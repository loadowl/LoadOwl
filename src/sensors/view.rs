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
        Self::native(power, id)
    }
    // An old pin from a retired reader must not leave the taskbar blank.
    // Retain native pins even when the corresponding device is disconnected.
    fn native(power: bool, id: String) -> Self {
        let supported = if power {
            id == "battery" || id.starts_with("meter/")
        } else {
            id == "gpu" || id.starts_with("zone/")
        };
        Self {
            power,
            id: if supported { id } else { String::new() },
        }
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
            value: value.filter(|_| slot.fresh()),
            status,
            chosen: false,
        }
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
            Some(v) if self.pin.power => watts(v, false),
            Some(v) => temperature(v),
            None => "—".into(),
        }
    }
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
            let name = choice
                .id
                .split_once('/')
                .map_or(choice.id.as_str(), |(_, name)| name);
            rows.push(Row::new(
                power,
                choice.id.clone(),
                name.into(),
                match choice.id.as_str() {
                    "gpu" => "WDDM",
                    "battery" => "Windows",
                    _ if power => "Energy Meter",
                    _ => "ACPI",
                },
                &Slot::default(),
                None,
            ));
        }
        let active = if choice.id.is_empty() {
            if power {
                rows.iter().position(|r| {
                    r.value.is_some() && !r.label.to_ascii_lowercase().contains("_core")
                })
            } else {
                rows.iter()
                    .position(|r| r.pin.id == "gpu" && r.value.is_some())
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
    pub fn reading(&self, power: bool) -> (&'static str, String, Option<f64>) {
        let selected = self.selected(power);
        let value = selected.as_ref().and_then(|r| r.value);
        let tag = match selected.as_ref() {
            Some(r) if r.source == "WDDM" => "GPU°",
            Some(r) if r.source == "ACPI" && self.cpu_zone_selected(&r.label) => "CPU°",
            Some(r) if r.source == "ACPI" => "ZONE",
            Some(r) if r.pin.id == "battery" => "BAT",
            Some(r) if rapl_package(&r.label).is_some() => "PKG",
            Some(r) if r.label.to_ascii_lowercase().contains("_core") => "CORE",
            Some(r) => match meter_rank(&r.label) {
                0 => "APU",
                1 => "SKT",
                3 => "CPU",
                4 => "GPU",
                5 => "SYS",
                _ => "PWR",
            },
            None if power => "PWR",
            None => "TEMP",
        };
        let text = match value {
            Some(v) if power => watts(v, true),
            Some(v) => temperature(v),
            None => "–".into(),
        };
        (tag, text, value)
    }
    #[cfg(test)]
    pub fn short(&self, power: bool) -> String {
        self.reading(power).1
    }
    pub fn battery_text(&self) -> &str {
        if self.battery.fresh() {
            &self.battery.data.battery
        } else {
            "—"
        }
    }
    pub fn selected(&self, power: bool) -> Option<Row> {
        if !features::enabled(if power { POWER } else { TEMPERATURE }) {
            return None;
        }
        self.rows(power).into_iter().find(|r| r.chosen)
    }
    pub fn dashboard_label(&self, row: &Row) -> String {
        if row.source == "WDDM" {
            tr!("GPU temperature", "Nhiệt độ GPU").into()
        } else if row.source == "ACPI" {
            tr!("Thermal zone", "Vùng nhiệt").into()
        } else if let Some(socket) = rapl_package(&row.label) {
            format!("CPU package #{socket} · RAPL")
        } else if row.label.eq_ignore_ascii_case("Socket Power")
            && self.agreement.merged()
            && self.energy.fresh()
        {
            "Socket Power · APU".into()
        } else {
            row.name().to_owned()
        }
    }
}

#[test]
fn pins_keep_native_channels_and_retire_other_sources() {
    for (power, id) in [
        (true, "battery"),
        (true, "meter/CPU Power"),
        (false, "gpu"),
        (false, "zone/THRM"),
    ] {
        assert_eq!(Pin::native(power, id.into()).id, id);
        assert!(Pin::native(!power, id.into()).id.is_empty());
        assert!(Pin::native(power, "old-reader/cpu/0".into()).id.is_empty());
    }
}
