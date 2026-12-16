use super::*;
use crate::{Monitor, MONITOR, POPUP};
use std::process::Command;
use std::time::{Duration, Instant};
use windows::Win32::System::StationsAndDesktops::*;

// RegOverridePredefKey is process-wide. Run the shell test in its own process
// so parallel tests cannot see this disposable HKCU or the test UI thread.
#[test]
fn isolated_windows_session() {
    const CHILD: &str = "LOADOWL_ISOLATED_CHILD";
    if std::env::var_os(CHILD).is_none() {
        let status = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "overlay::tests::isolated_windows_session",
                "--nocapture",
            ])
            .env(CHILD, "1")
            .status()
            .unwrap();
        assert!(status.success(), "isolated Windows test failed");
        return;
    }

    unsafe {
        let profile = TestProfile::new();
        // Never switch the interactive desktop or send input to other windows.
        let name = HSTRING::from(format!("LoadOwlTest-{}", std::process::id()));
        let desktop = CreateDesktopW(
            &name,
            PCWSTR::null(),
            None,
            DESKTOP_CONTROL_FLAGS(0),
            DESKTOP_CREATEWINDOW.0
                | DESKTOP_CREATEMENU.0
                | DESKTOP_READOBJECTS.0
                | DESKTOP_WRITEOBJECTS.0,
            None,
        )
        .unwrap();
        SetThreadDesktop(desktop).unwrap();
        exercise_session();
        drop(profile);
        // The child exits here, releasing its desktop and UI thread.
    }
}

struct TestProfile {
    name: HSTRING,
    key: HKEY,
}

impl TestProfile {
    unsafe fn new() -> Self {
        let name = HSTRING::from(format!("Software\\LoadOwlTest-{}", std::process::id()));
        let mut key = HKEY::default();
        let mut disposition = REG_CREATE_KEY_DISPOSITION::default();
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            &name,
            None,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_ALL_ACCESS,
            None,
            &mut key,
            Some(&mut disposition),
        )
        .ok()
        .unwrap();
        assert_eq!(
            disposition, REG_CREATED_NEW_KEY,
            "refusing to use an existing key"
        );
        let profile = Self { name, key };
        RegOverridePredefKey(HKEY_CURRENT_USER, Some(key))
            .ok()
            .unwrap();
        profile
    }
}

impl Drop for TestProfile {
    fn drop(&mut self) {
        unsafe {
            RegOverridePredefKey(HKEY_CURRENT_USER, None).ok().unwrap();
            RegCloseKey(self.key).ok().unwrap();
            RegDeleteTreeW(HKEY_CURRENT_USER, &self.name).ok().unwrap();
        }
    }
}

// Minimal Explorer stand-ins on the private desktop. No user taskbar is touched.
unsafe fn fake_tray(instance: HINSTANCE, class: PCWSTR) -> HWND {
    unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        DefWindowProcW(hwnd, msg, wp, lp)
    }
    let wc = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        lpfnWndProc: Some(proc),
        hInstance: instance,
        lpszClassName: class,
        ..Default::default()
    };
    RegisterClassExW(&wc);
    CreateWindowExW(
        WS_EX_TOOLWINDOW,
        class,
        PCWSTR::null(),
        WS_POPUP,
        0,
        0,
        1920,
        48,
        None,
        None,
        Some(instance),
        None,
    )
    .unwrap()
}

unsafe fn exercise_session() {
    let mutex = HSTRING::from(format!("Local\\LoadOwl.Test.{}", std::process::id()));
    let first = crate::single_instance(PCWSTR(mutex.as_ptr()))
        .unwrap()
        .unwrap();
    assert!(crate::single_instance(PCWSTR(mutex.as_ptr()))
        .unwrap()
        .is_none());

    const ORIGINAL: PCWSTR = w!("Software\\TaskbarMonitor");
    const RUN: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    let sentinel = 5u32;
    for (key, value) in [(ORIGINAL, SHOWN_VALUE), (RUN, w!("TaskbarMonitor"))] {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            key,
            value,
            REG_DWORD.0,
            Some(&sentinel as *const _ as _),
            4,
        )
        .ok()
        .unwrap();
    }
    assert_eq!(load_shown(), DEFAULT_SHOWN);
    assert!(!autostart::enabled());
    i18n::init();
    let mut monitor = Monitor::new();
    monitor.tick();
    MONITOR.with(|m| *m.borrow_mut() = Some(monitor));

    let instance = GetModuleHandleW(None).unwrap().into();
    let panel = popup::create(instance).unwrap();
    POPUP.set(panel);
    let primary = fake_tray(instance, w!("Shell_TrayWnd"));
    let secondary = fake_tray(instance, w!("Shell_SecondaryTrayWnd"));
    sync().unwrap();
    let bars = bars::current();
    assert_eq!(bars.len(), 1);
    assert_eq!(bars[0].tray, primary);
    let bar = bars[0].hwnd;
    assert!(!IsWindowVisible(panel).as_bool());

    let menu = build_menu().unwrap();
    assert_eq!(GetMenuItemCount(Some(menu)), 9);
    assert_eq!(GetMenuItemID(menu, 8), ID_EXIT as u32);
    DestroyMenu(menu).unwrap();

    handle_command(bar, ID_AUTOSTART);
    assert!(autostart::enabled());
    let mut command = [0u16; 1024];
    let mut bytes = size_of_val(&command) as u32;
    RegGetValueW(
        HKEY_CURRENT_USER,
        RUN,
        w!("LoadOwl"),
        RRF_RT_REG_SZ,
        None,
        Some(command.as_mut_ptr().cast()),
        Some(&mut bytes),
    )
    .ok()
    .unwrap();
    let command = String::from_utf16(&command[..bytes as usize / 2 - 1]).unwrap();
    assert_eq!(
        command,
        format!("\"{}\"", std::env::current_exe().unwrap().display())
    );
    handle_command(bar, ID_AUTOSTART);
    assert!(!autostart::enabled());
    assert_eq!(
        RegGetValueW(
            HKEY_CURRENT_USER,
            RUN,
            w!("LoadOwl"),
            RRF_RT_ANY,
            None,
            None,
            None,
        ),
        ERROR_FILE_NOT_FOUND
    );

    handle_command(bar, ID_SHOW + 2);
    assert_eq!(load_shown(), 0b1111);
    handle_command(bar, ID_POS_LEFT);
    assert_eq!(read_dword(SETTINGS_KEY, POSITION_VALUE), Some(1));
    handle_command(bar, ID_POS_RIGHT);
    assert_eq!(read_dword(SETTINGS_KEY, POSITION_VALUE), Some(0));
    for (cmd, expected) in [
        (ID_LANG_VI, Choice::Vi),
        (ID_LANG_EN, Choice::En),
        (ID_LANG_AUTO, Choice::Auto),
    ] {
        handle_command(bar, cmd);
        assert!(i18n::choice() == expected);
    }
    assert_eq!(read_dword(ORIGINAL, SHOWN_VALUE), Some(sentinel));
    assert_eq!(read_dword(RUN, w!("TaskbarMonitor")), Some(sentinel));

    handle_command(bar, ID_ALL);
    assert_eq!(read_dword(SETTINGS_KEY, ALL_VALUE), Some(1));
    let pair = bars::current();
    assert_eq!(pair.len(), 2);
    assert_eq!(pair[0].hwnd, bar);
    assert_eq!(pair[1].tray, secondary);
    let other = pair[1].hwnd;
    let samples = || crate::with_monitor(|m| m.cpu_hist.len()).unwrap();
    let before = samples();
    for hwnd in [bar, other] {
        SendMessageW(hwnd, WM_TIMER, Some(WPARAM(popup::TIMER_TICK)), None);
    }
    assert_eq!(
        samples(),
        before,
        "overlays must never sample independently"
    );
    SendMessageW(panel, WM_TIMER, Some(WPARAM(popup::TIMER_TICK)), None);
    assert_eq!(samples(), before + 1);
    assert_eq!(bars::current().len(), 2);
    assert_eq!(bars::current()[1].hwnd, other);

    popup::toggle(bar);
    popup::toggle(other);
    assert!(
        IsWindowVisible(panel).as_bool(),
        "the popup follows a different bar"
    );
    DestroyWindow(secondary).unwrap();
    sync().unwrap();
    assert!(!IsWindowVisible(panel).as_bool());
    assert!(!IsWindow(Some(other)).as_bool());
    assert_eq!(bars::current().len(), 1);
    let secondary = fake_tray(instance, w!("Shell_SecondaryTrayWnd"));
    sync().unwrap();
    assert_eq!(bars::current().len(), 2);
    handle_command(bar, ID_PRIMARY);
    assert_eq!(read_dword(SETTINGS_KEY, ALL_VALUE), Some(0));
    assert_eq!(bars::current().len(), 1);
    assert_eq!(bars::current()[0].hwnd, bar);

    let benchmark = std::env::var_os("LOADOWL_MEASURE_UI").is_some();
    let mut timings = Vec::new();
    let mut ticks = Vec::new();
    for _ in 0..if benchmark { 30 } else { 1 } {
        let start = Instant::now();
        popup::toggle(bar);
        assert!(IsWindowVisible(panel).as_bool());
        assert!(UpdateWindow(panel).as_bool());
        timings.push(start.elapsed().as_micros());
        popup::close();
        assert!(!IsWindowVisible(panel).as_bool());
        if benchmark {
            // Respect the normal click debounce and pump the shared timer.
            pump_for(Duration::from_millis(300), &mut ticks);
        }
    }
    if benchmark {
        timings.sort_unstable();
        println!(
            "30 opens through synchronous paint, median {:.2} ms, p95 {:.2} ms",
            (timings[14] + timings[15]) as f64 / 2000.0,
            timings[28] as f64 / 1000.0
        );
        assert!(ticks.len() >= 2, "no recurring shared timer");
        println!(
            "Shared tick intervals (ms): {:?}",
            ticks
                .windows(2)
                .map(|pair| (pair[1] - pair[0]).as_millis())
                .collect::<Vec<_>>()
        );
    }

    // Simulate a shell restart. Sampling continues with zero bars and
    // the shared popup survives a close request.
    SendMessageW(panel, WM_CLOSE, None, None);
    assert!(IsWindow(Some(panel)).as_bool());
    DestroyWindow(primary).unwrap();
    DestroyWindow(secondary).unwrap();
    let before = samples();
    SendMessageW(panel, WM_TIMER, Some(WPARAM(popup::TIMER_TICK)), None);
    assert!(bars::current().is_empty());
    assert_eq!(samples(), before + 1);
    let primary = fake_tray(instance, w!("Shell_TrayWnd"));
    let secondary = fake_tray(instance, w!("Shell_SecondaryTrayWnd"));
    sync().unwrap();
    let restored = bars::current();
    assert_eq!(restored.len(), 1);
    handle_command(restored[0].hwnd, ID_ALL);
    assert_eq!(bars::current().len(), 2);
    handle_command(restored[0].hwnd, ID_EXIT);
    assert!(bars::current().is_empty());
    DestroyWindow(primary).unwrap();
    DestroyWindow(secondary).unwrap();
    assert!(!IsWindow(Some(restored[0].hwnd)).as_bool());
    let mut msg = MSG::default();
    // PostQuitMessage generates WM_QUIT after the pending queue drains.
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        assert!(Instant::now() < deadline, "Exit did not post WM_QUIT");
        if PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
            if msg.message == WM_QUIT {
                break;
            }
            DispatchMessageW(&msg);
        } else {
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    DestroyWindow(panel).unwrap();
    CloseHandle(first).unwrap();
    let next = crate::single_instance(PCWSTR(mutex.as_ptr()))
        .unwrap()
        .unwrap();
    CloseHandle(next).unwrap();
}

unsafe fn pump_for(duration: Duration, ticks: &mut Vec<Instant>) {
    let start = Instant::now();
    let mut msg = MSG::default();
    while start.elapsed() < duration {
        if PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
            if msg.hwnd == POPUP.get()
                && msg.message == WM_TIMER
                && msg.wParam.0 == popup::TIMER_TICK
            {
                ticks.push(Instant::now());
            }
            DispatchMessageW(&msg);
        } else {
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

#[test]
fn placement_respects_negative_coordinates_dpi_and_hidden_taskbars() {
    let screen = RECT {
        left: -1920,
        top: -120,
        right: 0,
        bottom: 960,
    };
    for scale in [1.0, 1.5, 2.0] {
        let tray = RECT {
            top: screen.bottom - px(48.0, scale),
            ..screen
        };
        let width = px(285.0, scale);
        let right = -px(120.0, scale);
        let rect = placement(tray, screen, scale, width, false, false, right).unwrap();
        assert_eq!(rect.0 + rect.2, right - px(8.0, scale));
        assert_eq!(rect.1, tray.top + px(6.0, scale));
        let left = placement(tray, screen, scale, width, true, true, right).unwrap();
        assert_eq!(left.0, tray.left + px(220.0, scale));
        assert!(placement(tray, screen, scale, 2000, true, true, right).is_none());
        let hidden = RECT {
            top: screen.bottom - 1,
            bottom: screen.bottom + 50,
            ..tray
        };
        assert!(placement(hidden, screen, scale, width, false, false, right).is_none());
    }
}

#[test]
#[ignore = "briefly displays overlays on the current desktop, run alone"]
fn connected_taskbars() {
    use windows::Win32::UI::HiDpi::{
        SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
    };
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _lock = crate::single_instance(w!("Local\\LoadOwl.SingleInstance"))
            .unwrap()
            .expect("Exit LoadOwl first");
        let _profile = TestProfile::new();
        let mut monitor = Monitor::new();
        monitor.tick();
        MONITOR.with(|m| *m.borrow_mut() = Some(monitor));
        let panel = popup::create(GetModuleHandleW(None).unwrap().into()).unwrap();
        POPUP.set(panel);
        ALL.set(true);
        let trays = bars::taskbars(true);
        println!(
            "{} displays, {} Explorer taskbars",
            GetSystemMetrics(SM_CMONITORS),
            trays.len()
        );
        assert!(!trays.is_empty());
        sync().unwrap();
        let mut ticks = vec![];
        pump_for(Duration::from_millis(3200), &mut ticks);
        assert!(ticks.len() >= 2);
        let samples = crate::with_monitor(|m| m.cpu_hist.len()).unwrap();
        println!(
            "{} timer ticks, {} samples after initialization",
            ticks.len(),
            samples - 1
        );
        assert_eq!(samples, ticks.len() + 1);
        assert_eq!(bars::current().len(), trays.len());
        for tray in trays {
            let bar = bars::current()
                .into_iter()
                .find(|b| b.tray == tray)
                .unwrap();
            let visible = IsWindowVisible(bar.hwnd).as_bool();
            let mut rect = RECT::default();
            GetWindowRect(bar.hwnd, &mut rect).unwrap();
            println!(
                "{} DPI, visible={visible}, bounds={rect:?}",
                GetDpiForWindow(tray)
            );
            assert_eq!(visible, target_rect(tray).is_some());
            if visible {
                assert_eq!(
                    MonitorFromWindow(bar.hwnd, MONITOR_DEFAULTTONULL),
                    MonitorFromWindow(tray, MONITOR_DEFAULTTONULL)
                );
                assert_eq!(GetDpiForWindow(bar.hwnd), GetDpiForWindow(tray));
            }
        }
        quit();
        DestroyWindow(panel).unwrap();
    }
}
