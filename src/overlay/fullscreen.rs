//! Remember fullscreen coverage per monitor even after focus moves to another display.
use super::*;
use std::cell::RefCell;
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};

thread_local! {
    static LAST_SCAN: Cell<Option<std::time::Instant>> = const {Cell::new(None)};
    static COVERED: RefCell<Vec<(HMONITOR, HWND)>> = const { RefCell::new(Vec::new()) };
}

pub fn covers(r: RECT, screen: RECT) -> bool {
    r.left <= screen.left
        && r.top <= screen.top
        && r.right >= screen.right
        && r.bottom >= screen.bottom
}

unsafe fn fullscreen_monitor(window: HWND) -> Option<HMONITOR> {
    if !IsWindowVisible(window).as_bool() || IsIconic(window).as_bool() {
        return None;
    }
    let flags = WINDOW_EX_STYLE(GetWindowLongW(window, GWL_EXSTYLE) as u32);
    if flags.contains(WS_EX_TOOLWINDOW) || flags.contains(WS_EX_TRANSPARENT) {
        return None;
    }
    // A maximized captioned window can extend beyond the monitor with auto-hide.
    if IsZoomed(window).as_bool()
        && WINDOW_STYLE(GetWindowLongW(window, GWL_STYLE) as u32).contains(WS_CAPTION)
    {
        return None;
    }
    let mut r = RECT::default();
    GetWindowRect(window, &mut r).ok()?;
    let monitor = MonitorFromWindow(window, MONITOR_DEFAULTTONULL);
    let mut mi = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if monitor.is_invalid()
        || !GetMonitorInfoW(monitor, &mut mi).as_bool()
        || !covers(r, mi.rcMonitor)
    {
        return None;
    }
    let mut cls = [0u16; 64];
    let len = GetClassNameW(window, &mut cls) as usize;
    let class = String::from_utf16_lossy(&cls[..len]);
    if matches!(
        class.as_str(),
        "Progman"
            | "WorkerW"
            | "Shell_TrayWnd"
            | "Shell_SecondaryTrayWnd"
            | "Windows.UI.Core.CoreWindow"
            | "XamlExplorerHostIslandWindow"
    ) || class.starts_with("LoadOwl")
    {
        return None;
    }
    let mut cloaked = 0u32;
    let _ = DwmGetWindowAttribute(
        window,
        DWMWA_CLOAKED,
        &mut cloaked as *mut _ as _,
        size_of::<u32>() as u32,
    );
    (cloaked == 0).then_some(monitor)
}

unsafe extern "system" fn collect(window: HWND, data: LPARAM) -> BOOL {
    if let Some(monitor) = fullscreen_monitor(window) {
        let out = &mut *(data.0 as *mut Vec<(HMONITOR, HWND)>);
        if !out.iter().any(|(m, _)| *m == monitor) {
            out.push((monitor, window));
        }
    }
    BOOL(1)
}

// Foreground checks remain immediate. Only background coverage needs a
// desktop-wide scan, after relevant events or as a safety net for a missed one.
pub fn invalidate() {
    LAST_SCAN.set(None);
}

pub unsafe fn refresh_if_due() {
    if LAST_SCAN.get().is_none_or(|t| t.elapsed().as_secs() >= 5) {
        refresh();
    }
}

pub unsafe fn refresh() {
    LAST_SCAN.set(Some(std::time::Instant::now()));
    let mut monitors = Vec::<(HMONITOR, HWND)>::new();
    let _ = EnumWindows(Some(collect), LPARAM(&mut monitors as *mut _ as isize));
    COVERED.with(|list| *list.borrow_mut() = monitors);
}

pub unsafe fn active(tray: HWND) -> bool {
    let monitor = MonitorFromWindow(tray, MONITOR_DEFAULTTONEAREST);
    let candidate = COVERED.with(|list| list.borrow().iter().find(|(m, _)| *m == monitor).copied());
    // A background window behind the shell must not suppress the bar.
    let foreground = GetForegroundWindow();
    fullscreen_monitor(foreground) == Some(monitor)
        || candidate.is_some_and(|(_, window)| {
            window != foreground
                && fullscreen_monitor(window) == Some(monitor)
                && is_above(window, tray)
        })
}
