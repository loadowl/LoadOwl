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

const MAX_SAMPLE_AGE: Duration = Duration::from_secs(10);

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
    pub vram: Option<f64>,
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
    pub fn numbers(&self) -> [Option<f64>; 6] {
        [
            self.cpu,
            self.memory,
            self.read,
            self.write,
            self.gpu(),
            self.vram,
        ]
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
        self.vram = add(self.vram, b.vram);
        if self.engines.is_empty() {
            self.engines = b.engines;
        } else {
            for (key, value) in b.engines {
                *self.engines.entry(key).or_default() += value;
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Access {
    #[default]
    Complete,
    Sampling,
    Partial,
    Unavailable,
    Denied,
}

impl Access {
    fn from_error(error: windows::core::Error) -> Self {
        if error.code() == E_ACCESSDENIED {
            Self::Denied
        } else {
            Self::Unavailable
        }
    }

    fn combined(self, other: Self) -> Self {
        use Access::*;
        match (self, other) {
            (a, b) if a == b => a,
            (Complete, Sampling) | (Sampling, Complete) => Sampling,
            (Unavailable, Denied) | (Denied, Unavailable) => Unavailable,
            _ => Partial,
        }
    }
}

#[derive(Clone, Default, Debug)]
pub struct App {
    pub name: String,
    pub count: usize,
    pub usage: Usage,
    pub access: Access,
}
fn aggregate(apps: &mut HashMap<String, App>, name: String, usage: Usage, access: Access) {
    let app = apps.entry(name.to_lowercase()).or_insert_with(|| App {
        name,
        access,
        ..Default::default()
    });
    app.count += 1;
    app.access = app.access.combined(access);
    app.usage.merge(usage);
}
#[derive(Clone, Default, Debug)]
pub struct Snapshot {
    pub apps: Vec<App>,
    pub error: Option<Access>,
    pub sampled: Option<Instant>,
    pub disk: [Option<f64>; 2],
}

impl Snapshot {
    pub fn fresh_at(&self, now: Instant) -> bool {
        self.sampled
            .and_then(|at| now.checked_duration_since(at))
            .is_some_and(|age| age < MAX_SAMPLE_AGE)
    }
}

#[derive(Default)]
struct History {
    previous: HashMap<Key, Counts>,
    last: Option<Instant>,
}

fn delta(old: Option<i64>, new: Option<i64>, elapsed: f64) -> Option<f64> {
    let diff = new?.checked_sub(old?)?;
    (diff >= 0 && elapsed > 0.0 && elapsed < MAX_SAMPLE_AGE.as_secs_f64())
        .then_some(diff as f64 / elapsed)
}

impl Counts {
    fn usage(
        &self,
        old: Option<&Self>,
        seconds: f64,
        processors: f64,
        memory: Option<f64>,
    ) -> (Usage, Access) {
        let mut usage = Usage {
            memory,
            ..Default::default()
        };
        if let Some(old) = old {
            usage.cpu =
                delta(old.cpu, self.cpu, seconds).map(|n| (n / 100_000. / processors).min(100.));
            usage.read = delta(old.read, self.read, seconds);
            usage.write = delta(old.write, self.write, seconds);
        }
        // Access depends on which counters Windows supplied. Rates can still
        // be pending for a readable process that needs a new baseline.
        let readable = [
            self.cpu.is_some(),
            memory.is_some(),
            self.read.is_some(),
            self.write.is_some(),
        ];
        let access = if !readable.contains(&true) {
            Access::Unavailable
        } else if readable.contains(&false) {
            Access::Partial
        } else if usage.cpu.is_none() || usage.read.is_none() || usage.write.is_none() {
            Access::Sampling
        } else {
            Access::Complete
        };
        (usage, access)
    }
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
fn counters(key: Key) -> Result<(Counts, Option<f64>)> {
    let mut counts = Counts::default();
    unsafe {
        let h = Owned(OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION,
            false,
            key.pid,
        )?);
        let [mut start, mut end, mut kernel, mut user] = [FILETIME::default(); 4];
        GetProcessTimes(h.0, &mut start, &mut end, &mut kernel, &mut user)?;
        if ticks(start) != key.start || ticks(end) != 0 {
            return Err(ERROR_NOT_FOUND.into());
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
        Ok((counts, memory))
    }
}
impl History {
    fn sample(
        &mut self,
        now: Instant,
        gpu: HashMap<u32, HashMap<String, f64>>,
        mut vram: HashMap<u32, f64>,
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
            let key = match entry.ProcessStartTime() {
                Ok(start) if start.UniversalTime > 0 => Key::new(pid, start.UniversalTime),
                result => {
                    let access = result.err().map_or(Access::Unavailable, Access::from_error);
                    aggregate(&mut apps, name, Usage::default(), access);
                    continue;
                }
            };
            let old = self.previous.get(&key);
            let (mut usage, mut access) = match counters(key) {
                Ok((counts, memory)) => {
                    let (mut usage, access) = counts.usage(old, seconds, processors, memory);
                    usage.vram = vram.remove(&pid);
                    current.insert(key, counts);
                    (usage, access)
                }
                Err(error) => {
                    let access = Access::from_error(error);
                    if access == Access::Denied {
                        // WinRT still identifies this process. Keep the key so independent
                        // PDH GPU readings can be attributed on the next interval.
                        current.insert(key, Counts::default());
                    }
                    (Usage::default(), access)
                }
            };
            if old.is_some() && current.contains_key(&key) {
                usage.engines = gpu.remove(&pid).unwrap_or_default();
                if matches!(access, Access::Denied | Access::Unavailable)
                    && !usage.engines.is_empty()
                {
                    access = Access::Partial;
                }
            }
            aggregate(&mut apps, name, usage, access);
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
                let gpu_memory = pdh.add(w!("\\GPU Process Memory(*)\\Dedicated Usage"));
                loop {
                    let now = Instant::now();
                    let mut result = Snapshot::default();
                    let mut samples: HashMap<u32, HashMap<String, f64>> = HashMap::new();
                    let mut vram: HashMap<u32, f64> = HashMap::new();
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
                        if let Some(c) = gpu_memory {
                            pdh.each(c, |name, value| {
                                if value.is_finite() && (0. ..1e15).contains(&value) {
                                    if let Some(pid) = name
                                        .strip_prefix("pid_")
                                        .and_then(|s| s.split('_').next())
                                        .and_then(|s| s.parse::<u32>().ok())
                                    {
                                        *vram.entry(pid).or_default() += value;
                                    }
                                }
                            });
                        }
                    }
                    match history.sample(now, samples, vram) {
                        Ok(apps) => result.apps = apps,
                        Err(error) => result.error = Some(Access::from_error(error)),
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
