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
    assert_eq!(index(SKIN), 0);
    assert_eq!(index(ACCENT), 4);
    assert_eq!(index(LAYOUT), 0);
    assert_eq!(send(LAYOUT, CB_GETCOUNT, 0, 0), 4);
    assert_eq!(send(METRIC + 4, BM_GETCHECK, 0, 0), 0);
    assert_eq!(send(METRIC + 5, BM_GETCHECK, 0, 0), 1);
    for variant in [1, 2, 3, 0] {
        pick(LAYOUT, variant);
        assert_eq!(Profile::load(1).layout as usize, variant);
        assert_eq!(IsWindowEnabled(control(SPACING)).as_bool(), variant != 2);
        assert_eq!(index(SPACING), isize::from(variant == 2));
        assert_eq!(Profile::load(2), Profile::default());
    }
    let _ = SetFocus(Some(control(SCREEN)));
    let tab = MSG {
        hwnd: control(SCREEN),
        message: WM_KEYDOWN,
        wParam: WPARAM(VK_TAB.0 as usize),
        ..Default::default()
    };
    assert!(dialog(&tab));
    assert_eq!(GetFocus(), control(LIMITS));
    pick(MODE, 1);
    assert_eq!(active(&displays::inventory()), vec![1, 2]);
    pick(SCREEN, 1);
    click(VISIBLE);
    assert_eq!(index(MODE), 2);
    assert_eq!(active(&displays::inventory()), vec![1]);
    pick(POSITION, 1);
    pick(INSET, 2);
    pick(SKIN, 1);
    pick(ACCENT, 3);
    pick(SPACING, 1);
    pick(COLORS, 1);
    assert_eq!(Profile::load(1), Profile::default());
    let p = Profile::load(2);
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
    click(SAVE);
    assert_eq!(Profile::load(2).limits, Profile::default().limits);
    label(WARNING, "50");
    label(CRITICAL, "79");
    label(WARNING + 4, "36");
    label(CRITICAL + 4, "65");
    label(WARNING + 5, "60");
    label(CRITICAL + 5, "80");
    click(METRIC + 2);
    click(METRIC + 4);
    assert_eq!(text(WARNING), "50");
    assert_eq!(Profile::load(2).metrics, 63);
    let enter = MSG {
        hwnd: control(CRITICAL + 5),
        message: WM_KEYDOWN,
        wParam: WPARAM(13),
        ..Default::default()
    };
    assert!(dialog(&enter));
    let saved = Profile::load(2).limits;
    assert_eq!(
        saved[0],
        Limits {
            warning: 50,
            critical: 79
        }
    );
    assert_eq!(saved[4].level(36.), 1);
    assert_eq!(saved[5].level(80. * 9.), 2);
    assert_eq!(Profile::load(1), Profile::default());
    for i in 1..6 {
        click(METRIC + i);
    }
    assert!(!IsWindowEnabled(control(METRIC)).as_bool());
    assert_eq!(Profile::load(2).metrics, 1);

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
    assert_eq!(Profile::load(2).limits[5].warning, 545);
    click(NAV + 2);
    click(CHECK + 2);
    click(NAV + 1);
    click(SAVE);
    assert_eq!(Profile::load(2).limits[5].warning, 545);
    click(DEFAULTS);
    assert_eq!(Profile::load(2).limits, Profile::default().limits);
    assert_eq!(Profile::load(2).metrics, 1);
    click(LIMITS);
    click(RESET);
    assert_eq!(Profile::load(2), Profile::default());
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
    assert!(IsWindowVisible(control(DOWNLOAD)).as_bool());
    assert_eq!(send(UPLOAD, BM_GETCHECK, 0, 0), 1);
    click(UPLOAD);
    assert_eq!(Profile::load(1).directions, 1);
    assert_eq!(Profile::load(2).directions, 3);
    click(NAV);
    click(CHECK + 5);
    assert!(inactive());
    assert_eq!(Network::saved(), Some(12));
    click(NAV + 1);
    assert!(!IsWindowVisible(control(UPLOAD)).as_bool());
    assert_eq!(Profile::load(1).effective(), Profile::default().metrics);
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
    assert_eq!(Profile::load(1), Profile::default());
    click(NAV);
    click(CHECK + 5);
    assert_eq!(load(), SENSORS);
    assert!(inactive());
}
