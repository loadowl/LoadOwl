//! System metrics. No driver and no admin rights needed:
//! CPU and GPU via PDH (the same source Task Manager uses), RAM via GlobalMemoryStatusEx,
//! adapter names and VRAM size via DXGI.

use std::collections::{HashMap, VecDeque};

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE};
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
    pub util: f32,
    /// (index into ENGINE_LABELS, %), only engine types this adapter has reported
    pub engines: Vec<(usize, f32)>,
    pub vram_used: u64,
    pub vram_total: u64,
    pub shared_used: u64,
}

impl GpuStat {
    pub fn vram_pct(&self) -> f32 {
        pct(self.vram_used, self.vram_total)
    }
}

#[derive(Clone, Default)]
pub struct Snapshot {
    pub cpu: Option<f32>,
    pub utility: bool,
    pub cpu_mhz: f32,
    pub cores: Vec<f32>,
    pub ram_used: u64,
    pub ram_total: u64,
    pub processes: u32,
    pub uptime_s: u64,
    pub gpus: Vec<GpuStat>,
    /// Adapter shown on the taskbar bar: the one with the most dedicated VRAM
    pub main_gpu: Option<usize>,
}

impl Snapshot {
    pub fn ram_pct(&self) -> f32 {
        pct(self.ram_used, self.ram_total)
    }

    pub fn main_gpu(&self) -> Option<&GpuStat> {
        self.main_gpu.and_then(|i| self.gpus.get(i))
    }
}

fn pct(used: u64, total: u64) -> f32 {
    if total == 0 {
        0.0
    } else {
        (used as f64 / total as f64 * 100.0) as f32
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
    pdh: Pdh,
    adapters: Vec<Adapter>,
    pub cpu_name: String,
    pub snap: Snapshot,
    pub cpu_hist: Ring,
    last_cpu: Option<std::time::Instant>,
    pub ram_hist: Ring,
    pub gpu_hist: Vec<Ring>,
    pub vram_hist: Vec<Ring>,
}

impl Monitor {
    pub fn new() -> Self {
        let adapters = enum_adapters();
        let n = adapters.len();
        Self {
            pdh: Pdh::new(),
            sensors: Default::default(),
            network: Default::default(),
            adapters,
            cpu_name: cpu_name(),
            snap: Snapshot::default(),
            cpu_hist: Ring::new(),
            last_cpu: None,
            ram_hist: Ring::new(),
            gpu_hist: vec![Ring::new(); n],
            vram_hist: vec![Ring::new(); n],
        }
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
            self.last_cpu = None;
        }
        self.sensors
            .tick(self.snap.main_gpu.and_then(|i| self.adapters.get(i)).map(|a| a.id));
    }

    pub fn resume(&mut self) {
        self.network.reset();
        self.sensors.reset();
        self.last_cpu = None;
        self.snap.cpu = None;
        self.snap.cores.clear();
        self.cpu_hist.clear();
    }

    pub fn tick(&mut self) {
        self.network.tick();
        let utility = crate::features::enabled(crate::features::UTILITY);
        if self.pdh.utility != utility {
            self.pdh.set_cpu_mode(utility);
            self.last_cpu = None;
            self.cpu_hist.clear();
        }
        let now = std::time::Instant::now();
        let collected = self.pdh.collect();
        let fresh = self.last_cpu.is_some_and(|t| now.duration_since(t).as_secs() < 10);
        if !fresh {
            self.cpu_hist.clear();
        }
        self.last_cpu = collected.then_some(now);
        let mut s = Snapshot {
            utility,
            ..Default::default()
        };
        // PDH computes busy time from successive Windows idle-time counters.
        // Only valid intervals contribute. Gaps must not look like idle CPUs.
        if collected && fresh {
            s.cpu = self.pdh.cpu.and_then(|c| self.pdh.value(c)).and_then(cpu_percent);
        }
        if let (Some(f), Some(p)) = (self.pdh.freq, self.pdh.perf) {
            if let (Some(f), Some(p)) = (self.pdh.value(f), self.pdh.value(p)) {
                s.cpu_mhz = (f * p / 100.0) as f32;
            }
        }
        if let Some(c) = self.pdh.cores.filter(|_| collected && fresh) {
            let mut cores: Vec<((u32, u32), f32)> = Vec::new();
            self.pdh.each(c, |name, v| {
                // instance names look like "0,5" = (group, thread); skip "_Total" and "0,_Total"
                let Some((g, i)) = name.split_once(',') else { return };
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
        if unsafe { GlobalMemoryStatusEx(&mut ms) }.is_ok() {
            s.ram_total = ms.ullTotalPhys;
            s.ram_used = ms.ullTotalPhys - ms.ullAvailPhys;
        }
        let mut pi = PERFORMANCE_INFORMATION {
            cb: size_of::<PERFORMANCE_INFORMATION>() as u32,
            ..Default::default()
        };
        if unsafe { GetPerformanceInfo(&mut pi, pi.cb) }.is_ok() {
            s.processes = pi.ProcessCount;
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
        let mut engines: HashMap<(usize, String), (Option<usize>, f64)> = HashMap::new();
        if let Some(c) = self.pdh.gpu_engine {
            self.pdh.each(c, |name, v| {
                let (Some(luid), Some(eng), Some(ty)) = (
                    between(name, "luid_", "_phys_"),
                    between(name, "_phys_", "_engtype_"),
                    name.split("_engtype_").nth(1),
                ) else {
                    return;
                };
                let Some(ai) = find(luid) else { return };
                let e = engines.entry((ai, eng.to_string())).or_insert((engine_kind(ty), 0.0));
                e.1 += v;
            });
        }
        let mut kinds = vec![[0f32; ENGINE_LABELS.len()]; gpus.len()];
        for ((ai, _), (kind, v)) in engines {
            let v = v.clamp(0.0, 100.0) as f32;
            gpus[ai].util = gpus[ai].util.max(v);
            if let Some(k) = kind {
                kinds[ai][k] = kinds[ai][k].max(v);
                self.adapters[ai].seen_engines[k] = true;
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
            let Some(c) = counter else { continue };
            self.pdh.each(c, |name, v| {
                let Some(ai) = between(name, "luid_", "_phys").and_then(find) else {
                    return;
                };
                if shared {
                    gpus[ai].shared_used += v as u64;
                } else {
                    gpus[ai].vram_used += v as u64;
                }
            });
        }
        s.main_gpu = (0..gpus.len()).max_by_key(|&i| gpus[i].vram_total);
        s.gpus = gpus;

        push(&mut self.cpu_hist, s.cpu.unwrap_or(f32::NAN));
        push(&mut self.ram_hist, s.ram_pct());
        for (i, g) in s.gpus.iter().enumerate() {
            push(&mut self.gpu_hist[i], g.util);
            push(&mut self.vram_hist[i], g.vram_pct());
        }
        self.sensors
            .tick(s.main_gpu.and_then(|i| self.adapters.get(i)).map(|a| a.id));
        self.snap = s;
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

fn engine_kind(ty: &str) -> Option<usize> {
    let ty = ty.replace(' ', "");
    match ty.as_str() {
        "3D" => Some(0),
        "Copy" => Some(1),
        "VideoDecode" => Some(2),
        "VideoEncode" => Some(3),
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
    fn new() -> Self {
        let mut pdh = Self::empty();
        pdh.set_cpu_mode(crate::features::enabled(crate::features::UTILITY));
        pdh.freq = pdh.add(w!("\\Processor Information(_Total)\\Processor Frequency"));
        pdh.perf = pdh.add(w!("\\Processor Information(_Total)\\% Processor Performance"));
        pdh.gpu_engine = pdh.add(w!("\\GPU Engine(*)\\Utilization Percentage"));
        pdh.gpu_dedicated = pdh.add(w!("\\GPU Adapter Memory(*)\\Dedicated Usage"));
        pdh.gpu_shared = pdh.add(w!("\\GPU Adapter Memory(*)\\Shared Usage"));
        // Rate counters need two samples; take the first now so the first tick already has values
        pdh.collect();
        pdh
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
        self.buf.resize((size as usize).div_ceil(8), 0);
        let ptr = self.buf.as_mut_ptr().cast::<PDH_RAW_COUNTER_ITEM_W>();
        if unsafe { PdhGetRawCounterArrayW(c, &mut size, &mut count, Some(ptr)) } != 0 {
            return pair;
        }
        for item in unsafe { std::slice::from_raw_parts(ptr, count as usize) } {
            let raw = item.RawValue;
            if raw.CStatus > 1 || item.szName.is_null() {
                continue;
            }
            let name = unsafe { item.szName.to_string() }.unwrap_or_default();
            let value = Some((raw.FirstValue, raw.SecondValue));
            if name.eq_ignore_ascii_case("apu power") {
                pair[0] = value;
            }
            if name.eq_ignore_ascii_case("socket power") {
                pair[1] = value;
            }
        }
        pair
    }

    /// Call `f(instance name, value)` for each instance of a wildcard counter.
    pub fn each(&mut self, c: PDH_HCOUNTER, mut f: impl FnMut(&str, f64)) {
        // The instance count can grow between the two calls (a new process starts using the GPU), so retry a few times
        for _ in 0..3 {
            let (mut size, mut count) = (0u32, 0u32);
            let st = unsafe { PdhGetFormattedCounterArrayW(c, FMT, &mut size, &mut count, None) };
            if st != PDH_MORE_DATA {
                return;
            }
            let words = (size as usize).div_ceil(8);
            if self.buf.len() < words {
                self.buf.resize(words, 0);
            }
            let ptr = self.buf.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W;
            let st = unsafe { PdhGetFormattedCounterArrayW(c, FMT, &mut size, &mut count, Some(ptr)) };
            if st == PDH_MORE_DATA {
                continue;
            }
            if st != 0 {
                return;
            }
            let items = unsafe { std::slice::from_raw_parts(ptr, count as usize) };
            let mut name = String::new();
            for it in items {
                if it.FmtValue.CStatus > 1 {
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

fn enum_adapters() -> Vec<Adapter> {
    let mut out: Vec<Adapter> = Vec::new();
    let Ok(factory) = (unsafe { CreateDXGIFactory1::<IDXGIFactory1>() }) else {
        return out;
    };
    let mut i = 0;
    while let Ok(a) = unsafe { factory.EnumAdapters1(i) } {
        i += 1;
        let Ok(d) = (unsafe { a.GetDesc1() }) else { continue };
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
    out
}

fn cpu_name() -> String {
    hardware_string(w!("HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0"), w!("ProcessorNameString"))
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
            let gpu = s.main_gpu().map(|gpu| format!("{:.1}", gpu.util)).unwrap_or_default();
            let u = monitor.pdh.value(utility).unwrap();
            let b = monitor.pdh.value(busy).unwrap();
            assert_eq!(s.cpu, cpu_percent(if s.utility { u } else { b }));
            println!("{time},{u:.1},{b:.1},{:.1},{gpu}", s.ram_pct());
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
        assert_eq!(pct(12 * gib, 32 * gib), 37.5);
        assert_eq!(pct(0, 0), 0.0);
    }

    #[test]
    fn windows_sampler_records_one_sample_per_tick() {
        let mut monitor = Monitor::new();
        monitor.tick();
        assert!(monitor.snap.ram_total > 0);
        assert_eq!(monitor.cpu_hist.len(), 1);
        assert_eq!(monitor.ram_hist.back(), Some(&monitor.snap.ram_pct()));
        assert_eq!(monitor.gpu_hist.len(), monitor.snap.gpus.len());
        assert!(monitor.gpu_hist.iter().all(|h| h.len() == 1));
    }
}
