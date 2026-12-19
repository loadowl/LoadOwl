#![windows_subsystem = "windows"]

#[macro_use]
mod i18n;

mod autostart;
mod gdi;
mod icon;
mod apps;
mod settings;
mod features;
mod sensors;
mod metrics;
mod network;
mod overlay;
mod package;
mod popup;
mod recorder;

use std::cell::{Cell, RefCell};

use windows::core::{w, Result, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows::Win32::UI::WindowsAndMessaging::*;

use metrics::Monitor;

// The whole app runs on a single UI thread, so state lives in thread_locals.
thread_local! {
    static MONITOR: RefCell<Option<Monitor>> = const { RefCell::new(None) };
    pub static POPUP: Cell<HWND> = Cell::new(HWND::default());
    static REPOSITION: Cell<Option<bool>> = const { Cell::new(None) };
}

/// Read the metrics state. Returns None if already borrowed (never happens on the UI thread, but avoids a panic).
pub fn with_monitor<T>(f: impl FnOnce(&Monitor) -> T) -> Option<T> {
    MONITOR.with(|m| m.try_borrow().ok().and_then(|m| m.as_ref().map(f)))
}

/// One timer for the whole session, even while Explorer is rebuilding its taskbars.
pub fn tick() {
    MONITOR.with(|m| {
        if let Ok(mut m) = m.try_borrow_mut() {
            if let Some(m) = m.as_mut() {
                m.tick();
            }
        }
    });
    let alert = MONITOR.with(|m| {
        m.try_borrow_mut()
            .ok()
            .and_then(|mut m| m.as_mut().and_then(|m| m.recorder.take_alert()))
    });
    if let Some(alert) = alert {
        overlay::alerts::notify(&alert);
    }
    overlay::alerts::tick();
    // A taskbar can disappear between discovery and window creation. Retry next tick.
    let _ = overlay::sync();
    overlay::welcome::tick();
    popup::refresh();
    settings::refresh();
}

/// The taskbar reclaims the top of the z-order on foreground changes, and also on its own (e.g. when
/// Quick Settings closes). Top-level z-order changes raise EVENT_OBJECT_REORDER on the desktop
/// window, so react to those as well as to foreground changes.
unsafe extern "system" fn on_win_event(_: HWINEVENTHOOK, event: u32, hwnd: HWND, _: i32, _: i32, _: u32, _: u32) {
    let reorder_only = event != EVENT_SYSTEM_FOREGROUND;
    if reorder_only && hwnd != GetDesktopWindow() {
        return;
    }
    // Coalesce a burst of shell events, keeping the stronger foreground
    // request. Avoid walking every taskbar's z-order inside the event hook.
    if let Some(pending) = REPOSITION.get() {
        REPOSITION.set(Some(pending && reorder_only));
    } else if PostMessageW(Some(POPUP.get()), popup::WM_REPOSITION, WPARAM(0), LPARAM(0)).is_ok() {
        REPOSITION.set(Some(reorder_only));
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
    if settings::about::install::helper() { return; }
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

        let Some(_instance) =
            single_instance(w!("Local\\LoadOwl.SingleInstance")).map_err(|e| ("instance lock", e))?
        else {
            return Ok(());
        };
        overlay::welcome::initialize();
        i18n::init();

        let mut monitor = Monitor::new();
        monitor.tick();
        MONITOR.with(|m| *m.borrow_mut() = Some(monitor));

        let hinst: HINSTANCE = GetModuleHandleW(None).map_err(|e| ("module lookup", e))?.into();
        POPUP.set(popup::create(hinst).map_err(|e| ("detail window", e))?);
        use windows::Win32::UI::Input::KeyboardAndMouse::{
            RegisterHotKey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT,
        };
        let _ =
            RegisterHotKey(Some(POPUP.get()), 1, MOD_ALT | MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT, b'L' as u32);
        overlay::sync().map_err(|e| ("taskbar overlay", e))?;
        autostart::initialize();

        let hooks = [EVENT_SYSTEM_FOREGROUND, EVENT_OBJECT_REORDER]
            .map(|e| SetWinEventHook(e, e, None, Some(on_win_event), 0, 0, WINEVENT_OUTOFCONTEXT));

        let mut probe = std::env::args_os().nth(1).is_some_and(|arg| arg == "--loadowl-health");
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            if overlay::menu_key(&msg) || settings::dialog(&msg) { continue; }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
            if probe && msg.hwnd == POPUP.get() && msg.message == WM_TIMER && msg.wParam.0 == popup::TIMER_TICK {
                probe = false;
                settings::about::install::signal_ready();
            }
        }
        for h in hooks {
            let _ = UnhookWinEvent(h);
        }
    }
    Ok(())
}
