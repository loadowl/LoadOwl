//! Update preferences and one outstanding release. No timers or network worker when idle.
use super::updates::{self, Report};
use crate::overlay::{read_dword, write_setting};
use std::time::{SystemTime, UNIX_EPOCH};
use windows::{
    core::{w, HSTRING, PCWSTR},
    Win32::{Foundation::ERROR_SUCCESS, System::Registry::*},
};

const KEY: PCWSTR = w!("Software\\LoadOwl\\Updates");
const MUTES: PCWSTR = w!("Software\\LoadOwl\\Updates\\MutedVersions");
const DAY: u32 = 24 * 60 * 60;
const NEVER: u32 = u32::MAX;

pub(super) fn now() -> u32 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as u32
}

fn read_tag() -> Option<String> {
    let mut buf = [0u16; 97];
    let mut size = size_of_val(&buf) as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            KEY,
            w!("Available"),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    if status != ERROR_SUCCESS {
        return None;
    }
    let tag = String::from_utf16(&buf[..buf.iter().position(|&c| c == 0)?]).ok()?;
    let installed = updates::version(env!("CARGO_PKG_VERSION"))?;
    updates::version(&tag)?
        .cmp_precedence(&installed)
        .is_gt()
        .then_some(tag)
}

fn mute_name(tag: &str) -> HSTRING {
    // Registry names ignore case; SemVer prerelease identifiers do not.
    // '~' is not a valid version character.
    let mut name = String::with_capacity(tag.len());
    for ch in tag.chars() {
        if ch.is_ascii_uppercase() {
            name.push('~');
        }
        name.push(ch);
    }
    HSTRING::from(name)
}

fn saved_mute(tag: &str) -> Option<u32> {
    read_dword(MUTES, PCWSTR(mute_name(tag).as_ptr()))
}

#[derive(Default)]
pub(super) struct Policy {
    pub daily: bool,
    pub beta: bool,
    pub available: Option<String>,
    last: u32,
    until: u32,
}

impl Policy {
    pub fn load() -> Self {
        let get = |key| read_dword(KEY, key).unwrap_or_default();
        let beta = get(w!("Beta")) == 1;
        let cached = read_tag();
        // Beta 3 stored one mute alongside Available. Import it before the
        // channel filter can hide the tag. A tag-specific choice takes priority.
        let until = cached.as_deref().map_or(0, |tag| {
            saved_mute(tag).unwrap_or_else(|| {
                let legacy = get(w!("MutedUntil"));
                if legacy != 0 {
                    write_setting(MUTES, PCWSTR(mute_name(tag).as_ptr()), legacy);
                }
                legacy
            })
        });
        let available =
            cached.filter(|tag| beta || updates::version(tag).is_some_and(|v| v.pre.is_empty()));
        Self {
            daily: get(w!("Daily")) == 1,
            beta,
            last: get(w!("LastCheck")),
            until: if available.is_some() { until } else { 0 },
            available,
        }
    }

    pub fn due(&self, time: u32) -> bool {
        self.daily && (self.last == 0 || time < self.last || time - self.last >= DAY)
    }

    pub fn started(&mut self, time: u32) {
        // Count attempts, including offline failures, so we never retry on every tick.
        self.last = time;
        write_setting(KEY, w!("LastCheck"), time);
    }

    pub fn toggle_daily(&mut self) {
        self.daily = !self.daily;
        write_setting(KEY, w!("Daily"), self.daily as u32);
    }

    pub fn toggle_beta(&mut self) {
        self.beta = !self.beta;
        write_setting(KEY, w!("Beta"), self.beta as u32);
        self.replace(None);
    }

    pub fn received(&mut self, result: &Report) {
        match result {
            Report::Available(tag) => self.replace(Some(tag.clone())),
            Report::Current | Report::Empty => self.replace(None),
            Report::Failed | Report::Inaccessible => {} // A failed check cannot revoke a known update.
        }
    }

    fn replace(&mut self, next: Option<String>) {
        if self.available == next && next.is_some() {
            return;
        }
        self.until = next.as_deref().and_then(saved_mute).unwrap_or_default();
        self.available = next;
        // Never associate a legacy mute with a different cached release.
        write_setting(KEY, w!("MutedUntil"), 0);
        unsafe {
            if let Some(ref tag) = self.available {
                let text = HSTRING::from(tag);
                let _ = RegSetKeyValueW(
                    HKEY_CURRENT_USER,
                    KEY,
                    w!("Available"),
                    REG_SZ.0,
                    Some(text.as_ptr().cast()),
                    ((text.len() + 1) * 2) as u32,
                );
            } else {
                let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, KEY, w!("Available"));
            }
        }
    }

    fn mute(&mut self, until: u32) {
        if let Some(tag) = &self.available {
            self.until = until;
            write_setting(MUTES, PCWSTR(mute_name(tag).as_ptr()), until);
            // Keep the cached tag readable by Beta 3 until it is replaced.
            write_setting(KEY, w!("MutedUntil"), until);
        }
    }

    pub fn notify(&self, time: u32) -> bool {
        self.available.is_some() && !self.skipped() && self.until <= time
    }

    pub fn skipped(&self) -> bool {
        self.until == NEVER
    }

    pub fn skip_or_restore(&mut self, time: u32) {
        if self.available.is_some() {
            self.mute(if self.notify(time) { NEVER } else { 0 });
        }
    }

    pub fn remind(&mut self, time: u32) {
        if self.notify(time) {
            self.mute(time.saturating_add(DAY));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scheduled_checks_require_consent_and_wait_a_full_day() {
        let mut p = Policy::default();
        assert!(!p.due(100_000));
        p.daily = true;
        assert!(p.due(100_000));
        p.last = 100_000;
        assert!(!p.due(p.last + DAY - 1));
        assert!(p.due(p.last + DAY));
        assert!(p.due(p.last - 1));
        p.daily = false;
        assert!(!p.due(p.last + 2 * DAY));
    }
}
