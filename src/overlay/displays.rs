//! Pair active monitors with Explorer taskbars. Display numbers are labels only.
use super::*;
use std::cell::RefCell;

pub const PRIMARY: u32 = 0;
pub const ALL: u32 = 1;
pub const CUSTOM: u32 = 2;

#[derive(Clone, Copy, Debug, PartialEq)]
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
    pub static MODE: Cell<u32> = Cell::new(load_mode());
    pub(crate) static SCREENS: RefCell<Vec<Display>> = const { RefCell::new(Vec::new()) };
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

pub fn skins() -> [&'static str; 5] {
    [
        tr!("Follow Windows", "Theo Windows"),
        tr!("Light", "Sáng"),
        tr!("Dark", "Tối"),
        tr!("High contrast", "Tương phản cao"),
        "Midnight Navy",
    ]
}
pub fn spacing() -> [&'static str; 2] {
    [tr!("Comfortable", "Thoải mái"), tr!("Compact", "Thu gọn")]
}
pub fn accents() -> [&'static str; 6] {
    [
        "Windows",
        tr!("Blue", "Xanh dương"),
        tr!("Violet", "Tím"),
        tr!("Teal", "Xanh ngọc"),
        tr!("Neutral", "Trung tính"),
        tr!("Skin default", "Theo giao diện"),
    ]
}
pub fn warnings() -> [&'static str; 3] {
    [
        tr!("Amber and red", "Vàng và đỏ"),
        tr!("Blue and orange", "Xanh và cam"),
        tr!("Monochrome", "Đơn sắc"),
    ]
}

/// Save by stable display identity, including when its widget is hidden.
/// The menu and Settings share the same geometry checks and repaint path.
pub unsafe fn commit(id: u64, profile: Profile) -> std::result::Result<(), &'static str> {
    let bar = bars::current().into_iter().find(|b| b.id == id);
    if let Some(bar) = bar {
        let old = bar.profile;
        let moved = (
            profile.bits(),
            profile.left,
            profile.inset,
            profile.compact_spacing(),
        ) != (old.bits(), old.left, old.inset, old.compact_spacing());
        // Users must be able to remove readings one at a time from an
        // already crowded taskbar, even if it still needs compact spacing.
        let shrinking =
            profile.effective() != old.effective() && profile.effective() & !old.effective() == 0;
        if moved
            && !shrinking
            && IsWindowVisible(bar.tray).as_bool()
            && target_rect(bar.tray, profile).is_none()
        {
            return Err(tr!(
                "Not enough taskbar space. Try compact spacing or fewer metrics.",
                "Không đủ chỗ trên thanh tác vụ. Hãy chọn khoảng cách thu gọn hoặc bớt chỉ số."
            ));
        }
    }
    profile.save(id);
    let saved = Profile::load(id);
    if let Some(bar) = bar {
        menu::apply(bar.hwnd, saved);
    }
    popup::refresh();
    if saved != profile {
        return Err(tr!(
            "Windows could not save the change.",
            "Windows không thể lưu thay đổi."
        ));
    }
    Ok(())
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

fn load_mode() -> u32 {
    match read_dword(SETTINGS_KEY, ALL_VALUE) {
        Some(PRIMARY) => PRIMARY,
        Some(CUSTOM) => CUSTOM,
        _ => ALL,
    }
}

pub fn mode(mode: u32) {
    write_setting(SETTINGS_KEY, ALL_VALUE, mode);
    MODE.set(load_mode());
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
    let mut ids: Vec<_> = active
        .into_iter()
        .filter(|d| d.id != id)
        .map(|d| d.id)
        .collect();
    if !checked {
        ids.push(id);
    }
    custom(screens, &ids);
}

pub fn custom(screens: &[Display], ids: &[u64]) {
    for screen in screens.iter().filter(|s| s.tray.is_some()) {
        let enabled = ids.contains(&screen.id);
        write_setting(
            PCWSTR(key(screen.id).as_ptr()),
            w!("Visible"),
            enabled as u32,
        );
    }
    mode(CUSTOM);
}

// One DWORD per metric. A zero pair disables coloring. Temperature is
// stored in ninths of a degree Celsius so switching display units never changes when it fires.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Limits {
    pub warning: u16,
    pub critical: u16,
}

impl Limits {
    pub fn valid(self, metric: usize) -> bool {
        self == Self::default()
            || (self.warning > 0
                && self.warning < self.critical
                && self.critical <= [100, 100, 100, 100, 9999, 1440][metric])
    }

    pub fn level(self, value: f64) -> u8 {
        if self.warning == 0 || !value.is_finite() || value < self.warning as f64 {
            0
        } else if value < self.critical as f64 {
            1
        } else {
            2
        }
    }
}

const LIMIT_KEYS: [PCWSTR; 6] = [
    w!("CpuLimits"),
    w!("GpuLimits"),
    w!("VramLimits"),
    w!("RamLimits"),
    w!("PowerLimits"),
    w!("TemperatureLimits"),
];

/// Stable indices shared by the registry, the Settings picker and the menu.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u32)]
pub enum WidgetLayout {
    #[default]
    Balanced = 0,
    SystemSize = 1,
    Compact = 2,
    Inline = 3,
}

impl WidgetLayout {
    pub fn from_index(value: u32) -> Self {
        match value {
            1 => Self::SystemSize,
            2 => Self::Compact,
            3 => Self::Inline,
            _ => Self::Balanced,
        }
    }
}

pub fn layouts() -> [&'static str; 4] {
    [
        tr!("A · Balanced", "A · Cân bằng"),
        tr!("B · System size", "B · Cỡ hệ thống"),
        tr!("C · Compact", "C · Thu gọn"),
        tr!("D · Inline", "D · Cùng dòng"),
    ]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Profile {
    pub metrics: u32,
    pub directions: u32,
    pub left: bool,
    pub inset: u32,
    pub skin: u32,
    pub compact: bool,
    pub layout: WidgetLayout,
    pub accent: u32,
    pub thresholds: u32,
    pub limits: [Limits; 6],
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            metrics: DEFAULT_SHOWN,
            directions: 3,
            left: false,
            inset: 0,
            skin: 0, // Follow Windows
            layout: WidgetLayout::Balanced,
            compact: false,
            accent: 4, // Neutral
            thresholds: 0,
            limits: std::array::from_fn(|i| {
                if i < 4 {
                    Limits {
                        warning: 60,
                        critical: 85,
                    }
                } else {
                    Limits::default()
                }
            }),
        }
    }
}

impl Profile {
    pub fn load(id: u64) -> Self {
        let key = key(id);
        let get = |name| read_dword(PCWSTR(key.as_ptr()), name);
        let choice = |name, max| get(name).filter(|v| *v <= max).unwrap_or_default();
        let directions = get(w!("NetworkMetrics")).filter(|v| *v < 4);
        Self {
            directions: directions.unwrap_or(3),
            metrics: get(SHOWN_VALUE)
                .filter(|v| (1..64).contains(v) || (*v == 0 && directions.is_some_and(|d| d != 0)))
                .unwrap_or_else(load_shown),
            left: get(POSITION_VALUE).or_else(|| read_dword(SETTINGS_KEY, POSITION_VALUE))
                == Some(1),
            inset: choice(w!("Inset"), 3),
            skin: get(w!("Skin"))
                .filter(|v| *v <= skin::MIDNIGHT_NAVY)
                .unwrap_or_else(|| Self::default().skin),
            layout: WidgetLayout::from_index(get(w!("WidgetLayout")).unwrap_or_default()),
            compact: choice(w!("Compact"), 1) == 1,
            accent: get(w!("Accent"))
                .filter(|v| *v <= skin::SKIN_ACCENT)
                .unwrap_or_else(|| Self::default().accent),
            thresholds: choice(w!("Thresholds"), 2),
            limits: std::array::from_fn(|i| {
                get(LIMIT_KEYS[i])
                    .map(|n| Limits {
                        warning: n as u16,
                        critical: (n >> 16) as u16,
                    })
                    .filter(|l| l.valid(i))
                    .unwrap_or_else(|| Self::default().limits[i])
            }),
        }
    }

    pub fn save(self, id: u64) {
        let key = key(id);
        for (name, limit) in LIMIT_KEYS.into_iter().zip(self.limits) {
            let n = u32::from(limit.warning) | (u32::from(limit.critical) << 16);
            write_setting(PCWSTR(key.as_ptr()), name, n);
        }
        for (name, v) in [
            (SHOWN_VALUE, self.metrics),
            (w!("NetworkMetrics"), self.directions),
            (POSITION_VALUE, self.left as u32),
            (w!("Inset"), self.inset),
            (w!("Skin"), self.skin),
            (w!("Compact"), self.compact as u32),
            (w!("WidgetLayout"), self.layout as u32),
            (w!("Accent"), self.accent),
            (w!("Thresholds"), self.thresholds),
        ] {
            write_setting(PCWSTR(key.as_ptr()), name, v);
        }
    }

    pub fn compact_spacing(self) -> bool {
        self.compact || self.layout == WidgetLayout::Compact
    }

    pub fn bits(self) -> u32 {
        self.metrics | self.directions << 6
    }
    pub fn toggle_metric(&mut self, index: usize) -> bool {
        let bits = self.bits() ^ (1 << index);
        if bits & Self::available() == 0 || Self::available() & (1 << index) == 0 {
            return false;
        }
        self.metrics = bits & BASE_MASK;
        self.directions = bits >> 6;
        true
    }
    pub fn available() -> u32 {
        15 | ((crate::features::flags() & crate::features::SENSORS) << 4)
            | if crate::features::enabled(crate::features::NETWORK) {
                NETWORK_MASK
            } else {
                0
            }
    }
    pub fn effective(self) -> u32 {
        let bits = self.bits() & Self::available();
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
