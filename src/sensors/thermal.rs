//! Per-source session peaks and independently verified thermal limits.
use super::{features, Hub, Slot};
use crate::metrics::hardware_string;
use std::sync::OnceLock;
use windows::core::w;

use crate::overlay::displays::Limits;

// Display highlights only. An unknown device limit must stay unknown.
pub(crate) fn heat_level(celsius: f64, rated: Option<f64>, limits: Limits) -> u8 {
    if limits.warning != 0 {
        return limits.level(celsius * 9.);
    }
    let scale = rated.unwrap_or(100.);
    u8::from(celsius >= scale * 0.80) + u8::from(celsius >= scale * 0.90)
}

const GPU: &str = "GPU · WDDM";
const THRM: &str = r"\_TZ.THRM";

pub(crate) struct ThermalRow {
    pub label: String,
    pub unmapped: bool,
    pub current: Option<f64>,
    pub peak: Option<f64>,
    pub rated: Option<f64>,
}

pub(super) fn gpu_max(raw: u32) -> Option<f64> {
    // Reject absent, sentinel and implausible driver responses.
    (400..=1500).contains(&raw).then_some(raw as f64 / 10.)
}

fn cpu_max(name: &str) -> Option<f64> {
    // AMD's published Tjmax. Match the exact model, never a family or a GPU.
    let model = name.to_ascii_lowercase();
    let model = model.split(" w/ ").next()?.trim();
    (model == "amd ryzen ai max+ 395").then_some(100.)
}

fn has_cpu_zone(board: &str, bios: &str) -> bool {
    // Verified on this firmware: THRM._TMP calls RTMP, which reads EC0.ECPU.
    // A THRM label by itself is not proof of the sensor's physical location.
    board == "HN7306EAC" && bios == "HN7306EAC.310"
}

fn cpu_zone() -> bool {
    static MATCH: OnceLock<bool> = OnceLock::new();
    *MATCH.get_or_init(|| {
        let key = w!("HARDWARE\\DESCRIPTION\\System\\BIOS");
        has_cpu_zone(
            &hardware_string(key, w!("BaseBoardProduct")).unwrap_or_default(),
            &hardware_string(key, w!("BIOSVersion")).unwrap_or_default(),
        )
    })
}

impl Slot {
    pub(super) fn observe_temperatures(&mut self) {
        for (name, value) in &self.data.temperatures {
            if value.is_finite() {
                self.peaks
                    .entry(name.clone())
                    .and_modify(|p| *p = p.max(*value))
                    .or_insert(*value);
            }
        }
    }

    fn current(&self, key: &str) -> Option<f64> {
        self.data
            .temperatures
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, t)| *t)
            .filter(|t| t.is_finite() && self.fresh())
    }

    fn thermal(&self, key: &str, label: &str, rated: Option<f64>) -> ThermalRow {
        ThermalRow {
            label: label.into(),
            unmapped: false,
            current: self.current(key),
            peak: self.peaks.get(key).copied(),
            rated,
        }
    }
}

impl Hub {
    pub(crate) fn has_cpu_source(&self) -> bool {
        features::provider(features::ZONES) && cpu_zone()
    }

    /// Match the dashboard's verified sources. A generic ACPI zone is
    /// never a substitute for a processor or GPU temperature.
    pub(crate) fn device_temperatures(&self) -> [Option<f64>; 2] {
        let cpu = if self.has_cpu_source() {
            self.zones.current(THRM)
        } else {
            None
        };
        let gpu = if features::provider(features::GPU_TEMP) {
            self.gpu.current(GPU)
        } else {
            None
        };
        [cpu, gpu]
    }

    pub(crate) fn device_limits(&self, name: &str) -> [Option<f64>; 2] {
        [cpu_max(name), self.gpu.data.gpu_max]
    }

    pub(crate) fn cpu_zone_selected(&self, label: &str) -> bool {
        label == THRM && self.has_cpu_source()
    }

    pub(crate) fn dashboard_temperatures(&self, name: &str) -> Vec<ThermalRow> {
        self.thermal_rows(name, self.has_cpu_source())
    }

    fn cpu_row(&self, name: &str, mapped: bool) -> ThermalRow {
        let rated = cpu_max(name);
        if mapped {
            self.zones.thermal(THRM, "CPU · THRM", rated)
        } else {
            ThermalRow {
                label: "CPU".into(),
                unmapped: true,
                current: None,
                peak: None,
                rated,
            }
        }
    }

    fn thermal_rows(&self, name: &str, mapped: bool) -> Vec<ThermalRow> {
        let mut rows = Vec::with_capacity(3);
        if features::provider(features::ZONES) {
            rows.push(self.cpu_row(name, mapped));
        }
        if features::provider(features::GPU_TEMP) {
            rows.push(self.gpu.thermal(GPU, "GPU", self.gpu.data.gpu_max));
        }
        // Keep a pinned zone visible without replacing GPU or duplicating THRM.
        if let Some(zone) = self.selected(false).filter(|r| r.source == "ACPI") {
            if features::provider(features::ZONES) && !(mapped && zone.label == THRM) {
                let short = zone.label.rsplit('.').next().unwrap_or(&zone.label);
                rows.push(
                    self.zones
                        .thermal(&zone.label, &format!("ACPI · {short}"), None),
                );
            }
        }
        rows
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn temperature_limits_are_model_and_source_specific() {
        assert_eq!(cpu_max("AMD RYZEN AI MAX+ 395 w/ Radeon 8060S"), Some(100.));
        assert_eq!(cpu_max("AMD Ryzen AI Max+ 3950"), None);
        assert!(has_cpu_zone("HN7306EAC", "HN7306EAC.310"));
        assert!(!has_cpu_zone("HN7306EAC", "unknown"));
        assert!(!has_cpu_zone("other", "HN7306EAC.310"));
        assert_eq!(gpu_max(0), None);
        assert_eq!(gpu_max(u32::MAX), None);
        assert_eq!(gpu_max(960), Some(96.));
    }

    #[test]
    fn an_unmapped_cpu_is_distinct_from_a_verified_sensor_waiting_for_data() {
        let mut hub = Hub::default();
        hub.fixture();
        let model = "AMD Ryzen AI Max+ 395";
        let row = hub.cpu_row(model, false);
        assert!(row.unmapped);
        assert_eq!((row.current, row.peak, row.rated), (None, None, Some(100.)));
        hub.reset();
        let row = hub.cpu_row(model, true);
        assert!(!row.unmapped);
        assert_eq!(row.current, None);
    }

    #[test]
    fn peaks_are_independent_and_never_replace_stale_current_temperatures() {
        let mut s = Slot {
            at: Some(Instant::now()),
            ..Default::default()
        };
        s.data.temperatures = vec![(THRM.into(), 75.), ("other".into(), 99.)];
        s.observe_temperatures();
        s.data.temperatures[0].1 = 60.;
        s.observe_temperatures();
        let row = s.thermal(THRM, "CPU · THRM", Some(100.));
        assert_eq!(
            (row.current, row.peak, row.rated),
            (Some(60.), Some(75.), Some(100.))
        );
        s.at = Some(Instant::now() - super::super::STALE);
        assert_eq!(s.thermal(THRM, "", None).current, None);
        s.stop();
        assert_eq!(s.thermal(THRM, "", None).peak, Some(75.));
        assert_eq!(s.thermal("unknown", "", None).peak, None);
        assert_eq!(Slot::default().thermal(THRM, "", None).peak, None);
    }
}
