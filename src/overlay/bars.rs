//! One UI-thread window per selected Explorer taskbar. Never borrow the window
//! list across Win32 calls, which can dispatch a nested WM_DESTROY or paint.
use super::*;
use std::cell::RefCell;

#[derive(Clone, Copy)]
pub(super) struct Bar {
    pub hwnd: HWND,
    pub tray: HWND,
    pub detached: bool,
    pub id: u64,
    pub profile: Profile,
    pub paint_compact: bool,
    pub paint_metrics: u32,
}

thread_local! {
    static BARS: RefCell<Vec<Bar>> = const { RefCell::new(Vec::new()) };
}

pub(super) fn current() -> Vec<Bar> {
    BARS.with(|bars| bars.borrow().clone())
}

pub(super) fn find(hwnd: HWND) -> Option<Bar> {
    BARS.with(|bars| bars.borrow().iter().find(|b| b.hwnd == hwnd).copied())
}

pub(super) fn forget(hwnd: HWND) {
    BARS.with(|bars| bars.borrow_mut().retain(|bar| bar.hwnd != hwnd));
    popup::detach(hwnd);
}

pub(super) unsafe fn taskbars(all: bool) -> Vec<HWND> {
    let mut trays: Vec<_> = FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null())
        .into_iter()
        .collect();
    if all {
        let mut previous = None;
        while let Ok(tray) =
            FindWindowExW(None, previous, w!("Shell_SecondaryTrayWnd"), PCWSTR::null())
        {
            // Explorer may be reordering windows during a display change.
            if trays.contains(&tray) {
                break;
            }
            trays.push(tray);
            previous = Some(tray);
        }
    }
    trays
}

pub(super) fn set_layout(hwnd: HWND, compact: bool, metrics: u32) {
    BARS.with(|bars| {
        if let Some(bar) = bars.borrow_mut().iter_mut().find(|b| b.hwnd == hwnd) {
            bar.paint_compact = compact;
            bar.paint_metrics = metrics;
        }
    });
}

pub(super) fn set_profile(hwnd: HWND, profile: Profile) {
    BARS.with(|bars| {
        if let Some(bar) = bars.borrow_mut().iter_mut().find(|b| b.hwnd == hwnd) {
            bar.profile = profile;
        }
    });
}

pub(super) unsafe fn reconcile(displays: &[displays::Display]) -> Result<()> {
    for bar in current() {
        if !displays
            .iter()
            .any(|d| d.tray == Some(bar.tray) && d.id == bar.id)
            || needs_owner(bar)
        {
            let _ = DestroyWindow(bar.hwnd);
        }
    }
    let mut failure = None;
    for display in displays {
        let Some(tray) = display.tray else { continue };
        if BARS.with(|bars| bars.borrow().iter().any(|bar| bar.tray == tray)) {
            continue;
        }
        match create(tray, display.id) {
            Ok(bar) => BARS.with(|bars| bars.borrow_mut().push(bar)),
            Err(err) => failure = Some(err),
        }
    }
    let bars = current();
    if let Some(err) = failure {
        if bars.is_empty() {
            return Err(err);
        }
    }
    for bar in bars {
        update_position(bar.hwnd);
        let _ = InvalidateRect(Some(bar.hwnd), None, false);
    }
    Ok(())
}
