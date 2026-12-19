//! Native read-only sensors. The UI never waits for a driver or a counter provider.
use crate::{
    features::{self, FAHRENHEIT, POWER, TEMPERATURE},
    metrics::Pdh,
};
mod thermal;
mod view;
pub(crate) use thermal::{heat_level, ThermalRow};
pub use view::{Pin, Row};

use std::{
    sync::mpsc::{self, Receiver, SyncSender},
    thread::JoinHandle,
    time::{Duration, Instant},
};
use windows::{
    core::w,
    Wdk::Graphics::Direct3D::*,
    Win32::{Foundation::LUID, System::Power::*},
};

#[derive(Default, Debug)]
struct Readings {
    pub watts: Vec<(String, f64)>,
    pub temperatures: Vec<(String, f64)>,
    gpu_max: Option<f64>,
    pub battery: String,
    battery_present: Option<BatteryInfo>,
    raw: [Option<(i64, i64)>; 2],
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BatteryInfo {
    pub percent: Option<u8>,
    pub charging: bool,
    pub discharging: bool,
    pub ac: bool,
    pub rate_w: Option<f64>,
    pub remaining_wh: Option<f64>,
    pub full_wh: Option<f64>,
}

fn watts(value: f64, compact: bool) -> String {
    let unit = if compact { "W" } else { " W" };
    if value > 0. && value < 0.1 {
        format!("<0.1{unit}")
    } else if compact && value >= 9.95 {
        format!("{value:.0}{unit}")
    } else {
        format!("{value:.1}{unit}")
    }
}

fn battery_rate(rate: u32) -> Option<f64> {
    let signed = rate as i32;
    (signed != 0 && signed != i32::MIN && signed != -1).then_some(signed as f64 / 1000.)
}

fn battery(r: &mut Readings) {
    let mut b = SYSTEM_BATTERY_STATE::default();
    let ok = unsafe {
        CallNtPowerInformation(
            SystemBatteryState,
            None,
            0,
            Some((&mut b as *mut SYSTEM_BATTERY_STATE).cast()),
            size_of::<SYSTEM_BATTERY_STATE>() as u32,
        )
    }
    .is_ok();
    if !ok {
        r.battery = tr!("Unavailable", "Không có dữ liệu").into();
        return;
    }
    if !b.BatteryPresent {
        r.battery = tr!("No battery", "Không có pin").into();
        return;
    }
    let mut status = SYSTEM_POWER_STATUS::default();
    let percent = if unsafe { GetSystemPowerStatus(&mut status) }.is_ok()
        && status.BatteryLifePercent <= 100
    {
        Some(status.BatteryLifePercent)
    } else {
        None
    };
    let level = percent.map_or_else(String::new, |p| format!("{p}% · "));
    let state = if b.Charging {
        tr!("Charging", "Đang sạc")
    } else if b.Discharging {
        tr!("Discharging", "Đang xả")
    } else if b.AcOnLine {
        "AC"
    } else {
        tr!("On battery", "Dùng pin")
    };
    r.battery = format!("{level}{state}");
    let signed_rate = battery_rate(b.Rate);
    if let Some(rate) = signed_rate.filter(|v| (*v < 0. && b.Discharging) || (*v > 0. && b.Charging)) {
        r.battery += &format!(" · {}", watts(rate.abs(), false));
        if rate < 0. {
            r.watts
                .insert(0, (tr!("Battery draw", "Xả pin").into(), -rate));
        }
    }
    let capacity = |mwh: u32| (mwh > 0).then_some(mwh as f64 / 1000.);
    r.battery_present = Some(BatteryInfo {
        percent: percent.map(|p| p.min(100)),
        charging: b.Charging,
        discharging: b.Discharging,
        ac: b.AcOnLine,
        rate_w: signed_rate.map(f64::abs),
        remaining_wh: capacity(b.RemainingCapacity),
        full_wh: capacity(b.MaxCapacity),
    });
}

fn gpu_temperature(id: LUID, limit: &std::cell::OnceCell<Option<f64>>) -> Option<f64> {
    unsafe {
        let mut open = D3DKMT_OPENADAPTERFROMLUID {
            AdapterLuid: id,
            ..Default::default()
        };
        D3DKMTOpenAdapterFromLuid(&mut open).ok().ok()?;
        // WDDM reports static adapter limits in tenths of a degree Celsius.
        // Query once for this worker's adapter. Zero denotes an unknown limit.
        limit.get_or_init(|| {
            let mut caps = D3DKMT_ADAPTER_PERFDATACAPS::default();
            let mut query = D3DKMT_QUERYADAPTERINFO {
                hAdapter: open.hAdapter,
                Type: KMTQAITYPE_ADAPTERPERFDATA_CAPS,
                pPrivateDriverData: (&mut caps as *mut D3DKMT_ADAPTER_PERFDATACAPS).cast(),
                PrivateDriverDataSize: size_of::<D3DKMT_ADAPTER_PERFDATACAPS>() as u32,
            };
            D3DKMTQueryAdapterInfo(&mut query).ok().ok()?;
            thermal::gpu_max(caps.TemperatureMax)
        });
        let mut data = D3DKMT_ADAPTER_PERFDATA::default();
        let mut query = D3DKMT_QUERYADAPTERINFO {
            hAdapter: open.hAdapter,
            Type: KMTQAITYPE_ADAPTERPERFDATA,
            pPrivateDriverData: (&mut data as *mut D3DKMT_ADAPTER_PERFDATA).cast(),
            PrivateDriverDataSize: size_of::<D3DKMT_ADAPTER_PERFDATA>() as u32,
        };
        let status = D3DKMTQueryAdapterInfo(&mut query);
        let _ = D3DKMTCloseAdapter(&D3DKMT_CLOSEADAPTER {
            hAdapter: open.hAdapter,
        });
        // Adapter Power is a percentage, never watts.
        (status.is_ok() && (1..=1500).contains(&data.Temperature))
            .then_some(data.Temperature as f64 / 10.)
    }
}
fn zone(raw: f64) -> Option<f64> {
    let c = raw / 10. - 273.15;
    (-50.0..=160.).contains(&c).then_some(c)
}
fn is_core(name: &str) -> bool {
    name.as_bytes().windows(5).any(|s| s.eq_ignore_ascii_case(b"_core"))
}

fn rapl_package(name: &str) -> Option<u32> {
    let (prefix, suffix) = name.rsplit_once('_')?;
    if !suffix.eq_ignore_ascii_case("pkg") {
        return None;
    }
    let (prefix, id) = prefix.split_at_checked("rapl_package".len())?;
    if !prefix.eq_ignore_ascii_case("rapl_package") {
        return None;
    }
    id.parse().ok()
}

fn meter_rank(name: &str) -> usize {
    if rapl_package(name).is_some() {
        return 2;
    }
    [
        ("apu power", 0),
        ("socket power", 1),
        ("cpu power", 3),
        ("gpu power", 4),
        ("system power", 5),
    ]
    .into_iter()
    .find_map(|(label, rank)| name.eq_ignore_ascii_case(label).then_some(rank))
    .unwrap_or(6)
}
pub(crate) fn temperature(c: f64) -> String {
    if features::enabled(FAHRENHEIT) {
        format!("{:.0}°F", c * 1.8 + 32.)
    } else {
        format!("{c:.0}°C")
    }
}

const POLL: Duration = Duration::from_secs(3);
const STALE: Duration = Duration::from_secs(10);
const DEADLINE: Duration = Duration::from_secs(2);

#[derive(Default)]
struct Agreement {
    first: Option<f64>,
    count: u8,
    changed: bool,
}
impl Agreement {
    fn observe(&mut self, r: &Readings) {
        let watts = |name: &str| {
            r.watts
                .iter()
                .find(|(n, _)| n.eq_ignore_ascii_case(name))
                .map(|x| x.1)
        };
        let apu = watts("APU Power");
        if r.raw[0].is_none()
            || r.raw[0] != r.raw[1]
            || apu != watts("Socket Power")
            || !apu.is_some_and(|v| v.is_finite() && v > 0.)
        {
            *self = Self::default();
            return;
        }
        if self.first.is_none() {
            self.first = apu;
        }
        self.count = self.count.saturating_add(1);
        self.changed |= self.first != apu;
    }
    fn merged(&self) -> bool {
        self.changed && self.count >= 5
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Provider {
    Energy,
    Battery,
    Zones,
    Gpu(LUID),
}

impl Provider {
    fn run(self, stop: Receiver<()>, output: SyncSender<Option<(Instant, Readings)>>) {
        let pdh = matches!(self, Self::Energy | Self::Zones).then(Pdh::empty);
        let counter = pdh.as_ref().and_then(|p| {
            p.add(if self == Self::Energy {
                w!("\\Energy Meter(*)\\Power")
            } else {
                w!("\\Thermal Zone Information(*)\\High Precision Temperature")
            })
        });
        let mut pdh = pdh;
        let gpu_limit = std::cell::OnceCell::new();
        if let Some(p) = &pdh {
            p.collect();
            if !matches!(
                stop.recv_timeout(Duration::from_secs(1)),
                Err(mpsc::RecvTimeoutError::Timeout)
            ) {
                return;
            }
        }
        loop {
            let read_start = Instant::now();
            let mut r = Readings::default();
            match self {
                Self::Battery => battery(&mut r),
                Self::Gpu(id) => {
                    if let Some(v) = gpu_temperature(id, &gpu_limit) {
                        r.temperatures.push(("GPU · WDDM".into(), v));
                    }
                    r.gpu_max = gpu_limit.get().copied().flatten();
                }
                Self::Energy | Self::Zones => {
                    if let (Some(p), Some(c)) = (&mut pdh, counter) {
                        if p.collect() {
                            if self == Self::Energy {
                                r.raw = p.raw_power_pair(c);
                                p.each(c, |name, mw| {
                                    if mw.is_finite()
                                        && (0. ..10_000_000.).contains(&mw)
                                        && !name.get(..6).is_some_and(|n| n.eq_ignore_ascii_case("_total"))
                                    {
                                        r.watts.push((name.into(), mw / 1000.));
                                    }
                                });
                                r.watts
                                    .sort_by_cached_key(|(n, _)| (meter_rank(n), n.to_ascii_lowercase()));
                            } else {
                                p.each(c, |name, v| {
                                    if let Some(c) = zone(v) {
                                        r.temperatures.push((name.into(), c));
                                    }
                                });
                                r.temperatures.sort_by(|a, b| a.0.cmp(&b.0));
                            }
                        }
                    }
                }
            }
            // Never accept a late read as a new measurement. A discarded read
            // sends no sample so the displayed value ages to Expired instead
            // of looking like fresh, unavailable data.
            let sample = (read_start.elapsed() <= DEADLINE).then(|| (Instant::now(), r));
            if output.send(sample).is_err()
                || !matches!(
                    stop.recv_timeout(POLL),
                    Err(mpsc::RecvTimeoutError::Timeout)
                )
            {
                break;
            }
        }
    }
}

struct Worker {
    _cancel: SyncSender<()>,
    samples: Receiver<Option<(Instant, Readings)>>,
}
/// Each provider owns one thread while enabled. A stalled native call may not be
/// cancellable. Retain its handle even after reset to prevent a second reader.
#[derive(Default)]
struct Slot {
    provider: Option<Provider>,
    worker: Option<Worker>,
    thread: Option<JoinHandle<()>>,
    data: Readings,
    at: Option<Instant>,
    started: Option<Instant>,
    peaks: std::collections::BTreeMap<String, f64>,
}
impl Slot {
    fn stop(&mut self) {
        self.worker = None;
        self.provider = None;
        self.at = None;
        self.started = None;
        self.data = Readings::default();
    }
    fn tick(&mut self, next: Option<Provider>) -> bool {
        if self.provider != next {
            self.stop();
        }
        let Some(provider) = next else { return false };
        if self.thread.as_ref().is_none_or(|h| h.is_finished()) {
            let (cancel, stop) = mpsc::sync_channel(1);
            let (tx, samples) = mpsc::sync_channel(1);
            self.provider = next;
            self.started = Some(Instant::now());
            self.thread = std::thread::Builder::new()
                .name(format!("LoadOwl {provider:?}"))
                .spawn(move || provider.run(stop, tx))
                .ok();
            self.worker = Some(Worker {
                _cancel: cancel,
                samples,
            });
        }
        let mut changed = false;
        while let Some(sample) = self.worker.as_ref().and_then(|w| w.samples.try_recv().ok()) {
            let Some((at, data)) = sample else {
                continue;
            };
            self.at = Some(at);
            self.data = if at.elapsed() < STALE {
                data
            } else {
                Readings::default()
            };
            if self.fresh() {
                self.observe_temperatures();
            }
            changed = true;
        }
        changed
    }
    fn timed_out(&self) -> bool {
        self.at.map_or_else(
            || self.started.is_some_and(|t| t.elapsed() >= STALE),
            |t| t.elapsed() >= POLL + DEADLINE + Duration::from_millis(500),
        )
    }
    fn fresh(&self) -> bool {
        self.at.is_some_and(|t| t.elapsed() < STALE) && !self.timed_out()
    }
    #[cfg(test)]
    fn age(&self) -> Option<u64> {
        self.at.map(|t| t.elapsed().as_secs())
    }
}

#[derive(Default)]
pub struct Hub {
    energy: Slot,
    battery: Slot,
    gpu: Slot,
    zones: Slot,
    agreement: Agreement,
    pins: view::Pins,
    last_gpu: Option<LUID>,
}
impl Hub {
    pub fn reset(&mut self) {
        for slot in [
            &mut self.energy,
            &mut self.battery,
            &mut self.gpu,
            &mut self.zones,
        ] {
            slot.stop();
        }
        self.agreement = Agreement::default();
    }

    pub fn battery_info(&self) -> Option<BatteryInfo> {
        self.battery
            .fresh()
            .then_some(self.battery.data.battery_present)
            .flatten()
    }
    pub fn tick(&mut self, id: Option<LUID>) {
        let power = features::enabled(POWER);
        let temp = features::enabled(TEMPERATURE);
        if self.energy.timed_out() {
            self.agreement = Agreement::default();
        }
        if self
            .energy
            .tick((power && features::provider(features::ENERGY)).then_some(Provider::Energy))
        {
            self.agreement.observe(&self.energy.data);
        }
        if !self.energy.fresh() {
            self.agreement = Agreement::default();
        }
        self.battery
            .tick((power && features::provider(features::BATTERY)).then_some(Provider::Battery));
        self.zones
            .tick((temp && features::provider(features::ZONES)).then_some(Provider::Zones));
        if id != self.last_gpu {
            self.gpu.peaks.clear();
            self.last_gpu = id;
        }
        self.gpu.tick(
            id.filter(|_| temp && features::provider(features::GPU_TEMP))
                .map(Provider::Gpu),
        );
    }
    #[cfg(test)]
    pub fn age(&self) -> Option<u64> {
        [&self.energy, &self.battery, &self.gpu, &self.zones]
            .into_iter()
            .filter(|s| s.fresh())
            .filter_map(Slot::age)
            .max()
    }
}

#[cfg(test)]
impl Hub {
    pub(crate) fn fixture(&mut self) {
        self.reset();
        let now = Some(Instant::now());
        self.energy.at = now;
        self.battery.at = now;
        self.zones.at = now;
        self.gpu.at = now;
        self.battery.data.battery = "80% · AC".into();
        self.energy.data.watts = vec![
            ("Apu Power".into(), 47.3),
            ("Socket Power".into(), 47.3),
            ("CPU Power".into(), 29.9),
            ("GPU Power".into(), 4.2),
        ];
        for i in 0..16 {
            self.energy
                .data
                .watts
                .push((format!("RAPL_Package0_Core{i}_CORE"), 1.2));
        }
        self.agreement = Agreement {
            first: Some(42.2),
            count: 5,
            changed: true,
        };
        self.gpu.data.temperatures.push(("GPU · WDDM".into(), 55.));
        self.gpu.peaks.insert("GPU · WDDM".into(), 72.);
        self.zones.peaks.insert(r"\_TZ.THRM".into(), 84.);
        self.zones.data.temperatures = vec![(r"\_TZ.THRM".into(), 70.), (r"\_TZ.TZ01".into(), 20.)];
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn units_and_missing_values() {
        assert!((zone(3232.).unwrap() - 50.05).abs() < 0.01);
        assert_eq!(zone(0.), None);
        assert_eq!(battery_rate((-10500_i32) as u32), Some(-10.5));
        assert_eq!(battery_rate(4500), Some(4.5));
        assert_eq!(battery_rate(i32::MIN as u32), None);
        assert_eq!(battery_rate(0), None);
        assert_eq!(watts(0.002, true), "<0.1W");
        assert_eq!(watts(0.04, false), "<0.1 W");
        assert_eq!(watts(0.47, true), "0.5W");
        assert_eq!(watts(9.88, true), "9.9W");
        assert_eq!(watts(14.7, true), "15W");
        assert_eq!(watts(14.7, false), "14.7 W");
        assert_eq!(Hub::default().short(true), "–");
    }

    #[test]
    fn cpu_package_priority_battery_and_stale_fallback() {
        let mut h = Hub::default();
        h.fixture();
        h.pins = view::Pins::automatic();
        h.energy.data.watts.push(("RAPL_Package0_PKG".into(), 45.1));
        let selected = |h: &Hub, power| h.rows(power).into_iter().find(|r| r.chosen).unwrap();
        assert_eq!(selected(&h, false).pin.id, "gpu");
        assert_eq!(selected(&h, true).pin.id, "meter/Apu Power");
        assert_eq!(h.reading(true).0, "APU");
        assert_eq!(h.reading(false).0, "GPU°");
        assert_eq!(rapl_package("RAPL_Package13_PKG"), Some(13));
        assert_eq!(rapl_package("RAPL_Package0_Core1_CORE"), None);
        assert!(meter_rank("RAPL_Package0_PKG") < meter_rank("GPU Power"));
        assert!(h.rows(true).iter().any(|r| r.label == "RAPL_Package0_PKG"));
        h.battery.data.watts.push(("Battery draw".into(), 31.));
        assert_eq!(selected(&h, true).pin.id, "battery");
        assert_eq!(h.reading(true).0, "BAT");
        h.battery.at = Some(Instant::now() - STALE);
        assert_eq!(selected(&h, true).pin.id, "meter/Apu Power");
        h.gpu.at = Some(Instant::now() - STALE);
        assert_eq!(selected(&h, false).source, "ACPI");
        // The same THRM path can be verified on one firmware but generic on another.
        assert_eq!(h.device_temperatures()[1], None);
        if h.device_temperatures()[0].is_some() {
            assert_eq!(h.reading(false).0, "CPU°");
        } else {
            assert_eq!(h.reading(false).0, "ZONE");
        }
        h.zones.data.temperatures[0].0 = r"\_TZ.UNKNOWN".into();
        assert_eq!(h.reading(false).0, "ZONE");
        assert_eq!(h.device_temperatures(), [None,None]);
    }

    fn sample(value: f64) -> Readings {
        Readings {
            watts: vec![
                ("Apu Power".into(), value),
                ("Socket Power".into(), value),
                ("CPU Power".into(), value / 2.),
            ],
            raw: [Some((1234, 100)); 2],
            ..Default::default()
        }
    }
    #[test]
    fn consolidation_needs_five_changing_matches_and_restores_on_divergence() {
        let mut a = Agreement::default();
        let mut h = Hub::default();
        for _ in 0..8 {
            a.observe(&sample(15.));
        }
        assert!(!a.merged(), "constant readings are insufficient");
        a.observe(&Readings::default());
        for v in 1..=4 {
            a.observe(&sample(v as f64));
            assert!(!a.merged());
        }
        a.observe(&sample(5.));
        assert!(a.merged());
        h.pins = view::Pins::automatic();
        h.agreement = a;
        h.energy.at = Some(Instant::now());
        h.energy.data = sample(5.);
        assert_eq!(
            h.rows(true)
                .iter()
                .filter(|r| meter_rank(&r.label) < 2)
                .count(),
            2
        );
        let socket = h.rows(true).into_iter().find(|r| r.label=="Socket Power").unwrap();
        assert_eq!(h.dashboard_label(&socket), "Socket Power · APU");
        h.energy.data.watts[1].1 += 0.0001;
        h.agreement.observe(&h.energy.data);
        assert!(!h.agreement.merged());
        assert_eq!(h.dashboard_label(&socket), "Socket Power");
        assert_eq!(h.selected(true).unwrap().name(), "APU Power");
        let mut mismatched = sample(15.);
        mismatched.raw[1] = Some((1234, 101));
        h.agreement.observe(&mismatched);
        assert_eq!(h.agreement.count, 0);
        mismatched.raw = [None, None];
        h.agreement.observe(&mismatched);
        assert_eq!(h.agreement.count, 0);
        for v in 1..=5 {
            h.agreement.observe(&sample(v as f64));
        }
        h.reset();
        assert!(!h.agreement.merged());
    }
    #[test]
    fn discarded_sensor_read_does_not_advance_freshness() {
        let (sample_tx, sample_rx) = mpsc::sync_channel(1);
        let (cancel, _stop) = mpsc::sync_channel(1);
        let sleeper = std::thread::spawn(|| std::thread::sleep(Duration::from_millis(400)));
        let mut slot = Slot {
            provider: Some(Provider::Battery),
            worker: Some(Worker {
                _cancel: cancel,
                samples: sample_rx,
            }),
            thread: Some(sleeper),
            ..Default::default()
        };
        sample_tx.send(None).unwrap();
        assert!(!slot.tick(Some(Provider::Battery)));
        assert!(slot.at.is_none() && !slot.fresh());
        sample_tx
            .send(Some((
                Instant::now(),
                Readings {
                    temperatures: vec![("GPU · WDDM".into(), 55.)],
                    ..Default::default()
                },
            )))
            .unwrap();
        assert!(slot.tick(Some(Provider::Battery)));
        assert!(slot.fresh());
        assert_eq!(slot.data.temperatures[0].1, 55.);
    }

    #[test]
    fn a_stall_does_not_block_other_sources_or_duplicate_workers() {
        let mut h = Hub::default();
        let (tx, rx) = mpsc::channel::<()>();
        h.energy.provider = Some(Provider::Energy);
        h.energy.thread = Some(std::thread::spawn(move || {
            let _ = rx.recv();
        }));
        let thread = h.energy.thread.as_ref().unwrap().thread().id();
        h.energy.data = sample(6.);
        h.energy.at = Some(Instant::now() - STALE);
        h.zones.at = Some(Instant::now());
        h.zones.data.temperatures.push(("THRM".into(), 57.));
        assert!(h.rows(true).iter().all(|r| r.value.is_none()));
        assert!(h.rows(false).iter().any(|r| r.value == Some(57.)));
        h.energy.stop();
        h.energy.tick(Some(Provider::Energy));
        assert_eq!(h.energy.thread.as_ref().unwrap().thread().id(), thread);
        drop(tx);
        h.energy.thread.take().unwrap().join().unwrap();
    }

    #[test]
    #[ignore = "read local Windows hardware through at least five intervals"]
    fn local_readings() {
        let mut m = crate::Monitor::new();
        let start = Instant::now();
        m.tick();
        let mut previous = None;
        for second in 1..=18 {
            std::thread::sleep(Duration::from_secs(second).saturating_sub(start.elapsed()));
            m.tick();
            let hub = &m.sensors;
            if hub.energy.at != previous {
                previous = hub.energy.at;
                let a = &hub.energy.data;
                println!("{second}s  raw present {}  equal {}   APU/Socket {:?}  consecutive {}  merged {}",a.raw[0].is_some(),a.raw[0]==a.raw[1],a.watts.iter().filter(|(name,_)|meter_rank(name)<2).collect::<Vec<_>>(),hub.agreement.count,hub.agreement.merged());
            }
        }
        let hub = &m.sensors;
        for power in [true, false] {
            println!(
                "{} inventory rows, taskbar {}",
                hub.rows(power).len(),
                hub.short(power)
            );
            for r in hub.rows(power) {
                println!("{} {} {}", r.label, r.source, r.display());
            }
        }
        for row in hub.dashboard_temperatures(&m.cpu_name) {
            println!("{} current {:?} peak {:?} rated {:?}", row.label, row.current, row.peak, row.rated);
            if let Some(now) = row.current {
                assert!(row.peak.is_some_and(|peak| peak >= now));
            }
        }
        assert!(hub.age().is_some());
    }
}
