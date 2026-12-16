#![windows_subsystem = "windows"]

#[macro_use]
mod i18n;

mod autostart;
mod gdi;
mod metrics;
mod overlay;
mod package;
mod popup;

use std::cell::{Cell, RefCell};

use windows::core::{w, Result, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::InvalidateRect;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows::Win32::UI::WindowsAndMessaging::*;

use metrics::Monitor;

// The whole app runs on a single UI thread, so state lives in thread_locals.
thread_local! {
    static MONITOR: RefCell<Option<Monitor>> = const { RefCell::new(None) };
    pub static OVERLAY: Cell<HWND> = Cell::new(HWND::default());
    pub static POPUP: Cell<HWND> = Cell::new(HWND::default());
}

/// Read the metrics state. Returns None if already borrowed (never happens on the UI thread, but avoids a panic).
pub fn with_monitor<T>(f: impl FnOnce(&Monitor) -> T) -> Option<T> {
    MONITOR.with(|m| m.try_borrow().ok().and_then(|m| m.as_ref().map(f)))
}

/// Every second: sample, reposition the bar, repaint.
pub fn tick() {
    MONITOR.with(|m| {
        if let Ok(mut m) = m.try_borrow_mut() {
            if let Some(m) = m.as_mut() {
                m.tick();
            }
        }
    });
    let ov = OVERLAY.get();
    overlay::update_position(ov);
    unsafe {
        let _ = InvalidateRect(Some(ov), None, false);
    }
    popup::refresh();
    overlay::ensure_lifted(ov);
}

/// The taskbar reclaims the top of the z-order on foreground changes, and also on its own (e.g. when
/// Quick Settings closes). Top-level z-order changes raise EVENT_OBJECT_REORDER on the desktop
/// window, so react to those as well as to foreground changes.
unsafe extern "system" fn on_win_event(_: HWINEVENTHOOK, event: u32, hwnd: HWND, _: i32, _: i32, _: u32, _: u32) {
    if event == EVENT_SYSTEM_FOREGROUND {
        overlay::update_position(OVERLAY.get());
    } else if hwnd == GetDesktopWindow() {
        overlay::on_reorder(OVERLAY.get());
    }
}

/// Keep the mutex open for the lifetime of the process.
unsafe fn single_instance(name: PCWSTR) -> Result<Option<HANDLE>> {
    let h = CreateMutexW(None, true, name)?;
    if GetLastError() == ERROR_ALREADY_EXISTS {
        let _ = CloseHandle(h);
        return Ok(None);
    }
    Ok(Some(h))
}

fn main() {
    if let Err((stage, error)) = run() {
        // GUI launches usually have no console. Preserve the HRESULT for the
        // caller without creating logs or displaying a blocking dialog.
        eprintln!("LoadOwl startup failed during {stage}: {error}");
        std::process::exit(error.code().0);
    }
}

fn run() -> std::result::Result<(), (&'static str, windows::core::Error)> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);

        let Some(_instance) = single_instance(w!("Local\\LoadOwl.SingleInstance"))
            .map_err(|e| ("instance lock", e))? else {
            return Ok(());
        };
        i18n::init();

        let mut monitor = Monitor::new();
        monitor.tick();
        MONITOR.with(|m| *m.borrow_mut() = Some(monitor));

        let hinst: HINSTANCE = GetModuleHandleW(None).map_err(|e| ("module lookup", e))?.into();
        POPUP.set(popup::create(hinst).map_err(|e| ("detail window", e))?);
        OVERLAY.set(overlay::create(hinst).map_err(|e| ("taskbar overlay", e))?);
        overlay::update_position(OVERLAY.get());

        let hooks = [EVENT_SYSTEM_FOREGROUND, EVENT_OBJECT_REORDER]
            .map(|e| SetWinEventHook(e, e, None, Some(on_win_event), 0, 0, WINEVENT_OUTOFCONTEXT));

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            if msg.hwnd.is_invalid() && msg.message == overlay::WM_APP_RECREATE {
                // The bar went away with Explorer, or was dropped to be owned by the taskbar again
                match overlay::create(hinst) {
                    Ok(h) => {
                        OVERLAY.set(h);
                        overlay::update_position(h);
                    }
                    Err(_) => break,
                }
                continue;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        for h in hooks {
            let _ = UnhookWinEvent(h);
        }
    }
    Ok(())
}
