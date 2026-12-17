//! A monitor setup is the unordered set of connected display identities.
//! Taskbars can disappear independently when Explorer restarts.
use super::*;
use std::time::{Duration, Instant};

const SETUPS: PCWSTR = w!("Software\\LoadOwl\\MonitorSetups");
const MIGRATED: PCWSTR = w!("Imported");
const SETTLE: Duration = Duration::from_secs(2);

#[derive(Default)]
struct Tracker {
    ids: Vec<u64>,
    pending: Option<(Vec<u64>, Instant)>,
    choice: Choice,
    new: bool,
}

#[derive(PartialEq, Eq)]
struct Choice {
    mode: u32,
    visible: Vec<u64>,
}

impl Default for Choice {
    fn default() -> Self {
        Self {
            mode: ALL,
            visible: Vec::new(),
        }
    }
}

thread_local! {
    static SETUP: RefCell<Tracker> = RefCell::default();
}

fn identities(screens: &[Display]) -> Vec<u64> {
    let mut ids: Vec<_> = screens.iter().map(|d| d.id).collect();
    ids.sort_unstable();
    ids
}

// Store one value per setup so a partial write can't change the selection.
// The first byte specifies the mode. Each following byte belongs to one
// monitor in sorted order, independent of the Windows display numbers.
fn name(ids: &[u64]) -> HSTRING {
    HSTRING::from(
        ids.iter()
            .map(|id| format!("{id:016x}"))
            .collect::<String>(),
    )
}

fn read(ids: &[u64]) -> Option<Choice> {
    let mut data = vec![0u8; ids.len() + 1];
    let mut size = data.len() as u32;
    let result = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            SETUPS,
            &name(ids),
            RRF_RT_REG_BINARY,
            None,
            Some(data.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    if result != ERROR_SUCCESS || size as usize != data.len() {
        return None;
    }
    let mode = u32::from(data[0]);
    match mode {
        PRIMARY | ALL => Some(Choice {
            mode,
            visible: Vec::new(),
        }),
        CUSTOM => {
            let visible: Vec<_> = ids
                .iter()
                .zip(&data[1..])
                .filter_map(|(&id, &flag)| (flag == 1).then_some(id))
                .collect();
            (!visible.is_empty()).then_some(Choice { mode, visible })
        }
        _ => None,
    }
}

fn save(ids: &[u64], choice: &Choice) -> bool {
    let mut data = vec![choice.mode as u8];
    data.extend(ids.iter().map(|id| u8::from(choice.visible.contains(id))));
    unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            SETUPS,
            &name(ids),
            REG_BINARY.0,
            Some(data.as_ptr().cast()),
            data.len() as u32,
        ) == ERROR_SUCCESS
    }
}

fn legacy(ids: &[u64]) -> Option<Choice> {
    let mode = read_dword(SETTINGS_KEY, ALL_VALUE)?;
    let mut visible = Vec::new();
    match mode {
        CUSTOM => {
            // Avoid assigning a partially matching office selection to a new dock.
            for &id in ids {
                if read_dword(PCWSTR(key(id).as_ptr()), w!("Visible"))? == 1 {
                    visible.push(id);
                }
            }
            if visible.is_empty() {
                return None;
            }
        }
        PRIMARY | ALL => {}
        _ => return None,
    }
    Some(Choice { mode, visible })
}

impl Tracker {
    fn activate(&mut self, ids: Vec<u64>) {
        self.ids = ids;
        self.pending = None;
        self.new = false;
        if let Some(choice) = read(&self.ids) {
            self.choice = choice;
            return;
        }
        let import = read_dword(SETUPS, MIGRATED) != Some(1);
        let old = import.then(|| legacy(&self.ids)).flatten();
        self.new = old.is_none();
        self.choice = old.unwrap_or_default();
        if save(&self.ids, &self.choice) && import && !self.new {
            write_setting(SETUPS, MIGRATED, 1);
        }
    }

    fn observe(&mut self, ids: Vec<u64>, now: Instant) {
        if ids.is_empty() || ids == self.ids {
            self.pending = None;
            return;
        }
        if !self.ids.is_empty() {
            match &self.pending {
                Some((next, since)) if *next == ids => {
                    if now.duration_since(*since) < SETTLE {
                        return;
                    }
                }
                _ => {
                    self.pending = Some((ids, now));
                    return;
                }
            }
        }
        self.activate(ids);
    }

    fn update(&mut self, choice: Choice) {
        if self.pending.is_none() && !self.ids.is_empty() && save(&self.ids, &choice) {
            self.choice = choice;
            self.new = false;
        }
    }
}

pub(crate) fn observe(screens: &[Display], now: Instant) {
    SETUP.with_borrow_mut(|t| t.observe(identities(screens), now));
}

pub fn current_mode() -> u32 {
    SETUP.with_borrow(|t| t.choice.mode)
}

pub(crate) fn settling() -> bool {
    SETUP.with_borrow(|t| t.pending.is_some())
}

pub fn ready(screens: &[Display]) -> bool {
    SETUP
        .with_borrow(|t| t.pending.is_none() && !screens.is_empty() && identities(screens) == t.ids)
}

pub fn setup_status(screens: &[Display]) -> &'static str {
    SETUP.with_borrow(|t| {
        if !ready(screens) {
            tr!(
                "Checking connected displays…",
                "Đang kiểm tra màn hình đã kết nối…"
            )
        } else if t.new {
            tr!(
                "New monitor setup. Showing LoadOwl on all available taskbars.",
                "Bộ màn hình mới. LoadOwl hiển thị trên mọi thanh tác vụ có sẵn."
            )
        } else {
            tr!(
                "LoadOwl remembers which taskbars to use for this monitor setup.",
                "LoadOwl ghi nhớ các thanh tác vụ đã chọn cho bộ màn hình này."
            )
        }
    })
}

pub fn selected(screens: &[Display]) -> Vec<Display> {
    SETUP.with_borrow(|t| {
        let mut eligible = screens.iter().filter(|s| s.tray.is_some());
        let mut active: Vec<_> = eligible
            .clone()
            .filter(|s| match t.choice.mode {
                ALL => true,
                CUSTOM => t.choice.visible.contains(&s.id),
                _ => s.primary,
            })
            .copied()
            .collect();
        // Keep the menu reachable without persisting a temporary fallback.
        if active.is_empty() {
            active.extend(eligible.next().copied());
        }
        active
    })
}

pub fn mode(mode: u32) {
    if matches!(mode, PRIMARY | ALL) {
        SETUP.with_borrow_mut(|t| {
            t.update(Choice {
                mode,
                visible: Vec::new(),
            })
        });
    }
}

pub fn custom(screens: &[Display], ids: &[u64]) {
    SETUP.with_borrow_mut(|t| {
        if t.ids != identities(screens)
            || !screens
                .iter()
                .any(|d| d.tray.is_some() && ids.contains(&d.id))
        {
            return;
        }
        // An unavailable taskbar must not lose its previous preference.
        let visible = screens
            .iter()
            .filter(|d| {
                if d.tray.is_some() {
                    ids.contains(&d.id)
                } else {
                    t.choice.visible.contains(&d.id)
                }
            })
            .map(|d| d.id)
            .collect();
        t.update(Choice {
            mode: CUSTOM,
            visible,
        });
    });
}

pub fn toggle(screens: &[Display], id: u64) {
    if !screens.iter().any(|s| s.id == id && s.tray.is_some()) {
        return;
    }
    let mut ids: Vec<_> = selected(screens).iter().map(|s| s.id).collect();
    if ids.contains(&id) {
        ids.retain(|&other| other != id);
    } else {
        ids.push(id);
    }
    custom(screens, &ids);
}

#[cfg(test)]
pub(crate) fn restart() {
    SETUP.replace(Tracker::default());
}

#[cfg(test)]
pub(crate) fn saved_mode() -> Option<u32> {
    SETUP.with_borrow(|t| read(&t.ids).map(|v| v.mode))
}
