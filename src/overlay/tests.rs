use super::*;
use crate::{Monitor, MONITOR, OVERLAY, POPUP};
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
    let bar = create(instance).unwrap();
    OVERLAY.set(bar);
    assert!(!IsWindowVisible(panel).as_bool());

    let menu = build_menu().unwrap();
    assert_eq!(GetMenuItemCount(Some(menu)), 8);
    assert_eq!(GetMenuItemID(menu, 7), ID_EXIT as u32);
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

    let benchmark = std::env::var_os("LOADOWL_MEASURE_UI").is_some();
    let mut timings = Vec::new();
    let mut ticks = Vec::new();
    for _ in 0..if benchmark { 30 } else { 1 } {
        let start = Instant::now();
        popup::toggle();
        assert!(IsWindowVisible(panel).as_bool());
        assert!(UpdateWindow(panel).as_bool());
        timings.push(start.elapsed().as_micros());
        popup::close();
        assert!(!IsWindowVisible(panel).as_bool());
        if benchmark {
            // Respect the normal click debounce and pump the real overlay timer.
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
        assert!(ticks.len() >= 2, "no recurring overlay timer");
        println!(
            "Overlay tick intervals (ms): {:?}",
            ticks
                .windows(2)
                .map(|pair| (pair[1] - pair[0]).as_millis())
                .collect::<Vec<_>>()
        );
    }

    handle_command(bar, ID_EXIT);
    assert!(!IsWindow(Some(bar)).as_bool());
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
            if msg.hwnd == OVERLAY.get() && msg.message == WM_TIMER && msg.wParam.0 == TIMER_TICK {
                ticks.push(Instant::now());
            }
            DispatchMessageW(&msg);
        } else {
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}
