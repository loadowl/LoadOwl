//! Local IP Helper snapshots. Never open a socket or sum a tunnel with its transport.
use crate::features::{enabled, NETWORK};
use std::{
    sync::{
        atomic::{AtomicUsize, Ordering},
        mpsc::{self, Receiver, Sender},
        Arc,
    },
    thread::JoinHandle,
    time::{Duration, Instant},
};
use windows::{
    core::w,
    Win32::{
        Foundation::HANDLE,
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
fn inventory(automatic: bool) -> Option<Inventory> {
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
    let routed = if automatic {
        routes().and_then(|r| routed(&adapters, &r))
    } else {
        None
    };
    Some(Inventory { adapters, routed })
}

#[derive(Default)]
struct State {
    inventory: Arc<Inventory>,
    previous: Option<(Instant, u128, u32, [u64; 2])>,
    rates: Option<[f64; 2]>,
}
impl State {
    #[cfg(test)]
    fn observe(&mut self, at: Instant, inventory: Inventory, pin: Option<u128>) {
        self.record(at, Arc::new(inventory), pin, None);
    }

    fn record(
        &mut self,
        at: Instant,
        inventory: Arc<Inventory>,
        pin: Option<u128>,
        counters: Option<[u64; 2]>,
    ) {
        self.inventory = inventory;
        let old = self.previous.take();
        self.rates = None;
        let Some(adapter) = self.selected(pin).filter(|a| a.up) else {
            return;
        };
        let (id, index, bytes) = (adapter.id, adapter.index, counters.unwrap_or(adapter.bytes));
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
        self.inventory.selected(pin)
    }
}

impl Inventory {
    fn selected(&self, pin: Option<u128>) -> Option<&Adapter> {
        let id = pin.or(self.routed)?;
        self.adapters.iter().find(|a| a.id == id)
    }
}

// IP Helper may deliver a whole burst of updates during a VPN switch.
// Callbacks only mark the inventory dirty. They never borrow worker data.
static CHANGES: AtomicUsize = AtomicUsize::new(0);

unsafe extern "system" fn interface_change(
    _: *const std::ffi::c_void,
    _: *const MIB_IPINTERFACE_ROW,
    _: MIB_NOTIFICATION_TYPE,
) {
    CHANGES.fetch_add(1, Ordering::Relaxed);
}
unsafe extern "system" fn route_change(
    _: *const std::ffi::c_void,
    _: *const MIB_IPFORWARD_ROW2,
    _: MIB_NOTIFICATION_TYPE,
) {
    CHANGES.fetch_add(1, Ordering::Relaxed);
}

struct Watch(Vec<HANDLE>);
impl Watch {
    fn new() -> Self {
        let mut handles = Vec::new();
        unsafe {
            let mut handle = HANDLE::default();
            if NotifyIpInterfaceChange(AF_UNSPEC, Some(interface_change), None, false, &mut handle)
                .is_ok()
            {
                handles.push(handle);
            }
            if NotifyRouteChange2(
                AF_UNSPEC,
                Some(route_change),
                std::ptr::null(),
                false,
                &mut handle,
            )
            .is_ok()
            {
                handles.push(handle);
            }
        }
        Self(handles)
    }
}
impl Drop for Watch {
    fn drop(&mut self) {
        for &handle in &self.0 {
            unsafe {
                let _ = CancelMibChangeNotify2(handle);
            }
        }
    }
}

fn counters(adapter: &Adapter) -> Option<[u64; 2]> {
    let mut row = MIB_IF_ROW2 {
        InterfaceIndex: adapter.index,
        ..Default::default()
    };
    unsafe {
        GetIfEntry2(&mut row).ok().ok()?;
    }
    // The same interface index can be assigned to a different adapter.
    (row.InterfaceGuid.to_u128() == adapter.id && row.OperStatus == IfOperStatusUp)
        .then_some([row.InOctets, row.OutOctets])
}

struct Sample {
    at: Instant,
    pin: Option<u128>,
    inventory: Arc<Inventory>,
    counters: Option<[u64; 2]>,
}

#[derive(Default)]
struct Reader {
    inventory: Arc<Inventory>,
    last: Option<(Instant, usize, Option<u128>)>,
}
impl Reader {
    fn read(
        &mut self,
        at: Instant,
        pin: Option<u128>,
        generation: usize,
        watching: bool,
        discover: impl FnOnce(bool) -> Option<Inventory>,
        read: impl FnOnce(&Adapter) -> Option<[u64; 2]>,
    ) -> Sample {
        // Keep the one-second byte counters. Revisit interface names and routes
        // periodically even if Windows misses a notification.
        let active = self.inventory.selected(pin).filter(|a| a.up);
        let ttl = if active.is_some() {
            Duration::from_secs(15)
        } else {
            MAX_GAP
        };
        let stable = watching
            && self.last.is_some_and(|(last, changes, selection)| {
                at.duration_since(last) < ttl && generation == changes && selection == pin
            });
        let counts = if stable { active.and_then(read) } else { None };
        if !stable || (active.is_some() && counts.is_none()) {
            self.inventory = Arc::new(discover(pin.is_none()).unwrap_or_default());
            self.last = Some((at, generation, pin));
        }
        Sample {
            at,
            pin,
            inventory: self.inventory.clone(),
            counters: counts,
        }
    }
}

struct Worker {
    select: Sender<Option<u128>>,
    samples: Receiver<Sample>,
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
            let (select, changes) = mpsc::channel();
            let (tx, samples) = mpsc::sync_channel(1);
            let mut pin = self.pin;
            self.thread = std::thread::Builder::new()
                .name("LoadOwl network".into())
                .spawn(move || {
                    let watch = Watch::new();
                    let mut reader = Reader::default();
                    loop {
                        let start = Instant::now();
                        let mut sample = reader.read(
                            start,
                            pin,
                            CHANGES.load(Ordering::Relaxed),
                            watch.0.len() == 2,
                            inventory,
                            counters,
                        );
                        // Discovery and route reads happen before the sample is
                        // delivered. Timestamp the completed snapshot so the
                        // following rate divides by the matching interval.
                        sample.at = Instant::now();
                        let wait = Duration::from_secs(1).saturating_sub(sample.at.elapsed());
                        if tx.send(sample).is_err() {
                            break;
                        }
                        // Wait one second from the completed measurement, not
                        // from before a slow interface or route discovery.
                        match changes.recv_timeout(wait) {
                            Ok(selection) => pin = changes.try_iter().last().unwrap_or(selection),
                            Err(mpsc::RecvTimeoutError::Timeout) => (),
                            Err(mpsc::RecvTimeoutError::Disconnected) => break,
                        }
                    }
                })
                .ok();
            self.worker = Some(Worker { select, samples });
        }
        if let Some(worker) = &self.worker {
            while let Ok(sample) = worker.samples.try_recv() {
                if sample.pin != self.pin {
                    continue;
                }
                if sample.at.elapsed() < MAX_GAP {
                    self.state
                        .record(sample.at, sample.inventory, self.pin, sample.counters);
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
            if let Some(worker) = &self.worker {
                let _ = worker.select.send(pin);
            }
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
        self.state.inventory = Arc::new(Inventory {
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
        });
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
