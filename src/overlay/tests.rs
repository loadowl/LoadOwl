use super::*;
use crate::{autostart,i18n::{self,Choice},Monitor, MONITOR, POPUP};
use std::process::Command;
use std::time::{Duration, Instant};
use windows::Win32::System::StationsAndDesktops::*;
use windows::Win32::UI::Controls::{
    TASKDIALOG_NOTIFICATIONS, TDM_CLICK_BUTTON, TDN_BUTTON_CLICKED, TDN_CREATED,
};

thread_local! {
    static EXIT_REPLY: Cell<(u32, usize)> = const { Cell::new((WM_CLOSE, 0)) };
    static EXIT_ANSWER: Cell<Option<usize>> = const { Cell::new(None) };
}

// Exercise the actual modal dialog on the private desktop without sending
// input to the user's desktop. Only the explicit Exit button should quit.
pub(super) unsafe extern "system" fn answer_exit_prompt(
    hwnd: HWND,
    event: TASKDIALOG_NOTIFICATIONS,
    wp: WPARAM,
    _: LPARAM,
    _: isize,
) -> windows::core::HRESULT {
    if event == TDN_CREATED {
        let (msg, key) = EXIT_REPLY.get();
        let _ = PostMessageW(Some(hwnd), msg, WPARAM(key), LPARAM(0));
    } else if event == TDN_BUTTON_CLICKED {
        EXIT_ANSWER.set(Some(wp.0));
    }
    S_OK
}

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
            .env("LOCALAPPDATA", std::env::temp_dir().join(format!("LoadOwlProfile-{}", std::process::id())))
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
        exercise_setups();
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
    // Keep the fake Start area and notification boundary on the same screen,
    // even on the hosted runner. Exercise a narrow taskbar locally too.
    let width = GetSystemMetrics(SM_CXSCREEN).min(1024);
    let tray = CreateWindowExW(
        WS_EX_TOOLWINDOW,
        class,
        PCWSTR::null(),
        WS_POPUP,
        0,
        0,
        width,
        48,
        None,
        None,
        Some(instance),
        None,
    )
    .unwrap();
    // A real notification area avoids the conservative 384 DIP fallback.
    let notify = w!("TrayNotifyWnd");
    RegisterClassExW(&WNDCLASSEXW { lpszClassName: notify, ..wc });
    CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        notify,
        PCWSTR::null(),
        WS_CHILD | WS_VISIBLE,
        width - 96,
        0,
        96,
        48,
        Some(tray),
        None,
        Some(instance),
        None,
    )
    .unwrap();
    tray
}

// Run only after HKCU has been redirected to the disposable test key.
fn exercise_setups() {
    use displays::{current_mode, observe, selected, ALL, CUSTOM, PRIMARY};
    let screen = |id| displays::Display {
        id, number: id as u32, primary: id == 10, monitor: HMONITOR::default(),
        bounds: RECT::default(), tray: Some(HWND::default()),
    };
    let office = [screen(10), screen(11), screen(12)];
    let home = [screen(10), screen(13)];
    let laptop = &home[..1];
    let visible = |screens: &[displays::Display]| {
        selected(screens).into_iter().map(|d| d.id).collect::<Vec<_>>()
    };
    let now = Instant::now();
    let after = |ms| now + Duration::from_millis(ms);
    let profile = Profile::load();
    displays::restart();
    write_setting(SETTINGS_KEY, ALL_VALUE, CUSTOM);
    for d in office {
        write_setting(PCWSTR(displays::key(d.id).as_ptr()), w!("Visible"), u32::from(d.id == 12));
    }
    // A waking dock initially exposes only some of the old setup. The
    // old selection must survive the transient partial match.
    write_setting(PCWSTR(displays::key(10).as_ptr()), w!("Visible"), 1);
    observe(laptop, now);
    assert!(displays::settling());
    observe(&office[..2], after(500));
    assert!(displays::settling());
    observe(&office, after(1500));
    assert!(displays::settling());
    observe(&office, after(3500));
    assert_eq!(visible(&office), [10, 12]);
    displays::toggle(&office, 10);
    assert_eq!(current_mode(), CUSTOM);
    for mode in [ALL, PRIMARY] {
        displays::mode(mode);
        displays::restart();
        observe(&office, now);
        assert_eq!(current_mode(), mode);
        displays::restore_custom(&office);
        assert_eq!(visible(&office), [12]);
    }

    let mut missing = office;
    missing[2].tray = None;
    assert_eq!(visible(&missing), [10]);
    assert!(displays::chosen(&missing).is_empty());
    displays::toggle(&missing, 11);
    assert_eq!(visible(&office), [11, 12]);
    displays::toggle(&office, 11);
    assert_eq!(visible(&office), [12]);

    // A missing tray, changing primary, DPI or screen numbers leave the key alone.
    let mut reordered = [office[2], office[0], office[1]];
    reordered[0].number = 1;
    reordered[0].primary = true;
    reordered[1].primary = false;
    reordered[1].bounds.right = 1280;
    observe(&reordered, now);
    assert!(displays::ready(&reordered));
    assert_eq!(visible(&reordered), [12]);
    reordered[0].tray = None;
    observe(&reordered, now);
    assert_eq!(visible(&reordered), [10]);
    assert_eq!(visible(&office), [12]);

    observe(laptop, now);
    observe(laptop, after(1999));
    assert!(displays::settling());
    displays::mode(ALL);
    assert_eq!(current_mode(), CUSTOM);
    assert_eq!(visible(laptop), [10]);
    observe(&office, after(2000));
    assert!(displays::ready(&office));
    assert_eq!(visible(&office), [12]);
    observe(&[], after(2100));
    assert!(!displays::ready(&[]));
    observe(laptop, after(2200));
    observe(&home, after(3000));
    observe(&home, after(4200));
    assert!(displays::settling());
    observe(&home, after(5000));
    assert_eq!(current_mode(), ALL);
    assert_eq!(visible(&home), [10, 13]);
    displays::toggle(&home, 13);
    assert_eq!(visible(&home), [10]);
    observe(laptop, after(6000));
    observe(laptop, after(8000));
    assert_eq!(current_mode(), ALL);
    assert_eq!(visible(laptop), [10]);
    displays::mode(PRIMARY);
    observe(&office, after(9000));
    observe(&office, after(11000));
    assert_eq!(visible(&office), [12]);
    displays::restart();
    observe(&home, now);
    assert_eq!(current_mode(), CUSTOM);
    assert_eq!(visible(&home), [10]);
    displays::restart();
    observe(laptop, now);
    assert_eq!(current_mode(), PRIMARY);
    assert_eq!(read_dword(SETTINGS_KEY, ALL_VALUE), Some(CUSTOM));
    assert_eq!(Profile::load(), profile);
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
    welcome::initialize();
    assert_eq!(crate::features::flags(), crate::features::SENSORS | crate::features::NETWORK);
    autostart::initialize();
    assert!(autostart::enabled());
    i18n::init();
    let mut monitor = Monitor::new();
    monitor.tick();
    MONITOR.with(|m| *m.borrow_mut() = Some(monitor));

    let instance = GetModuleHandleW(None).unwrap().into();
    let panel = popup::create(instance).unwrap();
    POPUP.set(panel);
    let primary = fake_tray(instance, w!("Shell_TrayWnd"));
    let secondary = fake_tray(instance, w!("Shell_SecondaryTrayWnd"));
    // Two independent screen identities on the same private desktop.
    let fixture = |id| displays::Display {
        id,
        number: id as u32,
        monitor: MonitorFromWindow(primary, MONITOR_DEFAULTTONEAREST),
        primary: id == 1,
        bounds: RECT {
            right: 1920,
            bottom: 1080,
            ..Default::default()
        },
        tray: None,
    };
    displays::SCREENS.with(|list| *list.borrow_mut() = vec![fixture(1), fixture(2)]);
    sync().unwrap();
    let bars = bars::current();
    assert_eq!(displays::current_mode(),displays::ALL);
    assert_eq!(bars.len(), 2);
    assert_eq!(bars[0].tray, primary);
    assert_eq!(bars[1].tray, secondary);
    for fresh in &bars {
        assert_eq!(fresh.profile,Profile::default());
        assert_eq!(fresh.profile.metrics,0b10_1011);
        assert_eq!(fresh.profile.layout,displays::WidgetLayout::Balanced);
        assert_eq!((fresh.profile.skin,fresh.profile.accent),(0,1));
    }
    let bar = bars[0].hwnd;
    welcome::exercise(primary, bar);
    crate::icon::verify(bar);
    crate::icon::verify(panel);
    assert!(!IsWindowVisible(panel).as_bool());
    if std::env::var_os("LOADOWL_MEASURE_IDLE").is_some() {
        measure_idle();
        // Timing assertions below examine history length before it reaches capacity.
        MONITOR.with_borrow_mut(|m| m.as_mut().unwrap().cpu_hist.clear());
    }

    let mut mi = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    assert!(GetMonitorInfoW(
        MonitorFromWindow(primary, MONITOR_DEFAULTTONEAREST),
        &mut mi
    )
    .as_bool());
    let r = mi.rcMonitor;
    let full = CreateWindowExW(
        WS_EX_TOPMOST,
        w!("STATIC"),
        PCWSTR::null(),
        WS_VISIBLE | WS_POPUP,
        r.left,
        r.top,
        r.right - r.left,
        r.bottom - r.top,
        None,
        None,
        Some(instance),
        None,
    )
    .unwrap();
    fullscreen::refresh();
    assert!(fullscreen::active(primary));
    DestroyWindow(full).unwrap();
    fullscreen::refresh();
    assert!(!fullscreen::active(primary));

    // Before D the record contained no limits. Keep earlier choices even
    // when one of the new fields is absent or malformed.
    let legacy = displays::key(3);
    let path = PCWSTR(legacy.as_ptr());
    write_setting(path, w!("WidgetLayout"), 99);
    write_setting(path, w!("Skin"), 0);
    write_setting(path, w!("Accent"), 3);
    write_setting(path, SHOWN_VALUE, 9);
    write_setting(path, w!("CpuLimits"), 90 | (30 << 16));
    let legacy=Profile::read(path);
    assert_eq!(legacy,Profile{skin:0,accent:3,metrics:9,..Profile::default()});
    assert!(legacy.shown(6) && legacy.shown(7));
    context_menu(bar,false);
    let flyout=MENU.get();
    assert!(IsWindowVisible(flyout).as_bool());
    let click=|id:usize| {
        let b=GetDlgItem(Some(flyout),id as i32).unwrap();
        SendMessageW(b,BM_CLICK,None,None);
        assert!(IsWindowVisible(flyout).as_bool());
    };
    click(NETWORK);
    assert!(!crate::features::enabled(crate::features::NETWORK));
    click(NETWORK);
    assert!(crate::features::enabled(crate::features::NETWORK));
    click(ID_SHOW+2);
    assert!(bars::current().iter().all(|b| b.profile.shown(2)));
    click(ID_SHOW+2);
    click(BARS);
    assert!(bars::current().iter().all(|b|!b.profile.bars));
    click(BARS);
    click(ID_SHOW+5);
    assert!(bars::current().iter().all(|b|!b.profile.shown(5)));
    click(ID_SHOW+5);
    SendMessageW(flyout, WM_CLOSE,None,None);
    assert!(MENU.get().is_invalid());
    popup::exercise_actions(bar, false);
    crate::settings::exercise(|| {
        let second = bars::current().into_iter().find(|b| b.id == 2).unwrap();
        assert!(second.profile.compact);
        assert_eq!(second.profile.inset, 2);
        displays::commit(Profile{skin:2,..second.profile}).unwrap();
        crate::settings::preferences_changed();
        assert!(bars::current().iter().all(|b|b.profile.skin==2));
    });

    assert!(autostart::set(true));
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
    assert!(autostart::set(false));
    autostart::initialize();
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
    handle_command(bar, ID_SHOW + 4);
    assert_eq!(Profile::load().metrics, 0b11_1111);
    for expected in [Choice::Vi, Choice::En, Choice::Auto] {
        i18n::set_choice(expected);
        assert!(i18n::choice() == expected);
    }
    assert_eq!(read_dword(ORIGINAL, SHOWN_VALUE), Some(sentinel));
    assert_eq!(read_dword(RUN, w!("TaskbarMonitor")), Some(sentinel));

    displays::mode(displays::ALL);
    sync().unwrap();
    assert_eq!(displays::saved_mode(), Some(1));
    let pair = bars::current();
    assert_eq!(pair.len(), 2);
    assert_eq!(pair[0].hwnd, bar);
    assert_eq!(pair[1].tray, secondary);
    let other = pair[1].hwnd;
    // Every widget uses the same metrics and styling. Visibility is independent.
    for cmd in [ID_SHOW, ID_SHOW+3] {handle_command(other,cmd);}
    let custom = Profile {
        metrics: 0b11_0110,
        left: true,
        inset: 2,
        skin: 2,
        compact: true,
        accent: 3,
        thresholds: 1,
        ..Profile::default()
    };
    assert_eq!(Profile::load().metrics,custom.metrics);
    for skin in 0..=skin::MIDNIGHT_NAVY {
        for i in 0..4 {
            let saved = Profile {skin,layout:displays::WidgetLayout::from_index(i),..custom};
            displays::commit(saved).unwrap();
            assert_eq!(Profile::load(),saved);
            assert!(bars::current().iter().all(|b|b.profile==saved));
        }
    }
    displays::commit(custom).unwrap();
    let screens = displays::inventory();
    displays::toggle(&screens, 1);
    sync().unwrap();
    assert_eq!(bars::current().len(), 1);
    assert_eq!(bars::current()[0].hwnd, other);
    displays::toggle(&screens, 2); // Last selected display is protected.
    assert_eq!(displays::selected(&screens)[0].id, 2);
    let mut unplugged = screens.clone();
    unplugged[1].tray = None;
    assert_eq!(displays::selected(&unplugged)[0].id, 1);
    bars::reconcile(&displays::selected(&unplugged)).unwrap();
    assert_eq!(bars::current()[0].id, 1);
    assert_eq!(displays::selected(&screens)[0].id, 2);
    bars::reconcile(&displays::selected(&screens)).unwrap();
    assert_eq!(bars::current()[0].profile, custom);
    let mut swapped = screens.clone();
    swapped[0].primary = false;
    swapped[1].primary = true;
    swapped[0].tray = Some(secondary);
    swapped[1].tray = Some(primary);
    swapped[0].number = 2;
    swapped[1].number = 1;
    swapped.swap(0, 1);
    assert_eq!(displays::selected(&swapped)[0].id, 2);
    displays::mode(displays::PRIMARY);
    bars::reconcile(&displays::selected(&swapped)).unwrap();
    assert_eq!(bars::current()[0].id, 2);
    assert_eq!(bars::current()[0].tray, primary);
    assert_eq!(bars::current()[0].profile, custom);
    sync().unwrap();
    assert_eq!(bars::current()[0].id, 1);
    let bar = bars::current()[0].hwnd;
    displays::mode(displays::ALL);
    sync().unwrap();
    let other = bars::current()[1].hwnd;
    assert_eq!(bars::find(other).unwrap().profile, custom);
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
    assert_eq!(bars::current()[1].profile, custom);
    displays::mode(displays::PRIMARY);
    sync().unwrap();
    assert_eq!(displays::saved_mode(), Some(0));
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

    // Exercise keyboard panel dismissal, then verify the timer survives Alt+F4.
    popup::detach(bar);
    SendMessageW(bar, WM_LBUTTONUP, None, None);
    assert!(IsWindowVisible(panel).as_bool());
    SendMessageW(panel, WM_KEYDOWN, Some(WPARAM(27)), None);
    assert!(!IsWindowVisible(panel).as_bool());
    let original = bars::find(bar).unwrap().profile;
    for skin in [0, 1, 2, 3, skin::MIDNIGHT_NAVY] {
        bars::set_profile(bar, Profile { skin, ..original });
        crate::popup::exercise_sensors(bar);
    }
    bars::set_profile(bar, original);
    // Exercise the native popup menu's mnemonic on this test desktop only.
    i18n::set_choice(Choice::En);
    popup::detach(bar);
    SendMessageW(panel, WM_HOTKEY, Some(WPARAM(1)), None);
    assert!(menu_key(&MSG {hwnd:MENU.get(), message:WM_KEYDOWN,wParam:WPARAM(b'V' as usize),..Default::default()}));
    assert!(
        IsWindowVisible(panel).as_bool(),
        "keyboard menu did not open details"
    );
    SendMessageW(panel, WM_KEYDOWN, Some(WPARAM(27)), None);
    assert!(!IsWindowVisible(panel).as_bool());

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
    displays::mode(displays::ALL);
    sync().unwrap();
    assert_eq!(bars::current().len(), 2);
    let bar = restored[0].hwnd;
    use windows::Win32::UI::Input::KeyboardAndMouse::{VK_ESCAPE, VK_RETURN};
    for reply in [
        (WM_CLOSE, 0),
        (WM_KEYDOWN, VK_ESCAPE.0 as usize),
        (TDM_CLICK_BUTTON.0 as u32, IDCANCEL.0 as usize),
    ] {
        EXIT_REPLY.set(reply);
        context_menu(bar, true);
        let exit = GetDlgItem(Some(MENU.get()), ID_EXIT as i32).unwrap();
        SendMessageW(exit, BM_CLICK, None, None);
        assert_eq!(EXIT_ANSWER.take(), Some(IDCANCEL.0 as usize));
        assert!(MENU.get().is_invalid());
        assert_eq!(bars::current().len(), 2);
    }
    // Enter must activate the safe default even with an explicit language override.
    i18n::set_choice(Choice::Vi);
    EXIT_REPLY.set((WM_KEYDOWN, VK_RETURN.0 as usize));
    popup::exercise_actions(bar, true);
    assert_eq!(EXIT_ANSWER.take(), Some(IDCANCEL.0 as usize));
    assert_eq!(bars::current().len(), 2);
    let before = samples();
    SendMessageW(panel, WM_TIMER, Some(WPARAM(popup::TIMER_TICK)), None);
    assert_eq!(samples(), before + 1);
    EXIT_REPLY.set((TDM_CLICK_BUTTON.0 as u32, ID_EXIT));
    context_menu(bar, true);
    SendMessageW(MENU.get(), WM_COMMAND, Some(WPARAM(ID_EXIT)), None);
    assert_eq!(EXIT_ANSWER.take(), Some(ID_EXIT));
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
    for scale in [1.0, 1.25, 1.5, 2.0, 2.25] {
        let tray = RECT {
            top: screen.bottom - px(48.0, scale),
            ..screen
        };
        let width = px(285.0, scale);
        let right = -px(120.0, scale);
        let rect = placement(tray, screen, scale, width, false, false, right).unwrap();
        assert_eq!(rect.0 + rect.2, right - px(8.0, scale));
        for height in [24., 32., 40., 48., 64.] {
            let h = px(height, scale);
            for top in [screen.top, screen.bottom - h] {
                let area = RECT { top, bottom: top + h, ..tray };
                let (_, y, _, size) = placement(area, screen, scale, width, false, false, right).unwrap();
                let gaps = (y - top, area.bottom - y - size);
                assert!(gaps.0 >= px(1., scale) && (gaps.0 - gaps.1).abs() <= 1);
                if height == 48. {
                    assert!((gaps.0 - px(5., scale)).abs() <= 1);
                    assert_eq!(size, px(38., scale));
                }
            }
        }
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
        let screens = displays::inventory();
        let ids: Vec<_> = screens.iter().map(|s| s.id).collect();
        let unique: std::collections::HashSet<_> = ids.iter().copied().collect();
        assert_eq!(unique.len(), screens.len());
        Profile{metrics:9,skin:1,inset:1,accent:2,thresholds:1,..Profile::default()}.save();
        SendMessageW(
            panel,
            WM_POWERBROADCAST,
            Some(WPARAM(PBT_APMRESUMEAUTOMATIC as usize)),
            None,
        );
        assert!(displays::SCREENS.with(|list| list.borrow().is_empty()));
        assert_eq!(displays::inventory().len(), screens.len());
        SendMessageW(panel, WM_DISPLAYCHANGE, None, None);
        let after = displays::inventory();
        assert_eq!(ids, after.iter().map(|s| s.id).collect::<Vec<_>>());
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
            "{} timer ticks, {} samples since resume",
            ticks.len(),
            samples
        );
        assert_eq!(samples, ticks.len());
        assert_eq!(bars::current().len(), trays.len());
        for tray in trays {
            let bar = bars::current()
                .into_iter()
                .find(|b| b.tray == tray)
                .unwrap();
            assert_eq!(bar.profile, Profile::load());
            assert_eq!(
                screens.iter().find(|s| s.id == bar.id).unwrap().tray,
                Some(tray)
            );
            let visible = IsWindowVisible(bar.hwnd).as_bool();
            let mut rect = RECT::default();
            GetWindowRect(bar.hwnd, &mut rect).unwrap();
            println!(
                "{} DPI, visible={visible}, fullscreen={}, fits={}, bounds={rect:?}",
                GetDpiForWindow(tray),
                fullscreen::active(tray),
                target_rect(tray, bar.profile).is_some()
            );
            if fullscreen::active(tray) {
                assert!(!visible);
            } else if target_rect(tray, bar.profile).is_some() {
                assert!(visible);
            }
            if visible {
                assert_eq!(
                    MonitorFromWindow(bar.hwnd, MONITOR_DEFAULTTONULL),
                    MonitorFromWindow(tray, MONITOR_DEFAULTTONULL)
                );
                assert_eq!(GetDpiForWindow(bar.hwnd), GetDpiForWindow(tray));
            }
        }
        if screens.iter().filter(|s| s.tray.is_some()).count() > 1 {
            let primary = screens.iter().find(|s| s.primary).unwrap();
            displays::toggle(&screens, primary.id);
            sync().unwrap();
            assert!(bars::current().iter().all(|b| b.id != primary.id));
            displays::toggle(&screens, primary.id);
            sync().unwrap();
            assert_eq!(
                bars::current().len(),
                screens.iter().filter(|s| s.tray.is_some()).count()
            );
        }
        quit();
        DestroyWindow(panel).unwrap();
    }
}

#[test]
fn placement_and_fullscreen_follow_the_selected_screen() {
    for scale in [1.0, 1.5, 2.0] {
        let w = px(1600.0, scale);
        let h = px(900.0, scale);
        let primary = RECT {
            left: 0,
            top: 0,
            right: w,
            bottom: h,
        };
        let external = RECT {
            left: -w,
            right: 0,
            ..primary
        };
        assert!(fullscreen::covers(external, external));
        assert!(!fullscreen::covers(external, primary));
        assert!(!fullscreen::covers(
            RECT {
                bottom: h - 1,
                ..external
            },
            external
        ));
        let tray = RECT {
            top: h - px(48., scale),
            ..external
        };
        let right = -px(160., scale);
        let width = px(250., scale);
        let x = placement(tray, external, scale, width, false, false, right).unwrap();
        let mut slot = Slot {
            tray,
            scale,
            centered: true,
            right,
            buttons: None,
        };
        let shifted = slot.inset(x, false, 2).unwrap();
        assert_eq!(shifted.0, x.0 - px(32., scale));
        slot.buttons = Some(RECT {
            left: -w / 2,
            right: x.0 - 1,
            ..tray
        });
        assert!(slot.inset(x, false, 0).is_some());
        assert!(slot.inset(x, false, 2).is_none());
        slot.centered = false;
        let left = placement(tray, external, scale, width, true, false, right).unwrap();
        assert!(slot.inset(left, true, 0).is_none());
        assert!(slot.inset(x, false, 0).is_some());
    }
}

/// Optional on the disposable desktop. Measure the release test host before
/// opening Settings or activity so the result includes only default collectors.
unsafe fn measure_idle() {
    use windows::Win32::System::{
        ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX},
        Threading::{GetActiveProcessorCount, GetCurrentProcess, GetProcessTimes},
    };
    let process = GetCurrentProcess();
    let cpu = || {
        let [mut created, mut ended, mut kernel, mut user] = [FILETIME::default(); 4];
        GetProcessTimes(process, &mut created, &mut ended, &mut kernel, &mut user).unwrap();
        let ticks = |t: FILETIME| ((t.dwHighDateTime as u64) << 32) | t.dwLowDateTime as u64;
        ticks(kernel) + ticks(user)
    };
    let mut msg = MSG::default();
    let mut tick = || loop {
        assert!(GetMessageW(&mut msg, None, 0, 0).as_bool());
        DispatchMessageW(&msg);
        if msg.message == WM_TIMER && msg.wParam.0 == popup::TIMER_TICK {
            return;
        }
    };
    for _ in 0..5 {
        tick();
    }
    let start = Instant::now();
    let base = cpu();
    let mut peak = 0;
    for _ in 0..60 {
        tick();
        let mut mem = PROCESS_MEMORY_COUNTERS_EX::default();
        assert!(K32GetProcessMemoryInfo(
            process,
            (&mut mem as *mut PROCESS_MEMORY_COUNTERS_EX).cast(),
            size_of_val(&mem) as u32
        )
        .as_bool());
        peak = peak.max(mem.PrivateUsage);
    }
    let elapsed = start.elapsed().as_secs_f64();
    let load =
        (cpu() - base) as f64 / (elapsed * 100_000. * GetActiveProcessorCount(u16::MAX) as f64);
    println!(
        "Private desktop, {elapsed:.1} s, {load:.4}% CPU, {:.2} MiB peak private",
        peak as f64 / 1048576.
    );
}

#[test]
#[ignore = "read-only layout check on the connected monitors"]
fn connected_layouts() {
    use windows::Win32::UI::HiDpi::{
        SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
    };
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        crate::features::network_for_layout();
        let displays = displays::inventory();
        assert!(!displays.is_empty());
        for display in displays {
            let Some(tray) = display.tray else { continue };
            let dpi = GetDpiForWindow(tray);
            let scale = dpi as f32 / 96.;
            let mut info = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            assert!(GetMonitorInfoW(display.monitor, &mut info).as_bool());
            let work = info.rcWork;
            let mut monitor = Monitor::new();
            monitor.tick();
            monitor.sensors.fixture();
            monitor.network.fixture();
            let (width, summary, expanded) = popup::measure_sensors(&monitor, scale);
            let default = Profile::default();
            if vertical_taskbar(tray) {
                // Leave time for the asynchronous Explorer button query.
                let until = Instant::now() + Duration::from_secs(2);
                while target_rect(tray, Profile { metrics: 1, directions: 0, ..default }).is_none()
                    && Instant::now() < until
                {
                    std::thread::sleep(Duration::from_millis(50));
                }
            }
            println!(
                "Network-enabled widget fits, standard {} compact {}",
                target_rect(tray, default).is_some(),
                target_rect(
                    tray,
                    Profile {
                        compact: true,
                        ..default
                    }
                )
                .is_some()
            );
            println!("{dpi} DPI, work area {}×{}, summary {width}×{summary}, expanded {width}×{expanded}",work.right-work.left,work.bottom-work.top);
            assert!(width > 0 && summary > 0 && expanded > 0);
            assert!(
                width <= work.right - work.left && summary.max(expanded) <= work.bottom - work.top
            );
        }
    }
}

#[test]
fn network_slots_fit_variable_units_at_all_scales() {
    crate::features::network_for_layout();
    let mut p = Profile::default();
    for scale in [1., 1.25, 1.5, 2., 2.25] {
        for compact in [false,true] {
            p.compact = compact;
            let both = layout(scale,p).width;
            let down = layout(scale,Profile { directions:1, ..p }).width;
            let up = layout(scale,Profile { directions:2, ..p }).width;
            let off = layout(scale,Profile { directions:0, ..p }).width;
            assert_eq!(both,down);
            assert_eq!(down,up);
            assert!(off < both);
        }
    }
    assert!(p.shown(6) && p.shown(7));
    p.metrics = 0;
    assert!(p.toggle_metric(6));
    assert!(!p.toggle_metric(7));
    assert_eq!(p.effective(), 128);
}
