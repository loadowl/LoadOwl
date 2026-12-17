//! Lightweight flyout. Native buttons expose names, checked state and keyboard
//! focus to Windows. Keep the menu open while changing several readings.
use super::*;
use crate::{autostart, features};
use windows::Win32::UI::{Controls::*, Input::KeyboardAndMouse::*};

pub(super) const ID_SETTINGS: usize = 202;
const ID_DETAILS: usize = 201;
pub(super) const BARS: usize = 203;
const START: usize = 204;
pub(super) const NETWORK: usize = ID_SHOW + 6;
const ROWS: [usize; 12] = [
    ID_DETAILS,
    ID_SETTINGS,
    ID_SHOW,
    ID_SHOW + 1,
    ID_SHOW + 3,
    ID_SHOW + 2,
    ID_SHOW + 4,
    ID_SHOW + 5,
    NETWORK,
    BARS,
    START,
    ID_EXIT,
];
thread_local! {
    pub(super) static MENU: Cell<HWND> = Cell::new(HWND::default());
    static ANCHOR: Cell<HWND> = Cell::new(HWND::default());
    static KEYBOARD: Cell<bool> = const { Cell::new(false) };
}

fn label(id: usize) -> &'static str {
    match id {
        ID_DETAILS => tr!("Dashboard", "Bảng điều khiển"),
        ID_SETTINGS => tr!("Settings…", "Cài đặt…"),
        BARS => tr!("Show load bars", "Hiện thanh tải"),
        START => tr!("Start with Windows", "Khởi động cùng Windows"),
        NETWORK => tr!("Network speeds", "Tốc độ mạng"),
        ID_EXIT => tr!("Exit LoadOwl", "Thoát LoadOwl"),
        _ => match id - ID_SHOW {
            4 => tr!("Power", "Công suất"),
            5 => tr!("Temperature", "Nhiệt độ"),
            i => LABELS[i],
        },
    }
}

pub(super) unsafe fn apply(hwnd: HWND, p: Profile) {
    bars::set_profile(hwnd, p);
    update_position(hwnd);
    let _ = InvalidateRect(Some(hwnd), None, false);
    let _ = UpdateWindow(hwnd);
}

pub(crate) unsafe fn toggle_reading(
    mut p: Profile,
    index: usize,
) -> std::result::Result<(), &'static str> {
    let flag = match index {
        4 => features::POWER,
        5 => features::TEMPERATURE,
        6 => features::NETWORK,
        _ => 0,
    };
    let mask = if index == 6 { NETWORK_MASK } else { 1 << index };
    let on = p.effective() & mask != 0;
    if on && p.effective() & !mask == 0 {
        return Err(tr!("Keep at least one reading.", "Giữ ít nhất một chỉ số."));
    }
    let change_feature = flag != 0 && (!features::enabled(flag) || (index == 6 && on));
    if change_feature && !features::toggle(flag) {
        return Err(tr!(
            "Could not save this feature.",
            "Không thể lưu tính năng."
        ));
    }
    if index == 6 {
        // Keep the preferred directions when disabling the collector.
        if !on && p.directions == 0 {
            p.directions = 3;
        }
    } else if on {
        p.metrics &= !mask;
    } else {
        p.metrics |= mask;
    }
    let saved = displays::commit(p);
    if change_feature {
        crate::settings::apply_features();
    }
    saved
}

pub(super) unsafe fn handle_command(hwnd: HWND, command: usize) {
    let Some(bar) = bars::find(hwnd) else { return };
    let mut p = bar.profile;
    let result = match command {
        ID_DETAILS => return popup::toggle(hwnd),
        ID_SETTINGS => return crate::settings::open_for(bar.id),
        ID_EXIT => return request_exit(),
        BARS => {
            p.bars = !p.bars;
            displays::commit(p)
        }
        START if !autostart::set(!autostart::enabled()) => Err(tr!(
            "Could not change Windows startup.",
            "Không thể thay đổi khởi động."
        )),
        ID_SHOW..=NETWORK => toggle_reading(p, command - ID_SHOW),
        _ => Ok(()),
    };
    if let Err(reason) = result {
        message(reason, MB_OK | MB_ICONINFORMATION);
    }
    crate::settings::preferences_changed();
    if !MENU.get().is_invalid() {
        refresh();
    }
}

unsafe fn refresh() {
    let Some(bar) = bars::find(ANCHOR.get()) else {
        return;
    };
    let bits = bar.profile.effective();
    for id in ROWS {
        let Ok(button) = GetDlgItem(Some(MENU.get()), id as i32) else {
            continue;
        };
        let mask = match id {
            NETWORK => NETWORK_MASK,
            ID_SHOW..=NETWORK => 1 << (id - ID_SHOW),
            _ => 0,
        };
        let checked = match id {
            BARS => bar.profile.bars,
            START => autostart::enabled(),
            _ => bits & mask != 0,
        };
        if mask != 0 || matches!(id, BARS | START) {
            SendMessageW(button, BM_SETCHECK, Some(WPARAM(checked as usize)), None);
            let _ = EnableWindow(button, bits & !mask != 0);
        }
        let _ = InvalidateRect(Some(button), None, false);
    }
}

pub(crate) unsafe fn keyboard_menu() {
    let mut pt = POINT::default();
    let _ = GetCursorPos(&mut pt);
    let monitor = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
    let bars = bars::current();
    if let Some(bar) = bars
        .iter()
        .find(|b| MonitorFromWindow(b.tray, MONITOR_DEFAULTTONEAREST) == monitor)
        .or_else(|| bars.first())
    {
        context_menu(bar.hwnd, true);
    }
}

pub(super) fn detach(anchor: HWND) {
    if ANCHOR.get() == anchor {
        unsafe {
            close();
        }
    }
}

unsafe fn close() {
    let h = MENU.get();
    if !h.is_invalid() {
        let _ = DestroyWindow(h);
    }
}

pub(super) unsafe fn context_menu(hwnd: HWND, keyboard: bool) {
    if focus_modal() {
        return;
    }
    welcome::dismiss();
    popup::close();
    close();
    if let Err(e) = open(hwnd, keyboard) {
        close();
        eprintln!("Opening LoadOwl menu failed: {e}");
    }
}

fn row_y(n: usize, h: i32) -> i32 {
    h / 5
        + n as i32 * h
        + if n >= 2 { h } else { 0 }
        + if n >= 9 { h / 3 } else { 0 }
        + if n >= 11 { h / 3 } else { 0 }
}

unsafe fn open(anchor: HWND, keyboard: bool) -> Result<()> {
    let Some(bar) = bars::find(anchor) else {
        return Ok(());
    };
    let instance = GetModuleHandleW(None)?.into();
    let class = w!("LoadOwl.Menu");
    RegisterClassW(&WNDCLASSW {
        style: CS_DROPSHADOW,
        lpfnWndProc: Some(proc),
        hInstance: instance,
        hCursor: LoadCursorW(None, IDC_ARROW)?,
        lpszClassName: class,
        ..Default::default()
    });
    let mut r = RECT::default();
    GetWindowRect(
        if IsWindowVisible(anchor).as_bool() {
            anchor
        } else {
            bar.tray
        },
        &mut r,
    )?;
    let mut mi = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    GetMonitorInfoW(
        MonitorFromWindow(bar.tray, MONITOR_DEFAULTTONEAREST),
        &mut mi,
    )
    .ok()?;
    let work = mi.rcWork;
    let s = GetDpiForWindow(bar.tray).max(96) as f32 / 96.;
    let gap = px(6., s);
    let w = px(244., s).min(work.right - work.left - 2 * gap);
    let row = px(34., s)
        .min((work.bottom - work.top - 2 * gap) / 15)
        .max(1);
    let h = row_y(ROWS.len(), row) + row / 5;
    let (x, y) = if let Some(side) = side_anchor(anchor) {
        (
            if side.left - mi.rcMonitor.left < mi.rcMonitor.right - side.right {
                side.right + gap
            } else {
                side.left - w - gap
            },
            (r.top + r.bottom - h) / 2,
        )
    } else {
        (
            (r.left + r.right - w) / 2,
            if r.bottom - mi.rcMonitor.top < mi.rcMonitor.bottom - r.top {
                r.bottom + gap
            } else {
                r.top - gap - h
            },
        )
    };
    let menu = CreateWindowExW(
        WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_CONTROLPARENT,
        class,
        w!("LoadOwl"),
        WS_POPUP | WS_CLIPCHILDREN,
        x.min(work.right - w - gap).max(work.left + gap),
        y.min(work.bottom - h - gap).max(work.top + gap),
        w,
        h,
        Some(host()),
        None,
        Some(instance),
        None,
    )?;
    MENU.set(menu);
    ANCHOR.set(anchor);
    KEYBOARD.set(keyboard);
    round_corners(menu, windows::Win32::Graphics::Dwm::DWMWCP_ROUND);
    for (i, id) in ROWS.into_iter().enumerate() {
        let style = if matches!(id, ID_DETAILS | ID_SETTINGS | ID_EXIT) {
            BS_PUSHBUTTON
        } else {
            BS_CHECKBOX
        };
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("BUTTON"),
            &HSTRING::from(label(id)),
            WS_TABSTOP | WS_VISIBLE | WS_CHILD | WINDOW_STYLE(style as u32),
            gap,
            row_y(i, row),
            w - 2 * gap,
            row,
            Some(menu),
            Some(HMENU(id as *mut _)),
            Some(instance),
            None,
        )?;
    }
    refresh();
    SetWindowPos(
        menu,
        Some(HWND_TOPMOST),
        0,
        0,
        0,
        0,
        SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW,
    )?;
    let _ = SetForegroundWindow(menu);
    let _ = SetFocus(GetDlgItem(Some(menu), ID_DETAILS as i32).ok());
    Ok(())
}

unsafe fn draw(item: &NMCUSTOMDRAW) -> LRESULT {
    if item.dwDrawStage != CDDS_PREPAINT {
        return LRESULT(0);
    }
    let id = item.hdr.idFrom;
    if !ROWS.contains(&id) {
        return LRESULT(0);
    }
    let button = item.hdr.hwndFrom;
    let c = Canvas::new(item.rc.right, item.rc.bottom);
    let p = Palette::resolve(super::profile(ANCHOR.get()));
    let scale = GetDpiForWindow(button).max(96) as f32 / 96.;
    let size = |n| px(n, scale);
    c.fill(0, 0, c.w, c.h, p.bg);
    let hot = (item.uItemState & (CDIS_HOT | CDIS_SELECTED)).0 != 0
        || KEYBOARD.get() && GetFocus() == button;
    let mut color = if IsWindowEnabled(button).as_bool() {
        p.text
    } else {
        p.dim
    };
    if hot {
        let fill = if p.contrast {
            color = p.bg;
            p.text
        } else {
            crate::gdi::blend(p.accent, p.bg, 0.12)
        };
        c.rounded(item.rc, size(5.), fill);
    }
    let font = Font::new(size(14.).min(c.h - 1), 400);
    c.font(&font);
    let y = (c.h - c.measure("A").1) / 2;
    c.text_fit(size(44.), y, c.w - size(48.), c.h, label(id), color);
    let checked = SendMessageW(button, BM_GETCHECK, None, None).0 == 1;
    let icon = match id {
        ID_DETAILS => "\u{ec4a}",
        ID_SETTINGS => "\u{e713}",
        ID_EXIT => "\u{e7e8}",
        _ if checked => "\u{e73e}",
        _ => "",
    };
    let icons = Font::with_face(
        size(17.).min(c.h - 1),
        if checked { 700 } else { 400 },
        "Segoe Fluent Icons",
    );
    c.font(&icons);
    c.text(
        size(12.),
        (c.h - c.measure(icon).1) / 2,
        icon,
        if checked && !p.contrast {
            p.accent
        } else {
            color
        },
    );
    c.release_font();
    c.blit(item.hdc);
    LRESULT(CDRF_SKIPDEFAULT as isize)
}

unsafe fn paint(h: HWND) {
    let mut ps = PAINTSTRUCT::default();
    let dc = BeginPaint(h, &mut ps);
    let mut r = RECT::default();
    let _ = GetClientRect(h, &mut r);
    let c = Canvas::new(r.right, r.bottom);
    let p = Palette::resolve(super::profile(ANCHOR.get()));
    c.fill(0, 0, c.w, c.h, p.bg);
    let s = GetDpiForWindow(h).max(96) as f32 / 96.;
    let pad = px(17., s);
    if let Ok(first) = GetDlgItem(Some(h), ID_DETAILS as i32) {
        let _ = GetClientRect(first, &mut r);
        let row = r.bottom;
        for y in [
            row_y(2, row) - row + row / 8,
            row_y(9, row) - row / 6,
            row_y(11, row) - row / 6,
        ] {
            c.fill(pad, y, c.w - pad * 2, px(1., s), p.divider);
        }
        let font = Font::new(px(13., s).min(row * 3 / 4), 400);
        c.font(&font);
        let title = match displays::current_mode() {
            displays::ALL => tr!("Show on all displays", "Hiện trên mọi màn hình"),
            displays::PRIMARY => tr!("Show on primary display", "Hiện trên màn hình chính"),
            _ => tr!("Show on selected displays", "Hiện trên màn hình đã chọn"),
        };
        c.text_fit(
            pad,
            row_y(2, row) - (row * 4 / 5 + c.measure(title).1) / 2,
            c.w - 2 * pad,
            row,
            title,
            p.dim,
        );
        c.release_font();
    }
    c.blit(dc);
    let _ = EndPaint(h, &ps);
}

pub(crate) unsafe fn menu_key(msg: &MSG) -> bool {
    let h = MENU.get();
    if h.is_invalid()
        || msg.message != WM_KEYDOWN
        || (h != msg.hwnd && !IsChild(h, msg.hwnd).as_bool())
    {
        return false;
    }
    KEYBOARD.set(true);
    match VIRTUAL_KEY(msg.wParam.0 as u16) {
        VK_ESCAPE => close(),
        VK_HOME | VK_END => {
            if let Ok(button) = GetDlgItem(
                Some(h),
                if msg.wParam.0 == VK_HOME.0 as usize {
                    ID_DETAILS
                } else {
                    ID_EXIT
                } as i32,
            ) {
                let _ = SetFocus(Some(button));
            }
        }
        VK_UP | VK_DOWN | VK_TAB => {
            let backwards = msg.wParam.0 == VK_UP.0 as usize
                || (msg.wParam.0 == VK_TAB.0 as usize && GetKeyState(VK_SHIFT.0 as i32) < 0);
            if let Ok(next) = GetNextDlgTabItem(h, Some(GetFocus()), backwards) {
                let _ = SetFocus(Some(next));
            }
        }
        VK_RETURN | VK_SPACE => {
            if msg.lParam.0 & (1 << 30) == 0 && IsChild(h, GetFocus()).as_bool() {
                SendMessageW(GetFocus(), BM_CLICK, None, None);
            }
        }
        VK_D | VK_V | VK_S => {
            let id = if msg.wParam.0 == VK_S.0 as usize {
                ID_SETTINGS
            } else {
                ID_DETAILS
            };
            SendMessageW(h, WM_COMMAND, Some(WPARAM(id)), None);
        }
        _ => return false,
    }
    true
}

unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => paint(h),
        WM_ERASEBKGND => return LRESULT(1),
        WM_ACTIVATE if wp.0 & 0xffff == WA_INACTIVE as usize && h == MENU.get() => close(),
        WM_DPICHANGED | WM_DISPLAYCHANGE if h == MENU.get() => close(),
        WM_NCDESTROY => {
            if MENU.get() == h {
                MENU.set(HWND::default());
                ANCHOR.set(HWND::default());
            }
            return DefWindowProcW(h, msg, wp, lp);
        }
        WM_NOTIFY if lp.0 != 0 && (*(lp.0 as *const NMHDR)).code == NM_CUSTOMDRAW => {
            return draw(&*(lp.0 as *const NMCUSTOMDRAW))
        }
        WM_COMMAND if wp.0 >> 16 == BN_CLICKED as usize => {
            let id = wp.0 & 65535;
            let anchor = ANCHOR.get();
            if matches!(id, ID_DETAILS | ID_EXIT | ID_SETTINGS) {
                close();
            }
            handle_command(anchor, id);
        }
        _ => return DefWindowProcW(h, msg, wp, lp),
    }
    LRESULT(0)
}
