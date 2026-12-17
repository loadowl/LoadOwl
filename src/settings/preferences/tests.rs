use super::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetFocus, IsWindowEnabled, VK_TAB};

unsafe fn click(id: usize) {
    assert!(
        IsWindowVisible(control(id)).as_bool(),
        "hidden control {id}"
    );
    assert!(
        IsWindowEnabled(control(id)).as_bool(),
        "disabled control {id}"
    );
    send(id, BM_CLICK, 0, 0);
}
unsafe fn pick(id: usize, n: usize) {
    assert!(IsWindowEnabled(control(id)).as_bool());
    assert_eq!(send(id, CB_SETCURSEL, n, 0), n as isize);
    SendMessageW(
        WINDOW.get(),
        WM_COMMAND,
        Some(WPARAM(id | ((CBN_SELCHANGE as usize) << 16))),
        Some(LPARAM(control(id).0 as isize)),
    );
}
unsafe fn index(id: usize) -> isize {
    send(id, CB_GETCURSEL, 0, 0)
}
unsafe fn text(id: usize) -> String {
    let mut buf = [0; 256];
    let n = GetWindowTextW(control(id), &mut buf);
    String::from_utf16_lossy(&buf[..n as usize])
}

// Runs inside overlay::tests::isolated_windows_session, on a private desktop
// with two stand-in taskbars and a disposable HKCU.
pub(in crate::settings) unsafe fn exercise(menu_change: impl Fn()) {
    pick(LANGUAGE, 2);
    assert!(i18n::lang() == i18n::Lang::Vi);
    assert_eq!(text(TITLE), "Cài đặt chung");
    click(NAV + 1);
    assert!(text(TITLE).contains("màn hình"));
    click(NAV);
    pick(LANGUAGE, 1);
    assert_eq!(text(TITLE), "General settings");
    click(ADVANCED);
    let _ = SetFocus(Some(control(ADVANCED)));
    for (from, to) in [(ADVANCED, CHECK + 3), (CHECK + 3, CHECK + 6)] {
        assert!(dialog(&MSG {
            hwnd: control(from),
            message: WM_KEYDOWN,
            wParam: WPARAM(VK_TAB.0 as usize),
            ..Default::default()
        }));
        assert_eq!(GetFocus(), control(to));
    }
    click(ADVANCED);
    exercise_network();
    assert_eq!(send(START, BM_GETCHECK, 0, 0), 1);
    let bounds = |id| {
        let mut r = RECT::default();
        GetWindowRect(control(id), &mut r).unwrap();
        r
    };
    assert_eq!(bounds(CHECK + 5).left, bounds(START).left);
    assert_eq!(bounds(LANGUAGE).left, bounds(START_NOTE).left);
    assert_eq!(bounds(LANGUAGE).left, bounds(NOTE + 5).left);
    assert_eq!(bounds(ADAPTER).left, bounds(LANGUAGE).left);
    assert!(bounds(CHECK + 5).bottom <= bounds(START).top);
    assert!(bounds(START).bottom <= bounds(LANGUAGE).top);
    assert!(!IsWindowVisible(control(USE_COPY)).as_bool());
    {
        use windows::Win32::System::Registry::*;
        let old = HSTRING::from(r#""C:\Previous LoadOwl\loadowl.exe""#);
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run"),
            w!("LoadOwl"),
            REG_SZ.0,
            Some(old.as_ptr().cast()),
            ((old.len() + 1) * 2) as u32,
        )
        .ok()
        .unwrap();
    }
    autostart::initialize();
    sync();
    assert!(autostart::other_copy());
    assert!(text(START_NOTE).contains("another copy"));
    click(USE_COPY);
    assert!(autostart::enabled() && !autostart::other_copy());
    assert!(!IsWindowVisible(control(USE_COPY)).as_bool());

    // This child has a private HKCU and a disposable LOCALAPPDATA. Model a
    // portable executable opened after a per-user setup has completed.
    {
        use windows::Win32::System::Registry::*;
        let profile = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap());
        assert_eq!(profile.parent(), Some(std::env::temp_dir().as_path()));
        assert!(!profile.exists());
        let folder = profile.join(r"Programs\LoadOwl");
        let exe = folder.join("loadowl.exe");
        let location = HSTRING::from(format!("{}\\", folder.display()));
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\LoadOwl_is1"),
            w!("InstallLocation"),
            REG_SZ.0,
            Some(location.as_ptr().cast()),
            ((location.len() + 1) * 2) as u32,
        )
        .ok()
        .unwrap();
        assert!(!autostart::installed(), "stale registration must not take over");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(&exe, b"test fixture").unwrap();
        autostart::initialize();
        sync();
        assert!(autostart::other_copy(), "launch must not silently change startup");
        assert_eq!(text(USE_COPY), "Repair startup");
        click(USE_COPY);
        assert!(!autostart::other_copy());
        assert!(!IsWindowVisible(control(USE_COPY)).as_bool());
        assert!(text(START_NOTE).contains("installed copy"));
        click(START);
        assert!(!autostart::enabled());
        click(START);
        assert!(autostart::enabled() && !autostart::other_copy());
        std::fs::remove_file(&exe).unwrap();
        std::fs::remove_dir(&folder).unwrap();
        std::fs::remove_dir(folder.parent().unwrap()).unwrap();
        std::fs::remove_dir(profile).unwrap();
        sync();
        assert!(autostart::other_copy());
        assert_eq!(text(USE_COPY), "Use this version");
        click(USE_COPY);
    }
    click(START);
    autostart::initialize();
    assert!(!autostart::enabled());
    click(START);
    assert!(autostart::enabled());
    click(NAV + 1);
    assert_eq!(page(), DISPLAYS);
    assert!(IsWindowVisible(control(PREVIEW)).as_bool());
    assert_eq!(send(SCREEN, CB_GETCOUNT, 0, 0), 2);
    assert_eq!(index(SCREEN), 0);
    assert!(IsWindowEnabled(control(VISIBLE)).as_bool());
    assert_eq!(index(MODE), 1);
    exercise_viewport();
    assert_eq!(index(SKIN), 0);
    assert_eq!(index(ACCENT), 1);
    assert_eq!(send(OPACITY, TBM_GETPOS, 0, 0), 75);
    if !crate::overlay::skin::system_contrast() {
        use windows::Win32::Graphics::Gdi::*;
        let mut r = RECT::default();
        GetClientRect(control(OPACITY), &mut r).unwrap();
        let dc = CreateCompatibleDC(None);
        let screen = GetDC(None);
        let bmp = CreateCompatibleBitmap(screen, r.right, r.bottom);
        ReleaseDC(None, screen);
        let old = SelectObject(dc, bmp.into());
        send(OPACITY, WM_PRINTCLIENT, dc.0 as usize, PRF_CLIENT as isize);
        let active = GetPixel(dc, r.right / 3, r.bottom / 2);
        let inactive = GetPixel(dc, r.right * 9 / 10, r.bottom / 2);
        SelectObject(dc, old);
        let _ = DeleteObject(bmp.into());
        let _ = DeleteDC(dc);
        assert_ne!(active, inactive, "Opacity track should be visible");
    }
    send(OPACITY, TBM_SETPOS, 1, 60);
    SendMessageW(
        WINDOW.get(),
        WM_HSCROLL,
        Some(WPARAM(TB_THUMBTRACK as usize)),
        Some(LPARAM(control(OPACITY).0 as isize)),
    );
    assert_eq!(text(OPACITY_VALUE), "60%");
    assert_eq!(Profile::load().opacity, 75);
    SendMessageW(
        WINDOW.get(),
        WM_HSCROLL,
        Some(WPARAM(TB_ENDTRACK as usize)),
        Some(LPARAM(control(OPACITY).0 as isize)),
    );
    assert_eq!(Profile::load().opacity, 60);
    pick(SKIN, 3);
    assert_eq!(text(OPACITY_VALUE), "100%");
    assert!(!IsWindowEnabled(control(OPACITY)).as_bool());
    assert!(!IsWindowEnabled(control(ACCENT)).as_bool());
    pick(SKIN, 0);
    assert_eq!(text(OPACITY_VALUE), "60%");
    assert!(IsWindowEnabled(control(OPACITY)).as_bool());
    click(SHOW_BARS);
    assert!(!Profile::load().bars);
    click(RESET);
    assert_eq!(Profile::load(), Profile::default());
    assert!(!IsWindowVisible(control(SCREEN)).as_bool());
    assert_eq!(index(LAYOUT), 0);
    assert_eq!(send(LAYOUT, CB_GETCOUNT, 0, 0), 4);
    assert_eq!(send(METRIC + 4, BM_GETCHECK, 0, 0), 0);
    assert_eq!(send(METRIC + 5, BM_GETCHECK, 0, 0), 1);
    for variant in [1, 2, 3, 0] {
        pick(LAYOUT, variant);
        assert_eq!(Profile::load().layout as usize, variant);
        assert_eq!(IsWindowEnabled(control(SPACING)).as_bool(), variant != 2);
        assert_eq!(index(SPACING), isize::from(variant == 2));
        assert_eq!(Profile::load().layout as usize, variant);
    }
    pick(MODE, 2);
    assert!(IsWindowVisible(control(SCREEN)).as_bool());
    assert_eq!(active(&displays::inventory()), vec![1, 2]);
    // Switch to another two-monitor setup without closing Settings.
    // Both initially show both taskbars, but only one uses custom mode.
    let switch = |id| {
        let now = std::time::Instant::now();
        displays::SCREENS.with_borrow_mut(|v| v[1].id = id);
        let screens = displays::inventory();
        displays::observe(&screens, now);
        refresh();
        assert!(!IsWindowEnabled(control(MODE)).as_bool());
        assert!(!IsWindowEnabled(control(VISIBLE)).as_bool());
        assert!(text(SETUP_NOTE).contains("Checking"));
        displays::observe(&screens, now + std::time::Duration::from_secs(2));
        overlay::sync().unwrap();
        refresh();
        assert!(IsWindowEnabled(control(MODE)).as_bool());
        assert!(IsWindowVisible(control(SETUP_NOTE)).as_bool());
        assert!(bounds(SETUP_NOTE).bottom <= bounds(PREVIEW).top);
    };
    switch(30);
    assert_eq!(index(MODE), 1);
    assert!(text(SETUP_NOTE).contains("New monitor setup"));
    assert!(!IsWindowVisible(control(SCREEN)).as_bool());
    assert_eq!(active(&displays::inventory()), vec![1, 30]);
    switch(2);
    assert_eq!(index(MODE), 2);
    assert!(text(SETUP_NOTE).contains("remembers"));
    assert!(IsWindowVisible(control(SCREEN)).as_bool());
    pick(SCREEN, 1);
    click(VISIBLE);
    assert_eq!(index(MODE), 2);
    assert_eq!(active(&displays::inventory()), vec![1]);
    pick(MODE, 1);
    assert_eq!(active(&displays::inventory()), vec![1, 2]);
    pick(MODE, 2);
    assert_eq!(active(&displays::inventory()), vec![1]);
    click(LIMITS);
    pick(POSITION, 1);
    pick(INSET, 2);
    pick(COLORS, 1);
    click(LIMITS);
    pick(SKIN, 1);
    pick(ACCENT, 3);
    pick(SPACING, 1);

    let p = Profile::load();
    assert!(p.left && p.compact);
    assert_eq!((p.inset, p.skin, p.accent, p.thresholds), (2, 1, 3, 1));
    click(VISIBLE);
    menu_change();
    assert_eq!(index(SKIN), 2);
    // A layout refresh must follow the stable identity across a reorder.
    displays::SCREENS.with_borrow_mut(|v| v.swap(0, 1));
    refresh();
    assert_eq!(index(SCREEN), 0);
    assert_eq!(index(SKIN), 2);
    displays::SCREENS.with_borrow_mut(|v| v.swap(0, 1));
    refresh();
    assert!(IsWindowVisible(control(METRIC)).as_bool());
    assert!(!IsWindowVisible(control(WARNING)).as_bool());
    click(LIMITS);
    assert_eq!(page(), DISPLAYS);
    assert!(IsWindowVisible(control(WARNING)).as_bool());
    assert!(!IsWindowVisible(control(PREVIEW)).as_bool());
    assert_eq!(index(SCREEN), 1);
    assert_eq!(text(WARNING), "60");
    assert_eq!(text(CRITICAL), "85");
    assert!(text(WARNING + 4).is_empty());
    label(WARNING, "88");
    click(NAV);
    click(NAV + 1);
    assert_eq!(text(WARNING), "88");
    pick(SCREEN, 0);
    assert_eq!(text(WARNING), "88");
    pick(SCREEN, 1);
    click(SAVE);
    assert_eq!(Profile::load().limits, Profile::default().limits);
    assert_eq!(GetFocus(), control(CRITICAL));
    assert!(text(STATUS).contains("CPU"));
    label(WARNING, "50");
    label(CRITICAL, "79");
    label(WARNING + 4, "36");
    label(CRITICAL + 4, "65");
    label(WARNING + 5, "60");
    label(CRITICAL + 5, "80");
    click(NAV + 2);
    click(CHECK + 2);
    click(NAV + 1);
    assert_eq!(text(WARNING + 5), "60");
    assert!(text(METRIC + 5).contains("°C"));
    click(LIMITS);
    assert!(text(METRIC + 5).contains("°F"));
    click(LIMITS);
    assert!(text(METRIC + 5).contains("°C"));
    assert_eq!(text(WARNING + 5), "60");
    assert_eq!(Profile::load().limits, Profile::default().limits);
    click(NAV + 2);
    click(CHECK + 2);
    click(NAV + 1);
    click(METRIC + 2);
    click(METRIC + 4);
    assert_eq!(text(WARNING), "50");
    assert_eq!(Profile::load().metrics, 63);
    let enter = MSG {
        hwnd: control(CRITICAL + 5),
        message: WM_KEYDOWN,
        wParam: WPARAM(13),
        ..Default::default()
    };
    assert!(dialog(&enter));
    let saved = Profile::load().limits;
    assert_eq!(
        saved[0],
        Limits {
            warning: 50,
            critical: 79
        }
    );
    assert_eq!(saved[4].level(36.), 1);
    assert_eq!(saved[5].level(80. * 9.), 2);
    assert_eq!(Profile::load().limits, saved);
    for i in 1..6 {
        click(METRIC + i);
    }
    assert!(!IsWindowEnabled(control(METRIC)).as_bool());
    assert_eq!(Profile::load().metrics, 1);

    crate::MONITOR.with_borrow_mut(|m| m.as_mut().unwrap().sensors.fixture());
    click(NAV + 2);
    assert_eq!(page(), SOURCES);
    assert_eq!(index(SOURCE), 0);
    assert!(send(SOURCE, CB_GETCOUNT, 0, 0) > 15);
    pick(SOURCE, 3);
    pick(SOURCE + 1, 1);
    let pins = crate::sensors::Hub::default();
    assert!(!pins.automatic(true) && !pins.automatic(false));
    crate::MONITOR.with_borrow_mut(|m| m.as_mut().unwrap().sensors.reset());
    refresh();
    assert!(index(SOURCE) > 0 && text(READING).contains("Unavailable"));
    pick(SOURCE, 0);
    pick(SOURCE + 1, 0);
    for (i, bit) in PROVIDERS.into_iter().enumerate() {
        click(PROVIDER + i);
        assert!(!provider(bit));
    }
    assert_eq!(send(SOURCE, CB_GETCOUNT, 0, 0), 1);
    assert_eq!(send(SOURCE + 1, CB_GETCOUNT, 0, 0), 1);
    for (i, bit) in PROVIDERS.into_iter().enumerate() {
        click(PROVIDER + i);
        assert!(provider(bit));
    }
    click(CHECK + 2);
    click(NAV + 1);
    assert_eq!(text(WARNING + 5), "140");
    assert_eq!(text(CRITICAL + 5), "176");
    label(WARNING + 5, "141");
    click(SAVE);
    assert_eq!(Profile::load().limits[5].warning, 545);
    click(NAV + 2);
    click(CHECK + 2);
    click(NAV + 1);
    click(SAVE);
    assert_eq!(Profile::load().limits[5].warning, 545);
    click(DEFAULTS);
    assert_eq!(Profile::load().limits, Profile::default().limits);
    assert_eq!(Profile::load().metrics, 1);
    click(LIMITS);
    click(RESET);
    assert_eq!(Profile::load(), Profile::default());
    pick(MODE, 0);
    assert_eq!(active(&displays::inventory()), vec![1]);
    click(NAV);
    click(CHECK);
    click(NAV + 2);
    assert!(!IsWindowEnabled(control(SOURCE)).as_bool());
    assert!(!IsWindowEnabled(control(PROVIDER)).as_bool());
    click(NAV);
    click(CHECK);
    pick(LANGUAGE, 0);
    assert_eq!(flags(), SENSORS);
}

// Exercise real Win32 scrollbar changes, focus navigation and the preview
// against this test's private taskbars, without changing the user's display.
unsafe fn exercise_viewport() {
    let h = WINDOW.get();
    let rect = |hwnd| {
        let mut r = RECT::default();
        GetWindowRect(hwnd, &mut r).unwrap();
        r
    };
    let original = rect(h);
    let resize = |hwnd, r: RECT| {
        SetWindowPos(
            hwnd,
            None,
            r.left,
            r.top,
            r.right - r.left,
            r.bottom - r.top,
            SWP_NOZORDER | SWP_NOACTIVATE,
        )
        .unwrap();
    };
    let next = |from, to| {
        let _ = SetFocus(Some(control(from)));
        assert!(dialog(&MSG {
            hwnd: control(from),
            message: WM_KEYDOWN,
            wParam: WPARAM(VK_TAB.0 as usize),
            ..Default::default()
        }));
        assert_eq!(GetFocus(), control(to));
    };
    next(MODE, METRIC);
    next(METRIC + 1, METRIC + 3);
    resize(
        h,
        RECT {
            right: original.left + scale(600),
            bottom: original.top + scale(408),
            ..original
        },
    );
    let style = WINDOW_STYLE(GetWindowLongW(h, GWL_STYLE) as u32);
    assert!(style.contains(WS_HSCROLL | WS_VSCROLL));
    next(LIMITS, RESET);
    let visible = || {
        let mut bounds = RECT::default();
        GetClientRect(h, &mut bounds).unwrap();
        let button = rect(control(RESET));
        let mut end = POINT {
            x: button.right,
            y: button.bottom,
        };
        let _ = windows::Win32::Graphics::Gdi::ScreenToClient(h, &mut end);
        end.x <= bounds.right && end.y <= bounds.bottom
    };
    assert!(visible());
    viewport::scroll_bar(WM_VSCROLL, WPARAM(SB_TOP.0 as usize));
    assert!(!visible());
    let skin = index(SKIN);
    assert!(dialog(&MSG {
        hwnd: control(SKIN),
        message: WM_MOUSEWHEEL,
        wParam: WPARAM(((-480i16) as u16 as usize) << 16),
        ..Default::default()
    }));
    assert_eq!(index(SKIN), skin);
    assert!(visible());
    viewport::top();
    resize(h, original);
    let tray = displays::inventory()[0].tray.unwrap();
    let before = rect(tray);
    let horizontal = rect(control(PREVIEW));
    assert!(horizontal.right - horizontal.left > horizontal.bottom - horizontal.top);
    resize(
        tray,
        RECT {
            right: before.left + scale(48),
            bottom: before.top + scale(700),
            ..before
        },
    );
    refresh();
    let side = rect(control(PREVIEW));
    assert!(side_preview());
    assert!(side.bottom - side.top > side.right - side.left);
    assert!(rect(control(RESET)).right < side.left);
    assert!(side.bottom <= rect(control(STATUS)).top);
    resize(tray, before);
    refresh();
    assert!(!side_preview());
    assert_eq!(rect(control(PREVIEW)), horizontal);
}

#[test]
fn limits_reject_invalid_pairs_and_handle_exact_boundaries() {
    let l = Limits {
        warning: 50,
        critical: 90,
    };
    assert!(l.valid(0));
    for (v, expected) in [(49.9, 0), (50., 1), (89.9, 1), (90., 2), (f64::NAN, 0)] {
        assert_eq!(l.level(v), expected);
    }
    assert!(!Limits {
        warning: 0,
        critical: 50
    }
    .valid(0));
    assert!(!Limits {
        warning: 60,
        critical: 60
    }
    .valid(1));
    assert!(!Limits {
        warning: 20,
        critical: 101
    }
    .valid(2));
    assert!(!Limits {
        warning: 20,
        critical: 10000
    }
    .valid(4));
    assert!(!Limits {
        warning: 20,
        critical: 1441
    }
    .valid(5));
    assert_eq!(Limits::default().level(1000.), 0);
}

unsafe fn exercise_network() {
    use crate::network::Network;
    let inactive = || crate::with_monitor(|m| m.network.inactive()) == Some(true);
    let fixture = || crate::MONITOR.with_borrow_mut(|m| m.as_mut().unwrap().network.fixture());
    assert_eq!(flags(), SENSORS | NETWORK);
    assert!(IsWindowVisible(control(ADAPTER)).as_bool());
    click(CHECK + 5);
    assert!(inactive());
    assert!(!enabled(NETWORK));
    assert!(!IsWindowVisible(control(ADAPTER)).as_bool());
    assert!(!IsWindowEnabled(control(ADAPTER)).as_bool());
    assert!(Network::saved().is_none());
    click(CHECK + 5);
    assert_eq!(load(), SENSORS | NETWORK);
    assert!(IsWindowVisible(control(ADAPTER)).as_bool());
    let (mut adapter, mut start) = (RECT::default(), RECT::default());
    GetWindowRect(control(ADAPTER), &mut adapter).unwrap();
    GetWindowRect(control(START), &mut start).unwrap();
    assert!(adapter.bottom <= start.top);
    assert!(IsWindowEnabled(control(ADAPTER)).as_bool());
    fixture();
    refresh();
    assert_eq!(index(ADAPTER), 0);
    assert_eq!(send(ADAPTER, CB_GETCOUNT, 0, 0), 4);
    assert!(text(NOTE + 5).contains("2.4 MB/s"));
    assert!(text(NOTE + 5).contains("386 KB/s"));
    pick(ADAPTER, 2);
    assert_eq!(Network::saved(), Some(12));
    assert!(text(NOTE + 5).contains("Ethernet"));
    assert_eq!(
        crate::with_monitor(|m| m.network.rate(true)),
        Some("–".to_string())
    );
    click(NAV + 1);
    assert_eq!(send(SPEEDS, BM_GETCHECK, 0, 0), 1);
    click(LIMITS);
    assert!(IsWindowVisible(control(DOWNLOAD)).as_bool());
    assert_eq!(send(UPLOAD, BM_GETCHECK, 0, 0), 1);
    click(UPLOAD);
    assert_eq!(Profile::load().directions, 1);
    assert_eq!(Profile::load().directions, 1);
    click(NAV);
    click(CHECK + 5);
    assert!(inactive());
    assert_eq!(Network::saved(), Some(12));
    click(NAV + 1);
    assert!(!IsWindowVisible(control(UPLOAD)).as_bool());
    assert_eq!(Profile::load().effective(), Profile::default().metrics);
    click(NAV);
    click(CHECK + 5);
    crate::MONITOR.with_borrow_mut(|m| m.as_mut().unwrap().network.reset());
    refresh();
    assert!(index(ADAPTER) > 0);
    assert!(text(NOTE + 5).contains("unavailable"));
    fixture();
    refresh();
    assert_eq!(index(ADAPTER), 2);
    pick(ADAPTER, 3);
    assert!(text(NOTE + 5).contains("Disconnected"));
    pick(ADAPTER, 0);
    assert!(Network::saved().is_none());
    click(NAV + 1);
    assert_eq!(send(UPLOAD, BM_GETCHECK, 0, 0), 0);
    click(UPLOAD);
    assert_eq!(Profile::load(), Profile::default());
    click(LIMITS);
    click(NAV);
    click(CHECK + 5);
    assert_eq!(load(), SENSORS);
    assert!(inactive());
}
