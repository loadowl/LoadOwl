//! Settings pages use the same per-display records and active sensor hub as
//! the taskbar menus. Only unsaved threshold text lives in the controls.
use super::*;
#[cfg(test)]
pub(super) mod tests;
use crate::{
    autostart,
    i18n::Choice,
    overlay::{
        self,
        displays::{self, Display, Limits, Profile},
    },
    sensors::Pin,
};

pub(super) const DISPLAYS: u32 = 100;
pub(super) const METRICS: u32 = 101;
pub(super) const SOURCES: u32 = 102;

const LANGUAGE: usize = 500;
const LANG_LABEL: usize = 501;
const START: usize = 502;
const SCREEN: usize = 503;
const SCREEN_LABEL: usize = 504;
const MODE: usize = 505;
const VISIBLE: usize = 506;
const POSITION: usize = 507;
const INSET: usize = 508;
const SKIN: usize = 509;
const SPACING: usize = 510;
const ACCENT: usize = 511;
const COLORS: usize = 512;
const FIELD: usize = 513; // seven labels in the same order as MODE..=COLORS, excluding VISIBLE
pub(super) const PREVIEW: usize = 520;
const RESET: usize = 521;
const METRIC: usize = 522;
const WARNING: usize = 528;
const CRITICAL: usize = 534;
const COLUMN: usize = 540;
const SAVE: usize = 543;
const DEFAULTS: usize = 544;
const SOURCE: usize = 545;
const GROUP: usize = 547;
const READING: usize = 549;
const PROVIDER: usize = 551;
const ADAPTER: usize = 555;
const ADAPTER_LABEL: usize = 556;
const DOWNLOAD: usize = 557;
const UPLOAD: usize = 558;
const CPU_PROVIDER: usize = 559;
const CPU_STATUS: usize = 561;
const CPU_READERS: [u32; 2] = [LIBRE, HWINFO];
const PROVIDERS: [u32; 4] = [BATTERY, ENERGY, GPU_TEMP, ZONES];
const FIELDS: [usize; 7] = [MODE, POSITION, INSET, SKIN, SPACING, ACCENT, COLORS];

pub(super) fn controls() -> std::ops::Range<usize> {
    LANGUAGE..CPU_STATUS + 2
}

#[derive(Default)]
struct State {
    screen: Option<u64>,
    screens: Vec<Display>,
    profile: Profile,
    active: Vec<u64>,
    centered: bool,
    sources: [Vec<(Pin, String)>; 2],
    adapters: Vec<crate::network::Choice>,
}
thread_local! { static STATE:RefCell<State>=RefCell::new(State::default()); }
pub(super) fn clear() {
    STATE.replace(State::default());
}
pub(super) fn select(id: u64) {
    STATE.with_borrow_mut(|s| s.screen = Some(id));
}

unsafe fn enable(id: usize, on: bool) {
    let _ = EnableWindow(control(id), on);
}
unsafe fn checked(id: usize, on: bool) {
    send(id, BM_SETCHECK, on as usize, 0);
}
unsafe fn choose(id: usize, index: usize) {
    send(id, CB_SETCURSEL, index, 0);
}
unsafe fn items(id: usize, names: impl IntoIterator<Item = impl AsRef<str>>) {
    send(id, CB_RESETCONTENT, 0, 0);
    for name in names {
        send(
            id,
            CB_ADDSTRING,
            0,
            HSTRING::from(name.as_ref()).as_ptr() as isize,
        );
    }
}

pub(super) unsafe fn create() -> Result<()> {
    let text = |id| add(id, w!("STATIC"), "", WINDOW_STYLE(0x80));
    let combo = |id| {
        add(
            id,
            w!("COMBOBOX"),
            "",
            WS_TABSTOP | WS_VSCROLL | WINDOW_STYLE(CBS_DROPDOWNLIST as u32),
        )
    };
    let check = |id| {
        add(
            id,
            w!("BUTTON"),
            "",
            WS_TABSTOP | WINDOW_STYLE(BS_AUTOCHECKBOX as u32),
        )
    };
    let button = |id| add(id, w!("BUTTON"), "", WS_TABSTOP);
    text(ADAPTER_LABEL)?;
    combo(ADAPTER)?;
    text(LANG_LABEL)?;
    combo(LANGUAGE)?;
    check(START)?;
    text(SCREEN_LABEL)?;
    combo(SCREEN)?;
    for (i, id) in FIELDS.into_iter().enumerate() {
        text(FIELD + i)?;
        combo(id)?;
        if id == MODE {
            check(VISIBLE)?;
        }
    }
    add(
        PREVIEW,
        w!("STATIC"),
        "",
        WINDOW_STYLE(0x0d /* SS_OWNERDRAW */),
    )?;
    button(RESET)?;
    for i in 0..3 {
        text(COLUMN + i)?;
    }
    for i in 0..6 {
        check(METRIC + i)?;
        for id in [WARNING + i, CRITICAL + i] {
            add(
                id,
                w!("EDIT"),
                "",
                WS_TABSTOP | WS_BORDER | WINDOW_STYLE((ES_NUMBER | ES_CENTER) as u32),
            )?;
            send(id, EM_SETLIMITTEXT, 4, 0);
        }
    }
    check(DOWNLOAD)?;
    check(UPLOAD)?;
    button(SAVE)?;
    button(DEFAULTS)?;
    for i in 0..2 {
        text(GROUP + i)?;
        combo(SOURCE + i)?;
        text(READING + i)?;
        check(PROVIDER + i * 2)?;
        check(PROVIDER + i * 2 + 1)?;
    }
    for i in 0..2 {
        check(CPU_PROVIDER + i)?;
        text(CPU_STATUS + i)?;
    }
    Ok(())
}

pub(super) unsafe fn localize() {
    label(ADAPTER_LABEL, tr!("Network adapter", "Bộ điều hợp mạng"));
    label(DOWNLOAD, tr!("Download ↓", "Tải xuống ↓"));
    label(UPLOAD, tr!("Upload ↑", "Tải lên ↑"));
    label(LANG_LABEL, tr!("Language", "Ngôn ngữ"));
    items(
        LANGUAGE,
        [
            tr!("Automatic (Windows)", "Tự động (Windows)"),
            "English",
            "Tiếng Việt",
        ],
    );
    label(START, tr!("Start with Windows", "Khởi động cùng Windows"));
    label(SCREEN_LABEL, tr!("Display", "Màn hình"));
    let labels = [
        tr!("Show on", "Hiển thị trên"),
        tr!("Position", "Vị trí"),
        tr!("Move inward", "Dịch vào trong"),
        tr!("Skin", "Giao diện"),
        tr!("Spacing", "Khoảng cách"),
        tr!("Accent", "Màu nhấn"),
        tr!("Threshold colors", "Màu cảnh báo"),
    ];
    for (i, name) in labels.iter().enumerate() {
        label(FIELD + i, name);
    }
    items(
        MODE,
        [
            tr!("Primary only", "Chỉ màn hình chính"),
            tr!("All taskbars", "Tất cả thanh tác vụ"),
            tr!("Custom selection", "Tùy chọn màn hình"),
        ],
    );
    label(
        VISIBLE,
        tr!("Show on this display", "Hiển thị trên màn hình này"),
    );
    items(
        POSITION,
        [
            tr!("Right edge", "Cạnh phải"),
            tr!("Left edge", "Cạnh trái"),
        ],
    );
    items(INSET, ["0 px", "16 px", "32 px", "64 px"]);
    items(SKIN, displays::skins());
    items(SPACING, displays::spacing());
    items(ACCENT, displays::accents());
    items(COLORS, displays::warnings());
    label(RESET, tr!("Reset this display", "Đặt lại màn hình này"));
    label(COLUMN, tr!("Show on taskbar", "Hiển thị trên thanh tác vụ"));
    label(COLUMN + 1, tr!("Warning", "Cảnh báo"));
    label(COLUMN + 2, tr!("Critical", "Nguy cấp"));
    label(SAVE, tr!("Save thresholds", "Lưu ngưỡng"));
    label(DEFAULTS, tr!("Restore thresholds", "Đặt lại ngưỡng"));
    label(CPU_PROVIDER, "LibreHardwareMonitor · WMI");
    label(
        CPU_PROVIDER + 1,
        tr!("HWiNFO · shared memory", "HWiNFO · bộ nhớ chung"),
    );
    label(GROUP, tr!("Power source", "Nguồn công suất"));
    label(GROUP + 1, tr!("Temperature source", "Nguồn nhiệt độ"));
    for (i, name) in [
        tr!("Windows battery", "Pin Windows"),
        tr!("Energy meters", "Bộ đo năng lượng"),
        tr!("GPU temperature (WDDM)", "Nhiệt độ GPU (WDDM)"),
        tr!("ACPI thermal zones", "Vùng nhiệt ACPI"),
    ]
    .iter()
    .enumerate()
    {
        label(PROVIDER + i, name);
    }
}

pub(super) unsafe fn show_page(next: u32) {
    for id in controls() {
        let visible = match id {
            LANGUAGE..=START | ADAPTER | ADAPTER_LABEL => next == 0,
            DOWNLOAD | UPLOAD => next == METRICS && enabled(NETWORK),
            SCREEN..=SCREEN_LABEL => matches!(next, DISPLAYS | METRICS),
            MODE..=RESET => next == DISPLAYS,
            METRIC..=DEFAULTS => next == METRICS,
            _ => next == SOURCES,
        };
        show(id, visible);
    }
}

pub(super) unsafe fn layout(width: i32) {
    let left = scale(24);
    let half = (width - scale(32)) / 2;
    let right = left + half + scale(32);
    let place = |id, x, y, w, h| {
        let _ = MoveWindow(control(id), x, scale(y), w, scale(h), true);
    };
    let field = |name, id, x, y, w| {
        let caption = scale(140);
        place(name, x, y + 3, caption - scale(4), 25);
        place(id, x + caption, y, w - caption, 240);
    };
    field(ADAPTER_LABEL, ADAPTER, left, 391, width);
    field(LANG_LABEL, LANGUAGE, left, 432, half);
    place(START, right, 429, half, 30);
    field(SCREEN_LABEL, SCREEN, left, 151, width);
    for (i, id) in FIELDS.into_iter().enumerate() {
        let x = if i == 0 || i % 2 == 1 { left } else { right };
        field(FIELD + i, id, x, 192 + 41 * i.div_ceil(2) as i32, half);
    }
    place(VISIBLE, right, 190, half, 30);
    place(PREVIEW, left, 366, width, 42);
    place(RESET, left, 424, scale(206), 32);
    let step = width / 3;
    for i in 0..3 {
        place(COLUMN + i, left + i as i32 * step, 191, step, 24);
    }
    for i in 0..6 {
        let y = 218 + (if enabled(NETWORK) { 30 } else { 35 }) * i as i32;
        place(METRIC + i, left, y, step - scale(12), 26);
        place(WARNING + i, left + step, y, step - scale(22), 25);
        place(CRITICAL + i, left + 2 * step, y, step - scale(22), 25);
    }
    place(DOWNLOAD, left, 400, step, 26);
    place(UPLOAD, left + step, 400, step, 26);
    place(SAVE, left, 435, scale(180), 32);
    place(DEFAULTS, left + scale(192), 435, scale(190), 32);
    for i in 0..2 {
        let y = 151 + 104 * i as i32;
        place(GROUP + i, left, y + 3, scale(182), 24);
        place(SOURCE + i, left + scale(188), y, width - scale(188), 268);
        place(
            READING + i,
            left + scale(188),
            y + 34,
            width - scale(188),
            26,
        );
        place(PROVIDER + 2 * i, left, y + 60, half, 28);
        place(PROVIDER + 2 * i + 1, right, y + 60, half, 28);
    }
    for (i, x) in [left, right].into_iter().enumerate() {
        place(CPU_PROVIDER + i, x, 359, half, 28);
        place(CPU_STATUS + i, x + scale(18), 388, half - scale(18), 25);
    }
    place(CHECK + 2, left, 420, scale(207), 29);
    place(NOTE + 2, scale(246), 425, width - scale(222), 36);
}

pub(super) unsafe fn draw(item: &DRAWITEMSTRUCT) {
    let dpi = GetDpiForWindow(WINDOW.get()).max(96);
    overlay::draw_bar(
        item.hDC,
        item.rcItem,
        dpi as f32 / 96.,
        STATE.with_borrow(|s| s.profile),
    );
}

fn active(screens: &[Display]) -> Vec<u64> {
    displays::selected(screens).iter().map(|d| d.id).collect()
}

unsafe fn display_page(reload_limits: bool) {
    let screens = displays::inventory();
    let shown = active(&screens);
    let centered = overlay::taskbar_centered();
    let current = STATE.with_borrow(|s| s.screen);
    let index = screens
        .iter()
        .position(|d| Some(d.id) == current)
        .unwrap_or(0);
    let selected = screens.get(index).copied();
    let id = selected.map(|d| d.id);
    let profile = id.map(Profile::load).unwrap_or_default();
    let changed = STATE.with_borrow_mut(|s| {
        let changed = s.screen != id || s.profile.limits != profile.limits;
        s.screen = id;
        s.profile = profile;
        s.centered = centered;
        s.active = shown.clone();
        s.screens = screens.clone();
        changed
    });
    if send(SCREEN, CB_GETDROPPEDSTATE, 0, 0) == 0 {
        items(SCREEN, screens.iter().map(Display::label));
        choose(SCREEN, index);
    }
    let visible = id.is_some_and(|id| shown.contains(&id));
    checked(VISIBLE, visible);
    enable(
        VISIBLE,
        selected.is_some_and(|d| d.tray.is_some()) && (!visible || shown.len() > 1),
    );
    for (field, value) in FIELDS.into_iter().zip([
        displays::MODE.get(),
        (profile.left && centered) as u32,
        profile.inset,
        profile.skin,
        profile.compact as u32,
        profile.accent,
        profile.thresholds,
    ]) {
        choose(field, value as usize);
        enable(field, id.is_some() && (field != POSITION || centered));
    }
    enable(RESET, id.is_some());
    enable(SCREEN, id.is_some());
    if page() == METRICS {
        for (i, control) in [(6, DOWNLOAD), (7, UPLOAD)] {
            checked(control, profile.shown(i));
            enable(
                control,
                id.is_some()
                    && enabled(NETWORK)
                    && (!profile.shown(i) || profile.effective().count_ones() > 1),
            );
        }
        enable(SAVE, id.is_some());
        enable(DEFAULTS, id.is_some());
        for (i, name) in [
            "CPU (%)",
            "GPU (%)",
            "VRAM (%)",
            "RAM (%)",
            tr!("Power (W)", "Công suất (W)"),
            if enabled(FAHRENHEIT) {
                tr!("Temperature (°F)", "Nhiệt độ (°F)")
            } else {
                tr!("Temperature (°C)", "Nhiệt độ (°C)")
            },
        ]
        .iter()
        .enumerate()
        {
            label(METRIC + i, name);
            let available = id.is_some() && Profile::available() & (1 << i) != 0;
            checked(METRIC + i, profile.shown(i));
            enable(
                METRIC + i,
                available && (!profile.shown(i) || profile.effective().count_ones() > 1),
            );
            enable(WARNING + i, available);
            enable(CRITICAL + i, available);
            if changed || reload_limits {
                let l = profile.limits[i];
                label(WARNING + i, &format_limit(i, l.warning));
                label(CRITICAL + i, &format_limit(i, l.critical));
            }
        }
    }
    let _ = InvalidateRect(Some(control(PREVIEW)), None, false);
    let message = if selected.is_none_or(|d| d.tray.is_none()) {
        tr!(
            "No taskbar here. Enable taskbars on all displays in Windows Settings.",
            "Không có thanh tác vụ. Bật thanh tác vụ trên mọi màn hình trong Windows."
        )
    } else if page() == METRICS {
        tr!(
            "Show at least one metric. Enable sensors and network speeds in General.",
            "Giữ ít nhất một chỉ số. Bật cảm biến và tốc độ mạng trong mục Chung."
        )
    } else if !centered {
        tr!(
            "The left edge requires centered Windows taskbar icons.",
            "Cạnh trái yêu cầu biểu tượng thanh tác vụ Windows ở giữa."
        )
    } else {
        tr!(
            "Live preview. Windows contrast themes override skin colors.",
            "Xem trước trực tiếp. Chủ đề tương phản Windows được ưu tiên."
        )
    };
    label(STATUS, message);
}

unsafe fn sources() {
    for i in 0..2 {
        if let Some(status) = crate::with_monitor(|m| m.sensors.external_status(i)) {
            label(CPU_STATUS + i, &status);
        }
    }
    for (i, power) in [true, false].into_iter().enumerate() {
        let on = enabled(if power { POWER } else { TEMPERATURE });
        let Some((auto, rows)) =
            crate::with_monitor(|m| (m.sensors.automatic(power), m.sensors.rows(power)))
        else {
            continue;
        };
        let chosen = rows.iter().position(|r| r.chosen);
        let selection = if auto { 0 } else { chosen.map_or(0, |n| n + 1) };
        let status = if !on {
            tr!("Disabled in General", "Đã tắt trong mục Chung").into()
        } else if let Some(r) = chosen.and_then(|n| rows.get(n)) {
            let text = if r.value.is_some() {
                r.display()
            } else {
                r.status.to_string()
            };
            format!("{}   ·   {}   ·   {text}", r.name(), r.source)
        } else {
            tr!("No reading available", "Chưa có dữ liệu").into()
        };
        label(READING + i, &status);
        let id = SOURCE + i;
        enable(id, on);
        // Keep the identity behind each open option stable even when a
        // provider reports a different inventory on the next tick.
        if send(id, CB_GETDROPPEDSTATE, 0, 0) != 0 {
            continue;
        }
        let mut names = vec![(
            Pin {
                power,
                id: String::new(),
            },
            tr!("Automatic", "Tự động").to_string(),
        )];
        names.extend(rows.into_iter().map(|r| {
            let name = format!("{}   ·   {}", r.name(), r.source);
            (r.pin, name)
        }));
        if STATE.with_borrow(|s| s.sources[i] != names) {
            items(id, names.iter().map(|(_, name)| name));
            STATE.with_borrow_mut(|s| s.sources[i] = names);
        }
        if send(id, CB_GETCURSEL, 0, 0) != selection as isize {
            choose(id, selection);
        }
    }
}

unsafe fn network() {
    let on = enabled(NETWORK);
    enable(ADAPTER, on);
    if !on {
        STATE.with_borrow_mut(|s| s.adapters.clear());
        items(ADAPTER, [tr!("Off", "Tắt")]);
        choose(ADAPTER, 0);
        label(NOTE + 7, options()[7].1);
        return;
    }
    let Some(((names, index), status)) = crate::with_monitor(|m| {
        let n = &m.network;
        (
            n.choices(),
            format!("{}    ↓ {}    ↑ {}", n.name(), n.rate(false), n.rate(true)),
        )
    }) else {
        return;
    };
    label(NOTE + 7, &status);
    if send(ADAPTER, CB_GETDROPPEDSTATE, 0, 0) != 0 {
        return;
    }
    if STATE.with_borrow(|s| s.adapters != names) {
        items(ADAPTER, names.iter().map(|(_, name)| name));
        STATE.with_borrow_mut(|s| s.adapters = names);
    }
    if send(ADAPTER, CB_GETCURSEL, 0, 0) != index as isize {
        choose(ADAPTER, index);
    }
}

pub(super) unsafe fn sync(reload_limits: bool) {
    match page() {
        0 => {
            network();
            choose(LANGUAGE, i18n::choice() as usize);
            checked(START, autostart::enabled());
        }
        DISPLAYS | METRICS => display_page(reload_limits),
        SOURCES => {
            for (i, bit) in PROVIDERS.into_iter().enumerate() {
                checked(PROVIDER + i, provider(bit));
                enable(
                    PROVIDER + i,
                    enabled(if i < 2 { POWER } else { TEMPERATURE }),
                );
            }
            for (i, bit) in CPU_READERS.into_iter().enumerate() {
                checked(CPU_PROVIDER + i, enabled(bit));
                enable(CPU_PROVIDER + i, enabled(SENSORS) || enabled(bit));
            }
            sources();
            label(STATUS,tr!("Optional CPU readings require a running local provider. LoadOwl never starts it or installs drivers.","Cần mở ứng dụng cục bộ để đọc CPU. LoadOwl không tự mở ứng dụng hay cài trình điều khiển."));
        }
        _ => {}
    }
}
pub(super) unsafe fn refresh() {
    match page() {
        0 if enabled(NETWORK) => network(),
        DISPLAYS | METRICS => {
            let screens = displays::inventory();
            let selected = active(&screens);
            if send(SCREEN, CB_GETDROPPEDSTATE, 0, 0) == 0
                && STATE.with_borrow(|s| {
                    s.screens != screens
                        || s.active != selected
                        || s.centered != overlay::taskbar_centered()
                })
            {
                display_page(false);
            }
            if page() == DISPLAYS {
                let _ = InvalidateRect(Some(control(PREVIEW)), None, false);
            }
        }
        SOURCES => sources(),
        _ => {}
    }
}

// Temperature limits use ninths of a degree Celsius. Both whole Celsius
// and Fahrenheit inputs are exact, even across repeated unit switches.
fn format_limit(i: usize, v: u16) -> String {
    if v == 0 {
        return String::new();
    }
    if i != 5 {
        return v.to_string();
    }
    if enabled(FAHRENHEIT) {
        (32 + (v + 2) / 5).to_string()
    } else {
        ((v + 4) / 9).to_string()
    }
}
unsafe fn input(id: usize, i: usize, old: u16) -> Option<u16> {
    let mut buf = [0; 8];
    let n = GetWindowTextW(control(id), &mut buf) as usize;
    if n == 0 {
        return Some(0);
    }
    let text = String::from_utf16_lossy(&buf[..n]);
    if text == format_limit(i, old) {
        return Some(old);
    }
    let v = text.parse::<u16>().ok()?;
    if v == 0 {
        return None;
    }
    if i != 5 {
        return Some(v);
    }
    if enabled(FAHRENHEIT) {
        v.checked_sub(32)?.checked_mul(5).filter(|v| *v > 0)
    } else {
        v.checked_mul(9)
    }
}
pub(super) unsafe fn save_on_enter(msg: &MSG) -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::VK_RETURN;
    if msg.message != WM_KEYDOWN || msg.wParam.0 != VK_RETURN.0 as usize {
        return false;
    }
    if !(WARNING..COLUMN).any(|id| msg.hwnd == control(id)) {
        return false;
    }
    edit(SAVE, 0);
    true
}

unsafe fn limits(p: &mut Profile) -> bool {
    for (i, pair) in p.limits.iter_mut().enumerate() {
        if let (Some(warning), Some(critical)) = (
            input(WARNING + i, i, pair.warning),
            input(CRITICAL + i, i, pair.critical),
        ) {
            let limits = Limits { warning, critical };
            if limits.valid(i) {
                *pair = limits;
                continue;
            }
        }
        let range = match i {
            4 => "1–9999 W",
            5 if enabled(FAHRENHEIT) => "33–320 °F",
            5 => "1–160 °C",
            _ => "1–100%",
        };
        label(STATUS,&tr!(format!("Enter two values in {range}, warning below critical, or clear both boxes."),
            format!("Nhập hai giá trị trong khoảng {range}, cảnh báo nhỏ hơn nguy cấp, hoặc xóa cả hai ô.")));
        let _ = SetFocus(Some(control(WARNING + i)));
        return false;
    }
    true
}

unsafe fn failed() {
    label(
        STATUS,
        tr!(
            "Windows could not save the change.",
            "Windows không thể lưu thay đổi."
        ),
    );
}

unsafe fn edit(id: usize, value: u32) {
    let Some(key) = STATE.with_borrow(|s| s.screen) else {
        return;
    };
    let screens = displays::inventory();
    if !screens.iter().any(|d| d.id == key) {
        display_page(true);
        return;
    }
    let mut p = Profile::load(key);
    match id {
        MODE | VISIBLE => {
            let before = active(&screens);
            if id == VISIBLE {
                displays::toggle(&screens, key);
            } else if value == displays::CUSTOM {
                displays::custom(&screens, &before);
            } else {
                displays::mode(value);
            }
            let ok = overlay::sync().is_ok()
                && if id == VISIBLE {
                    active(&screens).contains(&key) != before.contains(&key)
                } else {
                    displays::MODE.get() == value
                };
            display_page(false);
            if !ok {
                failed();
            }
            return;
        }
        POSITION => p.left = value == 1,
        INSET => p.inset = value,
        SKIN => p.skin = value,
        SPACING => p.compact = value == 1,
        ACCENT => p.accent = value,
        COLORS => p.thresholds = value,
        RESET => p = Profile::default(),
        SAVE => {
            if !limits(&mut p) {
                return;
            }
        }
        DEFAULTS => p.limits = Profile::default().limits,
        _ if (METRIC..METRIC + 6).contains(&id) || matches!(id, DOWNLOAD | UPLOAD) => {
            let i = match id {
                DOWNLOAD => 6,
                UPLOAD => 7,
                _ => id - METRIC,
            };
            if !p.toggle_metric(i) {
                display_page(false);
                return;
            }
        }
        _ => return,
    }
    let result = displays::commit(key, p);
    display_page(matches!(id, SAVE | DEFAULTS | RESET));
    if let Err(reason) = result {
        label(STATUS, reason);
    } else if matches!(id, SAVE | DEFAULTS) {
        label(
            STATUS,
            tr!(
                "Thresholds saved for this display.",
                "Đã lưu ngưỡng cho màn hình này."
            ),
        );
    }
}

pub(super) unsafe fn command(id: usize, code: u32) {
    if code == EN_CHANGE && page() == METRICS && (WARNING..COLUMN).contains(&id) {
        label(
            STATUS,
            tr!(
                "Save thresholds before switching tabs or displays. Press Enter to save.",
                "Lưu ngưỡng trước khi đổi thẻ hoặc màn hình. Nhấn Enter để lưu."
            ),
        );
        return;
    }
    let combo =
        FIELDS.contains(&id) || [LANGUAGE, SCREEN, SOURCE, SOURCE + 1, ADAPTER].contains(&id);
    let value = if combo {
        if code != CBN_SELCHANGE {
            return;
        }
        let n = send(id, CB_GETCURSEL, 0, 0);
        if n < 0 {
            return;
        }
        n as usize
    } else if code == BN_CLICKED {
        0
    } else {
        return;
    };
    match id {
        ADAPTER if enabled(NETWORK) => {
            if let Some(pin) = STATE.with_borrow(|s| s.adapters.get(value).map(|p| p.0)) {
                let ok = crate::MONITOR
                    .with_borrow_mut(|m| m.as_mut().is_some_and(|m| m.network.choose(pin)));
                network();
                if !ok {
                    failed();
                }
                overlay::redraw();
                crate::popup::refresh();
            }
        }
        LANGUAGE => {
            let Some(&choice) = [Choice::Auto, Choice::En, Choice::Vi].get(value) else {
                return;
            };
            i18n::set_choice(choice);
            preferences_changed();
            overlay::redraw();
            crate::popup::refresh();
            if i18n::choice() != choice {
                failed();
            }
        }
        START => {
            let ok = autostart::set(!autostart::enabled());
            sync(false);
            if !ok {
                failed();
            }
        }
        SCREEN => {
            let key = STATE.with_borrow(|s| s.screens.get(value).map(|d| d.id));
            if let Some(id) = key {
                select(id);
            }
            display_page(true);
        }
        _ if (SOURCE..SOURCE + 2).contains(&id) => {
            let pin = STATE.with_borrow(|s| s.sources[id - SOURCE].get(value).map(|p| p.0.clone()));
            if let Some(pin) = pin {
                let ok = crate::MONITOR
                    .with_borrow_mut(|m| m.as_mut().is_some_and(|m| m.sensors.pin(pin)));
                sync(false);
                if !ok {
                    failed();
                }
                overlay::redraw();
                crate::popup::refresh();
            }
        }
        _ if (CPU_PROVIDER..CPU_PROVIDER + 2).contains(&id) => {
            let ok = toggle(CPU_READERS[id - CPU_PROVIDER]);
            apply_features();
            if !ok {
                failed();
            }
        }
        _ if (PROVIDER..PROVIDER + 4).contains(&id) => {
            let ok = toggle_provider(PROVIDERS[id - PROVIDER]);
            apply_features();
            if !ok {
                failed();
            }
        }
        _ => edit(id, value as u32),
    }
}
