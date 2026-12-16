//! Strict allowlist for CPU sensors published by another local application.
//! A channel's saved identity never depends on enumeration order or user aliases.
use super::*;
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Source {
    Libre,
    Hwinfo,
}
pub(super) const SOURCES: [Source; 2] = [Source::Libre, Source::Hwinfo];
impl Source {
    pub(super) fn bit(self) -> u32 {
        match self {
            Self::Libre => features::LIBRE,
            Self::Hwinfo => features::HWINFO,
        }
    }
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Libre => "LibreHardwareMonitor",
            Self::Hwinfo => "HWiNFO",
        }
    }
    pub(super) fn prefix(self) -> &'static str {
        match self {
            Self::Libre => "lhm/",
            Self::Hwinfo => "hwinfo/",
        }
    }
    pub(super) fn read(self, mask: u32) -> Option<Vec<Channel>> {
        let mut channels = match self {
            Self::Libre => libre::read(mask),
            Self::Hwinfo => hwinfo::read(mask),
        }?;
        channels.sort_by(|a, b| (a.rank, &a.id).cmp(&(b.rank, &b.id)));
        Some(channels)
    }
}

#[derive(Debug)]
pub(super) struct Channel {
    pub id: String,
    pub label: String,
    pub power: bool,
    pub value: f64,
    rank: u8,
}

impl Channel {
    pub(super) fn parse(
        mask: u32,
        kind: u32,
        socket: u32,
        id: String,
        name: &str,
        value: f64,
    ) -> Option<Self> {
        if mask & kind == 0 || !value.is_finite() || value <= 0. {
            return None;
        }
        let (label, rank) = match (kind, name.trim().to_ascii_lowercase().as_str()) {
            (POWER, "package" | "cpu package" | "cpu package power") if value < 10_000. => {
                ("package", 0)
            }
            (TEMPERATURE, name) if value <= 150. => match name {
                "cpu package" | "package" => ("package", 0),
                "core (tctl/tdie)" | "cpu (tctl/tdie)" => ("Tctl/Tdie", 0),
                "core (tdie)" | "cpu (tdie)" => ("Tdie", 1),
                "cpu die (average)" => ("die avg", 2),
                _ => return None,
            },
            _ => return None,
        };
        let label = if socket == 0 {
            format!("CPU {label}")
        } else {
            format!("CPU #{socket} {label}")
        };
        Some(Self {
            id,
            label,
            power: kind == POWER,
            value,
            rank,
        })
    }
}

impl Hub {
    pub fn external_status(&self, i: usize) -> String {
        let source = SOURCES[i];
        let slot = &self.external[i];
        let message = if !features::enabled(source.bit()) {
            tr!("Off", "Tắt")
        } else if !features::enabled(features::SENSORS) {
            tr!("Disabled in General", "Đã tắt ở mục Chung")
        } else if slot.timed_out() {
            tr!("Expired", "Đã cũ")
        } else if slot.at.is_none() {
            tr!("Waiting", "Đang chờ")
        } else if slot.data.cpu.is_empty() {
            match source {
                Source::Libre => tr!("No CPU data via local WMI", "WMI không có dữ liệu CPU"),
                Source::Hwinfo => tr!(
                    "No fresh CPU data in shared memory",
                    "Không có dữ liệu CPU mới trong bộ nhớ chung"
                ),
            }
        } else {
            let mut values = Vec::new();
            for power in [false, true] {
                if let Some(c) = slot.data.cpu.iter().find(|c| c.power == power) {
                    values.push(if power {
                        format!("{:.1} W", c.value)
                    } else {
                        temperature(c.value)
                    });
                }
            }
            return values.join("   ·   ");
        };
        message.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "opt in to a local comparison of optional CPU providers and energy meters under brief load"]
    fn compare_package() {
        use std::time::{SystemTime, UNIX_EPOCH};
        let mut slots = [Slot::default(), Slot::default(), Slot::default()];
        let providers = [
            Provider::Energy,
            Provider::Cpu(Source::Libre, features::SENSORS),
            Provider::Cpu(Source::Hwinfo, features::SENSORS),
        ];
        let start = Instant::now();
        let mut seen = [false; 3];
        let mut jobs = Vec::new();
        for tick in 0..=26 {
            std::thread::sleep(Duration::from_secs(tick).saturating_sub(start.elapsed()));
            if tick == 13 {
                for _ in 0..2 {
                    jobs.push(std::thread::spawn(move || {
                        while start.elapsed() < Duration::from_secs(25) {
                            std::hint::black_box(
                                (std::f64::consts::PI * start.elapsed().as_secs_f64()).sin(),
                            );
                        }
                    }));
                }
            }
            for (i, (slot, &p)) in slots.iter_mut().zip(&providers).enumerate() {
                if slot.tick(Some(p)) {
                    seen[i] = true;
                    let sample = SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .unwrap()
                        .as_secs_f64()
                        - slot.at.unwrap().elapsed().as_secs_f64();
                    let phase = if tick <= 13 { "baseline" } else { "load" };
                    let values: Vec<_> = slot
                        .data
                        .watts
                        .iter()
                        .filter(|(n, _)| {
                            rapl_package(n).is_some() || n.eq_ignore_ascii_case("CPU Power")
                        })
                        .collect();
                    println!(
                        "{sample:.2} {phase} {p:?} windows_W={values:?} external={:?}",
                        slot.data.cpu
                    );
                }
            }
        }
        for job in jobs {
            job.join().unwrap();
        }
        for slot in &mut slots {
            slot.stop();
            if let Some(thread) = slot.thread.take() {
                let end = Instant::now() + Duration::from_secs(4);
                while !thread.is_finished() && Instant::now() < end {
                    std::thread::sleep(Duration::from_millis(20));
                }
                assert!(thread.is_finished());
                thread.join().unwrap();
            }
        }
        assert_eq!(seen, [true; 3]);
    }
}
