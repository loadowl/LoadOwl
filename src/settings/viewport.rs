//! Size Settings against the launching monitor. Keep controls at the Windows
//! font size and let the native scrollbars handle a short or narrow work area.
use super::*;
use windows::Win32::{
    Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromRect, MonitorFromWindow, ScreenToClient, HMONITOR, MONITORINFO,
        MONITOR_DEFAULTTONEAREST,
    },
    UI::{
        HiDpi::GetSystemMetricsForDpi,
        Input::KeyboardAndMouse::{GetFocus, VK_NEXT, VK_PRIOR},
    },
};

thread_local! {
    static OFFSET: Cell<POINT> = Cell::new(POINT::default());
    static BUSY: Cell<bool> = const {Cell::new(false)};
}

unsafe fn area(mon: HMONITOR) -> Option<RECT> {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    (GetMonitorInfoW(mon, &mut info).as_bool()
        && info.rcWork.right > info.rcWork.left
        && info.rcWork.bottom > info.rcWork.top)
        .then_some(info.rcWork)
}

fn bounded(work: RECT, mut r: RECT, center: bool) -> RECT {
    let w = (r.right - r.left).min(work.right - work.left);
    let h = (r.bottom - r.top).min(work.bottom - work.top);
    let position = |value: i32, start: i32, last: i32| {
        if center {
            start + (last - start) / 2
        } else {
            value.clamp(start, last)
        }
    };
    r.left = position(r.left, work.left, work.right - w);
    r.top = position(r.top, work.top, work.bottom - h);
    r.right = r.left + w;
    r.bottom = r.top + h;
    r
}

pub(super) unsafe fn initial(display: u64) -> RECT {
    let screens = crate::overlay::displays::inventory();
    let screen = screens
        .iter()
        .find(|s| s.id == display)
        .or_else(|| screens.first());
    let dpi = screen
        .and_then(|s| s.tray)
        .map_or_else(
            || windows::Win32::UI::HiDpi::GetDpiForSystem(),
            |h| GetDpiForWindow(h),
        )
        .max(96) as i32;
    let r = RECT {
        right: 975 * dpi / 96,
        bottom: 630 * dpi / 96,
        ..Default::default()
    };
    let work = screen
        .and_then(|s| area(s.monitor))
        .or_else(|| area(MonitorFromRect(&r, MONITOR_DEFAULTTONEAREST)));
    work.map_or(r, |work| bounded(work, r, true))
}

pub(super) unsafe fn minimum(h: HWND) -> POINT {
    let dpi = GetDpiForWindow(h).max(96) as i32;
    let mut min = POINT {
        x: 560 * dpi / 96,
        y: 360 * dpi / 96,
    };
    if let Some(work) = area(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST)) {
        min.x = min.x.min(work.right - work.left);
        min.y = min.y.min(work.bottom - work.top);
    }
    min
}

pub(super) unsafe fn keep_visible(h: HWND) {
    if !IsIconic(h).as_bool() && !IsZoomed(h).as_bool() {
        let mut r = RECT::default();
        if GetWindowRect(h, &mut r).is_ok() {
            fit(h, r);
        }
    }
}

pub(super) unsafe fn fit(h: HWND, suggested: RECT) {
    let work = area(MonitorFromRect(&suggested, MONITOR_DEFAULTTONEAREST));
    let r = work.map_or(suggested, |work| bounded(work, suggested, false));
    let mut old = RECT::default();
    if GetWindowRect(h, &mut old).is_err() || old != r {
        let _ = SetWindowPos(
            h,
            None,
            r.left,
            r.top,
            r.right - r.left,
            r.bottom - r.top,
            SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
}

pub(super) fn top() {
    OFFSET.set(POINT::default());
}

pub(super) unsafe fn place(id: usize, x: i32, y: i32, w: i32, h: i32) {
    let offset = OFFSET.get();
    let _ = MoveWindow(control(id), x - offset.x, y - offset.y, w, h, true);
}

fn viewport(full: POINT, minimum: POINT, bars: POINT) -> POINT {
    // Adding one scrollbar can make the other necessary.
    let mut view = full;
    for _ in 0..2 {
        view = POINT {
            x: (full.x - if view.y < minimum.y { bars.x } else { 0 }).max(1),
            y: (full.y - if view.x < minimum.x { bars.y } else { 0 }).max(1),
        };
    }
    view
}

pub(super) unsafe fn layout(position: unsafe fn(RECT)) {
    let h = WINDOW.get();
    let mut r = RECT::default();
    if h.is_invalid()
        || IsIconic(h).as_bool()
        || GetClientRect(h, &mut r).is_err()
        || BUSY.replace(true)
    {
        return;
    }
    // SetScrollInfo sends WM_SIZE synchronously when the scrollbars change.
    let dpi = GetDpiForWindow(h).max(96);
    let bars = POINT {
        x: GetSystemMetricsForDpi(SM_CXVSCROLL, dpi),
        y: GetSystemMetricsForDpi(SM_CYHSCROLL, dpi),
    };
    let style = WINDOW_STYLE(GetWindowLongW(h, GWL_STYLE) as u32);
    let full = POINT {
        x: r.right
            + if style.contains(WS_VSCROLL) {
                bars.x
            } else {
                0
            },
        y: r.bottom
            + if style.contains(WS_HSCROLL) {
                bars.y
            } else {
                0
            },
    };
    let side = preferences::side_preview();
    let minimum = POINT {
        x: scale(if side { 812 } else { 680 }),
        y: scale(match page() {
            DISPLAYS if side => 584,
            APPS => 366,
            SOURCES => 472,
            ABOUT => about::minimum_height(),
            DISPLAYS => 532,
            _ => preferences::general_height(),
        }),
    };
    let view = viewport(full, minimum, bars);
    let axis = |bar, length: i32, min: i32, pos: i32| {
        let info = SCROLLINFO {
            cbSize: size_of::<SCROLLINFO>() as u32,
            fMask: SIF_RANGE | SIF_PAGE | SIF_POS,
            nMax: length.max(min) - 1,
            nPage: length as u32,
            nPos: pos.clamp(0, (min - length).max(0)),
            ..Default::default()
        };
        SetScrollInfo(h, bar, &info, true);
        info.nPos
    };
    let p = OFFSET.get();
    OFFSET.set(POINT {
        x: axis(SB_HORZ, view.x, minimum.x, p.x),
        y: axis(SB_VERT, view.y, minimum.y, p.y),
    });
    position(RECT {
        right: view.x.max(minimum.x),
        bottom: view.y.max(minimum.y),
        ..Default::default()
    });
    BUSY.set(false);
}

unsafe fn shift(dx: i32, dy: i32) {
    let p = OFFSET.get();
    OFFSET.set(POINT {
        x: p.x.saturating_add(dx),
        y: p.y.saturating_add(dy),
    });
    super::layout();
}

pub(super) unsafe fn scroll_bar(msg: u32, w: WPARAM) {
    let horizontal = msg == WM_HSCROLL;
    let mut info = SCROLLINFO {
        cbSize: size_of::<SCROLLINFO>() as u32,
        fMask: SIF_ALL,
        ..Default::default()
    };
    if GetScrollInfo(
        WINDOW.get(),
        if horizontal { SB_HORZ } else { SB_VERT },
        &mut info,
    )
    .is_err()
    {
        return;
    }
    let delta = match SCROLLBAR_COMMAND((w.0 & 65535) as i32) {
        SB_TOP => i32::MIN,
        SB_BOTTOM => i32::MAX,
        SB_LINEUP => -scale(30),
        SB_LINEDOWN => scale(30),
        SB_PAGEUP => -(info.nPage as i32),
        SB_PAGEDOWN => info.nPage as i32,
        SB_THUMBTRACK | SB_THUMBPOSITION => info.nTrackPos - info.nPos,
        _ => return,
    };
    if horizontal {
        shift(delta, 0)
    } else {
        shift(0, delta)
    }
}

pub(super) unsafe fn wheel(msg: u32, w: WPARAM) {
    let delta = ((w.0 >> 16) as i16 as i32) * scale(72) / 120;
    let style = WINDOW_STYLE(GetWindowLongW(WINDOW.get(), GWL_STYLE) as u32);
    if msg == WM_MOUSEHWHEEL && style.contains(WS_HSCROLL) {
        shift(delta, 0)
    } else if msg == WM_MOUSEWHEEL && style.contains(WS_VSCROLL) {
        shift(0, -delta)
    }
}

pub(super) unsafe fn navigation(msg: &MSG) -> bool {
    if !matches!(msg.message, WM_MOUSEWHEEL | WM_KEYDOWN)
        || GetWindowLongW(WINDOW.get(), GWL_STYLE) as u32 & WS_VSCROLL.0 == 0
    {
        return false;
    }
    if msg.message == WM_MOUSEWHEEL {
        // Do not accidentally change a closed dropdown while scrolling past it.
        if msg.hwnd == control(LIST) || preferences::dropdown_open(msg.hwnd) {
            return false;
        }
        wheel(WM_MOUSEWHEEL, msg.wParam);
        return true;
    }
    let cmd = if msg.wParam.0 == VK_PRIOR.0 as usize {
        SB_PAGEUP
    } else if msg.wParam.0 == VK_NEXT.0 as usize {
        SB_PAGEDOWN
    } else {
        return false;
    };
    // Leave navigation within the list, the slider and dropdowns to Windows.
    let mut name = [0u16; 32];
    let n = GetClassNameW(msg.hwnd, &mut name);
    if !String::from_utf16_lossy(&name[..n as usize]).eq_ignore_ascii_case("button") {
        return false;
    }
    scroll_bar(WM_VSCROLL, WPARAM(cmd.0 as usize));
    true
}

pub(super) unsafe fn reveal_focus() {
    let h = WINDOW.get();
    if h.is_invalid() || GetWindowLongW(h, GWL_STYLE) as u32 & (WS_VSCROLL | WS_HSCROLL).0 == 0 {
        return;
    }
    let focus = GetFocus();
    let (mut bounds, mut view) = (RECT::default(), RECT::default());
    if !IsChild(h, focus).as_bool()
        || GetWindowRect(focus, &mut bounds).is_err()
        || GetClientRect(h, &mut view).is_err()
    {
        return;
    }
    let mut pos = POINT {
        x: bounds.left,
        y: bounds.top,
    };
    let _ = ScreenToClient(h, &mut pos);
    let delta = |at: i32, len: i32, available: i32| {
        if at < 0 {
            at - scale(8)
        } else if len <= available && at + len > available {
            at + len - available + scale(8)
        } else {
            0
        }
    };
    let dx = delta(pos.x, bounds.right - bounds.left, view.right);
    let dy = delta(pos.y, bounds.bottom - bounds.top, view.bottom);
    if dx != 0 || dy != 0 {
        shift(dx, dy)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn settings_fit_small_secondary_work_areas_and_negative_coordinates() {
        let work = RECT {
            left: -1280,
            top: -320,
            right: 0,
            bottom: 360,
        };
        let request = RECT {
            left: 80,
            top: 20,
            right: 2030,
            bottom: 1280,
        };
        assert_eq!(bounded(work, request, true), work);
        let small = RECT {
            right: 880,
            bottom: 520,
            ..request
        };
        let centered = bounded(work, small, true);
        assert_eq!((centered.left, centered.top), (-1040, -230));
        let clamped = bounded(work, small, false);
        assert_eq!((clamped.right, clamped.bottom), (0, 360));
    }
    #[test]
    fn both_scrollbars_fit_when_one_reduces_the_other_axis() {
        let min = POINT { x: 680, y: 532 };
        let bar = POINT { x: 17, y: 17 };
        assert_eq!(viewport(min, min, bar), min);
        for size in [POINT { x: 682, y: 530 }, POINT { x: 678, y: 535 }] {
            let v = viewport(size, min, bar);
            assert_eq!((v.x, v.y), (size.x - 17, size.y - 17));
        }
    }
}
