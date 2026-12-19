//! Shared feature flags for both controls and collectors. Never persist observations.
use std::cell::Cell;
use windows::core::w;

pub const POWER: u32 = 1;
pub const TEMPERATURE: u32 = 2;
pub const APPS: u32 = 4;
pub const FAHRENHEIT: u32 = 32;
pub const UTILITY: u32 = 64;
pub const NETWORK: u32 = 128;
// Bits 3, 4, 8 and 9 were used by retired features.
pub const CORE_BARS: u32 = 1 << 10;
pub const DISK_SPACE: u32 = 1 << 11;
pub const RECORDER: u32 = 1 << 12;
pub const ALERTS: u32 = 1 << 13;
pub const SENSORS: u32 = POWER | TEMPERATURE;
const DEFAULT: u32 = SENSORS | NETWORK;
const KNOWN: u32 = SENSORS
    | APPS
    | FAHRENHEIT
    | UTILITY
    | NETWORK
    | CORE_BARS
    | DISK_SPACE
    | RECORDER
    | ALERTS;

// Existing native readers stay on across upgrades. These bits only mute
// individual providers and never turn a disabled feature back on.
pub const BATTERY: u32 = 1;
pub const ENERGY: u32 = 2;
pub const GPU_TEMP: u32 = 4;
pub const ZONES: u32 = 8;
fn disabled() -> u32 {
    crate::overlay::read_dword(w!("Software\\LoadOwl"), w!("DisabledProviders")).unwrap_or(0)
}
pub fn provider(bit: u32) -> bool {
    MUTED.get() & bit == 0
}
pub fn toggle_provider(bit: u32) -> bool {
    let next = MUTED.get() ^ bit;
    crate::overlay::write_setting(w!("Software\\LoadOwl"), w!("DisabledProviders"), next);
    MUTED.set(disabled());
    MUTED.get() == next
}
thread_local! {
    static MUTED: Cell<u32> = Cell::new(disabled());
    static FLAGS: Cell<u32> = Cell::new(load());
}

pub fn load() -> u32 {
    crate::overlay::read_dword(w!("Software\\LoadOwl"), w!("Features")).unwrap_or(DEFAULT) & KNOWN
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
pub(crate) fn network_for_layout() {
    FLAGS.set(flags() | NETWORK | DISK_SPACE);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn default_collectors_exclude_app_ranking_and_disk() {
        assert_eq!(DEFAULT & (APPS | CORE_BARS | DISK_SPACE | RECORDER | ALERTS), 0);
        assert_eq!(SENSORS, POWER | TEMPERATURE);
        // Retired bits must never activate a different feature on upgrade.
        assert_eq!(KNOWN & (8 | 16 | 256 | 512), 0);
    }
}
