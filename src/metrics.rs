//! System metrics. No driver and no admin rights needed:
//! CPU and GPU via PDH (the same source Task Manager uses), RAM via GlobalMemoryStatusEx,
//! adapter names and VRAM size via DXGI.

use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, IDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE, DXGI_ERROR_NOT_FOUND,
};
use windows::Win32::System::Performance::*;
use windows::Win32::System::ProcessStatus::{GetPerformanceInfo, PERFORMANCE_INFORMATION};
use windows::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};
use windows::Win32::System::SystemInformation::{GetTickCount64, GlobalMemoryStatusEx, MEMORYSTATUSEX};

pub const HISTORY_LEN: usize = 60;
pub const ENGINE_LABELS: [&str; 5] = ["3D", "Copy", "Video Decode", "Video Encode", "Compute"];

const PDH_MORE_DATA: u32 = 0x800007D2;
const MICROSOFT_VENDOR_ID: u32 = 0x1414;

pub type Ring = VecDeque<f32>;

fn push(r: &mut Ring, v: f32) {
    if r.len() == HISTORY_LEN {
        r.pop_front();
    }
    r.push_back(v);
}

#[derive(Clone, Default)]
pub struct GpuStat {
    pub name: String,
    pub util: Option<f32>,
    /// (index into ENGINE_LABELS, %), only engine types this adapter has reported
    pub engines: Vec<(usize, Option<f32>)>,
    pub vram_used: Option<u64>,
    pub vram_total: u64,
    pub shared_used: Option<u64>,
}

impl GpuStat {
    pub fn vram_pct(&self) -> Option<f32> {
        pct(self.vram_used?, self.vram_total)
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct DiskStat {
    pub active: Option<f32>,
    pub queue: Option<f32>,
    pub latency_ms: Option<f32>,
}

#[derive(Clone, Default)]
pub struct Snapshot {
    pub cpu: Option<f32>,
    pub utility: bool,
    pub cpu_mhz: f32,
    pub cpu_perf: Option<f32>,
    pub cpu_nominal_mhz: Option<f32>,
    pub cpu_limited: bool,
    pub cores: Vec<f32>,
    pub cpu_pending: bool,
    pub gpu_pending: bool,
    /// Physical bytes in use and total. None if Windows has no valid sample.
    pub ram: Option<(u64, u64)>,
    /// Commit charge in bytes (used, limit).
    pub commit: Option<(u64, u64)>,
    pub disk: DiskStat,
    pub processes: Option<u32>,
    pub uptime_s: u64,
    pub gpus: Vec<GpuStat>,
    /// Adapter shown on the taskbar bar: the one with the most dedicated VRAM
    pub main_gpu: Option<usize>,
}

impl Snapshot {
    pub fn ram_pct(&self) -> Option<f32> {
        let (used, total) = self.ram?;
        pct(used, total)
    }

    pub fn main_gpu(&self) -> Option<&GpuStat> {
        self.main_gpu.and_then(|i| self.gpus.get(i))
    }
}

fn pct(used: u64, total: u64) -> Option<f32> {
    (total > 0).then(|| (used as f64 / total as f64 * 100.0) as f32)
}

fn accumulate_bytes(total: &mut Option<u64>, value: f64) {
    if value.is_finite() && value >= 0.0 && value < u64::MAX as f64 {
        *total = total.unwrap_or(0).checked_add(value as u64);
    }
}

struct Adapter {
    name: String,
    /// "0x00000000_0x0000d1e3", matches PDH instance names
    luid: String,
    id: windows::Win32::Foundation::LUID,
    vram_total: u64,
    seen_engines: [bool; ENGINE_LABELS.len()],
}

pub struct Monitor {
    pub sensors: crate::sensors::Hub,
    pub network: crate::network::Network,
    pub recorder: crate::recorder::Recorder,
    pdh: Pdh,
    adapters: Vec<Adapter>,
    main_gpu_id: Option<windows::Win32::Foundation::LUID>,
    pub cpu_name: String,
    pub snap: Snapshot,
    pub cpu_hist: Ring,
    last_tick: Option<Instant>,
    cpu_ready: bool,
    gpu_ready: bool,
    limit_ticks: u8,
    battery_samples: VecDeque<(Instant, f64)>,
    refresh_at: Option<Instant>,
    pub ram_hist: Ring,
    pub gpu_hist: Vec<Ring>,
    pub vram_hist: Vec<Ring>,
}

impl Monitor {
    pub fn new() -> Self {
        let found = enum_adapters();
        let refresh_at = found.is_none().then(|| Instant::now() + Duration::from_secs(3));
        let adapters = found.unwrap_or_default();
        let n = adapters.len();
        Self {
            pdh: Pdh::new(n > 0),
            sensors: Default::default(),
            network: Default::default(),
            recorder: Default::default(),
            adapters,
            main_gpu_id: None,
            cpu_name: cpu_name(),
            snap: Snapshot::default(),
            cpu_hist: Ring::new(),
            last_tick: None,
            cpu_ready: false,
            gpu_ready: false,
            limit_ticks: 0,
            battery_samples: VecDeque::new(),
            refresh_at,
            ram_hist: Ring::new(),
            gpu_hist: vec![Ring::new(); n],
            vram_hist: vec![Ring::new(); n],
        }
    }

    pub fn battery_discharge_average(&self) -> Option<f64> {
        (!self.battery_samples.is_empty()).then(|| {
            self.battery_samples.iter().map(|(_, w)| *w).sum::<f64>()
                / self.battery_samples.len() as f64
        })
    }

    #[cfg(test)]
    pub fn core_bars_active(&self) -> bool {
        self.pdh.cores.is_some()
    }

    pub fn apply_preferences(&mut self) {
        self.network.tick();
        let utility = crate::features::enabled(crate::features::UTILITY);
        if self.pdh.core_bars != crate::features::enabled(crate::features::CORE_BARS) {
            self.snap.cores.clear();
            self.pdh.set_core_bars(utility);
        }
        if self.snap.utility != utility {
            self.snap.cpu = None;
            self.snap.utility = utility;
            self.snap.cores.clear();
            self.cpu_hist.clear();
            self.pdh.set_cpu_mode(utility);
            self.cpu_ready = false;
            self.snap.cpu_pending = true;
        }
        self.sensors.tick(
            self.snap
                .main_gpu
                .and_then(|i| self.adapters.get(i))
                .map(|a| a.id),
        );
        self.recorder.preferences_changed();
    }

    pub fn resume(&mut self) {
        self.network.reset();
        self.sensors.reset();
        self.recorder.resume();
        self.last_tick = None;
        self.cpu_ready = false;
        self.gpu_ready = false;
        self.limit_ticks = 0;
        self.battery_samples.clear();
        self.snap = Snapshot::default();
        self.cpu_hist.clear();
        self.ram_hist.clear();
        for history in self.gpu_hist.iter_mut().chain(&mut self.vram_hist) {
            history.clear();
        }
        self.refresh_at = Some(Instant::now());
    }

    /// Coalesce device broadcasts. Run DXGI discovery outside the window procedure.
    pub fn devices_changed(&mut self) {
        let due = Instant::now() + Duration::from_millis(750);
        self.refresh_at = Some(self.refresh_at.map_or(due, |old| old.min(due)));
    }

    fn refresh_adapters(&mut self, mut next: Vec<Adapter>) {
        // Enumeration order is not stable. Only the same Windows LUID may
        // inherit graphs. Moved adapters keep history and new ones start empty.
        let mut gpu = Vec::with_capacity(next.len());
        let mut vram = Vec::with_capacity(next.len());
        let mut changed = next.len() != self.adapters.len();
        for adapter in &mut next {
            if let Some(i) = self.adapters.iter().position(|a| a.id == adapter.id) {
                adapter.seen_engines = self.adapters[i].seen_engines;
                gpu.push(std::mem::take(&mut self.gpu_hist[i]));
                vram.push(if adapter.vram_total == self.adapters[i].vram_total {
                    std::mem::take(&mut self.vram_hist[i])
                } else {
                    Ring::new()
                });
            } else {
                changed = true;
                gpu.push(Ring::new());
                vram.push(Ring::new());
            }
        }
        self.gpu_hist = gpu;
        self.vram_hist = vram;
        self.adapters = next;
        if changed
            || !self.gpu_ready
            || self.snap.gpus.iter().any(|g| g.util.is_none())
            || self.pdh.gpu_engine.is_none()
            || self.pdh.gpu_shared.is_none()
            || self.pdh.gpu_dedicated.is_none()
        {
            self.pdh.bind_gpu(!self.adapters.is_empty());
            self.gpu_ready = false;
        }
    }

    pub fn tick(&mut self) {
        let now = Instant::now();
        if self
            .last_tick
            .is_some_and(|t| now.duration_since(t) >= Duration::from_secs(10))
        {
            self.resume();
        }
        self.last_tick = Some(now);
        if self.refresh_at.is_some_and(|due| Instant::now() >= due) {
            if let Some(adapters) = enum_adapters() {
                self.refresh_adapters(adapters);
                self.refresh_at = None;
            } else {
                // A failed enumeration is not evidence that every GPU vanished.
                self.refresh_at = Some(now + Duration::from_secs(10));
            }
        }
        self.network.tick();
        let utility = crate::features::enabled(crate::features::UTILITY);
        if self.pdh.utility != utility {
            self.pdh.set_cpu_mode(utility);
            self.cpu_ready = false;
            self.cpu_hist.clear();
        }
        let collected = self.pdh.collect();
        let fresh = std::mem::replace(&mut self.cpu_ready, collected);
        let gpu_fresh = std::mem::replace(&mut self.gpu_ready, collected);
        let mut s = Snapshot {
            utility,
            cpu_pending: collected && !fresh && self.pdh.cpu.is_some(),
            gpu_pending: collected && !gpu_fresh && self.pdh.gpu_engine.is_some(),
            ..Default::default()
        };
        // PDH computes busy time from successive Windows idle-time counters.
        // Only valid intervals contribute. Gaps must not look like idle CPUs.
        if collected && fresh {
            s.cpu = self.pdh.cpu.and_then(|c| self.pdh.value(c)).and_then(cpu_percent);
            if let (Some(f), Some(p)) = (self.pdh.freq, self.pdh.perf) {
                if let (Some(f), Some(p)) = (self.pdh.value(f), self.pdh.value(p)) {
                    if f.is_finite() && f > 0.0 && p.is_finite() && p > 0.0 {
                        s.cpu_nominal_mhz = Some(f as f32);
                        s.cpu_perf = Some(p as f32);
                        s.cpu_mhz = (f * p / 100.0) as f32;
                    }
                }
            }
        }
        // Only call it performance-limited after several loaded samples below
        // nominal speed. The caller adds thermal context when available.
        if s.cpu.unwrap_or(0.0) >= 55.0 && s.cpu_perf.is_some_and(|p| p < 90.0) {
            self.limit_ticks = self.limit_ticks.saturating_add(1);
        } else {
            self.limit_ticks = 0;
        }
        s.cpu_limited = self.limit_ticks >= 3;
        if let Some(c) = self.pdh.cores.filter(|_| collected && fresh) {
            let mut cores: Vec<((u32, u32), f32)> = Vec::new();
            self.pdh.each(c, |name, v| {
                // instance names look like "0,5" = (group, thread); skip "_Total" and "0,_Total"
                let Some((g, i)) = name.split_once(',') else {
                    return;
                };
                if let (Ok(g), Ok(i)) = (g.parse(), i.parse()) {
                    if let Some(value) = cpu_percent(v) {
                        cores.push(((g, i), value));
                    }
                }
            });
            cores.sort_by_key(|c| c.0);
            s.cores = cores.into_iter().map(|c| c.1).collect();
        }

        // RAM
        let mut ms = MEMORYSTATUSEX {
            dwLength: size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };
        if unsafe { GlobalMemoryStatusEx(&mut ms) }.is_ok()
            && ms.ullTotalPhys > 0
            && ms.ullAvailPhys <= ms.ullTotalPhys
        {
            s.ram = Some((ms.ullTotalPhys - ms.ullAvailPhys, ms.ullTotalPhys));
        }
        let mut pi = PERFORMANCE_INFORMATION {
            cb: size_of::<PERFORMANCE_INFORMATION>() as u32,
            ..Default::default()
        };
        if unsafe { GetPerformanceInfo(&mut pi, pi.cb) }.is_ok() {
            s.processes = Some(pi.ProcessCount);
            if pi.PageSize > 0 && pi.CommitLimit > 0 {
                s.commit = Some((
                    (pi.CommitTotal as u64).saturating_mul(pi.PageSize as u64),
                    (pi.CommitLimit as u64).saturating_mul(pi.PageSize as u64),
                ));
            }
        }
        if collected {
            s.disk.active = self
                .pdh
                .disk_idle
                .and_then(|c| self.pdh.value(c))
                .filter(|v| v.is_finite())
                .map(|idle| (100.0 - idle).clamp(0.0, 100.0) as f32);
            s.disk.queue = self
                .pdh
                .disk_queue
                .and_then(|c| self.pdh.value(c))
                .filter(|v| v.is_finite() && *v >= 0.0)
                .map(|v| v as f32);
            s.disk.latency_ms = self
                .pdh
                .disk_latency
                .and_then(|c| self.pdh.value(c))
                .filter(|v| v.is_finite() && *v >= 0.0)
                .map(|v| (v * 1000.0) as f32);
        }
        s.uptime_s = unsafe { GetTickCount64() } / 1000;

        // GPU
        let mut gpus: Vec<GpuStat> = self
            .adapters
            .iter()
            .map(|a| GpuStat {
                name: a.name.clone(),
                vram_total: a.vram_total,
                ..Default::default()
            })
            .collect();
        let adapters = &self.adapters;
        let find = |luid: &str| adapters.iter().position(|a| a.luid.eq_ignore_ascii_case(luid));

        // Instance: "pid_1234_luid_0x00000000_0x0000D1E3_phys_0_eng_0_engtype_3D".
        // Sum all processes per engine; the adapter's % is its busiest engine (same as Task Manager).
        let mut engines = vec![HashMap::new(); gpus.len()];
        if let Some(c) = self.pdh.gpu_engine.filter(|_| collected && gpu_fresh) {
            self.pdh.each(c, |name, v| {
                if !v.is_finite() || v < 0.0 {
                    return;
                }
                let Some((_, instance)) = name.split_once("luid_") else {
                    return;
                };
                let Some((luid, engine)) = instance.split_once("_phys_") else {
                    return;
                };
                let Some(ai) = find(luid) else {
                    return;
                };
                add_engine(&mut engines[ai], engine, v);
            });
        }
        let mut kinds = vec![[None::<f32>; ENGINE_LABELS.len()]; gpus.len()];
        for (ai, counters) in engines.into_iter().enumerate() {
            for (kind, value) in counters.into_values() {
                let v = value.clamp(0.0, 100.0) as f32;
                gpus[ai].util = Some(gpus[ai].util.unwrap_or(0.).max(v));
                if let Some(k) = kind {
                    kinds[ai][k] = Some(kinds[ai][k].unwrap_or(0.).max(v));
                    self.adapters[ai].seen_engines[k] = true;
                }
            }
        }
        for (i, g) in gpus.iter_mut().enumerate() {
            g.engines = (0..ENGINE_LABELS.len())
                .filter(|&k| self.adapters[i].seen_engines[k])
                .map(|k| (k, kinds[i][k]))
                .collect();
        }

        // Instance: "luid_0x00000000_0x0000D1E3_phys_0"
        let adapters = &self.adapters;
        let find = |luid: &str| adapters.iter().position(|a| a.luid.eq_ignore_ascii_case(luid));
        for (counter, shared) in [(self.pdh.gpu_dedicated, false), (self.pdh.gpu_shared, true)] {
            let Some(c) = counter.filter(|_| collected) else {
                continue;
            };
            self.pdh.each(c, |name, v| {
                let Some(ai) = between(name, "luid_", "_phys").and_then(find) else {
                    return;
                };
                if shared {
                    accumulate_bytes(&mut gpus[ai].shared_used, v);
                } else {
                    accumulate_bytes(&mut gpus[ai].vram_used, v);
                }
            });
        }
        let best = gpus
            .iter()
            .map(|g| g.vram_total)
            .max()
            .unwrap_or(0);
        let candidates: Vec<usize> = gpus
            .iter()
            .enumerate()
            .filter(|(_, g)| g.vram_total == best)
            .map(|(i, _)| i)
            .collect();
        s.main_gpu = candidates
            .iter()
            .copied()
            .find(|&i| Some(self.adapters[i].id) == self.main_gpu_id)
            .or_else(|| candidates.first().copied());
        self.main_gpu_id = s.main_gpu.map(|i| self.adapters[i].id);
        s.gpus = gpus;

        push(&mut self.cpu_hist, s.cpu.unwrap_or(f32::NAN));
        push(&mut self.ram_hist, s.ram_pct().unwrap_or(f32::NAN));
        for (i, g) in s.gpus.iter().enumerate() {
            push(&mut self.gpu_hist[i], g.util.unwrap_or(f32::NAN));
            push(&mut self.vram_hist[i], g.vram_pct().unwrap_or(f32::NAN));
        }
        self.sensors
            .tick(s.main_gpu.and_then(|i| self.adapters.get(i)).map(|a| a.id));
        if let Some(info) = self.sensors.battery_info() {
            if info.discharging {
                if let Some(rate) = info.rate_w.filter(|w| w.is_finite() && *w > 0.0) {
                    self.battery_samples.push_back((Instant::now(), rate));
                    self.battery_samples
                        .retain(|(t, _)| t.elapsed() < Duration::from_secs(30));
                }
            } else {
                self.battery_samples.clear();
            }
        } else {
            self.battery_samples.clear();
        }
        self.snap = s;
        self.recorder
            .tick(&self.snap, &self.sensors, &self.cpu_name);
    }
}

fn cpu_percent(v: f64) -> Option<f32> {
    (v.is_finite() && v >= 0.0).then_some(v.min(100.0) as f32)
}

fn between<'a>(s: &'a str, start: &str, end: &str) -> Option<&'a str> {
    let i = s.find(start)? + start.len();
    let j = s[i..].find(end)? + i;
    Some(&s[i..j])
}

// Many processes report the same engine. Allocate its name and classify
// its type once per adapter, including real zero samples for idle engines.
fn add_engine(engines: &mut HashMap<String, (Option<usize>, f64)>, instance: &str, value: f64) {
    let Some((id, kind)) = instance.split_once("_engtype_") else {
        return;
    };
    if let Some((_, total)) = engines.get_mut(id) {
        *total += value;
    } else {
        engines.insert(id.to_owned(), (engine_kind(kind), value));
    }
}

fn engine_kind(ty: &str) -> Option<usize> {
    match ty {
        "3D" => Some(0),
        "Copy" => Some(1),
        "VideoDecode" | "Video Decode" => Some(2),
        "VideoEncode" | "Video Encode" => Some(3),
        t if t.starts_with("Compute") || t.starts_with("Cuda") => Some(4),
        _ => None,
    }
}

pub(crate) struct Pdh {
    query: PDH_HQUERY,
    cpu: Option<PDH_HCOUNTER>,
    utility: bool,
    core_bars: bool,
    cores: Option<PDH_HCOUNTER>,
    freq: Option<PDH_HCOUNTER>,
    perf: Option<PDH_HCOUNTER>,
    disk_idle: Option<PDH_HCOUNTER>,
    disk_queue: Option<PDH_HCOUNTER>,
    disk_latency: Option<PDH_HCOUNTER>,
    gpu_engine: Option<PDH_HCOUNTER>,
    gpu_dedicated: Option<PDH_HCOUNTER>,
    gpu_shared: Option<PDH_HCOUNTER>,
    /// Buffer for PdhGetFormattedCounterArrayW; u64 for 8-byte alignment
    buf: Vec<u64>,
}

/// PDH_FMT_DOUBLE | PDH_FMT_NOCAP100 (the crate doesn't export NOCAP100)
const FMT: PDH_FMT = PDH_FMT(PDH_FMT_DOUBLE.0 | 0x8000);

impl Pdh {
    pub fn empty() -> Self {
        let mut query = PDH_HQUERY::default();
        unsafe { PdhOpenQueryW(PCWSTR::null(), 0, &mut query) };
        Self {
            query,
            cpu: None,
            utility: false,
            core_bars: false,
            cores: None,
            freq: None,
            perf: None,
            disk_idle: None,
            disk_queue: None,
            disk_latency: None,
            gpu_engine: None,
            gpu_dedicated: None,
            gpu_shared: None,
            buf: Vec::new(),
        }
    }
    pub fn add(&self, path: PCWSTR) -> Option<PDH_HCOUNTER> {
        let mut c = PDH_HCOUNTER::default();
        (unsafe { PdhAddEnglishCounterW(self.query, path, 0, &mut c) } == 0).then_some(c)
    }
    pub fn collect(&self) -> bool {
        unsafe { PdhCollectQueryData(self.query) == 0 }
    }
    fn set_cpu_mode(&mut self, utility: bool) {
        if let Some(c) = self.cpu.take() {
            unsafe { PdhRemoveCounter(c) };
        }
        self.utility = utility;
        self.cpu = self.add(if utility {
            w!("\\Processor Information(_Total)\\% Processor Utility")
        } else {
            w!("\\Processor Information(_Total)\\% Processor Time")
        });
        self.set_core_bars(utility);
    }
    fn set_core_bars(&mut self, utility: bool) {
        if let Some(c) = self.cores.take() {
            unsafe { PdhRemoveCounter(c) };
        }
        self.core_bars = crate::features::enabled(crate::features::CORE_BARS);
        if self.core_bars {
            self.cores = self.add(if utility {
                w!("\\Processor Information(*)\\% Processor Utility")
            } else {
                w!("\\Processor Information(*)\\% Processor Time")
            });
        }
    }
    fn new(has_gpu: bool) -> Self {
        let mut pdh = Self::empty();
        pdh.set_cpu_mode(crate::features::enabled(crate::features::UTILITY));
        pdh.freq = pdh.add(w!("\\Processor Information(_Total)\\Processor Frequency"));
        pdh.perf = pdh.add(w!("\\Processor Information(_Total)\\% Processor Performance"));
        pdh.disk_idle = pdh.add(w!("\\PhysicalDisk(_Total)\\% Idle Time"));
        pdh.disk_queue = pdh.add(w!("\\PhysicalDisk(_Total)\\Current Disk Queue Length"));
        pdh.disk_latency = pdh.add(w!("\\PhysicalDisk(_Total)\\Avg. Disk sec/Transfer"));
        pdh.bind_gpu(has_gpu);
        pdh
    }

    fn bind_gpu(&mut self, has_gpu: bool) {
        for handle in [
            self.gpu_engine.take(),
            self.gpu_dedicated.take(),
            self.gpu_shared.take(),
        ]
        .into_iter()
        .flatten()
        {
            unsafe { PdhRemoveCounter(handle) };
        }
        if !has_gpu {
            return;
        }
        self.gpu_engine = self.add(w!("\\GPU Engine(*)\\Utilization Percentage"));
        self.gpu_dedicated = self.add(w!("\\GPU Adapter Memory(*)\\Dedicated Usage"));
        self.gpu_shared = self.add(w!("\\GPU Adapter Memory(*)\\Shared Usage"));
    }

    pub fn value(&self, c: PDH_HCOUNTER) -> Option<f64> {
        let mut v = PDH_FMT_COUNTERVALUE::default();
        let st = unsafe { PdhGetFormattedCounterValue(c, FMT, None, &mut v) };
        if st != 0 || v.CStatus > 1 {
            return None;
        }
        Some(unsafe { v.Anonymous.doubleValue })
    }

    // Read the underlying counters from the same collection as the watts.
    pub fn raw_power_pair(&mut self, c: PDH_HCOUNTER) -> [Option<(i64, i64)>; 2] {
        let mut pair = [None; 2];
        let (mut size, mut count) = (0, 0);
        if unsafe { PdhGetRawCounterArrayW(c, &mut size, &mut count, None) } != PDH_MORE_DATA || size == 0 {
            return pair;
        }
        if self.buf.len() < (size as usize).div_ceil(8) {
            self.buf.resize((size as usize).div_ceil(8), 0);
        }
        let ptr = self.buf.as_mut_ptr().cast::<PDH_RAW_COUNTER_ITEM_W>();
        if unsafe { PdhGetRawCounterArrayW(c, &mut size, &mut count, Some(ptr)) } != 0 {
            return pair;
        }
        for item in unsafe { std::slice::from_raw_parts(ptr, count as usize) } {
            let raw = item.RawValue;
            if raw.CStatus > 1 || item.szName.is_null() {
                continue;
            }
            let name = unsafe { item.szName.as_wide() };
            let matches = |s: &str| {
                name.len() == s.len()
                    && name
                        .iter()
                        .zip(s.bytes())
                        .all(|(&a, b)| a <= 127 && (a as u8).eq_ignore_ascii_case(&b))
            };
            let value = Some((raw.FirstValue, raw.SecondValue));
            if matches("apu power") {
                pair[0] = value;
            }
            if matches("socket power") {
                pair[1] = value;
            }
        }
        pair
    }

    /// Call `f(instance name, value)` for each instance of a wildcard counter.
    pub fn each(&mut self, c: PDH_HCOUNTER, mut f: impl FnMut(&str, f64)) {
        // The instance count can grow between the two calls (a new process starts using the GPU), so retry a few times
        // The previous buffer usually fits. Ask PDH for a size only on
        // first use or after growth. On MORE_DATA repeat the sizing call
        // with a null pointer, as the failed read's byte count is unreliable.
        for attempt in 0..3 {
            let (mut size, mut count) = (0u32, 0u32);
            if attempt > 0 || self.buf.is_empty() {
                let st = unsafe { PdhGetFormattedCounterArrayW(c, FMT, &mut size, &mut count, None) };
                if st != PDH_MORE_DATA || size == 0 {
                    return;
                }
                self.buf.resize((size as usize).div_ceil(8), 0);
            }
            size = size_of_val(self.buf.as_slice()).min(u32::MAX as usize) as u32;
            let ptr = self.buf.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W;
            let st = unsafe { PdhGetFormattedCounterArrayW(c, FMT, &mut size, &mut count, Some(ptr)) };
            if st == PDH_MORE_DATA {
                continue;
            }
            if st != 0 {
                return;
            }
            let items = unsafe { std::slice::from_raw_parts(ptr, count as usize) };
            let mut name = String::with_capacity(96);
            for it in items {
                if it.FmtValue.CStatus > 1 || it.szName.is_null() {
                    continue;
                }
                name.clear();
                let wide = unsafe { it.szName.as_wide() };
                name.extend(char::decode_utf16(wide.iter().copied()).map(|r| r.unwrap_or('?')));
                f(&name, unsafe { it.FmtValue.Anonymous.doubleValue });
            }
            return;
        }
    }
}

impl Drop for Pdh {
    fn drop(&mut self) {
        if !self.query.is_invalid() {
            unsafe { PdhCloseQuery(self.query) };
        }
    }
}

fn enum_adapters() -> Option<Vec<Adapter>> {
    let mut out: Vec<Adapter> = Vec::new();
    let factory = unsafe { CreateDXGIFactory1::<IDXGIFactory1>() }.ok()?;
    for i in 0.. {
        let a = match unsafe { factory.EnumAdapters1(i) } {
            Ok(a) => a,
            Err(e) if e.code() == DXGI_ERROR_NOT_FOUND => break,
            Err(_) => return None,
        };
        let d = unsafe { a.GetDesc1() }.ok()?;
        if d.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 || d.VendorId == MICROSOFT_VENDOR_ID {
            continue;
        }
        let luid = format!(
            "0x{:08x}_0x{:08x}",
            d.AdapterLuid.HighPart as u32, d.AdapterLuid.LowPart
        );
        if out.iter().any(|x| x.luid == luid) {
            continue;
        }
        let len = d
            .Description
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(d.Description.len());
        out.push(Adapter {
            name: String::from_utf16_lossy(&d.Description[..len]).trim().to_string(),
            luid,
            id: d.AdapterLuid,
            vram_total: d.DedicatedVideoMemory as u64,
            seen_engines: Default::default(),
        });
    }
    Some(out)
}

fn cpu_name() -> String {
    hardware_string(
        w!("HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0"),
        w!("ProcessorNameString"),
    )
    .unwrap_or_else(|| "CPU".into())
}

pub(crate) fn hardware_string(key: PCWSTR, name: PCWSTR) -> Option<String> {
    let mut buf = [0u16; 128];
    let mut size = (buf.len() * 2) as u32;
    let r = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            key,
            name,
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr() as _),
            Some(&mut size),
        )
    };
    if r != ERROR_SUCCESS {
        return None;
    }
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    Some(String::from_utf16_lossy(&buf[..len]).trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Explicit local QA only. The GUI never writes or exports these readings.
    #[test]
    #[ignore = "manual comparison with the Task Manager performance page"]
    fn compare_task_manager() {
        use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

        let mut monitor = Monitor::new();
        let utility = monitor
            .pdh
            .add(w!("\\Processor Information(_Total)\\% Processor Utility"))
            .unwrap();
        let busy = monitor
            .pdh
            .add(w!("\\Processor Information(_Total)\\% Processor Time"))
            .unwrap();
        monitor.tick();
        let clock = Instant::now();
        println!("unix_ms,utility_pct,busy_time_pct,ram_pct,gpu_pct");
        for second in 1..=60 {
            std::thread::sleep(Duration::from_secs(second).saturating_sub(clock.elapsed()));
            monitor.tick();
            let time = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis();
            let s = &monitor.snap;
            let gpu = s
                .main_gpu()
                .and_then(|gpu| gpu.util)
                .map(|v| format!("{v:.1}"))
                .unwrap_or_default();
            let u = monitor.pdh.value(utility).unwrap();
            let b = monitor.pdh.value(busy).unwrap();
            assert_eq!(s.cpu, cpu_percent(if s.utility { u } else { b }));
            println!("{time},{u:.1},{b:.1},{:.1},{gpu}", s.ram_pct().unwrap());
        }
    }

    #[test]
    fn missing_or_invalid_cpu_samples_leave_gaps() {
        for value in [f64::NAN, f64::INFINITY, -1.] {
            assert_eq!(cpu_percent(value), None);
        }
        assert_eq!(cpu_percent(0.), Some(0.));
        assert_eq!(cpu_percent(104.), Some(100.));
        let mut monitor = Monitor::new();
        monitor.tick();
        assert!(monitor.snap.cpu.is_none());
        monitor.resume();
        monitor.tick();
        assert!(monitor.snap.cpu.is_none());
        assert!(monitor.cpu_hist.back().unwrap().is_nan());
    }

    fn adapter(id: u32, vram_total: u64) -> Adapter {
        Adapter {
            name: "Test GPU".into(),
            luid: format!("fixture-{id}"),
            id: windows::Win32::Foundation::LUID {
                LowPart: id,
                HighPart: -1,
            },
            vram_total,
            seen_engines: Default::default(),
        }
    }

    #[test]
    fn gpu_engine_instances_merge_by_physical_engine_only() {
        let mut totals = HashMap::new();
        for _ in 0..100 {
            add_engine(&mut totals, "0_eng_1_engtype_3D", 0.5);
        }
        add_engine(&mut totals, "1_eng_1_engtype_3D", 0.);
        add_engine(&mut totals, "0_eng_2_engtype_Video Decode", 4.);
        add_engine(&mut totals, "malformed", 12.);
        assert_eq!(totals.len(), 3);
        assert_eq!(totals["0_eng_1"], (Some(0), 50.));
        assert_eq!(totals["1_eng_1"], (Some(0), 0.));
        assert_eq!(totals["0_eng_2"], (Some(2), 4.));
    }

    #[test]
    fn gpu_history_follows_identity_and_vram_capacity() {
        let mut m = Monitor::new();
        m.refresh_adapters(vec![adapter(1, 200), adapter(2, 300)]);
        m.adapters[0].seen_engines[1] = true;
        for (i, value) in [11., 22.].into_iter().enumerate() {
            m.gpu_hist[i].push_back(value);
            m.vram_hist[i].push_back(value);
        }
        m.refresh_adapters(vec![adapter(2, 300), adapter(1, 400)]);
        assert_eq!(m.gpu_hist[0], [22.]);
        assert_eq!(m.gpu_hist[1], [11.]);
        assert_eq!(m.vram_hist[0], [22.]);
        assert!(m.vram_hist[1].is_empty());
        assert!(m.adapters[1].seen_engines[1]);
        m.gpu_ready = true;
        m.refresh_adapters(vec![adapter(2, 300), adapter(3, 400)]);
        assert!(!m.gpu_ready && m.gpu_hist[1].is_empty());
        assert!(!m.adapters[1].seen_engines[1]);
        m.refresh_adapters(vec![]);
        assert!(m.gpu_hist.is_empty() && m.vram_hist.is_empty());
        assert!(m.pdh.gpu_engine.is_none() && m.pdh.gpu_dedicated.is_none() && m.pdh.gpu_shared.is_none());
    }

    #[test]
    fn missing_counters_are_gaps_and_real_zero_is_idle() {
        let s = Snapshot::default();
        assert_eq!(s.ram_pct(), None);
        assert_eq!(s.processes, None);
        let mut m = Monitor::new();
        m.refresh_at = None;
        m.refresh_adapters(vec![adapter(1, 1000)]);
        m.adapters[0].seen_engines[0] = true;
        m.pdh.gpu_engine = None;
        m.pdh.gpu_dedicated = None;
        m.pdh.gpu_shared = None;
        m.tick();
        let gpu = m.snap.main_gpu().unwrap();
        assert!(!m.snap.gpu_pending);
        assert_eq!(gpu.util, None);
        assert_eq!(gpu.engines, [(0, None)]);
        assert_eq!(gpu.shared_used, None);
        assert_eq!(gpu.vram_pct(), None);
        assert!(m.gpu_hist[0][0].is_nan() && m.vram_hist[0][0].is_nan());
        let mut bytes = None;
        for invalid in [f64::NAN, f64::INFINITY, -1.] {
            accumulate_bytes(&mut bytes, invalid);
            assert_eq!(bytes, None);
        }
        accumulate_bytes(&mut bytes, 0.);
        assert_eq!(bytes, Some(0));
        assert_eq!(pct(bytes.unwrap(), 1000), Some(0.));
    }

    #[test]
    fn a_long_gap_discards_all_old_samples_and_restarts_rates() {
        let mut m = Monitor::new();
        m.tick();
        m.tick();
        assert_eq!(m.ram_hist.len(), 2);
        m.last_tick = Some(Instant::now() - Duration::from_secs(11));
        m.tick();
        assert_eq!(m.cpu_hist.len(), 1);
        assert!(m.cpu_hist[0].is_nan());
        assert_eq!(m.ram_hist.len(), 1);
        assert!(m.gpu_hist.iter().all(|h| h.len() == 1 && h[0].is_nan()));
        assert!(m.vram_hist.iter().all(|h| h.len() == 1));
        m.resume();
        assert!(m.cpu_hist.is_empty() && m.ram_hist.is_empty());
        assert!(m.gpu_hist.iter().chain(&m.vram_hist).all(Ring::is_empty));
        assert!(m.snap.ram.is_none() && m.snap.gpus.is_empty());
    }

    #[test]
    fn history_keeps_the_last_minute_in_order() {
        let mut history = Ring::new();
        for value in 0..65 {
            push(&mut history, value as f32);
        }
        assert_eq!(history.len(), 60);
        assert!(history.into_iter().eq((5..65).map(|v| v as f32)));
    }

    #[test]
    fn memory_usage_handles_large_counters_and_missing_capacity() {
        let gib = 1_u64 << 30;
        assert_eq!(pct(12 * gib, 32 * gib), Some(37.5));
        assert_eq!(pct(0, 0), None);
    }

    #[test]
    fn windows_sampler_records_one_sample_per_tick() {
        let mut monitor = Monitor::new();
        monitor.tick();
        assert!(monitor.snap.ram.is_some());
        assert_eq!(monitor.cpu_hist.len(), 1);
        assert_eq!(monitor.ram_hist.back(), monitor.snap.ram_pct().as_ref());
        assert_eq!(monitor.gpu_hist.len(), monitor.snap.gpus.len());
        assert!(monitor.gpu_hist.iter().all(|h| h.len() == 1));
    }
}
