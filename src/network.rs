//! Local IP Helper snapshots. Never open a socket or sum a tunnel with its transport.
use crate::features::{enabled, NETWORK};
use std::{
    sync::mpsc::{self, Receiver, SyncSender},
    thread::JoinHandle,
    time::{Duration, Instant},
};
use windows::{
    core::w,
    Win32::{
        NetworkManagement::{IpHelper::*, Ndis::IfOperStatusUp},
        Networking::WinSock::{AF_INET, AF_INET6, AF_UNSPEC},
        System::Registry::*,
    },
};
#[cfg(test)]
mod tests;

pub type Choice = (Option<u128>, String);
const MAX_GAP: Duration = Duration::from_secs(3);
const KEY: windows::core::PCWSTR = w!("Software\\LoadOwl");
const ADAPTER: windows::core::PCWSTR = w!("NetworkAdapter");

fn preference() -> Option<u128> {
    let mut id = 0u128;
    let mut size = 16;
    let result = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            KEY,
            ADAPTER,
            RRF_RT_REG_BINARY,
            None,
            Some((&mut id as *mut u128).cast()),
            Some(&mut size),
        )
    };
    (result.is_ok() && size == 16 && id != 0).then_some(id)
}

#[derive(Clone, Debug)]
struct Adapter {
    id: u128,
    index: u32,
    name: String,
    up: bool,
    bytes: [u64; 2],
}
#[derive(Default)]
struct Inventory {
    adapters: Vec<Adapter>,
    routed: Option<u128>,
}

#[derive(Clone, Copy)]
struct Route {
    index: u32,
    v6: bool,
    // 0 = default, 1 and 2 = lower and upper half of the address space.
    half: u8,
    cost: u64,
}

fn routed(adapters: &[Adapter], routes: &[Route]) -> Option<u128> {
    // Some VPNs install a pair of /1 routes instead of replacing /0.
    // Prefer a complete pair, then IPv4 over IPv6 and the lowest combined
    // interface and route metric. Never pick a random busy virtual NIC.
    routes
        .iter()
        .filter_map(|r| {
            let a = adapters.iter().find(|a| a.index == r.index && a.up)?;
            let cost = match r.half {
                0 => r.cost,
                1 => r.cost.max(
                    routes
                        .iter()
                        .filter(|s| s.index == r.index && s.v6 == r.v6 && s.half == 2)
                        .map(|s| s.cost)
                        .min()?,
                ),
                _ => return None,
            };
            Some((r.half == 0, r.v6, cost, r.index, a.id))
        })
        .min()
        .map(|x| x.4)
}

// Each successful Get*Table call returns a variable-length allocation
// containing NumEntries rows. Keep the owner alive until the last row is copied.
struct Table<T>(*mut T);
impl<T> Drop for Table<T> {
    fn drop(&mut self) {
        unsafe {
            FreeMibTable(self.0.cast());
        }
    }
}
macro_rules! rows {
    ($owner:ident, $row:ty) => {
        std::slice::from_raw_parts(
            std::ptr::addr_of!((*$owner.0).Table).cast::<$row>(),
            (*$owner.0).NumEntries as usize,
        )
    };
}

fn routes() -> Option<Vec<Route>> {
    unsafe {
        let mut interfaces = std::ptr::null_mut();
        GetIpInterfaceTable(AF_UNSPEC, &mut interfaces).ok().ok()?;
        let interfaces = Table(interfaces);
        let mut routes = std::ptr::null_mut();
        GetIpForwardTable2(AF_UNSPEC, &mut routes).ok().ok()?;
        let routes = Table(routes);
        Some(
            rows!(routes, MIB_IPFORWARD_ROW2)
                .iter()
                .filter_map(|r| {
                    let dest = r.DestinationPrefix;
                    if r.Loopback || dest.PrefixLength > 1 || r.ValidLifetime == 0 {
                        return None;
                    }
                    let family = dest.Prefix.si_family;
                    let half = if dest.PrefixLength == 0 {
                        0
                    } else {
                        let first = match family {
                            AF_INET => dest.Prefix.Ipv4.sin_addr.S_un.S_un_b.s_b1,
                            AF_INET6 => dest.Prefix.Ipv6.sin6_addr.u.Byte[0],
                            _ => return None,
                        };
                        1 + (first >> 7)
                    };
                    let interface = rows!(interfaces, MIB_IPINTERFACE_ROW).iter().find(|i| {
                        i.InterfaceIndex == r.InterfaceIndex
                            && i.Family == family
                            && i.Connected
                            && !(i.DisableDefaultRoutes && half == 0)
                    })?;
                    Some(Route {
                        index: r.InterfaceIndex,
                        v6: family == AF_INET6,
                        half,
                        cost: u64::from(r.Metric) + u64::from(interface.Metric),
                    })
                })
                .collect(),
        )
    }
}
fn inventory() -> Option<Inventory> {
    let adapters = unsafe {
        let mut table = std::ptr::null_mut();
        GetIfTable2(&mut table).ok().ok()?;
        let table = Table(table);
        let mut adapters: Vec<_> = rows!(table, MIB_IF_ROW2)
            .iter()
            .filter_map(|r| {
                let id = r.InterfaceGuid.to_u128();
                // MIB_IF_ROW2 flags FilterInterface and EndPointInterface.
                // Skip packet filter layers while retaining real VPN adapters.
                let internal = r.InterfaceAndOperStatusFlags._bitfield & 0x82 != 0;
                if internal || r.Type == IF_TYPE_SOFTWARE_LOOPBACK || id == 0 {
                    return None;
                }
                let end = r
                    .Alias
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(r.Alias.len());
                let name = String::from_utf16_lossy(&r.Alias[..end]);
                if name.is_empty() {
                    return None;
                }
                Some(Adapter {
                    id,
                    index: r.InterfaceIndex,
                    name,
                    up: r.OperStatus == IfOperStatusUp,
                    bytes: [r.InOctets, r.OutOctets],
                })
            })
            .collect();
        adapters.sort_by(|a, b| {
            b.up.cmp(&a.up)
                .then(a.name.cmp(&b.name))
                .then(a.id.cmp(&b.id))
        });
        adapters
    };
    let routed = routes().and_then(|r| routed(&adapters, &r));
    Some(Inventory { adapters, routed })
}

#[derive(Default)]
struct State {
    inventory: Inventory,
    previous: Option<(Instant, u128, u32, [u64; 2])>,
    rates: Option<[f64; 2]>,
}
impl State {
    fn observe(&mut self, at: Instant, inventory: Inventory, pin: Option<u128>) {
        self.inventory = inventory;
        let old = self.previous.take();
        self.rates = None;
        let Some(adapter) = self.selected(pin).filter(|a| a.up) else {
            return;
        };
        let (id, index, bytes) = (adapter.id, adapter.index, adapter.bytes);
        self.previous = Some((at, id, index, bytes));
        self.rates = old.and_then(|(then, previous, idx, last)| {
            let elapsed = at.checked_duration_since(then)?;
            if id != previous || index != idx || elapsed.is_zero() || elapsed > MAX_GAP {
                return None;
            }
            Some([
                bytes[0].checked_sub(last[0])? as f64 / elapsed.as_secs_f64(),
                bytes[1].checked_sub(last[1])? as f64 / elapsed.as_secs_f64(),
            ])
        });
    }
    fn selected(&self, pin: Option<u128>) -> Option<&Adapter> {
        let id = pin.or(self.inventory.routed)?;
        self.inventory.adapters.iter().find(|a| a.id == id)
    }
}

// A single worker for all displays. Bounded replies provide backpressure
// and dropping the sender wakes the sleeping worker on disable or resume.
struct Worker {
    _stop: SyncSender<()>,
    samples: Receiver<(Instant, Inventory)>,
}
#[derive(Default)]
pub struct Network {
    worker: Option<Worker>,
    thread: Option<JoinHandle<()>>,
    pin: Option<u128>,
    state: State,
}

impl Network {
    pub fn reset(&mut self) {
        self.worker = None;
        self.state = State::default();
    }

    pub fn tick(&mut self) {
        if !enabled(NETWORK) {
            self.reset();
            return;
        }
        if self.worker.is_none() {
            self.pin = preference();
        }
        if self.thread.as_ref().is_none_or(JoinHandle::is_finished) {
            self.state = State::default();
            let (stop, cancel) = mpsc::sync_channel(1);
            let (tx, samples) = mpsc::sync_channel(1);
            self.thread = std::thread::Builder::new()
                .name("LoadOwl network".into())
                .spawn(move || loop {
                    let start = Instant::now();
                    let data = inventory().unwrap_or_default();
                    if tx.send((start, data)).is_err()
                        || !matches!(
                            cancel.recv_timeout(
                                Duration::from_secs(1).saturating_sub(start.elapsed())
                            ),
                            Err(mpsc::RecvTimeoutError::Timeout)
                        )
                    {
                        break;
                    }
                })
                .ok();
            self.worker = Some(Worker {
                _stop: stop,
                samples,
            });
        }
        if let Some(worker) = &self.worker {
            while let Ok((at, sample)) = worker.samples.try_recv() {
                if at.elapsed() < MAX_GAP {
                    self.state.observe(at, sample, self.pin);
                } else {
                    self.state = State::default();
                }
            }
        }
        if self
            .state
            .previous
            .is_some_and(|(at, ..)| at.elapsed() >= MAX_GAP)
        {
            self.state = State::default();
        }
    }

    pub fn choose(&mut self, pin: Option<u128>) -> bool {
        if !enabled(NETWORK) {
            return false;
        }
        unsafe {
            if let Some(id) = pin {
                let bytes = id.to_le_bytes();
                let _ = RegSetKeyValueW(
                    HKEY_CURRENT_USER,
                    KEY,
                    ADAPTER,
                    REG_BINARY.0,
                    Some(bytes.as_ptr().cast()),
                    16,
                );
            } else {
                let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, KEY, ADAPTER);
            }
        }
        if preference() != pin {
            return false;
        }
        if self.pin != pin {
            self.pin = pin;
            self.state.rates = None;
            self.state.previous = None;
        }
        true
    }

    pub fn choices(&self) -> (Vec<Choice>, usize) {
        let mut list = vec![(None, tr!("Automatic", "Tự động").into())];
        for a in &self.state.inventory.adapters {
            let name = if a.up {
                a.name.clone()
            } else {
                format!("{} · {}", a.name, tr!("Disconnected", "Đã ngắt kết nối"))
            };
            list.push((Some(a.id), name));
        }
        let index = list
            .iter()
            .position(|(id, _)| *id == self.pin)
            .unwrap_or_else(|| {
                list.push((
                    self.pin,
                    tr!(
                        "Saved adapter · unavailable",
                        "Bộ điều hợp đã lưu · không khả dụng"
                    )
                    .into(),
                ));
                list.len() - 1
            });
        (list, index)
    }

    pub fn name(&self) -> &str {
        match self.state.selected(self.pin) {
            Some(a) if a.up => &a.name,
            Some(_) => tr!("Disconnected", "Đã ngắt kết nối"),
            None if self.pin.is_some() => tr!("Adapter unavailable", "Không có bộ điều hợp"),
            None => tr!("No active route", "Không có tuyến hoạt động"),
        }
    }
    pub fn rate(&self, upload: bool) -> String {
        self.state
            .rates
            .map_or_else(|| "–".into(), |rates| format_rate(rates[upload as usize]))
    }
}

fn format_rate(mut bytes: f64) -> String {
    for unit in ["B/s", "KB/s", "MB/s", "GB/s", "TB/s"] {
        if bytes < 999.5 {
            return if bytes < 9.95 && unit != "B/s" {
                format!("{bytes:.1} {unit}")
            } else {
                format!("{bytes:.0} {unit}")
            };
        }
        bytes /= 1000.;
    }
    ">999 TB/s".into()
}

#[cfg(test)]
impl Network {
    pub(crate) fn fixture(&mut self) {
        self.state.inventory = Inventory {
            routed: Some(11),
            adapters: vec![
                Adapter {
                    id: 11,
                    index: 1,
                    name: "Wi-Fi".into(),
                    up: true,
                    bytes: [0, 0],
                },
                Adapter {
                    id: 12,
                    index: 2,
                    name: "Ethernet".into(),
                    up: true,
                    bytes: [0, 0],
                },
                Adapter {
                    id: 13,
                    index: 3,
                    name: "VPN".into(),
                    up: false,
                    bytes: [0, 0],
                },
            ],
        };
        self.state.rates = Some([2_400_000., 386_000.]);
    }
    pub(crate) fn inactive(&self) -> bool {
        self.worker.is_none()
            && self.state.inventory.adapters.is_empty()
            && self.state.rates.is_none()
    }
    pub(crate) fn saved() -> Option<u128> {
        preference()
    }
}
