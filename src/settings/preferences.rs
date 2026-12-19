//! Settings pages use the same shared preferences and active sensor hub as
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
pub(super) const SOURCES: u32 = 102;

const LANGUAGE: usize = 500;
const LANG_LABEL: usize = 501;
pub(super) const START: usize = 502;
const START_NOTE: usize = 561;
const LAYOUT_LABEL: usize = 562;
const LAYOUT: usize = 563;
const SPEEDS: usize = 564;
const SHOW_BARS: usize = 565;
const APPEARANCE: usize = 566;
pub(super) const OPACITY: usize = 567;
const OPACITY_LABEL: usize = 568;
const OPACITY_VALUE: usize = 569;
const USE_COPY: usize = 570;
const TBM_GETPOS: u32 = WM_USER; // Trackbar message zero in the WM_USER range.
const SCREEN: usize = 503;
const SETUP_NOTE: usize = 504;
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
pub(super) const ADVANCED: usize = 559;
const LIMITS: usize = 560;
const PROVIDERS: [u32; 4] = [BATTERY, ENERGY, GPU_TEMP, ZONES];
const FIELDS: [usize; 7] = [MODE, POSITION, INSET, SKIN, SPACING, ACCENT, COLORS];

pub(super) fn controls() -> std::ops::Range<usize> {
    LANGUAGE..USE_COPY + 1
}

#[derive(Default)]
struct State {
    advanced: bool,
    limits: bool,
    limit_fahrenheit: Option<bool>,
    screen: Option<u64>,
    screens: Vec<Display>,
    profile: Profile,
    pending_opacity: Option<u32>,
    contrast: bool,
    active: Vec<u64>,
    mode: u32,
    setup_note: &'static str,
    centered: bool,
    vertical: bool,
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
    check(START)?;
    text(START_NOTE)?;
    button(USE_COPY)?;
    text(LANG_LABEL)?;
    combo(LANGUAGE)?;
    button(ADVANCED)?;
    text(SETUP_NOTE)?;
    combo(SCREEN)?;
    button(LIMITS)?;
    for (i, id) in FIELDS.into_iter().enumerate() {
        text(FIELD + i)?;
        combo(id)?;
        if id == MODE {
            check(VISIBLE)?;
        }
    }
    text(LAYOUT_LABEL)?;
    combo(LAYOUT)?;
    add(
        PREVIEW,
        w!("STATIC"),
        "",
        WINDOW_STYLE(0x0d /* SS_OWNERDRAW */),
    )?;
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
    check(SPEEDS)?;
    check(SHOW_BARS)?;
    text(APPEARANCE)?;
    text(OPACITY_LABEL)?;
    text(OPACITY_VALUE)?;
    add(
        OPACITY,
        TRACKBAR_CLASSW,
        "",
        WS_TABSTOP | WINDOW_STYLE(TBS_NOTICKS),
    )?;
    send(OPACITY, TBM_SETRANGEMIN, 0, 25);
    send(OPACITY, TBM_SETRANGEMAX, 1, 100);
    check(DOWNLOAD)?;
    check(UPLOAD)?;
    button(RESET)?;
    button(SAVE)?;
    button(DEFAULTS)?;
    for i in 0..2 {
        text(GROUP + i)?;
        combo(SOURCE + i)?;
        text(READING + i)?;
        check(PROVIDER + i * 2)?;
        check(PROVIDER + i * 2 + 1)?;
    }
    Ok(())
}

pub(super) unsafe fn localize() {
    label(ADAPTER_LABEL, tr!("Network adapter", "Bộ điều hợp mạng"));
    label(SPEEDS, tr!("Network speeds", "Tốc độ mạng"));
    label(SHOW_BARS, tr!("Show load bars", "Hiện thanh tải"));
    label(APPEARANCE, tr!("Appearance", "Giao diện"));
    label(OPACITY_LABEL, tr!("Background opacity", "Độ đục nền"));
    label(OPACITY, tr!("Background opacity", "Độ đục nền"));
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
    let labels = [
        tr!("Show widget on", "Hiển thị trên"),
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
    items(INSET, ["0 px", "16 px", "32 px", "64 px"]);
    items(SKIN, displays::skins());
    items(SPACING, displays::spacing());
    label(LAYOUT_LABEL, tr!("Layout", "Bố cục"));
    items(LAYOUT, displays::layouts());
    items(ACCENT, displays::accents());
    items(COLORS, displays::warnings());
    label(RESET, tr!("Reset widget", "Đặt lại tiện ích"));
    label(COLUMN, tr!("Readings", "Chỉ số"));
    label(COLUMN + 1, tr!("Warning", "Cảnh báo"));
    label(COLUMN + 2, tr!("Critical", "Nguy cấp"));
    label(SAVE, tr!("Save thresholds", "Lưu ngưỡng"));
    label(DEFAULTS, tr!("Restore thresholds", "Đặt lại ngưỡng"));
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
    let (advanced, limits) = STATE.with_borrow(|s| (s.advanced, s.limits));
    label(
        ADVANCED,
        if advanced {
            tr!("▾  Advanced", "▾  Nâng cao")
        } else {
            tr!("▸  Advanced", "▸  Nâng cao")
        },
    );
    label(
        LIMITS,
        if limits {
            tr!("‹  Back to taskbar", "‹  Thanh tác vụ")
        } else {
            tr!("›   Position and thresholds", "›   Vị trí và ngưỡng")
        },
    );
    for (i, flag) in OPTIONS.into_iter().enumerate() {
        let visible = match flag {
            FAHRENHEIT => next == SOURCES,
            UTILITY | CORE_BARS => next == 0 && advanced,
            _ => next == 0,
        };
        show(CHECK + i, visible);
        show(NOTE + i, visible);
    }
    for id in controls() {
        let visible = match id {
            LANGUAGE..=START | ADVANCED | START_NOTE => next == 0,
            USE_COPY => next == 0 && autostart::other_copy(),
            ADAPTER | ADAPTER_LABEL => next == 0 && enabled(NETWORK),
            DOWNLOAD | UPLOAD => next == DISPLAYS && enabled(NETWORK) && limits,
            SCREEN | VISIBLE => {
                next == DISPLAYS && !limits && displays::current_mode() == displays::CUSTOM
            }
            SETUP_NOTE => next == DISPLAYS && !limits,
            LIMITS | METRIC..WARNING | COLUMN => next == DISPLAYS,
            POSITION | INSET | COLORS => next == DISPLAYS && limits,
            FIELD..PREVIEW if [FIELD + 1, FIELD + 2, FIELD + 6].contains(&id) => {
                next == DISPLAYS && limits
            }
            MODE..=RESET | LAYOUT_LABEL..=OPACITY_VALUE => next == DISPLAYS && !limits,
            WARNING..=DEFAULTS => next == DISPLAYS && limits,
            _ => next == SOURCES,
        };
        show(id, visible);
    }
    if next == DISPLAYS {
        // The same reading checkboxes appear in two different arrangements.
        // Native Tab and Shift+Tab follow child-window order.
        let mut previous = control(NAV + PAGES.len() - 1);
        let mut after = |id| {
            let hwnd = control(id);
            let _ = SetWindowPos(
                hwnd,
                Some(previous),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
            previous = hwnd;
        };
        if limits {
            for id in [LIMITS, POSITION, INSET, COLORS, UPLOAD, DOWNLOAD] {
                after(id);
            }
            for i in 0..6 {
                for id in [METRIC + i, WARNING + i, CRITICAL + i] {
                    after(id);
                }
            }
            after(SAVE);
            after(DEFAULTS);
        } else {
            for id in [
                MODE,
                SCREEN,
                VISIBLE,
                METRIC,
                METRIC + 1,
                METRIC + 3,
                METRIC + 2,
                METRIC + 4,
                METRIC + 5,
                SPEEDS,
                SHOW_BARS,
                LAYOUT,
                SKIN,
                SPACING,
                ACCENT,
                OPACITY,
                LIMITS,
                RESET,
            ] {
                after(id);
            }
        }
    }
}

// Share the feature row grid with the main settings window. Fit the expanded
// network and advanced sections even at the minimum client height.
pub(super) fn general_height() -> i32 {
    let last = if STATE.with_borrow(|s| s.advanced) {
        11
    } else {
        9
    };
    general_y(last, 30) + 88
}

pub(super) fn general_y(row: i32, step: i32) -> i32 {
    let top = if step == 30 { 132 } else { 142 };
    let adapter = if row >= 5 && enabled(NETWORK) {
        step + 4
    } else {
        0
    };
    top + row * step + adapter + (row - 5).clamp(0, 3) * 6
}

pub(super) fn side_preview() -> bool {
    page() == DISPLAYS && STATE.with_borrow(|s| s.vertical && !s.limits)
}

pub(super) unsafe fn layout(width: i32, step: i32) {
    let left = scale(24);
    let half = (width - scale(32)) / 2;
    let right = left + half + scale(32);
    let side = side_preview();
    let full_taskbar = page() == DISPLAYS && step == 33 && !STATE.with_borrow(|s| s.limits);
    let place = |id, x, y, w, h| {
        // Distribute extra height between sections on a full-size frame.
        let y = if full_taskbar {
            y + match y {
                445.. => 44,
                410.. if side => 25,
                410.. => 36,
                344.. if side => 10,
                344.. => 29,
                318.. if side => 2,
                318.. => 25,
                241.. if !side => 14,
                _ => 0,
            }
        } else {
            y
        };
        viewport::place(id, x, scale(y), w, scale(h));
    };
    let field = |name, id, x, y, w| {
        let caption = scale(if w < scale(345) { 123 } else { 140 });
        place(name, x, y + 3, caption - scale(4), 25);
        place(id, x + caption, y, w - caption, 240);
    };
    let y = |row| general_y(row, step);
    let column = description_x();
    let available = left + width - column;
    let general_field = |name, id, y, w| {
        place(name, left, y + 3, scale(207), 25);
        place(id, column, y, w, 240);
    };
    general_field(ADAPTER_LABEL, ADAPTER, y(4) + step + 1, available);
    place(START, left, y(7), scale(207), 29);
    place(
        START_NOTE,
        column,
        y(7) + 5,
        if IsWindowVisible(control(USE_COPY)).as_bool() {
            available - scale(166)
        } else {
            available
        },
        24,
    );
    place(
        USE_COPY,
        column + available - scale(158),
        y(7),
        scale(158),
        29,
    );
    general_field(LANG_LABEL, LANGUAGE, y(8), available.min(scale(340)));
    place(ADVANCED, left, y(9), scale(176), 32);
    let limits = STATE.with_borrow(|s| s.limits);
    if limits {
        place(LIMITS, left, 145, scale(172), 30);
        field(FIELD + 1, POSITION, left, 184, half);
        field(FIELD + 2, INSET, right, 184, half);
        field(FIELD + 6, COLORS, left, 218, half);
        place(UPLOAD, right, 218, half / 2, 26);
        place(DOWNLOAD, right + half / 2, 218, half / 2, 26);
        let step = width / 3;
        for i in 0..3 {
            place(COLUMN + i, left + i as i32 * step, 251, step, 22);
        }
        for i in 0..6 {
            let y = 275 + 27 * i as i32;
            place(METRIC + i, left, y, step - scale(8), 25);
            place(WARNING + i, left + step, y, step - scale(22), 25);
            place(CRITICAL + i, left + 2 * step, y, step - scale(22), 25);
        }
        place(SAVE, left, 444, scale(180), 29);
        place(DEFAULTS, left + scale(192), 444, scale(190), 29);
    } else {
        let narrow = width < scale(820);
        let check = scale(if narrow { 114 } else { 184 });
        let picker = if narrow { left + scale(310) } else { right };
        let check_left = left + width - check;
        field(
            FIELD,
            MODE,
            left,
            138,
            if narrow { scale(296) } else { half },
        );
        place(SCREEN, picker, 138, check_left - picker - scale(8), 240);
        send(SCREEN, CB_SETDROPPEDWIDTH, scale(350) as usize, 0);
        label(
            VISIBLE,
            if narrow {
                tr!("Show here", "Hiện ở đây")
            } else {
                tr!("Show on this display", "Hiện trên màn hình này")
            },
        );
        place(VISIBLE, check_left, 138, check, 28);
        place(SETUP_NOTE, left, 169, width, 23);
        let width = if side {
            viewport::place(
                PREVIEW,
                left + width - scale(116),
                scale(193),
                scale(116),
                scale(335),
            );
            width - scale(132)
        } else {
            viewport::place(
                PREVIEW,
                left,
                scale(193),
                width,
                scale(if step == 33 { 54 } else { 43 }),
            );
            width
        };
        let half = (width - scale(32)) / 2;
        let right = left + half + scale(32);
        let start = if side { 212 } else { 241 };
        place(COLUMN, left, start, width, 22);
        let step = width / 4;
        for (i, id) in [
            METRIC,
            METRIC + 1,
            METRIC + 3,
            METRIC + 2,
            METRIC + 4,
            METRIC + 5,
            SPEEDS,
            SHOW_BARS,
        ]
        .into_iter()
        .enumerate()
        {
            place(
                id,
                left + (i % 4) as i32 * step,
                start + (if side { 28 } else { 23 }) + (i / 4) as i32 * if side { 32 } else { 25 },
                step,
                24,
            );
        }
        place(APPEARANCE, left, 318, width, 22);
        field(LAYOUT_LABEL, LAYOUT, left, 344, half);
        field(FIELD + 3, SKIN, right, 344, half);
        field(FIELD + 4, SPACING, left, 378, half);
        field(FIELD + 5, ACCENT, right, 378, half);
        place(OPACITY_LABEL, left, 416, scale(158), 26);
        place(OPACITY, left + scale(161), 410, width - scale(235), 32);
        place(OPACITY_VALUE, left + width - scale(65), 416, scale(65), 26);
        place(LIMITS, left, 445, width - scale(168), 31);
        place(RESET, left + width - scale(156), 445, scale(156), 31);
    }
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
    place(CHECK + 2, left, 371, scale(207), 29);
    place(NOTE + 2, scale(246), 376, width - scale(222), 36);
}

pub(super) fn heading(id: usize) -> bool {
    matches!(id, COLUMN | APPEARANCE)
}

pub(super) unsafe fn opacity(dragging: bool) {
    if page() != DISPLAYS || STATE.with_borrow(|s| s.contrast) {
        return;
    }
    let value = (send(OPACITY, TBM_GETPOS, 0, 0) as u32).clamp(25, 100);
    if STATE.with_borrow(|s| s.profile.opacity) != value {
        STATE.with_borrow_mut(|s| {
            s.profile.opacity = value;
            s.pending_opacity = Some(value);
        });
        label(OPACITY_VALUE, &format!("{value}%"));
        if dragging {
            displays::preview_opacity(value);
        }
        refresh_preview();
    }
    if !dragging {
        finish_opacity();
    }
}

pub(super) unsafe fn finish_opacity() {
    let Some(value) = STATE.with_borrow_mut(|s| s.pending_opacity.take()) else {
        return;
    };
    let saved = displays::set_opacity(value);
    if saved != value {
        STATE.with_borrow_mut(|s| s.profile.opacity = saved);
        send(OPACITY, TBM_SETPOS, 1, saved as isize);
        label(OPACITY_VALUE, &format!("{saved}%"));
        refresh_preview();
        failed();
    }
}

unsafe fn refresh_preview() {
    // Layout handles size and DPI changes. A new reading only changes pixels.
    if !STATE.with_borrow(|s| s.limits) {
        let _ = InvalidateRect(Some(control(PREVIEW)), None, false);
    }
}

pub(super) unsafe fn draw(item: &DRAWITEMSTRUCT) {
    let dpi = GetDpiForWindow(WINDOW.get()).max(96);
    let (profile, tray) = STATE.with_borrow(|s| {
        (
            s.profile,
            s.screens
                .iter()
                .find(|d| Some(d.id) == s.screen)
                .and_then(|d| d.tray),
        )
    });
    overlay::Preview::new(tray, profile, dpi as f32 / 96.).draw(item.hDC, item.rcItem);
}

fn active(screens: &[Display]) -> Vec<u64> {
    displays::chosen(screens).iter().map(|d| d.id).collect()
}

unsafe fn display_page(reload_limits: bool) {
    finish_opacity();
    let screens = displays::inventory();
    let shown = active(&screens);
    let ready = displays::ready(&screens);
    let note = displays::setup_status(&screens);
    label(SETUP_NOTE, note);
    let centered = overlay::taskbar_centered();
    let current = STATE.with_borrow(|s| s.screen);
    let index = screens
        .iter()
        .position(|d| Some(d.id) == current)
        .unwrap_or(0);
    let selected = screens.get(index).copied();
    let vertical = selected
        .and_then(|d| d.tray)
        .is_some_and(|tray| overlay::vertical_taskbar(tray));
    let relayout = STATE.with_borrow(|s| s.vertical != vertical);
    let id = selected.map(|d| d.id);
    let profile = Profile::load();
    let contrast = overlay::skin::Palette::resolve(profile).contrast;
    // Thresholds are shared across all displays. Navigation and background
    // updates must not replace drafts, even while monitors are reconnecting.
    let (units, saved) = STATE.with_borrow(|s| (s.limit_fahrenheit, s.profile.limits));
    let reload = reload_limits || units.is_none() || saved != profile.limits;
    let fahrenheit = enabled(FAHRENHEIT);
    // Keep the original unit label with an unfinished temperature pair. Once
    // saved, show it in the newly selected unit without losing precision.
    let convert = units != Some(fahrenheit)
        && !reload
        && input(WARNING + 5, 5, saved[5].warning) == Some(saved[5].warning)
        && input(CRITICAL + 5, 5, saved[5].critical) == Some(saved[5].critical);
    STATE.with_borrow_mut(|s| {
        if reload || convert {
            s.limit_fahrenheit = Some(fahrenheit);
        }
        s.mode = displays::current_mode();
        s.setup_note = note;
        s.screen = id;
        s.profile = profile;
        s.contrast = contrast;
        s.centered = centered;
        s.vertical = vertical;
        s.active = shown.clone();
        s.screens = screens.clone();
    });
    if relayout {
        super::layout();
    }
    if send(SCREEN, CB_GETDROPPEDSTATE, 0, 0) == 0 {
        items(SCREEN, screens.iter().map(Display::label));
        choose(SCREEN, index);
    }
    items(
        POSITION,
        if vertical {
            [
                tr!("Bottom edge", "Cạnh dưới"),
                tr!("Top edge", "Cạnh trên"),
            ]
        } else {
            [
                tr!("Right edge", "Cạnh phải"),
                tr!("Left edge", "Cạnh trái"),
            ]
        },
    );
    let visible = id.is_some_and(|id| shown.contains(&id));
    checked(VISIBLE, visible);
    enable(
        VISIBLE,
        ready && selected.is_some_and(|d| d.tray.is_some()) && (!visible || shown.len() > 1),
    );
    for (field, value) in FIELDS.into_iter().zip([
        displays::current_mode(),
        (profile.left && centered) as u32,
        profile.inset,
        profile.skin,
        profile.compact_spacing() as u32,
        profile.accent,
        profile.thresholds,
    ]) {
        choose(field, value as usize);
        enable(
            field,
            id.is_some() && (field != POSITION || centered) && (field != MODE || ready),
        );
    }
    let opacity = if contrast { 100 } else { profile.opacity };
    send(OPACITY, TBM_SETPOS, 1, opacity as isize);
    label(OPACITY_VALUE, &format!("{opacity}%"));
    enable(OPACITY, !contrast);
    enable(ACCENT, id.is_some() && !contrast);
    enable(COLORS, id.is_some() && !contrast);
    checked(SHOW_BARS, profile.bars);
    let speeds = profile.effective() & overlay::NETWORK_MASK != 0;
    checked(SPEEDS, speeds);
    enable(
        SPEEDS,
        !speeds || profile.effective() & overlay::BASE_MASK != 0,
    );
    choose(LAYOUT, profile.layout as usize);
    enable(LAYOUT, id.is_some());
    enable(
        SPACING,
        id.is_some() && profile.layout != displays::WidgetLayout::Compact,
    );
    enable(RESET, id.is_some());
    enable(SCREEN, ready);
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
    let limits_page = STATE.with_borrow(|s| s.limits);
    let show_fahrenheit = if limits_page {
        limit_fahrenheit()
    } else {
        fahrenheit
    };
    for (i, name) in [
        "CPU (%)",
        "GPU (%)",
        "VRAM (%)",
        "RAM (%)",
        tr!("Power (W)", "Công suất (W)"),
        if show_fahrenheit {
            tr!("Temperature (°F)", "Nhiệt độ (°F)")
        } else {
            tr!("Temperature (°C)", "Nhiệt độ (°C)")
        },
    ]
    .iter()
    .enumerate()
    {
        label(METRIC + i, name);
        let available = id.is_some();
        checked(METRIC + i, profile.shown(i));
        enable(
            METRIC + i,
            available && (!profile.shown(i) || profile.effective().count_ones() > 1),
        );
        enable(WARNING + i, available);
        enable(CRITICAL + i, available);
        if reload || (i == 5 && convert) {
            let l = profile.limits[i];
            label(WARNING + i, &format_limit(i, l.warning));
            label(CRITICAL + i, &format_limit(i, l.critical));
        }
    }
    refresh_preview();
    let message = if selected.is_none_or(|d| d.tray.is_none()) {
        tr!(
            "No taskbar here. Enable taskbars on all displays in Windows Settings.",
            "Không có thanh tác vụ. Bật thanh tác vụ trên mọi màn hình trong Windows."
        )
    } else if limits_page && limit_fahrenheit() != fahrenheit {
        tr!(
            "Finish the temperature edits in their original unit. Save to convert to the new unit.",
            "Hoàn tất ngưỡng nhiệt theo đơn vị cũ. Lưu để đổi sang đơn vị mới."
        )
    } else if limits_page {
        tr!(
            "Save both limits or clear both fields. Warning must be lower than critical.",
            "Nhập cả hai ngưỡng hoặc xóa cả hai ô. Ngưỡng cảnh báo phải nhỏ hơn ngưỡng nguy cấp."
        )
    } else if contrast {
        tr!(
            "High contrast uses solid colors. Your accent and opacity are saved for other skins.",
            "Tương phản cao dùng nền đặc. Màu nhấn và độ đục vẫn được lưu cho giao diện khác."
        )
    } else if vertical {
        tr!(
            "Side taskbars stack these readings vertically in the available space.",
            "Thanh tác vụ dọc xếp các chỉ số này theo chiều dọc trong khoảng trống."
        )
    } else if !centered {
        tr!(
            "The left edge requires centered Windows taskbar icons.",
            "Cạnh trái yêu cầu biểu tượng thanh tác vụ Windows ở giữa."
        )
    } else {
        tr!(
            "Live preview at taskbar size. Windows contrast themes override skin colors.",
            "Xem trước đúng kích thước. Chủ đề tương phản Windows được ưu tiên."
        )
    };
    label(STATUS, message);
}

unsafe fn sources() {
    for (i, power) in [true, false].into_iter().enumerate() {
        let on = enabled(if power { POWER } else { TEMPERATURE });
        let Some((auto, rows)) =
            crate::with_monitor(|m| (m.sensors.automatic(power), m.sensors.rows(power)))
        else {
            continue;
        };
        let chosen = rows.iter().position(|r| r.chosen);
        let selection = if auto { 0 } else { chosen.map_or(0, |n| n + 1) };
        let mut status = if !on {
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
        if !power && auto && on {
            if let Some(summary) = crate::with_monitor(|m| {
                m.sensors
                    .dashboard_temperatures(&m.cpu_name)
                    .into_iter()
                    .filter_map(|row| {
                        let c = row.current?;
                        let name = if row.label == "GPU" {
                            "GPU · WDDM"
                        } else {
                            &row.label
                        };
                        Some(format!("{name}   {}", crate::sensors::temperature(c)))
                    })
                    .collect::<Vec<_>>()
                    .join("      ")
            })
            .filter(|s| !s.is_empty())
            {
                status = summary;
            }
        }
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
        label(NOTE + 5, options()[5].1);
        return;
    }
    let Some(((names, index), status)) = crate::with_monitor(|m| {
        let n = &m.network;
        (
            n.choices(),
            format!("{}    ↑ {}    ↓ {}", n.name(), n.rate(true), n.rate(false)),
        )
    }) else {
        return;
    };
    label(NOTE + 5, &status);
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

pub(super) unsafe fn sync() {
    match page() {
        0 => {
            network();
            choose(LANGUAGE, i18n::choice() as usize);
            checked(START, autostart::enabled());
            let installed = autostart::installed();
            let other = autostart::other_copy();
            label(
                USE_COPY,
                if installed {
                    tr!("Repair startup", "Sửa khởi động")
                } else {
                    tr!("Use this version", "Dùng bản này")
                },
            );
            label(
                START_NOTE,
                if other {
                    tr!(
                        "Startup points to another copy.",
                        "Đang khởi động bản khác."
                    )
                } else if installed {
                    tr!("Launch the installed copy at sign-in", "Mở bản đã cài đặt khi đăng nhập")
                } else {
                    tr!(
                        "Launch LoadOwl when you sign in",
                        "Mở LoadOwl khi bạn đăng nhập"
                    )
                },
            );
            show(USE_COPY, other);
        }
        DISPLAYS => display_page(false),
        SOURCES => {
            for (i, bit) in PROVIDERS.into_iter().enumerate() {
                checked(PROVIDER + i, provider(bit));
                enable(
                    PROVIDER + i,
                    enabled(if i < 2 { POWER } else { TEMPERATURE }),
                );
            }
            sources();
            let note = if !enabled(TEMPERATURE) {
                tr!(
                    "Turn on Temperature in General to choose temperature sources.",
                    "Bật Nhiệt độ trong mục Chung để chọn nguồn nhiệt độ."
                )
            } else if !provider(ZONES) {
                tr!(
                    "ACPI thermal zones are off. CPU temperature requires a verified thermal zone.",
                    "Vùng nhiệt ACPI đang tắt. Nhiệt độ CPU cần vùng nhiệt đã được xác minh."
                )
            } else if crate::with_monitor(|m| m.sensors.has_cpu_source()) == Some(true) {
                tr!("CPU · THRM is a verified firmware reading for this PC. It does not measure individual cores.",
                    "CPU · THRM là chỉ số của phần sụn đã xác minh trên máy này, không đo từng lõi.")
            } else {
                tr!("No verified CPU sensor for this PC. Windows thermal zones can cover several devices.",
                    "Chưa xác minh cảm biến CPU cho máy này. Một vùng nhiệt có thể bao gồm nhiều thiết bị.")
            };
            label(STATUS, note);
        }
        _ => {}
    }
}
pub(super) unsafe fn refresh() {
    match page() {
        0 if enabled(NETWORK) => network(),
        DISPLAYS => {
            let screens = displays::inventory();
            let selected = active(&screens);
            if send(SCREEN, CB_GETDROPPEDSTATE, 0, 0) == 0
                && STATE.with_borrow(|s| {
                    s.screens != screens
                        || s.contrast != overlay::skin::Palette::resolve(s.profile).contrast
                        || s.mode != displays::current_mode()
                        || s.setup_note != displays::setup_status(&screens)
                        || s.active != selected
                        || s.centered != overlay::taskbar_centered()
                        || s.vertical
                            != screens
                                .iter()
                                .find(|d| Some(d.id) == s.screen)
                                .and_then(|d| d.tray)
                                .is_some_and(|tray| overlay::vertical_taskbar(tray))
                })
            {
                display_page(false);
                show_page(DISPLAYS);
            }
            if page() == DISPLAYS {
                refresh_preview();
            }
        }
        SOURCES => sources(),
        _ => {}
    }
}

// Temperature limits use ninths of a degree Celsius. Both whole Celsius
// and Fahrenheit inputs are exact, even across repeated unit switches.
fn limit_fahrenheit() -> bool {
    STATE.with_borrow(|s| s.limit_fahrenheit.unwrap_or_default())
}

fn format_limit(i: usize, v: u16) -> String {
    if v == 0 {
        return String::new();
    }
    if i != 5 {
        return v.to_string();
    }
    if limit_fahrenheit() {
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
    if limit_fahrenheit() {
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
        let low = input(WARNING + i, i, pair.warning);
        let high = input(CRITICAL + i, i, pair.critical);
        if let (Some(warning), Some(critical)) = (low, high) {
            let limits = Limits { warning, critical };
            if limits.valid(i) {
                *pair = limits;
                continue;
            }
        }
        let range = match i {
            4 => "1–9999 W",
            5 if limit_fahrenheit() => "33–320 °F",
            5 => "1–160 °C",
            _ => "1–100%",
        };
        let id = if low.is_none_or(|v| v == 0 || v >= Limits::maximum(i)) {
            WARNING + i
        } else {
            CRITICAL + i
        };
        let mut name = [0u16; 64];
        let n = GetWindowTextW(control(METRIC + i), &mut name);
        let metric = String::from_utf16_lossy(&name[..n as usize]);
        label(
            STATUS,
            &tr!(
                format!("{metric} · Use {range}. Set warning below critical, or clear both boxes."),
                format!(
                    "{metric} · Dùng {range}. Cảnh báo phải thấp hơn nguy cấp hoặc xóa cả hai ô."
                )
            ),
        );
        let _ = SetFocus(Some(control(id)));
        send(id, EM_SETSEL, 0, -1);
        viewport::reveal_focus();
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
    finish_opacity();
    let Some(key) = STATE.with_borrow(|s| s.screen) else {
        return;
    };
    let screens = displays::inventory();
    if !screens.iter().any(|d| d.id == key) {
        display_page(false);
        return;
    }
    let mut p = Profile::load();
    match id {
        MODE | VISIBLE => {
            if !displays::ready(&screens)
                || STATE.with_borrow(|s| s.screens != screens || s.mode != displays::current_mode())
            {
                display_page(false);
                show_page(DISPLAYS);
                return;
            }
            let before = active(&screens);
            if id == VISIBLE {
                displays::toggle(&screens, key);
            } else if value == displays::CUSTOM {
                displays::restore_custom(&screens);
            } else {
                displays::mode(value);
            }
            let ok = overlay::sync().is_ok()
                && if id == VISIBLE {
                    active(&screens).contains(&key) != before.contains(&key)
                } else {
                    displays::current_mode() == value
                };
            display_page(false);
            show_page(DISPLAYS);
            if !ok {
                failed();
            }
            return;
        }
        POSITION => p.left = value == 1,
        INSET => p.inset = value,
        SKIN => p.skin = value,
        SPACING => p.compact = value == 1,
        LAYOUT => p.layout = displays::WidgetLayout::from_index(value),
        ACCENT => p.accent = value,
        COLORS => p.thresholds = value,
        SHOW_BARS => p.bars = !p.bars,
        RESET => p = Profile::default(),
        SAVE => {
            if !limits(&mut p) {
                return;
            }
        }
        DEFAULTS => p.limits = Profile::default().limits,
        SPEEDS | METRIC..WARNING => {
            let index = if id == SPEEDS { 6 } else { id - METRIC };
            let result = overlay::toggle_reading(p, index);
            display_page(false);
            if let Err(reason) = result {
                label(STATUS, reason);
            }
            return;
        }
        UPLOAD | DOWNLOAD => {
            if !p.toggle_metric(if id == UPLOAD { 7 } else { 6 }) {
                display_page(false);
                return;
            }
        }
        _ => return,
    }
    let result = displays::commit(p);
    display_page(result.is_ok() && matches!(id, SAVE | DEFAULTS | RESET));
    if let Err(reason) = result {
        label(STATUS, reason);
    } else if matches!(id, SAVE | DEFAULTS) {
        label(
            STATUS,
            tr!(
                "Thresholds saved for all displays.",
                "Đã lưu ngưỡng cho mọi màn hình."
            ),
        );
    }
}

fn combo(id: usize) -> bool {
    FIELDS.contains(&id) || [LANGUAGE, SCREEN, SOURCE, SOURCE + 1, ADAPTER, LAYOUT].contains(&id)
}

pub(super) unsafe fn dropdown_open(hwnd: HWND) -> bool {
    let id = GetDlgCtrlID(hwnd) as usize;
    combo(id) && send(id, CB_GETDROPPEDSTATE, 0, 0) != 0
}

pub(super) unsafe fn command(id: usize, code: u32) {
    if code == EN_CHANGE
        && page() == DISPLAYS
        && STATE.with_borrow(|s| s.limits)
        && (WARNING..COLUMN).contains(&id)
    {
        label(
            STATUS,
            tr!(
                "Press Enter to save these thresholds before closing Settings.",
                "Nhấn Enter để lưu ngưỡng trước khi đóng Cài đặt."
            ),
        );
        return;
    }
    let value = if combo(id) {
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
        ADVANCED | LIMITS => {
            STATE.with_borrow_mut(|s| {
                if id == ADVANCED {
                    s.advanced = !s.advanced;
                } else {
                    s.limits = !s.limits;
                }
            });
            if id == LIMITS {
                viewport::top();
            }
            show_page(page());
            super::layout();
            sync();
            if id == ADVANCED && STATE.with_borrow(|s| s.advanced) {
                viewport::scroll_bar(WM_VSCROLL, WPARAM(SB_BOTTOM.0 as usize));
            }
        }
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
        START | USE_COPY => {
            let ok = if id == USE_COPY {
                autostart::other_copy() && autostart::set(true)
            } else {
                autostart::set(!autostart::enabled())
            };
            sync();
            super::layout();
            if !ok {
                failed();
            }
        }
        SCREEN => {
            let key = STATE.with_borrow(|s| s.screens.get(value).map(|d| d.id));
            if let Some(id) = key {
                select(id);
            }
            display_page(false);
        }
        _ if (SOURCE..SOURCE + 2).contains(&id) => {
            let pin = STATE.with_borrow(|s| s.sources[id - SOURCE].get(value).map(|p| p.0.clone()));
            if let Some(pin) = pin {
                let ok = crate::MONITOR
                    .with_borrow_mut(|m| m.as_mut().is_some_and(|m| m.sensors.pin(pin)));
                sync();
                if !ok {
                    failed();
                }
                overlay::redraw();
                crate::popup::refresh();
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
