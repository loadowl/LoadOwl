//! Group live resource usage by executable before sending it to the Apps tab.
use crate::metrics::Pdh;
use std::{
    collections::HashMap,
    sync::{
        mpsc::{self, Receiver, SyncSender},
        OnceLock,
    },
    time::{Duration, Instant},
};
use windows::{
    core::{w, Result},
    System::Diagnostics::ProcessDiagnosticInfo,
    Win32::{
        Foundation::*,
        System::{
            Com::CoIncrementMTAUsage,
            ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS},
            Threading::*,
        },
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct Key {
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
    fn merge(&mut self, b: Self) {
        let add = |a: Option<f64>, b: Option<f64>| match (a, b) {
            (Some(x), Some(y)) => Some(x + y),
            _ => a.or(b),
        };
        self.cpu = add(self.cpu, b.cpu);
        self.memory = add(self.memory, b.memory);
        self.read = add(self.read, b.read);
        self.write = add(self.write, b.write);
        if self.engines.is_empty() {
            self.engines = b.engines;
        } else {
            for (key, value) in b.engines {
                *self.engines.entry(key).or_default() += value;
            }
        }
    }
}

#[derive(Default, Debug)]
pub struct App {
    pub name: String,
    pub count: usize,
    pub usage: Usage,
    pub partial: bool,
}
fn aggregate(apps: &mut HashMap<String, App>, name: String, usage: Usage, partial: bool) {
    let app = apps.entry(name.to_lowercase()).or_insert_with(|| App {
        name,
        ..Default::default()
    });
    app.count += 1;
    app.partial |= partial || usage.cpu.is_none() || usage.read.is_none() || usage.write.is_none();
    app.usage.merge(usage);
}
#[derive(Default, Debug)]
pub struct Snapshot {
    pub apps: Vec<App>,
    pub failed: bool,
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
    ) -> Result<Vec<App>> {
        // Requesting a separate WinRT usage report per PID is prohibitively expensive.
        // windows-rs caches the agile activation factory process-wide. Keep one MTA
        // reference for its lifetime, including between activity sessions. No sampler
        // thread or process data survives closing the window.
        static MTA: OnceLock<Result<()>> = OnceLock::new();
        MTA.get_or_init(|| unsafe { CoIncrementMTAUsage().map(|_| ()) })
            .clone()?;
        let list = ProcessDiagnosticInfo::GetForProcesses()?;
        let mut gpu = gpu;
        let mut current = HashMap::with_capacity(self.previous.len());
        let mut apps = HashMap::new();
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
            let Some(name) = entry
                .ExecutableFileName()
                .ok()
                .map(|s| {
                    let mut name = s.to_string_lossy();
                    if let Some(i) = name.rfind(['\\', '/']) {
                        name.drain(..=i);
                    }
                    name
                })
                .filter(|s| !s.is_empty())
            else {
                continue;
            };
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
            aggregate(&mut apps, name, usage, partial);
        }
        self.previous = current;
        self.last = Some(now);
        Ok(apps.into_values().collect())
    }
}

pub struct Worker {
    _stop: SyncSender<()>,
    pub output: Receiver<Snapshot>,
}
impl Worker {
    pub fn start() -> Option<Self> {
        let (signal, stop) = mpsc::sync_channel(1);
        let (tx, output) = mpsc::sync_channel(1);
        std::thread::Builder::new()
            .name("LoadOwl app ranking".into())
            .spawn(move || {
                let mut history = History::default();
                let mut pdh = Pdh::empty();
                let engine = pdh.add(w!("\\GPU Engine(*)\\Utilization Percentage"));
                let disk = [
                    w!("\\PhysicalDisk(_Total)\\Disk Read Bytes/sec"),
                    w!("\\PhysicalDisk(_Total)\\Disk Write Bytes/sec"),
                ]
                .map(|name| pdh.add(name));
                loop {
                    let now = Instant::now();
                    let mut result = Snapshot::default();
                    let mut samples: HashMap<u32, HashMap<String, f64>> = HashMap::new();
                    if pdh.collect() {
                        result.disk = disk.map(|c| c.and_then(|c| pdh.value(c)));
                        if let Some(c) = engine {
                            pdh.each(c, |name, value| {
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
                    match history.sample(now, samples) {
                        Ok(apps) => result.apps = apps,
                        Err(_) => result.failed = true,
                    }
                    result.sampled = Some(now);
                    if tx.send(result).is_err()
                        || stop.recv_timeout(Duration::from_secs(1))
                            != Err(mpsc::RecvTimeoutError::Timeout)
                    {
                        break;
                    }
                }
            })
            .ok()?;
        Some(Self {
            _stop: signal,
            output,
        })
    }
}

#[cfg(test)]
mod tests;
