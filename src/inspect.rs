//! Short-lived inspection worker. No names, samples or process IDs go to disk.
use crate::{
    features::{APPS, PROCESSES, SERVICES},
    metrics::Pdh,
};
use std::{
    collections::HashMap,
    sync::{
        mpsc::{self, Receiver, SyncSender},
        OnceLock,
    },
    time::{Duration, Instant},
};
use windows::{
    core::{w, Result, PCWSTR},
    System::Diagnostics::ProcessDiagnosticInfo,
    Win32::{
        Foundation::*,
        System::{
            Com::CoIncrementMTAUsage,
            ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS},
            Services::*,
            Threading::*,
        },
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Key {
    pub pid: u32,
    pub start: i64,
    boot: u64,
}
impl Key {
    pub(crate) fn new(pid: u32, start: i64) -> Self {
        // Boot estimate is sampled once. This cache never crosses a process restart.
        static BOOT: OnceLock<u64> = OnceLock::new();
        let boot = *BOOT.get_or_init(|| unsafe {
            use windows::Win32::System::SystemInformation::{
                GetSystemTimeAsFileTime, GetTickCount64,
            };
            let now = GetSystemTimeAsFileTime();
            (((now.dwHighDateTime as u64) << 32) | now.dwLowDateTime as u64)
                .saturating_sub(GetTickCount64() * 10000)
        });
        Self { pid, start, boot }
    }
}

#[derive(Default, Clone, Debug)]
struct Counts {
    cpu: Option<i64>,
    read: Option<i64>,
    write: Option<i64>,
}
#[derive(Clone, Default, Debug)]
pub struct Usage {
    pub cpu: Option<f64>,
    pub memory: Option<f64>,
    pub read: Option<f64>,
    pub write: Option<f64>,
    engines: HashMap<String, f64>,
}
impl Usage {
    pub fn gpu(&self) -> Option<f64> {
        self.engines
            .values()
            .copied()
            .reduce(f64::max)
            .map(|v| v.min(100.))
    }
    pub fn numbers(&self) -> [Option<f64>; 5] {
        [self.cpu, self.memory, self.read, self.write, self.gpu()]
    }
    fn merge(&mut self, b: &Self) {
        let add = |a: Option<f64>, b: Option<f64>| match (a, b) {
            (Some(x), Some(y)) => Some(x + y),
            _ => a.or(b),
        };
        self.cpu = add(self.cpu, b.cpu);
        self.memory = add(self.memory, b.memory);
        self.read = add(self.read, b.read);
        self.write = add(self.write, b.write);
        for (key, value) in &b.engines {
            *self.engines.entry(key.clone()).or_default() += value;
        }
    }
}

#[derive(Clone, Debug)]
pub struct Process {
    pub pid: u32,
    pub key: Option<Key>,
    pub name: String,
    pub usage: Usage,
    pub partial: bool,
}
#[derive(Clone, Debug)]
pub struct Service {
    pub host: Option<Key>,
    pub name: String,
    pub display: String,
    pub state: u32,
    pub startup: Option<u32>,
    pub pid: u32,
}
#[derive(Default, Debug)]
pub struct Snapshot {
    pub processes: Vec<Process>,
    pub services: Vec<Service>,
    pub process_error: bool,
    pub service_error: bool,
    pub sampled: Option<Instant>,
    pub disk: [Option<f64>; 2],
}

#[derive(Default)]
struct History {
    previous: HashMap<Key, Counts>,
    last: Option<Instant>,
}

fn delta(old: Option<i64>, new: Option<i64>, elapsed: f64) -> Option<f64> {
    let diff = new?.checked_sub(old?)?;
    (diff >= 0 && elapsed > 0.0 && elapsed <= 10.).then_some(diff as f64 / elapsed)
}

struct Owned(HANDLE);
impl Drop for Owned {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}
fn ticks(t: FILETIME) -> i64 {
    ((t.dwHighDateTime as i64) << 32) | t.dwLowDateTime as i64
}
fn counters(key: Key) -> (Counts, Option<f64>) {
    let mut counts = Counts::default();
    unsafe {
        let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, key.pid) else {
            return (counts, None);
        };
        let h = Owned(handle);
        let [mut start, mut end, mut kernel, mut user] = [FILETIME::default(); 4];
        if GetProcessTimes(h.0, &mut start, &mut end, &mut kernel, &mut user).is_err()
            || ticks(start) <= 0
            || ticks(start) != key.start
            || ticks(end) != 0
        {
            return (counts, None);
        }
        counts.cpu = ticks(kernel).checked_add(ticks(user));
        let mut io = IO_COUNTERS::default();
        if GetProcessIoCounters(h.0, &mut io).is_ok() {
            counts.read = io.ReadTransferCount.try_into().ok();
            counts.write = io.WriteTransferCount.try_into().ok();
        }
        let mut mem = PROCESS_MEMORY_COUNTERS::default();
        let memory =
            K32GetProcessMemoryInfo(h.0, &mut mem, size_of::<PROCESS_MEMORY_COUNTERS>() as u32)
                .as_bool()
                .then_some(mem.WorkingSetSize as f64);
        (counts, memory)
    }
}
impl History {
    fn sample(
        &mut self,
        now: Instant,
        gpu: HashMap<u32, HashMap<String, f64>>,
    ) -> Result<Vec<Process>> {
        // The snapshot includes creation times even for services that deny OpenProcess.
        // Requesting a separate WinRT usage report per PID is prohibitively expensive.
        // windows-rs caches the agile activation factory process-wide. Keep one MTA
        // reference for its lifetime, including between activity sessions. No sampler
        // thread or process data survives closing the window.
        static MTA: OnceLock<Result<()>> = OnceLock::new();
        MTA.get_or_init(|| unsafe { CoIncrementMTAUsage().map(|_| ()) })
            .clone()?;
        let list = ProcessDiagnosticInfo::GetForProcesses()?;
        let mut gpu = gpu;
        let mut current = HashMap::new();
        let mut processes = Vec::new();
        let seconds = self
            .last
            .map(|t| now.duration_since(t).as_secs_f64())
            .unwrap_or(0.);
        let processors = unsafe { GetActiveProcessorCount(u16::MAX) }.max(1) as f64;
        for index in 0..list.Size()? {
            let Ok(entry) = list.GetAt(index) else {
                continue;
            };
            let Ok(pid) = entry.ProcessId() else {
                continue;
            };
            if pid == 0 {
                continue;
            }
            let name = entry
                .ExecutableFileName()
                .ok()
                .map(|s| s.to_string_lossy())
                .filter(|s| !s.is_empty())
                .map(|s| s.rsplit(['\\', '/']).next().unwrap_or("").to_string())
                .unwrap_or_else(|| format!("PID {pid}"));
            let key = entry
                .ProcessStartTime()
                .ok()
                .filter(|t| t.UniversalTime > 0)
                .map(|t| Key::new(pid, t.UniversalTime));
            let (counts, memory) = key.map(counters).unwrap_or_default();
            let cpu = counts.cpu;
            let mut usage = Usage {
                memory,
                ..Default::default()
            };
            let partial = key.is_none()
                || cpu.is_none()
                || memory.is_none()
                || counts.read.is_none()
                || counts.write.is_none();
            if let Some(k) = key {
                if let Some(old) = self.previous.get(&k) {
                    usage.cpu =
                        delta(old.cpu, cpu, seconds).map(|n| (n / 100_000. / processors).min(100.));
                    usage.read = delta(old.read, counts.read, seconds);
                    usage.write = delta(old.write, counts.write, seconds);
                    usage.engines = gpu.remove(&pid).unwrap_or_default();
                }
                current.insert(k, counts);
            }
            processes.push(Process {
                pid,
                key,
                name,
                usage,
                partial,
            });
        }
        self.previous = current;
        self.last = Some(now);
        Ok(processes)
    }
}

pub fn grouped(processes: &[Process]) -> Vec<(String, usize, Usage, bool)> {
    let mut map = HashMap::new();
    for p in processes {
        let entry = map
            .entry(p.name.to_lowercase())
            .or_insert_with(|| (p.name.clone(), 0, Usage::default(), false));
        entry.1 += 1;
        entry.2.merge(&p.usage);
        entry.3 |=
            p.partial || p.usage.cpu.is_none() || p.usage.read.is_none() || p.usage.write.is_none();
    }
    map.into_values().collect()
}

struct Sc(SC_HANDLE);
impl Drop for Sc {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseServiceHandle(self.0);
        }
    }
}

unsafe fn startup(manager: SC_HANDLE, name: PCWSTR) -> Option<u32> {
    let service = Sc(OpenServiceW(manager, name, SERVICE_QUERY_CONFIG).ok()?);
    // SCM's maximum config buffer is 8 KiB. Retain only the start mode.
    let mut data = [0usize; 8192 / size_of::<usize>()];
    let config = data.as_mut_ptr().cast::<QUERY_SERVICE_CONFIGW>();
    let mut used = 0;
    QueryServiceConfigW(service.0, Some(config), 8192, &mut used).ok()?;
    Some((*config).dwStartType.0)
}

fn services() -> Result<Vec<Service>> {
    unsafe {
        let manager = Sc(OpenSCManagerW(
            PCWSTR::null(),
            PCWSTR::null(),
            SC_MANAGER_CONNECT | SC_MANAGER_ENUMERATE_SERVICE,
        )?);
        let mut records = Vec::new();
        let mut buf = vec![0usize; 256 * 1024 / size_of::<usize>()];
        let mut resume = 0;
        loop {
            let (mut size, mut count) = (0, 0);
            let bytes = std::slice::from_raw_parts_mut(
                buf.as_mut_ptr().cast::<u8>(),
                buf.len() * size_of::<usize>(),
            );
            let response = EnumServicesStatusExW(
                manager.0,
                SC_ENUM_PROCESS_INFO,
                SERVICE_WIN32,
                SERVICE_STATE_ALL,
                Some(bytes),
                &mut size,
                &mut count,
                Some(&mut resume),
                PCWSTR::null(),
            );
            if let Err(ref e) = response {
                if e.code() != ERROR_MORE_DATA.to_hresult() || count == 0 {
                    return Err(e.clone());
                }
            }
            for row in std::slice::from_raw_parts(
                buf.as_ptr().cast::<ENUM_SERVICE_STATUS_PROCESSW>(),
                count as usize,
            ) {
                let state = row.ServiceStatusProcess.dwCurrentState;
                let pid = if matches!(
                    state,
                    SERVICE_RUNNING
                        | SERVICE_PAUSED
                        | SERVICE_PAUSE_PENDING
                        | SERVICE_CONTINUE_PENDING
                ) {
                    row.ServiceStatusProcess.dwProcessId
                } else {
                    0
                };
                records.push(Service {
                    host: None,
                    name: row.lpServiceName.to_string().unwrap_or_default(),
                    display: row.lpDisplayName.to_string().unwrap_or_default(),
                    state: state.0,
                    pid,
                    startup: startup(manager.0, PCWSTR(row.lpServiceName.0)),
                });
            }
            if response.is_ok() {
                break;
            }
        }
        Ok(records)
    }
}

pub struct Worker {
    pub flags: u32,
    _stop: SyncSender<()>,
    pub output: Receiver<Snapshot>,
}
impl Worker {
    pub fn start(flags: u32) -> Option<Self> {
        if flags & (APPS | PROCESSES | SERVICES) == 0 {
            return None;
        }
        let (signal, stop) = mpsc::sync_channel(1);
        let (tx, output) = mpsc::sync_channel(1);
        std::thread::Builder::new()
            .name("LoadOwl inspection".into())
            .spawn(move || {
                let processes = flags & (APPS | PROCESSES) != 0;

                let mut history = History::default();
                let mut pdh = processes.then(Pdh::empty);
                let engine = pdh
                    .as_ref()
                    .and_then(|q| q.add(w!("\\GPU Engine(*)\\Utilization Percentage")));
                let disk = [
                    w!("\\PhysicalDisk(_Total)\\Disk Read Bytes/sec"),
                    w!("\\PhysicalDisk(_Total)\\Disk Write Bytes/sec"),
                ]
                .map(|name| pdh.as_ref().and_then(|q| q.add(name)));
                let mut cached = None;
                loop {
                    let now = Instant::now();
                    let mut result = Snapshot::default();
                    if processes {
                        let mut samples: HashMap<u32, HashMap<String, f64>> = HashMap::new();
                        if let Some(q) = &mut pdh {
                            if q.collect() {
                                result.disk = disk.map(|c| c.and_then(|c| q.value(c)));
                                if let Some(c) = engine {
                                    q.each(c, |name, value| {
                                        if let Some((pid, identity)) = name
                                            .strip_prefix("pid_")
                                            .and_then(|s| s.split_once("_luid_"))
                                        {
                                            if let Ok(pid) = pid.parse::<u32>() {
                                                *samples
                                                    .entry(pid)
                                                    .or_default()
                                                    .entry(identity.to_owned())
                                                    .or_default() += value.max(0.);
                                            }
                                        }
                                    });
                                }
                            }
                        }
                        match history.sample(now, samples) {
                            Ok(p) => result.processes = p,
                            Err(_) => result.process_error = true,
                        }
                    }
                    if flags & SERVICES != 0 {
                        if cached.as_ref().is_none_or(|(at, _): &(Instant, _)| {
                            at.elapsed() >= Duration::from_secs(5)
                        }) {
                            let rows = services().ok().map(|mut rows| {
                                let keys: HashMap<_, _> = result
                                    .processes
                                    .iter()
                                    .filter_map(|p| Some((p.pid, p.key?)))
                                    .collect();
                                for service in &mut rows {
                                    service.host = keys.get(&service.pid).copied();
                                }
                                rows
                            });
                            cached = Some((Instant::now(), rows));
                        }
                        if let Some((_, Some(rows))) = &cached {
                            result.services = rows.clone();
                        } else {
                            result.service_error = true;
                        }
                    }
                    result.sampled = Some(now);
                    if tx.send(result).is_err()
                        || stop.recv_timeout(Duration::from_secs(if processes { 1 } else { 5 }))
                            != Err(mpsc::RecvTimeoutError::Timeout)
                    {
                        break;
                    }
                }
            })
            .ok()?;
        Some(Self {
            flags,
            _stop: signal,
            output,
        })
    }
}

#[cfg(test)]
mod tests;
