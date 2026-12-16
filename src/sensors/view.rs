use super::*;
use windows::{
    core::{HSTRING, PCWSTR},
    Win32::System::Registry::*,
};
const KEY: PCWSTR = w!("Software\\LoadOwl");
fn pref(power: bool) -> PCWSTR {
    if power {
        w!("PowerSource")
    } else {
        w!("TemperatureSource")
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Pin {
    pub power: bool,
    pub id: String,
}
impl Pin {
    fn load(power: bool) -> Self {
        let mut buf = [0u16; 512];
        let mut size = size_of_val(&buf) as u32;
        let ok = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                KEY,
                pref(power),
                RRF_RT_REG_SZ,
                None,
                Some(buf.as_mut_ptr().cast()),
                Some(&mut size),
            )
        }
        .is_ok();
        let id = if ok {
            String::from_utf16_lossy(&buf[..buf.iter().position(|v| *v == 0).unwrap_or(0)])
        } else {
            String::new()
        };
        Self { power, id }
    }
    fn save(&self) -> bool {
        if self.id.encode_utf16().count() >= 512 {
            return false;
        }
        let data = HSTRING::from(&self.id);
        unsafe {
            if self.id.is_empty() {
                let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, KEY, pref(self.power));
            } else {
                let _ = RegSetKeyValueW(
                    HKEY_CURRENT_USER,
                    KEY,
                    pref(self.power),
                    REG_SZ.0,
                    Some(data.as_ptr().cast()),
                    ((data.len() + 1) * 2) as u32,
                );
            }
        }
        Self::load(self.power) == *self
    }
}
pub(super) struct Pins([Pin; 2]);
#[cfg(test)]
impl Pins {
    pub(super) fn automatic() -> Self {
        Self([
            Pin {
                power: true,
                id: String::new(),
            },
            Pin::default(),
        ])
    }
}
impl Default for Pins {
    fn default() -> Self {
        Self([Pin::load(true), Pin::load(false)])
    }
}

#[derive(Clone, Debug)]
pub struct Row {
    pub pin: Pin,
    pub label: String,
    pub source: &'static str,
    pub age: Option<u64>,
    pub value: Option<f64>,
    pub status: &'static str,
    pub chosen: bool,
}
impl Row {
    fn new(
        power: bool,
        id: String,
        label: String,
        source: &'static str,
        slot: &Slot,
        value: Option<f64>,
    ) -> Self {
        let status = if slot.timed_out() {
            tr!("Expired", "Đã cũ")
        } else if slot.provider.is_some() && slot.at.is_none() {
            tr!("Waiting", "Đang chờ")
        } else {
            tr!("Unavailable", "Không có dữ liệu")
        };
        Self {
            pin: Pin { power, id },
            label,
            source,
            age: slot.age(),
            value: value.filter(|_| slot.fresh()),
            status,
            chosen: false,
        }
    }
    pub fn external(&self) -> bool {
        cpu::SOURCES
            .iter()
            .any(|s| self.pin.id.starts_with(s.prefix()))
    }
    pub fn name(&self) -> &str {
        if self.label.eq_ignore_ascii_case("Apu Power") {
            "APU Power"
        } else {
            &self.label
        }
    }

    pub fn display(&self) -> String {
        match self.value {
            Some(v) if self.pin.power => format!("{v:.1} W"),
            Some(v) => temperature(v),
            None => "—".into(),
        }
    }
}
fn zone_label(name: &str) -> String {
    let short = name.rsplit('.').next().unwrap_or(name);
    format!("{} · {short}", tr!("Thermal zone", "Vùng nhiệt"))
}
impl Hub {
    pub fn pin(&mut self, pin: Pin) -> bool {
        if !pin.save() {
            return false;
        }
        let i = usize::from(!pin.power);
        self.pins.0[i] = pin;
        true
    }
    fn choice(&self, power: bool) -> &Pin {
        &self.pins.0[usize::from(!power)]
    }

    // Keep energy meter names and ACPI paths intact for source selection. The
    // summary may hide a duplicate, but this inventory never merges channels.
    pub fn rows(&self, power: bool) -> Vec<Row> {
        let mut rows = Vec::new();
        let mut add = |id: &str, label: String, source, slot: &Slot, v| {
            rows.push(Row::new(power, id.into(), label, source, slot, v));
        };
        for (slot, source) in self.external.iter().zip(cpu::SOURCES) {
            for c in slot.data.cpu.iter().filter(|c| c.power == power) {
                add(&c.id, c.label.clone(), source.name(), slot, Some(c.value));
            }
        }
        if power {
            if features::provider(features::BATTERY) {
                add(
                    "battery",
                    tr!("Battery draw", "Xả pin").into(),
                    "Windows",
                    &self.battery,
                    self.battery.data.watts.first().map(|v| v.1),
                );
            }
            for (name, v) in &self.energy.data.watts {
                add(
                    &format!("meter/{name}"),
                    name.clone(),
                    "Energy Meter",
                    &self.energy,
                    Some(*v),
                );
            }
        } else {
            if features::provider(features::GPU_TEMP) {
                add(
                    "gpu",
                    "GPU".into(),
                    "WDDM",
                    &self.gpu,
                    self.gpu.data.temperatures.first().map(|v| v.1),
                );
            }
            for (name, v) in &self.zones.data.temperatures {
                add(
                    &format!("zone/{name}"),
                    name.clone(),
                    "ACPI",
                    &self.zones,
                    Some(*v),
                );
            }
        }
        let choice = self.choice(power);
        if !choice.id.is_empty() && !rows.iter().any(|r| &r.pin == choice) {
            let external = cpu::SOURCES
                .into_iter()
                .find(|s| choice.id.starts_with(s.prefix()));
            let name = choice
                .id
                .split_once('/')
                .map_or(choice.id.as_str(), |(_, name)| name);
            rows.push(Row::new(
                power,
                choice.id.clone(),
                if external.is_some() {
                    tr!("Saved CPU sensor", "Cảm biến CPU đã lưu").into()
                } else {
                    name.into()
                },
                external.map_or_else(
                    || match choice.id.as_str() {
                        "gpu" => "WDDM",
                        "battery" => "Windows",
                        _ if power => "Energy Meter",
                        _ => "ACPI",
                    },
                    cpu::Source::name,
                ),
                &Slot::default(),
                None,
            ));
        }
        let cpu = rows.iter().position(|r| r.external() && r.value.is_some());
        let active = if choice.id.is_empty() {
            if power {
                rows.iter()
                    .position(|r| r.pin.id == "battery" && r.value.is_some())
                    .or(cpu)
                    .or_else(|| {
                        rows.iter().position(|r| {
                            r.value.is_some() && !r.label.to_ascii_lowercase().contains("_core")
                        })
                    })
            } else {
                cpu.or_else(|| {
                    rows.iter()
                        .position(|r| r.pin.id == "gpu" && r.value.is_some())
                })
                .or_else(|| {
                    rows.iter()
                        .enumerate()
                        .filter_map(|(i, r)| Some((i, r.value?)))
                        .max_by(|a, b| a.1.total_cmp(&b.1))
                        .map(|x| x.0)
                })
            }
        } else {
            rows.iter().position(|r| &r.pin == choice)
        };
        if let Some(i) = active {
            rows[i].chosen = true;
        }
        rows
    }
    pub fn automatic(&self, power: bool) -> bool {
        self.choice(power).id.is_empty()
    }
    pub fn reading(&self, power: bool) -> (String, Option<f64>) {
        let value = if features::enabled(if power { POWER } else { TEMPERATURE }) {
            self.rows(power)
                .iter()
                .find(|r| r.chosen)
                .and_then(|r| r.value)
        } else {
            None
        };
        let text = match value {
            Some(v) if power => format!("{v:.0}W"),
            Some(v) => temperature(v),
            None => "–".into(),
        };
        (text, value)
    }
    #[cfg(test)]
    pub fn short(&self, power: bool) -> String {
        self.reading(power).0
    }
    pub fn battery_text(&self) -> &str {
        if self.battery.fresh() {
            &self.battery.data.battery
        } else {
            "—"
        }
    }
    pub fn summary(&self, power: bool) -> Vec<Row> {
        let rows = self.rows(power);
        // The summary has room for one package per category. All original
        // readings, including additional sockets, stay in More sensors.
        let package = rows
            .iter()
            .filter(|r| r.external() || (power && rapl_package(&r.label).is_some()))
            .filter(|r| r.chosen || r.value.is_some())
            .min_by_key(|r| (!r.chosen, !r.external()))
            .map(|r| r.pin.clone());
        let mut summary = Vec::new();
        let mut append = |mut r: Row| {
            if r.external() {
                let provider = if r.source == "LibreHardwareMonitor" {
                    "LHM"
                } else {
                    r.source
                };
                r.label = format!("{} · {provider}", r.label);
            } else if let Some(socket) = rapl_package(&r.label) {
                r.label = format!("CPU package #{socket} · RAPL");
            }
            if r.source == "ACPI" {
                r.label = zone_label(&r.label);
            }
            if r.source == "WDDM" {
                r.label = "GPU · WDDM".into();
            }
            if power {
                r.label = r.name().to_owned();
            }
            summary.push(r);
        };
        if power {
            let merged = self.agreement.merged() && self.energy.fresh();
            let socket_pinned = rows
                .iter()
                .any(|r| r.chosen && r.label.eq_ignore_ascii_case("socket power"));
            for mut r in rows {
                if merged && r.label.eq_ignore_ascii_case("socket power") {
                    continue;
                }
                if merged && socket_pinned && r.label.eq_ignore_ascii_case("apu power") {
                    r.chosen = true;
                    r.label = "APU Power · Socket".into();
                }
                if r.chosen
                    || package.as_ref() == Some(&r.pin)
                    || (matches!(meter_rank(&r.label), 0 | 1 | 3 | 4) && r.value.is_some())
                {
                    append(r);
                }
            }
        } else {
            let zone = rows
                .iter()
                .filter(|r| r.source == "ACPI" && r.value.is_some())
                .max_by(|a, b| {
                    a.value
                        .partial_cmp(&b.value)
                        .unwrap_or(std::cmp::Ordering::Equal)
                });
            for r in &rows {
                if r.chosen
                    || package.as_ref() == Some(&r.pin)
                    || r.source == "WDDM"
                    || zone.is_some_and(|z| z.pin == r.pin)
                {
                    append(r.clone());
                }
            }
        }
        summary
    }
}
