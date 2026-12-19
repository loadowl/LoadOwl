//! Opt-in local spike recorder and threshold alert source.
//! Metrics and top app names stay on this PC; no file is written while disabled.
use crate::apps::{self, Access, Snapshot as AppSnapshot};
use crate::features::{self, ALERTS, RECORDER};
use crate::metrics::Snapshot;
use crate::sensors::{self, Hub};
use std::collections::{HashMap, VecDeque};
use std::fs;
use std::path::PathBuf;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

const BEFORE: usize = 30;
const AFTER: usize = 30;
const MAX_EVENTS: usize = 20;
const ALERT_COOLDOWN_SECS: u64 = 60;
const MAGIC: &[u8] = b"OWLSPK1\0";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Metric {
    Cpu = 0,
    Gpu = 1,
    Vram = 2,
    Ram = 3,
    Temp = 4,
}

impl Metric {
    fn from_u8(v: u8) -> Option<Self> {
        Some(match v {
            0 => Self::Cpu,
            1 => Self::Gpu,
            2 => Self::Vram,
            3 => Self::Ram,
            4 => Self::Temp,
            _ => return None,
        })
    }
    pub fn name(self) -> String {
        match self {
            Self::Cpu => tr!("CPU", "CPU"),
            Self::Gpu => tr!("GPU", "GPU"),
            Self::Vram => tr!("VRAM", "VRAM"),
            Self::Ram => tr!("RAM", "RAM"),
            Self::Temp => tr!("Temperature", "Nhiệt độ"),
        }
        .into()
    }
    fn frame_value(self, frame: &Frame) -> Option<f32> {
        match self {
            Self::Cpu => frame.cpu,
            Self::Gpu => frame.gpu,
            Self::Vram => frame.vram,
            Self::Ram => frame.ram,
            Self::Temp => frame.temp,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct EventApp {
    pub name: String,
    pub cpu: Option<f32>,
    pub gpu: Option<f32>,
    pub vram: Option<f64>,
    pub ram: Option<f64>,
    pub read: Option<f64>,
    pub write: Option<f64>,
}

#[derive(Clone, Debug, Default)]
pub struct Frame {
    pub at: u64,
    pub cpu: Option<f32>,
    pub gpu: Option<f32>,
    pub vram: Option<f32>,
    pub ram: Option<f32>,
    pub temp: Option<f32>,
    pub battery_pct: Option<u8>,
    pub battery_discharging: bool,
    pub battery_w: Option<f32>,
    pub apps: Vec<EventApp>,
}

#[derive(Clone, Debug)]
pub struct SpikeEvent {
    pub id: u64,
    pub metric: Metric,
    pub threshold: f32,
    pub peak: f32,
    pub started: u64,
    pub frames: Vec<Frame>,
}

impl SpikeEvent {
    pub fn peak_text(&self) -> String {
        match self.metric {
            Metric::Temp => sensors::temperature(self.peak as f64),
            _ => format!("{:.0}%", self.peak),
        }
    }

    pub fn title(&self) -> String {
        format!("{} {}", self.metric.name(), self.peak_text())
    }

    pub fn contributors(&self, limit: usize) -> Vec<(String, String)> {
        #[derive(Default)]
        struct Agg {
            name: String,
            cpu: f32,
            gpu: f32,
            vram: f64,
            ram: f64,
            read: f64,
            write: f64,
        }
        let qualifies = |frame: &Frame| {
            let Some(value) = self.metric.frame_value(frame) else {
                return false;
            };
            if self.threshold > 0.0 {
                value >= self.threshold
            } else {
                value >= self.peak * 0.9
            }
        };
        let has_qualifying = self.frames.iter().any(qualifies);
        let mut map: HashMap<String, Agg> = HashMap::new();
        for frame in &self.frames {
            if has_qualifying && !qualifies(frame) {
                continue;
            }
            for app in &frame.apps {
                let key = app.name.to_lowercase();
                let a = map.entry(key).or_insert_with(|| Agg {
                    name: app.name.clone(),
                    ..Default::default()
                });
                a.cpu = a.cpu.max(app.cpu.unwrap_or(0.0));
                a.gpu = a.gpu.max(app.gpu.unwrap_or(0.0));
                a.vram = a.vram.max(app.vram.unwrap_or(0.0));
                a.ram = a.ram.max(app.ram.unwrap_or(0.0));
                a.read = a.read.max(app.read.unwrap_or(0.0));
                a.write = a.write.max(app.write.unwrap_or(0.0));
            }
        }
        let mut rows: Vec<(String, f64, String)> = map
            .into_values()
            .filter_map(|a| {
                let (value, text) = match self.metric {
                    Metric::Cpu => (a.cpu as f64, format!("{:.0}% CPU", a.cpu)),
                    Metric::Gpu => (a.gpu as f64, format!("{:.0}% GPU", a.gpu)),
                    Metric::Vram => (
                        a.vram,
                        format!("{:.0} MiB VRAM", a.vram / 1048576.0),
                    ),
                    Metric::Ram => (a.ram, format!("{:.1} GiB RAM", a.ram / 1073741824.0)),
                    Metric::Temp => (
                        (a.cpu + a.gpu) as f64,
                        format!("{:.0}% activity", a.cpu + a.gpu),
                    ),
                };
                (value > 0.01).then_some((a.name, value, text))
            })
            .collect();
        rows.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        rows.truncate(limit);
        rows.into_iter().map(|(name, _, text)| (name, text)).collect()
    }

    pub fn top_line(&self) -> Option<String> {
        self.contributors(1)
            .into_iter()
            .next()
            .map(|(name, value)| format!("{name} {value}"))
    }

    pub fn age_text(&self) -> String {
        let now = unix_now();
        let age = now.saturating_sub(self.started);
        if age < 60 {
            tr!("just now", "vừa xong").into()
        } else if age < 3600 {
            format!("{}m {}", age / 60, tr!("ago", "trước"))
        } else if age < 86400 {
            format!("{}h {}", age / 3600, tr!("ago", "trước"))
        } else {
            format!("{}d {}", age / 86400, tr!("ago", "trước"))
        }
    }

    pub fn coverage(&self) -> String {
        let span = self
            .frames
            .first()
            .zip(self.frames.last())
            .map_or(0, |(a, b)| b.at.saturating_sub(a.at));
        format!(
            "{} {} · {} {}",
            self.frames.len(),
            tr!("samples", "mẫu"),
            span,
            tr!("seconds captured", "giây được ghi")
        )
    }
}

#[derive(Clone, Debug)]
pub struct Alert {
    pub metric: Metric,
    pub peak: f32,
    pub top: Option<String>,
}

impl Alert {
    pub fn text(&self) -> String {
        let value = match self.metric {
            Metric::Temp => sensors::temperature(self.peak as f64),
            _ => format!("{:.0}%", self.peak),
        };
        match &self.top {
            Some(top) => format!(
                "{} {} {} {}",
                self.metric.name(),
                value,
                tr!("sustained — top:", "kéo dài — cao nhất:"),
                top
            ),
            None => format!(
                "{} {} {}",
                self.metric.name(),
                value,
                tr!("sustained over the critical threshold.", "kéo dài trên ngưỡng nguy cấp.")
            ),
        }
    }
}

struct Active {
    id: u64,
    remaining: u8,
}

pub struct Recorder {
    worker: Option<apps::Worker>,
    latest_apps: AppSnapshot,
    storage: Option<PathBuf>,
    loaded: bool,
    was_enabled: bool,
    frames: VecDeque<Frame>,
    events: VecDeque<SpikeEvent>,
    active: Option<Active>,
    latest_id: u64,
    streaks: [u8; 5],
    peaks: [f64; 5],
    cooldown: [u64; 5],
    pending_alerts: VecDeque<Alert>,
    last_tick: Option<Instant>,
}

impl Default for Recorder {
    fn default() -> Self {
        Self::with_storage(default_path())
    }
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn default_path() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|base| {
        PathBuf::from(base)
            .join("LoadOwl")
            .join("events.bin")
    })
}

impl Recorder {
    pub fn with_storage(storage: Option<PathBuf>) -> Self {
        Self {
            worker: None,
            latest_apps: AppSnapshot::default(),
            storage,
            loaded: false,
            was_enabled: false,
            frames: VecDeque::with_capacity(BEFORE),
            events: VecDeque::new(),
            active: None,
            latest_id: 0,
            streaks: [0; 5],
            peaks: [0.0; 5],
            cooldown: [0; 5],
            pending_alerts: VecDeque::new(),
            last_tick: None,
        }
    }

    pub fn events(&self) -> &VecDeque<SpikeEvent> {
        &self.events
    }

    pub fn take_alert(&mut self) -> Option<Alert> {
        self.pending_alerts.pop_front()
    }

    /// Stop background sampling. Turning the feature off also clears the
    /// local event file, so opting out removes recorded app identities.
    pub fn preferences_changed(&mut self) {
        self.sync_enabled();
    }

    fn sync_enabled(&mut self) {
        let enabled = features::enabled(RECORDER);
        if !enabled {
            if self.was_enabled {
                self.worker = None;
                self.latest_apps = AppSnapshot::default();
                self.frames.clear();
                self.active = None;
                self.events.clear();
                self.pending_alerts.clear();
                self.streaks = [0; 5];
                self.peaks = [0.0; 5];
                self.cooldown = [0; 5];
                if let Some(path) = &self.storage {
                    let _ = fs::remove_file(path);
                }
                self.loaded = false;
                self.was_enabled = false;
            }
            return;
        }
        if !self.was_enabled {
            if !self.loaded {
                if let Some(path) = &self.storage {
                    if let Ok(bytes) = fs::read(path) {
                        if let Some(events) = decode_events(&bytes) {
                            self.latest_id = events.iter().map(|e| e.id).max().unwrap_or(0);
                            self.events = events;
                        }
                    }
                }
                self.loaded = true;
            }
            self.was_enabled = true;
        }
        if self.worker.is_none() {
            self.worker = apps::Worker::start();
        }
    }

    pub fn resume(&mut self) {
        self.frames.clear();
        self.active = None;
        self.latest_apps = AppSnapshot::default();
        self.worker = None;
        self.streaks = [0; 5];
        self.peaks = [0.0; 5];
        self.last_tick = None;
    }

    pub fn clear_events(&mut self) {
        self.events.clear();
        self.active = None;
        if let Some(path) = &self.storage {
            let _ = fs::remove_file(path);
        }
    }

    pub fn tick(&mut self, snap: &Snapshot, hub: &Hub, cpu_name: &str) {
        self.sync_enabled();
        if !self.was_enabled {
            return;
        }
        let now = Instant::now();
        if self
            .last_tick
            .is_some_and(|last| now.duration_since(last) >= std::time::Duration::from_secs(10))
        {
            self.frames.clear();
            self.active = None;
            self.latest_apps = AppSnapshot::default();
            self.worker = None;
        }
        self.last_tick = Some(now);
        if self.worker.is_none() {
            self.worker = apps::Worker::start();
        }
        if let Some(worker) = &self.worker {
            while let Ok(snapshot) = worker.output.try_recv() {
                self.latest_apps = snapshot;
            }
        }
        let now_unix = unix_now();
        let profile = crate::overlay::displays::Profile::load();
        let limits = profile.limits;
        let thermal = hub.dashboard_temperatures(cpu_name);
        let temp = thermal
            .iter()
            .filter_map(|r| r.current)
            .reduce(f64::max)
            .map(|v| v as f32);
        let temp_critical = thermal.iter().any(|r| {
            r.current.is_some_and(|c| {
                sensors::heat_level(c, r.rated, limits[5]) == 2
            })
        });
        let info = hub.battery_info();
        let main_gpu = snap.main_gpu();
        let frame = Frame {
            at: now_unix,
            cpu: snap.cpu,
            gpu: main_gpu.and_then(|g| g.util),
            vram: main_gpu.and_then(|g| g.vram_pct()),
            ram: snap.ram_pct(),
            temp,
            battery_pct: info.and_then(|i| i.percent),
            battery_discharging: info.is_some_and(|i| i.discharging),
            battery_w: info
                .filter(|i| i.discharging)
                .and_then(|i| i.rate_w)
                .map(|v| v as f32),
            apps: frame_apps(&self.latest_apps, snap.ram.map(|(_, t)| t)),
        };
        self.ingest(frame, &limits, temp_critical, now_unix);
    }

    fn ingest(
        &mut self,
        frame: Frame,
        limits: &[crate::overlay::displays::Limits; 6],
        temp_critical: bool,
        now_unix: u64,
    ) {
        self.frames.push_back(frame.clone());
        while self.frames.len() > BEFORE {
            self.frames.pop_front();
        }
        let had_active = self.active.is_some();
        if had_active {
            let id = self.active.as_ref().map(|a| a.id);
            let mut finished = false;
            if let Some(active) = &mut self.active {
                if let Some(event) = id.and_then(|id| self.events.iter_mut().find(|e| e.id == id)) {
                    event.frames.push(frame);
                    if let Some(v) = event.metric.frame_value(event.frames.last().unwrap()) {
                        event.peak = event.peak.max(v);
                    }
                }
                active.remaining = active.remaining.saturating_sub(1);
                finished = active.remaining == 0;
            }
            if finished {
                self.active = None;
                self.persist();
            }
        } else {
            let vals = [
                frame.cpu,
                frame.gpu,
                frame.vram,
                frame.ram,
                frame.temp,
            ];
            let mut critical = [false; 5];
            for i in 0..4 {
                critical[i] = vals[i].is_some_and(|v| {
                    limits[i].warning != 0 && limits[i].level(v as f64) == 2
                });
            }
            critical[4] = temp_critical;
            for i in 0..5 {
                if critical[i] {
                    self.streaks[i] = self.streaks[i].saturating_add(1);
                    self.peaks[i] = self.peaks[i].max(vals[i].unwrap_or(0.0) as f64);
                } else {
                    self.streaks[i] = 0;
                    self.peaks[i] = 0.0;
                }
            }
            for i in [4usize, 0, 1, 2, 3] {
                if self.streaks[i] >= 3 && now_unix >= self.cooldown[i] {
                    let metric = Metric::from_u8(i as u8).unwrap();
                    let threshold = if i == 4 {
                        0.0
                    } else {
                        limits[i].critical as f32
                    };
                    let peak = self.peaks[i] as f32;
                    let id = self.latest_id.saturating_add(1);
                    self.latest_id = id;
                    let event = SpikeEvent {
                        id,
                        metric,
                        threshold,
                        peak,
                        started: now_unix,
                        frames: self.frames.iter().cloned().collect(),
                    };
                    let top = event.top_line();
                    self.events.push_front(event);
                    while self.events.len() > MAX_EVENTS {
                        self.events.pop_back();
                    }
                    self.active = Some(Active { id, remaining: AFTER as u8 });
                    self.streaks[i] = 0;
                    self.peaks[i] = 0.0;
                    self.cooldown[i] = now_unix + ALERT_COOLDOWN_SECS;
                    if features::enabled(ALERTS) {
                        self.pending_alerts.push_back(Alert {
                            metric,
                            peak,
                            top,
                        });
                    }
                    self.persist();
                    break;
                }
            }
        }
    }

    fn persist(&self) {
        let Some(path) = &self.storage else {
            return;
        };
        let Some(parent) = path.parent() else {
            return;
        };
        if fs::create_dir_all(parent).is_err() {
            return;
        }
        let bytes = encode_events(&self.events);
        let _ = fs::write(path, bytes);
    }

    /// Relative app activity during recent unplugged samples. This is an
    /// activity proxy, never a claim of measured per-app watts.
    pub fn battery_activity(&self) -> Vec<(String, f32)> {
        let mut by_app: HashMap<String, (String, f64)> = HashMap::new();
        let mut total = 0.0;
        for frame in &self.frames {
            if !frame.battery_discharging {
                continue;
            }
            for app in &frame.apps {
                let score = app.cpu.unwrap_or(0.0) + app.gpu.unwrap_or(0.0);
                if score <= 0.0 {
                    continue;
                }
                total += score as f64;
                let entry = by_app
                    .entry(app.name.to_lowercase())
                    .or_insert_with(|| (app.name.clone(), 0.0));
                entry.1 += score as f64;
            }
        }
        if total <= 0.0 {
            return Vec::new();
        }
        let mut rows: Vec<_> = by_app.into_values().collect();
        rows.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        rows.truncate(2);
        rows.into_iter()
            .map(|(name, value)| (name, (value / total * 100.0) as f32))
            .collect()
    }
}

fn frame_apps(snapshot: &AppSnapshot, ram_total: Option<u64>) -> Vec<EventApp> {
    let total = ram_total.unwrap_or(0) as f64;
    let mut ranked: Vec<&apps::App> = snapshot
        .apps
        .iter()
        .filter(|a| {
            a.access != Access::Unavailable
                && (a.usage.cpu.is_some_and(|v| v > 0.0)
                    || a.usage.gpu().is_some_and(|v| v > 0.0)
                    || a.usage.memory.is_some_and(|v| v > 0.0))
        })
        .collect();
    let score = |a: &apps::App| {
        a.usage.cpu.unwrap_or(0.0)
            + a.usage.gpu().unwrap_or(0.0)
            + if total > 0.0 {
                a.usage.memory.unwrap_or(0.0) / total * 100.0
            } else {
                0.0
            }
    };
    ranked.sort_by(|a, b| score(b).total_cmp(&score(a)).then_with(|| a.name.cmp(&b.name)));
    ranked.truncate(6);
    ranked
        .into_iter()
        .map(|a| EventApp {
            name: a.name.clone(),
            cpu: a.usage.cpu.map(|v| v as f32),
            gpu: a.usage.gpu().map(|v| v as f32),
            vram: a.usage.vram,
            ram: a.usage.memory,
            read: a.usage.read,
            write: a.usage.write,
        })
        .collect()
}

fn put_u8(out: &mut Vec<u8>, v: u8) {
    out.push(v);
}
fn put_u32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}
fn put_u64(out: &mut Vec<u8>, v: u64) {
    out.extend_from_slice(&v.to_le_bytes());
}
fn put_f32(out: &mut Vec<u8>, v: f32) {
    out.extend_from_slice(&v.to_le_bytes());
}
fn put_f64(out: &mut Vec<u8>, v: f64) {
    out.extend_from_slice(&v.to_le_bytes());
}
fn put_opt_f32(out: &mut Vec<u8>, v: Option<f32>) {
    match v {
        Some(v) => {
            put_u8(out, 1);
            put_f32(out, v);
        }
        None => put_u8(out, 0),
    }
}
fn put_opt_f64(out: &mut Vec<u8>, v: Option<f64>) {
    match v {
        Some(v) => {
            put_u8(out, 1);
            put_f64(out, v);
        }
        None => put_u8(out, 0),
    }
}
fn put_str(out: &mut Vec<u8>, s: &str) {
    let bytes = s.as_bytes();
    let len = bytes.len().min(u16::MAX as usize);
    out.extend_from_slice(&(len as u16).to_le_bytes());
    out.extend_from_slice(&bytes[..len]);
}

fn get_u8(b: &[u8], i: &mut usize) -> Option<u8> {
    let v = *b.get(*i)?;
    *i += 1;
    Some(v)
}
fn get_u16(b: &[u8], i: &mut usize) -> Option<u16> {
    let end = (*i).checked_add(2)?;
    let slice = b.get(*i..end)?;
    *i = end;
    Some(u16::from_le_bytes(slice.try_into().ok()?))
}
fn get_u32(b: &[u8], i: &mut usize) -> Option<u32> {
    let end = (*i).checked_add(4)?;
    let slice = b.get(*i..end)?;
    *i = end;
    Some(u32::from_le_bytes(slice.try_into().ok()?))
}
fn get_u64(b: &[u8], i: &mut usize) -> Option<u64> {
    let end = (*i).checked_add(8)?;
    let slice = b.get(*i..end)?;
    *i = end;
    Some(u64::from_le_bytes(slice.try_into().ok()?))
}
fn get_f32(b: &[u8], i: &mut usize) -> Option<f32> {
    let end = (*i).checked_add(4)?;
    let slice = b.get(*i..end)?;
    *i = end;
    Some(f32::from_le_bytes(slice.try_into().ok()?))
}
fn get_f64(b: &[u8], i: &mut usize) -> Option<f64> {
    let end = (*i).checked_add(8)?;
    let slice = b.get(*i..end)?;
    *i = end;
    Some(f64::from_le_bytes(slice.try_into().ok()?))
}
fn get_opt_f32(b: &[u8], i: &mut usize) -> Option<Option<f32>> {
    match get_u8(b, i)? {
        0 => Some(None),
        1 => Some(Some(get_f32(b, i)?)),
        _ => None,
    }
}
fn get_opt_f64(b: &[u8], i: &mut usize) -> Option<Option<f64>> {
    match get_u8(b, i)? {
        0 => Some(None),
        1 => Some(Some(get_f64(b, i)?)),
        _ => None,
    }
}
fn get_str(b: &[u8], i: &mut usize) -> Option<String> {
    let len = get_u16(b, i)? as usize;
    if len > 256 {
        return None;
    }
    let end = (*i).checked_add(len)?;
    let slice = b.get(*i..end)?;
    *i = end;
    String::from_utf8(slice.to_vec()).ok()
}

fn encode_events(events: &VecDeque<SpikeEvent>) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(MAGIC);
    put_u32(&mut out, events.len() as u32);
    for event in events {
        put_u64(&mut out, event.id);
        put_u8(&mut out, event.metric as u8);
        put_f32(&mut out, event.threshold);
        put_f32(&mut out, event.peak);
        put_u64(&mut out, event.started);
        put_u32(&mut out, event.frames.len() as u32);
        for frame in &event.frames {
            put_u64(&mut out, frame.at);
            put_opt_f32(&mut out, frame.cpu);
            put_opt_f32(&mut out, frame.gpu);
            put_opt_f32(&mut out, frame.vram);
            put_opt_f32(&mut out, frame.ram);
            put_opt_f32(&mut out, frame.temp);
            put_u8(&mut out, frame.battery_pct.unwrap_or(u8::MAX));
            put_u8(&mut out, frame.battery_discharging as u8);
            put_opt_f32(&mut out, frame.battery_w);
            put_u8(&mut out, frame.apps.len().min(255) as u8);
            for app in &frame.apps {
                put_str(&mut out, &app.name);
                put_opt_f32(&mut out, app.cpu);
                put_opt_f32(&mut out, app.gpu);
                put_opt_f64(&mut out, app.vram);
                put_opt_f64(&mut out, app.ram);
                put_opt_f64(&mut out, app.read);
                put_opt_f64(&mut out, app.write);
            }
        }
    }
    out
}

fn decode_events(b: &[u8]) -> Option<VecDeque<SpikeEvent>> {
    if !b.starts_with(MAGIC) {
        return None;
    }
    let mut i = MAGIC.len();
    let count = get_u32(b, &mut i)? as usize;
    if count > MAX_EVENTS {
        return None;
    }
    let mut events = VecDeque::with_capacity(count);
    for _ in 0..count {
        let id = get_u64(b, &mut i)?;
        let metric = Metric::from_u8(get_u8(b, &mut i)?)?;
        let threshold = get_f32(b, &mut i)?;
        let peak = get_f32(b, &mut i)?;
        let started = get_u64(b, &mut i)?;
        let frame_count = get_u32(b, &mut i)? as usize;
        if frame_count > (BEFORE + AFTER + 2) {
            return None;
        }
        let mut frames = Vec::with_capacity(frame_count);
        for _ in 0..frame_count {
            let at = get_u64(b, &mut i)?;
            let cpu = get_opt_f32(b, &mut i)?;
            let gpu = get_opt_f32(b, &mut i)?;
            let vram = get_opt_f32(b, &mut i)?;
            let ram = get_opt_f32(b, &mut i)?;
            let temp = get_opt_f32(b, &mut i)?;
            let bp = get_u8(b, &mut i)?;
            let battery_pct = (bp != u8::MAX).then_some(bp);
            let battery_discharging = get_u8(b, &mut i)? != 0;
            let battery_w = get_opt_f32(b, &mut i)?;
            let app_count = get_u8(b, &mut i)? as usize;
            if app_count > 32 {
                return None;
            }
            let mut apps = Vec::with_capacity(app_count);
            for _ in 0..app_count {
                apps.push(EventApp {
                    name: get_str(b, &mut i)?,
                    cpu: get_opt_f32(b, &mut i)?,
                    gpu: get_opt_f32(b, &mut i)?,
                    vram: get_opt_f64(b, &mut i)?,
                    ram: get_opt_f64(b, &mut i)?,
                    read: get_opt_f64(b, &mut i)?,
                    write: get_opt_f64(b, &mut i)?,
                });
            }
            frames.push(Frame {
                at,
                cpu,
                gpu,
                vram,
                ram,
                temp,
                battery_pct,
                battery_discharging,
                battery_w,
                apps,
            });
        }
        events.push_back(SpikeEvent {
            id,
            metric,
            threshold,
            peak,
            started,
            frames,
        });
    }
    Some(events)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_event() -> SpikeEvent {
        let app = EventApp {
            name: "Build.exe".into(),
            cpu: Some(82.0),
            gpu: Some(4.0),
            vram: Some(1048576.0),
            ram: Some(1073741824.0),
            read: Some(0.0),
            write: Some(0.0),
        };
        SpikeEvent {
            id: 7,
            metric: Metric::Cpu,
            threshold: 85.0,
            peak: 92.0,
            started: 1000,
            frames: vec![Frame {
                at: 1000,
                cpu: Some(90.0),
                apps: vec![app],
                ..Default::default()
            }],
        }
    }

    #[test]
    fn events_round_trip_and_rank_contributors() {
        let mut events = VecDeque::new();
        events.push_back(sample_event());
        let bytes = encode_events(&events);
        let decoded = decode_events(&bytes).unwrap();
        assert_eq!(decoded.len(), 1);
        let event = &decoded[0];
        assert_eq!(event.id, 7);
        assert_eq!(event.metric, Metric::Cpu);
        assert_eq!(event.peak_text(), "92%");
        assert_eq!(
            event.contributors(1),
            vec![("Build.exe".into(), "82% CPU".into())]
        );
        assert!(decode_events(b"bad").is_none());
    }

    #[test]
    fn persisted_events_survive_reload_and_clear_removes_file() {
        let dir = std::env::temp_dir().join(format!(
            "loadowl-recorder-test-{}-persist",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("events.bin");
        let limits = crate::overlay::displays::Profile::default().limits;
        let mut r = Recorder::with_storage(Some(path.clone()));
        for t in 0..3u64 {
            r.ingest(
                Frame {
                    at: 2000 + t,
                    cpu: Some(95.0),
                    ..Default::default()
                },
                &limits,
                false,
                3000 + t,
            );
        }
        assert!(path.is_file());
        let loaded = decode_events(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].metric, Metric::Cpu);
        r.clear_events();
        assert!(!path.exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn sustained_critical_cpu_records_before_and_after_context() {
        let limits = crate::overlay::displays::Profile::default().limits;
        let mut r = Recorder::with_storage(None);
        for t in 0..30u64 {
            r.frames.push_back(Frame {
                at: 1000 + t,
                cpu: Some(10.0),
                ..Default::default()
            });
        }
        for t in 0..3u64 {
            r.ingest(
                Frame {
                    at: 1030 + t,
                    cpu: Some(90.0),
                    ..Default::default()
                },
                &limits,
                false,
                2000 + t,
            );
        }
        assert_eq!(r.events.len(), 1);
        let event = &r.events[0];
        assert_eq!(event.metric, Metric::Cpu);
        assert_eq!(event.peak, 90.0);
        assert_eq!(event.frames.len(), BEFORE);
        assert!(r.active.is_some());
        for t in 3..(3 + AFTER as u64) {
            r.ingest(
                Frame {
                    at: 1030 + t,
                    cpu: Some(20.0),
                    ..Default::default()
                },
                &limits,
                false,
                2000 + t,
            );
        }
        assert!(r.active.is_none());
        assert_eq!(r.events[0].frames.len(), BEFORE + AFTER);
    }

    #[test]
    fn relative_battery_activity_labels_are_shares_not_watts() {
        let mut r = Recorder::with_storage(None);
        let frame = Frame {
            battery_discharging: true,
            apps: vec![
                EventApp {
                    name: "A.exe".into(),
                    cpu: Some(30.0),
                    gpu: Some(10.0),
                    ..Default::default()
                },
                EventApp {
                    name: "B.exe".into(),
                    cpu: Some(10.0),
                    gpu: Some(0.0),
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        r.frames.push_back(frame);
        let activity = r.battery_activity();
        assert_eq!(activity.len(), 2);
        assert_eq!(activity[0].0, "A.exe");
        assert!((activity[0].1 - 80.0).abs() < 0.01);
        assert!((activity[1].1 - 20.0).abs() < 0.01);
    }
}
