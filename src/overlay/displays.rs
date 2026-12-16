//! Pair active monitors with Explorer taskbars. Display numbers are labels only.
use super::*;
use std::cell::RefCell;

pub const PRIMARY: u32 = 0;
pub const ALL: u32 = 1;
const CUSTOM: u32 = 2;

#[derive(Clone, Copy, Debug)]
pub struct Display {
    pub id: u64,
    pub monitor: HMONITOR,
    pub primary: bool,
    pub number: u32,
    pub bounds: RECT,
    pub tray: Option<HWND>,
}

impl Display {
    pub fn label(&self) -> String {
        let r = self.bounds;
        let title = tr!("Display", "Màn hình");
        let tag = if self.tray.is_none() {
            tr!(" · No taskbar", " · Không có thanh tác vụ")
        } else if self.primary {
            tr!(" · Primary", " · Chính")
        } else {
            ""
        };
        format!(
            "{title} {}   {} × {}{tag}",
            self.number,
            r.right - r.left,
            r.bottom - r.top
        )
    }
}

thread_local! {
    pub static MODE: Cell<u32> = Cell::new(read_dword(SETTINGS_KEY, ALL_VALUE)
        .filter(|m| *m <= CUSTOM).unwrap_or_default());
    pub(super) static SCREENS: RefCell<Vec<Display>> = const { RefCell::new(Vec::new()) };
}

pub fn invalidate() {
    SCREENS.with(|list| list.borrow_mut().clear());
}

// FNV-1a gives a reproducible registry subkey without saving raw interface paths.
fn identifier(path: &[u16]) -> u64 {
    path.iter()
        .take_while(|&&c| c != 0)
        .flat_map(|c| c.to_le_bytes())
        .fold(0xcbf29ce484222325, |hash, b| {
            (hash ^ b as u64).wrapping_mul(0x100000001b3)
        })
}

unsafe extern "system" fn collect(mon: HMONITOR, _: HDC, _: *mut RECT, data: LPARAM) -> BOOL {
    let out = &mut *(data.0 as *mut Vec<Display>);
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    if GetMonitorInfoW(mon, &mut info.monitorInfo).as_bool() {
        let name = PCWSTR(info.szDevice.as_ptr());
        let number = String::from_utf16_lossy(&info.szDevice)
            .trim_end_matches('\0')
            .trim_start_matches(|c: char| !c.is_ascii_digit())
            .parse()
            .unwrap_or(out.len() as u32 + 1);
        // Some remote and virtual displays expose no device interface.
        let mut id = identifier(&info.szDevice);
        let mut device = DISPLAY_DEVICEW {
            cb: size_of::<DISPLAY_DEVICEW>() as u32,
            ..Default::default()
        };
        let mut index = 0;
        while EnumDisplayDevicesW(name, index, &mut device, EDD_GET_DEVICE_INTERFACE_NAME).as_bool()
        {
            if device.DeviceID[0] != 0 && device.StateFlags.contains(DISPLAY_DEVICE_ACTIVE) {
                id = identifier(&device.DeviceID);
                break;
            }
            index += 1;
        }
        if out.iter().any(|screen| screen.id == id) {
            id = identifier(&info.szDevice);
        }
        out.push(Display {
            id,
            monitor: mon,
            number,
            primary: info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
            bounds: info.monitorInfo.rcMonitor,
            tray: None,
        });
    }
    BOOL(1)
}

pub unsafe fn inventory() -> Vec<Display> {
    let mut screens = SCREENS.with(|list| list.borrow().clone());
    if screens.is_empty() {
        let _ = EnumDisplayMonitors(
            None,
            None,
            Some(collect),
            LPARAM(&mut screens as *mut _ as isize),
        );
        screens.sort_by_key(|s| (!s.primary, s.number));
        SCREENS.with(|list| *list.borrow_mut() = screens.clone());
    }
    for tray in bars::taskbars(true) {
        let monitor = MonitorFromWindow(tray, MONITOR_DEFAULTTONEAREST);
        if let Some(s) = screens
            .iter_mut()
            .find(|s| s.monitor == monitor && s.tray.is_none())
        {
            s.tray = Some(tray);
        }
    }
    screens
}

pub fn key(id: u64) -> HSTRING {
    HSTRING::from(format!("Software\\LoadOwl\\Displays\\{id:016x}"))
}

pub fn selected(screens: &[Display]) -> Vec<Display> {
    let eligible = screens.iter().filter(|s| s.tray.is_some());
    let mut active: Vec<_> = eligible
        .clone()
        .filter(|s| match MODE.get() {
            ALL => true,
            CUSTOM => read_dword(PCWSTR(key(s.id).as_ptr()), w!("Visible")) == Some(1),
            _ => s.primary,
        })
        .copied()
        .collect();
    // A disconnected selection must not leave the user without a menu.
    if active.is_empty() && MODE.get() == CUSTOM {
        if let Some(first) = eligible.clone().next() {
            active.push(*first);
        }
    }
    active
}

pub fn mode(mode: u32) {
    MODE.set(mode);
    write_setting(SETTINGS_KEY, ALL_VALUE, mode);
}

pub fn toggle(screens: &[Display], id: u64) {
    if !screens.iter().any(|s| s.id == id && s.tray.is_some()) {
        return;
    }
    let active = selected(screens);
    let checked = active.iter().any(|s| s.id == id);
    if checked && active.len() == 1 {
        return;
    }
    for screen in screens.iter().filter(|s| s.tray.is_some()) {
        let enabled = active.iter().any(|s| s.id == screen.id) ^ (screen.id == id);
        write_setting(
            PCWSTR(key(screen.id).as_ptr()),
            w!("Visible"),
            enabled as u32,
        );
    }
    mode(CUSTOM);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Profile {
    pub metrics: u32,
    pub left: bool,
    pub inset: u32,
    pub skin: u32,
    pub compact: bool,
    pub accent: u32,
    pub thresholds: u32,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            metrics: DEFAULT_SHOWN,
            left: false,
            inset: 0,
            skin: skin::MIDNIGHT_NAVY,
            compact: false,
            accent: skin::SKIN_ACCENT,
            thresholds: 0,
        }
    }
}

impl Profile {
    pub fn load(id: u64) -> Self {
        let key = key(id);
        let get = |name| read_dword(PCWSTR(key.as_ptr()), name);
        let choice = |name, max| get(name).filter(|v| *v <= max).unwrap_or_default();
        Self {
            metrics: get(SHOWN_VALUE)
                .filter(|v| (1..64).contains(v))
                .unwrap_or_else(load_shown),
            left: get(POSITION_VALUE).or_else(|| read_dword(SETTINGS_KEY, POSITION_VALUE))
                == Some(1),
            inset: choice(w!("Inset"), 3),
            skin: get(w!("Skin"))
                .filter(|v| *v <= skin::MIDNIGHT_NAVY)
                .unwrap_or(skin::MIDNIGHT_NAVY),
            compact: choice(w!("Compact"), 1) == 1,
            accent: get(w!("Accent"))
                .filter(|v| *v <= skin::SKIN_ACCENT)
                .unwrap_or(skin::SKIN_ACCENT),
            thresholds: choice(w!("Thresholds"), 2),
        }
    }

    pub fn save(self, id: u64) {
        let key = key(id);
        for (name, v) in [
            (SHOWN_VALUE, self.metrics),
            (POSITION_VALUE, self.left as u32),
            (w!("Inset"), self.inset),
            (w!("Skin"), self.skin),
            (w!("Compact"), self.compact as u32),
            (w!("Accent"), self.accent),
            (w!("Thresholds"), self.thresholds),
        ] {
            write_setting(PCWSTR(key.as_ptr()), name, v);
        }
    }

    pub fn effective(self) -> u32 {
        let flags = crate::features::flags() & crate::features::SENSORS;
        let bits = self.metrics & (15 | (flags << 4));
        if bits == 0 {
            1
        } else {
            bits
        }
    }
    pub fn shown(self, i: usize) -> bool {
        self.effective() & (1 << i) != 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn device_paths_ignore_padding_but_distinguish_instances() {
        assert_eq!(identifier(&[1, 2, 0, 9]), identifier(&[1, 2]));
        assert_ne!(identifier(&[1, 2]), identifier(&[1, 3]));
    }
}
