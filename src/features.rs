//! One opt-in policy for both controls and collectors. Never persist observations.
use std::cell::Cell;
use windows::core::w;

pub const POWER: u32 = 1;
pub const TEMPERATURE: u32 = 2;
pub const APPS: u32 = 4;
pub const PROCESSES: u32 = 8;
pub const SERVICES: u32 = 16;
pub const FAHRENHEIT: u32 = 32;
pub const UTILITY: u32 = 64;
pub const SENSORS: u32 = POWER | TEMPERATURE;
pub const INSPECTION: u32 = APPS | PROCESSES | SERVICES;
const KNOWN: u32 = SENSORS | INSPECTION | FAHRENHEIT | UTILITY;

thread_local! {
    static FLAGS: Cell<u32> = Cell::new(load());
}

pub fn load() -> u32 {
    crate::overlay::read_dword(w!("Software\\LoadOwl"), w!("Features")).unwrap_or(SENSORS) & KNOWN
}
pub fn flags() -> u32 {
    FLAGS.get()
}
pub fn enabled(mask: u32) -> bool {
    flags() & mask != 0
}
pub fn toggle(flag: u32) -> bool {
    let updated = (flags() ^ flag) & KNOWN;
    crate::overlay::write_setting(w!("Software\\LoadOwl"), w!("Features"), updated);
    if load() != updated {
        return false;
    }
    FLAGS.set(updated);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_required_sensors_default_on() {
        assert_eq!(SENSORS & INSPECTION, 0);
        assert_eq!(SENSORS, POWER | TEMPERATURE);
    }
}
