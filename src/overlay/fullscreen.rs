//! Remember fullscreen coverage per monitor and window, even after focus
//! moves to another display.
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

struct MonitorScan {
    window_rect: RECT,
    out: Vec<HMONITOR>,
}

unsafe extern "system" fn scan_monitor(
    monitor: HMONITOR,
    _: HDC,
    _: *mut RECT,
    data: LPARAM,
) -> BOOL {
    let scan = &mut *(data.0 as *mut MonitorScan);
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if GetMonitorInfoW(monitor, &mut info).as_bool() && covers(scan.window_rect, info.rcMonitor) {
        scan.out.push(monitor);
    }
    BOOL(1)
}

unsafe fn fullscreen_monitors(window: HWND) -> Vec<HMONITOR> {
    if !IsWindowVisible(window).as_bool() || IsIconic(window).as_bool() {
        return Vec::new();
    }
    let flags = WINDOW_EX_STYLE(GetWindowLongW(window, GWL_EXSTYLE) as u32);
    if flags.contains(WS_EX_TOOLWINDOW) || flags.contains(WS_EX_TRANSPARENT) {
        return Vec::new();
    }
    // A maximized captioned window can extend beyond the monitor with auto-hide.
    if IsZoomed(window).as_bool()
        && WINDOW_STYLE(GetWindowLongW(window, GWL_STYLE) as u32).contains(WS_CAPTION)
    {
        return Vec::new();
    }
    let mut r = RECT::default();
    if GetWindowRect(window, &mut r).is_err() {
        return Vec::new();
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
        return Vec::new();
    }
    let mut cloaked = 0u32;
    let _ = DwmGetWindowAttribute(
        window,
        DWMWA_CLOAKED,
        &mut cloaked as *mut _ as _,
        size_of::<u32>() as u32,
    );
    if cloaked != 0 {
        return Vec::new();
    }
    let mut scan = MonitorScan {
        window_rect: r,
        out: Vec::new(),
    };
    let _ = EnumDisplayMonitors(None, None, Some(scan_monitor), LPARAM(&mut scan as *mut _ as isize));
    scan.out
}

unsafe fn covers_monitor(window: HWND, monitor: HMONITOR) -> bool {
    fullscreen_monitors(window).contains(&monitor)
}

unsafe extern "system" fn collect(window: HWND, data: LPARAM) -> BOOL {
    for monitor in fullscreen_monitors(window) {
        let out = &mut *(data.0 as *mut Vec<(HMONITOR, HWND)>);
        if !out.iter().any(|(m, w)| *m == monitor && *w == window) {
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
    // A background window behind the shell must not suppress the bar.
    let foreground = GetForegroundWindow();
    if covers_monitor(foreground, monitor) {
        return true;
    }
    COVERED.with(|list| {
        list.borrow().iter().any(|(m, window)| {
            *m == monitor
                && *window != foreground
                && covers_monitor(*window, monitor)
                && is_above(*window, tray)
        })
    })
}
