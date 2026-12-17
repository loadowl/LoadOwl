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
// Borrow sensor names for the taskbar. Only the inventory and selected
// dashboard row need owned labels, registry IDs or localized status text.
#[derive(Clone, Copy, PartialEq)]
enum Channel {
    Battery,
    Gpu,
    Meter,
    Zone,
}

#[derive(Clone, Copy)]
struct Reading<'a> {
    kind: Channel,
    label: &'a str,
    slot: Option<&'a Slot>,
    value: Option<f64>,
}

impl Reading<'_> {
    fn row(self, chosen: bool) -> Row {
        let status = if self.slot.is_some_and(Slot::timed_out) {
            tr!("Expired", "Đã cũ")
        } else if self
            .slot
            .is_some_and(|s| s.provider.is_some() && s.at.is_none())
        {
            tr!("Waiting", "Đang chờ")
        } else {
            tr!("Unavailable", "Không có dữ liệu")
        };
        let (power, source, id) = match self.kind {
            Channel::Battery => (true, "Windows", "battery".to_string()),
            Channel::Gpu => (false, "WDDM", "gpu".to_string()),
            Channel::Meter => (true, "Energy Meter", format!("meter/{}", self.label)),
            Channel::Zone => (false, "ACPI", format!("zone/{}", self.label)),
        };
        Row {
            pin: Pin { power, id },
            label: self.label.into(),
            source,
            value: self.value,
            status,
            chosen,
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

    fn channels(&self, power: bool) -> impl Iterator<Item = Reading<'_>> {
        let (kind, label, single, available, value) = if power {
            (
                Channel::Battery,
                tr!("Battery draw", "Xả pin"),
                &self.battery,
                features::provider(features::BATTERY),
                self.battery.data.watts.first(),
            )
        } else {
            (
                Channel::Gpu,
                "GPU",
                &self.gpu,
                features::provider(features::GPU_TEMP),
                self.gpu.data.temperatures.first(),
            )
        };
        let first = available.then(|| Reading {
            kind,
            label,
            slot: Some(single),
            value: value.map(|v| v.1).filter(|_| single.fresh()),
        });
        let (group, slot, entries) = if power {
            (Channel::Meter, &self.energy, &self.energy.data.watts)
        } else {
            (Channel::Zone, &self.zones, &self.zones.data.temperatures)
        };
        let fresh = slot.fresh();
        first
            .into_iter()
            .chain(entries.iter().map(move |(name, v)| Reading {
                kind: group,
                label: name,
                slot: Some(slot),
                value: fresh.then_some(*v),
            }))
    }

    fn pick(&self, power: bool) -> Option<Reading<'_>> {
        let pin = &self.choice(power).id;
        let mut channels = self.channels(power);
        if !pin.is_empty() {
            let (kind, name) = match pin.as_str() {
                "battery" => (Channel::Battery, None),
                "gpu" => (Channel::Gpu, None),
                _ if power => (Channel::Meter, pin.strip_prefix("meter/")),
                _ => (Channel::Zone, pin.strip_prefix("zone/")),
            };
            return Some(
                channels
                    .find(|r| r.kind == kind && name.is_none_or(|n| n == r.label))
                    .unwrap_or(Reading {
                        kind,
                        label: name.unwrap_or(pin),
                        slot: None,
                        value: None,
                    }),
            );
        }
        if power {
            channels.find(|r| r.value.is_some() && !is_core(r.label))
        } else {
            let mut available = channels.filter(|r| r.value.is_some());
            let first = available.next()?;
            if first.kind == Channel::Gpu {
                return Some(first);
            }
            std::iter::once(first)
                .chain(available)
                .max_by(|a, b| a.value.unwrap().total_cmp(&b.value.unwrap()))
        }
    }

    /// Count the source choices without formatting or copying their names.
    pub(crate) fn row_count(&self, power: bool) -> usize {
        let missing = self.pick(power).is_some_and(|r| r.slot.is_none());
        self.channels(power).count() + usize::from(missing)
    }

    pub fn rows(&self, power: bool) -> Vec<Row> {
        let active = self.pick(power);
        let mut found = false;
        let mut rows: Vec<_> = self
            .channels(power)
            .map(|r| {
                let selected =
                    !found && active.is_some_and(|a| (r.kind, r.label) == (a.kind, a.label));
                found |= selected;
                r.row(selected)
            })
            .collect();
        if let Some(missing) = active.filter(|_| !found) {
            rows.push(missing.row(true));
        }
        rows
    }

    pub fn automatic(&self, power: bool) -> bool {
        self.choice(power).id.is_empty()
    }
    pub fn temperature_tag(&self) -> &'static str {
        self.tag(false).0
    }

    fn tag(&self, power: bool) -> (&'static str, Option<f64>) {
        let selected = if features::enabled(if power { POWER } else { TEMPERATURE }) {
            self.pick(power)
        } else {
            None
        };
        let tag = match selected {
            Some(r) if r.kind == Channel::Gpu => "GPU°",
            Some(r) if r.kind == Channel::Zone && self.cpu_zone_selected(r.label) => "CPU°",
            Some(r) if r.kind == Channel::Zone => "ZONE",
            Some(r) if r.kind == Channel::Battery => "BAT",
            Some(r) if is_core(r.label) => "CORE",
            Some(r) => match meter_rank(r.label) {
                0 => "APU",
                1 => "SKT",
                2 => "PKG",
                3 => "CPU",
                4 => "GPU",
                5 => "SYS",
                _ => "PWR",
            },
            None if power => "PWR",
            None => "TEMP",
        };
        (tag, selected.and_then(|r| r.value))
    }

    pub fn reading(&self, power: bool) -> (&'static str, String, Option<f64>) {
        let (tag, value) = self.tag(power);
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
        self.pick(power).map(|r| r.row(true))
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

#[test]
fn unavailable_pin_keeps_its_identity_without_selecting_a_fallback() {
    let mut hub = Hub::default();
    hub.fixture();
    for (power, id) in [(true, "meter/Gone"), (false, "zone/Gone")] {
        let pin = Pin::native(power, id.into());
        hub.pins.0[usize::from(!power)] = pin.clone();
        let row = hub.pick(power).unwrap().row(true);
        assert_eq!(row.pin, pin);
        assert_eq!(row.value, None);
        let choices = hub.rows(power);
        assert_eq!(choices.len(), hub.row_count(power));
        let selected: Vec<_> = choices.iter().filter(|r| r.chosen).collect();
        assert_eq!(selected.len(), 1);
        assert_eq!(selected[0].pin, pin);
    }
}
