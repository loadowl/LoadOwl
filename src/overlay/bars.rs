//! One UI-thread window per selected Explorer taskbar. Never borrow the window
//! list across Win32 calls, which can dispatch a nested WM_DESTROY or paint.
use super::*;
use std::cell::RefCell;
use std::time::{Duration, Instant};
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};

#[derive(Clone, Copy)]
pub(super) struct Bar {
    pub hwnd: HWND,
    pub tray: HWND,
    pub detached: bool,
    pub id: u64,
    pub profile: Profile,
    pub paint_compact: bool,
    pub paint_metrics: u32,
    pub geometry: Geometry,
}

impl Bar {
    pub(super) fn fitted(self) -> Profile {
        Profile {
            compact: self.paint_compact,
            metrics: self.paint_metrics & BASE_MASK,
            directions: self.paint_metrics >> 6,
            ..self.profile
        }
    }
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
    widget::invalidate();
    for bar in bars {
        update_position(bar.hwnd);
        if IsWindowVisible(bar.hwnd).as_bool() {
            let _ = InvalidateRect(Some(bar.hwnd), None, false);
        }
    }
    Ok(())
}

// Watch only the Explorer thread that owns this tray. Shell children can
// finish moving after the tray window itself reports its new position.
#[derive(Clone, Copy, Default)]
pub(super) struct Geometry {
    hook: HWINEVENTHOOK,
    pending: bool,
    rect: Option<RECT>,
    until: Option<Instant>,
}

impl Geometry {
    pub unsafe fn watch(tray: HWND) -> Self {
        let thread = GetWindowThreadProcessId(tray, None);
        let mut state = Self::default();
        if thread != 0 {
            state.hook = SetWinEventHook(
                EVENT_OBJECT_LOCATIONCHANGE,
                EVENT_OBJECT_LOCATIONCHANGE,
                None,
                Some(location_changed),
                0,
                thread,
                WINEVENT_OUTOFCONTEXT,
            );
        }
        state
    }

    pub unsafe fn stop(self) {
        if !self.hook.is_invalid() {
            let _ = UnhookWinEvent(self.hook);
        }
    }

    // Delay showing an overlay across an edge change while Explorer rotates
    // the notification area. Ordinary resizes still follow the tray immediately.
    fn ready(&mut self, rect: RECT, now: Instant) -> bool {
        if let Some(old) = self.rect.replace(rect) {
            let was_side = vertical::is_side(old);
            let moved = if was_side {
                old.right <= rect.left || old.left >= rect.right
            } else {
                old.bottom <= rect.top || old.top >= rect.bottom
            };
            if was_side != vertical::is_side(rect) || moved || (self.until.is_some() && old != rect)
            {
                self.until = Some(now + Duration::from_millis(250));
            }
        }
        if self.until.is_some_and(|t| now < t) {
            return false;
        }
        self.until = None;
        true
    }
}

pub(super) unsafe fn settled(bar: Bar) -> bool {
    let mut rect = RECT::default();
    if GetWindowRect(bar.tray, &mut rect).is_err() {
        return false;
    }
    BARS.with_borrow_mut(|bars| {
        bars.iter_mut()
            .find(|b| b.hwnd == bar.hwnd)
            .is_some_and(|b| b.geometry.ready(rect, Instant::now()))
    })
}

unsafe extern "system" fn location_changed(
    hook: HWINEVENTHOOK,
    _: u32,
    hwnd: HWND,
    object: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    if object != 0 || hwnd.is_invalid() {
        return;
    }
    // Explorer sends many child-location events during one layout pass.
    let bar = BARS.with_borrow(|bars| {
        bars.iter()
            .find(|b| b.geometry.hook == hook && !b.geometry.pending)
            .copied()
    });
    let Some(b) = bar else {
        return;
    };
    if (hwnd == b.tray || GetParent(hwnd).ok() == Some(b.tray))
        && PostMessageW(Some(b.hwnd), WM_APP_TRAY_MOVED, WPARAM(0), LPARAM(0)).is_ok()
    {
        set_pending(b.hwnd, true);
    }
}

pub(super) fn set_pending(hwnd: HWND, pending: bool) {
    BARS.with_borrow_mut(|bars| {
        if let Some(bar) = bars.iter_mut().find(|b| b.hwnd == hwnd) {
            bar.geometry.pending = pending;
        }
    });
}

#[test]
fn edge_changes_wait_for_explorer_but_resizes_are_immediate() {
    let mut g = Geometry::default();
    let t = Instant::now();
    let side = RECT {
        left: 0,
        top: 0,
        right: 48,
        bottom: 1080,
    };
    let bottom = RECT {
        left: 0,
        top: 1032,
        right: 1920,
        bottom: 1080,
    };
    assert!(g.ready(side, t));
    assert!(g.ready(RECT { right: 64, ..side }, t));
    assert!(!g.ready(bottom, t));
    assert!(!g.ready(bottom, t + Duration::from_millis(200)));
    assert!(g.ready(bottom, t + Duration::from_millis(300)));
    assert!(!g.ready(
        RECT {
            top: 0,
            bottom: 48,
            ..bottom
        },
        t + Duration::from_millis(400)
    ));
}
