//! Native read-only sensors. The UI never waits for a driver or a counter provider.
use crate::{
    features::{self, FAHRENHEIT, POWER, SENSORS, TEMPERATURE},
    metrics::Pdh,
};
use std::{
    sync::mpsc::{self, Receiver, SyncSender},
    time::{Duration, Instant},
};
use windows::{
    core::w,
    Wdk::Graphics::Direct3D::*,
    Win32::{Foundation::LUID, System::Power::*},
};

#[derive(Default, Debug)]
pub struct Readings {
    pub watts: Vec<(String, f64)>,
    pub temperatures: Vec<(String, f64)>,
    pub battery: String,
    at: Option<Instant>,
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
    let level = if unsafe { GetSystemPowerStatus(&mut status) }.is_ok()
        && status.BatteryLifePercent <= 100
    {
        format!("{}% · ", status.BatteryLifePercent)
    } else {
        String::new()
    };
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
    if let Some(rate) =
        battery_rate(b.Rate).filter(|v| (*v < 0. && b.Discharging) || (*v > 0. && b.Charging))
    {
        r.battery += &format!(" · {:.1} W", rate.abs());
        if rate < 0. {
            r.watts
                .insert(0, (tr!("Battery draw", "Xả pin").into(), -rate));
        }
    }
}

fn gpu_temperature(id: LUID) -> Option<f64> {
    unsafe {
        let mut open = D3DKMT_OPENADAPTERFROMLUID {
            AdapterLuid: id,
            ..Default::default()
        };
        D3DKMTOpenAdapterFromLuid(&mut open).ok().ok()?;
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
fn meter_rank(name: &str) -> usize {
    let n = name.to_ascii_lowercase();
    match n.as_str() {
        "apu power" => 0,
        "socket power" => 1,
        "cpu power" => 2,
        "gpu power" => 3,
        "system power" => 4,
        _ if n.ends_with("_pkg") => 5,
        _ => 6,
    }
}
fn worker(flags: u32, id: Option<LUID>, stop: Receiver<()>, output: SyncSender<Readings>) {
    let mut pdh = Pdh::empty();
    let watts = if flags & POWER != 0 {
        pdh.add(w!("\\Energy Meter(*)\\Power"))
    } else {
        None
    };
    let temp = if flags & TEMPERATURE != 0 {
        pdh.add(w!(
            "\\Thermal Zone Information(*)\\High Precision Temperature"
        ))
    } else {
        None
    };
    pdh.collect();
    if stop.recv_timeout(Duration::from_secs(1)) != Err(mpsc::RecvTimeoutError::Timeout) {
        return;
    }
    loop {
        let mut r = Readings {
            at: Some(Instant::now()),
            ..Default::default()
        };
        if pdh.collect() {
            if let Some(c) = watts {
                pdh.each(c, |name, mw| {
                    let n = name.to_ascii_lowercase();
                    if mw.is_finite()
                        && mw > 0.
                        && mw < 10_000_000.
                        && !n.contains("_core")
                        && !n.starts_with("_total")
                    {
                        r.watts.push((name.into(), mw / 1000.));
                    }
                });
                r.watts.sort_by_key(|(name, _)| meter_rank(name));
            }
            if let Some(c) = temp {
                pdh.each(c, |name, v| {
                    if let Some(c) = zone(v) {
                        r.temperatures.push((format!("ACPI {name}"), c));
                    }
                });
                r.temperatures.sort_by(|a, b| b.1.total_cmp(&a.1));
            }
        }
        if flags & POWER != 0 {
            battery(&mut r);
        }
        if flags & TEMPERATURE != 0 {
            if let Some(c) = id.and_then(gpu_temperature) {
                r.temperatures.insert(0, ("GPU · WDDM".into(), c));
            }
        }
        if output.send(r).is_err()
            || stop.recv_timeout(Duration::from_secs(3)) != Err(mpsc::RecvTimeoutError::Timeout)
        {
            break;
        }
    }
}

#[derive(Default)]
pub struct Hub {
    config: (u32, Option<LUID>),
    channel: Option<(SyncSender<()>, Receiver<Readings>)>,
    data: Readings,
}
impl Hub {
    pub fn tick(&mut self, id: Option<LUID>) {
        let flags = features::flags() & SENSORS;
        if self.config != (flags, id) {
            self.channel = None;
            self.data = Readings::default();
            self.config = (flags, id);
            if flags != 0 {
                let (cancel, stop) = mpsc::sync_channel(1);
                let (tx, rx) = mpsc::sync_channel(1);
                if std::thread::Builder::new()
                    .name("LoadOwl sensors".into())
                    .spawn(move || worker(flags, id, stop, tx))
                    .is_ok()
                {
                    self.channel = Some((cancel, rx));
                }
            }
        }
        if let Some((_, rx)) = &self.channel {
            while let Ok(r) = rx.try_recv() {
                self.data = r;
            }
        }
    }
    pub fn age(&self) -> Option<u64> {
        self.data.at.map(|at| at.elapsed().as_secs())
    }
    pub fn current(&self) -> Option<&Readings> {
        (self.age()? < 10 && self.config.0 == features::flags() & SENSORS).then_some(&self.data)
    }
    pub fn short(&self, power: bool) -> String {
        let value = self.current().and_then(|r| {
            if power {
                r.watts.first()
            } else {
                r.temperatures.first()
            }
        });
        match value {
            None => "–".into(),
            Some((_, v)) if power => format!("{v:.0}W"),
            Some((_, v)) => temperature(*v),
        }
    }
    pub fn lines(&self) -> Vec<(String, String)> {
        let mut lines = Vec::new();
        let unavailable = tr!("Unavailable", "Không có dữ liệu");
        let Some(data) = self.current() else {
            lines.push((
                if self.age().is_some() {
                    tr!("Sensor data expired", "Dữ liệu đã cũ")
                } else {
                    tr!("Waiting for sensors", "Chờ cảm biến")
                }
                .into(),
                "–".into(),
            ));
            return lines;
        };
        if features::enabled(POWER) {
            lines.push((tr!("Battery", "Pin").into(), data.battery.clone()));
            if data.watts.is_empty() {
                lines.push((
                    tr!("Power meter", "Đồng hồ điện").into(),
                    unavailable.into(),
                ));
            }
            for (name, v) in data.watts.iter().take(4) {
                lines.push((name.clone(), format!("{v:.1} W")));
            }
        }
        if features::enabled(TEMPERATURE) {
            if data.temperatures.is_empty() {
                lines.push((tr!("Temperature", "Nhiệt độ").into(), unavailable.into()));
            }
            for (name, v) in data.temperatures.iter().take(4) {
                lines.push((name.clone(), temperature(*v)));
            }
        }
        lines
    }
}
fn temperature(c: f64) -> String {
    if features::enabled(FAHRENHEIT) {
        format!("{:.0}°F", c * 1.8 + 32.)
    } else {
        format!("{c:.0}°C")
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
        assert_eq!(Hub::default().short(true), "–");
    }
    #[test]
    #[ignore = "live hardware"]
    fn local_readings() {
        let mut monitor = crate::Monitor::new();
        monitor.tick();
        std::thread::sleep(Duration::from_millis(2500));
        monitor.tick();
        let r = monitor
            .sensors
            .current()
            .expect("sensor worker did not answer");
        println!(
            "{} energy and {} temperature readings",
            r.watts.len(),
            r.temperatures.len()
        );
        for (name, value) in monitor.sensors.lines() {
            println!("{name} {value}");
        }
    }
}
