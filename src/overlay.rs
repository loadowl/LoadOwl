//! The metrics bar drawn over the taskbar.
//!
//! Windows 11 removed DeskBands, so nothing can be embedded in the taskbar. Instead this is a
//! borderless topmost window placed just left of the notification area, put back above the taskbar
//! whenever the taskbar reclaims the z-order.
//!
//! While Start or Quick Settings is open the shell lifts the taskbar from the desktop z-band (1)
//! into band 6, above every ordinary topmost window, and it can stay there after the panel closes
//! (e.g. when the panel is closed by clicking its taskbar button). Windows owned by the taskbar are
//! lifted with it, so the bar is created owned by the taskbar; the shell then drops the ownership
//! but leaves the bar in band 6 for good.

use std::cell::Cell;
use std::sync::OnceLock;

use windows::core::{s, w, Result, BOOL, HSTRING, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::DWMWCP_ROUNDSMALL;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::System::Registry::*;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::gdi::{px, rgb, round_corners, Canvas, Font};
use crate::i18n::{self, Choice};
use crate::{autostart, popup, with_monitor};

mod bars;

const CLASS: PCWSTR = w!("LoadOwl.Overlay");
const ID_PRIMARY: usize = 140;
const ID_ALL: usize = 141;
const ALL_VALUE: PCWSTR = w!("AllTaskbars");
const ID_AUTOSTART: usize = 101;
const ID_EXIT: usize = 102;
const ID_LANG_AUTO: usize = 110;
const ID_LANG_EN: usize = 111;
const ID_LANG_VI: usize = 112;
const MA_NOACTIVATE: isize = 3;
/// Appbar notifications from the shell. wParam: ABN_* code.
const WM_APP_APPBAR: u32 = WM_APP + 4;

const BG: COLORREF = rgb(0x1c, 0x1c, 0x1c);
const LABEL: COLORREF = rgb(0xb4, 0xb4, 0xb4);
const VALUE: COLORREF = rgb(0xf2, 0xf2, 0xf2);
const WARN: COLORREF = rgb(0xff, 0xd1, 0x66);
const HOT: COLORREF = rgb(0xff, 0x6b, 0x6b);

const LABELS: [&str; 4] = ["CPU", "GPU", "VRAM", "RAM"];
const ID_SHOW: usize = 120; // + index into LABELS
const ID_POS_RIGHT: usize = 130;
const ID_POS_LEFT: usize = 131;

/// Which metrics are on the bar, one bit per entry of LABELS. Stored in
/// HKCU\Software\LoadOwl\Metrics; defaults to CPU, GPU and RAM.
const DEFAULT_SHOWN: u32 = 0b1011;
const SETTINGS_KEY: PCWSTR = w!("Software\\LoadOwl");
const SHOWN_VALUE: PCWSTR = w!("Metrics");
/// Where the bar sits on the taskbar: 0 = right, next to the notification area; 1 = left edge.
const POSITION_VALUE: PCWSTR = w!("Position");
const EXPLORER_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced");

thread_local! {
    static TASKBAR_CREATED: Cell<u32> = const { Cell::new(0) };
    static ALL: Cell<bool> = Cell::new(read_dword(SETTINGS_KEY, ALL_VALUE) == Some(1));
    static SHOWN: Cell<u32> = Cell::new(load_shown());
    static LEFT: Cell<bool> = Cell::new(read_dword(SETTINGS_KEY, POSITION_VALUE) == Some(1));
}

fn read_dword(key: PCWSTR, name: PCWSTR) -> Option<u32> {
    let mut v = 0u32;
    let mut size = 4u32;
    let r = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key,
            name,
            RRF_RT_REG_DWORD,
            None,
            Some(&mut v as *mut u32 as _),
            Some(&mut size),
        )
    };
    (r == ERROR_SUCCESS).then_some(v)
}

fn write_setting(name: PCWSTR, v: u32) {
    unsafe {
        let _ = RegSetKeyValueW(HKEY_CURRENT_USER, SETTINGS_KEY, name, REG_DWORD.0, Some(&v as *const u32 as _), 4);
    }
}

fn load_shown() -> u32 {
    match read_dword(SETTINGS_KEY, SHOWN_VALUE).map(|v| v & 0b1111) {
        Some(bits) if bits != 0 => bits,
        _ => DEFAULT_SHOWN,
    }
}

fn set_shown(bits: u32) {
    SHOWN.set(bits);
    write_setting(SHOWN_VALUE, bits);
}

/// With left-aligned taskbar icons the Start button is at the left edge, so the bar can't go there.
fn taskbar_centered() -> bool {
    read_dword(EXPLORER_KEY, w!("TaskbarAl")) != Some(0)
}

fn on_left() -> bool {
    LEFT.get() && taskbar_centered()
}

fn shown(i: usize) -> bool {
    SHOWN.get() & (1 << i) != 0
}

pub fn sync() -> Result<()> {
    unsafe { bars::reconcile(&bars::taskbars(ALL.get())) }
}

unsafe fn create(tray: HWND) -> Result<bars::Bar> {
    let hinst = GetModuleHandleW(None)?.into();
    let wc = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        lpfnWndProc: Some(wndproc),
        hInstance: hinst,
        hCursor: LoadCursorW(None, IDC_HAND)?,
        lpszClassName: CLASS,
        ..Default::default()
    };
    RegisterClassExW(&wc);
    let make_window = |owner| CreateWindowExW(
        WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED,
        CLASS,
        w!("LoadOwl"),
        WS_POPUP,
        0,
        0,
        0,
        0,
        owner,
        None,
        Some(hinst),
        None,
    );
    // Explorer in another logon context may reject ownership.
    let (hwnd, detached) = match make_window(Some(tray)) {
        Err(e) if e.code() == E_ACCESSDENIED => (make_window(None)?, true),
        result => (result?, false),
    };
    if let Err(err) = SetLayeredWindowAttributes(hwnd, COLORREF(0), 245, LWA_ALPHA) {
        let _ = DestroyWindow(hwnd);
        return Err(err);
    }
    round_corners(hwnd, DWMWCP_ROUNDSMALL);
    TASKBAR_CREATED.set(RegisterWindowMessageW(w!("TaskbarCreated")));
    appbar(hwnd, ABM_NEW);
    Ok(bars::Bar { hwnd, tray, detached })
}

/// Registered as an appbar (without reserving any screen space) only to get ABN_FULLSCREENAPP the
/// moment an app goes fullscreen or leaves it, e.g. a browser video, which resizes its window
/// without a foreground change.
unsafe fn appbar(hwnd: HWND, msg: u32) {
    let mut abd = APPBARDATA {
        cbSize: size_of::<APPBARDATA>() as u32,
        hWnd: hwnd,
        uCallbackMessage: WM_APP_APPBAR,
        ..Default::default()
    };
    SHAppBarMessage(msg, &mut abd);
}

unsafe fn quit() {
    let _ = KillTimer(Some(host()), popup::TIMER_TICK);
    for bar in bars::current() {
        let _ = DestroyWindow(bar.hwnd);
    }
    PostQuitMessage(0);
}

/// Owner for menus and message boxes. Windows refuses to open them (access denied) from a window in
/// band 6, so they hang off the detail panel, which stays in the ordinary band.
fn host() -> HWND {
    crate::POPUP.get()
}

fn message(text: &str, flags: MESSAGEBOX_STYLE) -> MESSAGEBOX_RESULT {
    unsafe { MessageBoxW(Some(host()), &HSTRING::from(text), w!("LoadOwl"), flags) }
}

struct Layout {
    pad: i32,
    gap_label: i32,
    gap_item: i32,
    label_w: [i32; 4],
    value_w: i32,
    width: i32,
}

fn font(scale: f32) -> Font {
    Font::new(px(14.0, scale), 700)
}

fn layout(scale: f32) -> Layout {
    let f = font(scale);
    let c = Canvas::new(1, 1);
    c.font(&f);
    let p = |v| px(v, scale);
    let label_w = LABELS.map(|l| c.measure(l).0);
    // Value slots are sized for "100%" so the bar doesn't change width as numbers change
    let value_w = c.measure("100%").0;
    let (pad, gap_label, gap_item) = (p(12.0), p(6.0), p(16.0));
    let n = (0..LABELS.len()).filter(|&i| shown(i)).count() as i32;
    let width = 2 * pad
        + (0..LABELS.len()).filter(|&i| shown(i)).map(|i| label_w[i]).sum::<i32>()
        + n * (gap_label + value_w)
        + (n - 1) * gap_item;
    Layout { pad, gap_label, gap_item, label_w, value_w, width }
}

fn load_color(v: f32) -> COLORREF {
    if v >= 85.0 {
        HOT
    } else if v >= 60.0 {
        WARN
    } else {
        VALUE
    }
}

/// Reposition, resize and push above the taskbar. Called every second and on every foreground change.
///
/// Only moves in the z-order when the taskbar has covered the bar, and then lands directly above
/// the taskbar rather than at the very top, so it never jumps over a shell flyout.
pub fn update_position(hwnd: HWND) {
    unsafe {
        let visible = IsWindowVisible(hwnd).as_bool();
        let Some(bar) = bars::find(hwnd) else { return };
        let tray = bar.tray;
        let Some((x, y, w, h)) = target_rect(tray) else {
            if visible {
                popup::detach(hwnd);
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
            return;
        };
        let mut flags = SWP_NOACTIVATE;
        if !visible {
            flags |= SWP_SHOWWINDOW;
        }
        let after = if !visible || is_above(tray, hwnd) {
            match GetWindow(tray, GW_HWNDPREV) {
                Ok(p) if p != hwnd => p,
                _ => HWND_TOPMOST,
            }
        } else {
            flags |= SWP_NOZORDER;
            let mut r = RECT::default();
            let _ = GetWindowRect(hwnd, &mut r);
            if (r.left, r.top, r.right - r.left, r.bottom - r.top) == (x, y, w, h) {
                return;
            }
            HWND::default()
        };
        let _ = SetWindowPos(hwnd, Some(after), x, y, w, h, flags);
    }
}

/// Some top-level window changed z-order (fires often): only do the full update when the taskbar
/// has just come over the bar.
pub fn reposition(reorder_only: bool) {
    for bar in bars::current() {
        if !reorder_only || unsafe { IsWindowVisible(bar.hwnd).as_bool() && is_above(bar.tray, bar.hwnd) } {
            update_position(bar.hwnd);
        }
    }
}

// If Explorer dropped ownership without lifting this bar, recreate it once
// both windows are back in the ordinary desktop band.
unsafe fn needs_owner(bar: bars::Bar) -> bool {
    !bar.detached && band(bar.hwnd) == Some(1) && band(bar.tray) == Some(1)
        && GetWindow(bar.hwnd, GW_OWNER).is_err()
}

/// The z-band a window is in (undocumented user32 GetWindowBand). 1 is the ordinary desktop band.
fn band(hwnd: HWND) -> Option<u32> {
    type GetWindowBand = unsafe extern "system" fn(HWND, *mut u32) -> BOOL;
    static PROC: OnceLock<Option<GetWindowBand>> = OnceLock::new();
    let f = (*PROC.get_or_init(|| unsafe {
        let user32 = GetModuleHandleW(w!("user32.dll")).ok()?;
        GetProcAddress(user32, s!("GetWindowBand")).map(|p| std::mem::transmute::<_, GetWindowBand>(p))
    }))?;
    let mut b = 0;
    unsafe { f(hwnd, &mut b).as_bool().then_some(b) }
}

/// Whether `a` is above `b` in the z-order.
unsafe fn is_above(a: HWND, b: HWND) -> bool {
    let mut h = b;
    while let Ok(p) = GetWindow(h, GW_HWNDPREV) {
        if p == a {
            return true;
        }
        h = p;
    }
    false
}

unsafe fn target_rect(tray: HWND) -> Option<(i32, i32, i32, i32)> {
    if !IsWindowVisible(tray).as_bool() || fullscreen_app_active(tray) {
        return None;
    }
    let mut tr = RECT::default();
    GetWindowRect(tray, &mut tr).ok()?;

    let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    if !GetMonitorInfoW(MonitorFromWindow(tray, MONITOR_DEFAULTTONEAREST), &mut mi).as_bool() {
        return None;
    }
    let scale = GetDpiForWindow(tray).max(96) as f32 / 96.0;
    let width = layout(scale).width;
    // Secondary taskbars often expose only a clock, with no TrayNotifyWnd.
    let left = on_left();
    let widgets = left && read_dword(EXPLORER_KEY, w!("TaskbarDa")) != Some(0);
    let right = [w!("TrayNotifyWnd"), w!("ClockButton")].into_iter().find_map(|class| {
        let child = FindWindowExW(Some(tray), None, class, PCWSTR::null()).ok()?;
        let mut r = RECT::default();
        GetWindowRect(child, &mut r).ok()?;
        (IsWindowVisible(child).as_bool() && r.left > tr.left && r.left < tr.right).then_some(r.left)
    }).unwrap_or_else(|| {
        let primary = mi.dwFlags & MONITORINFOF_PRIMARY != 0;
        tr.right - px(if primary { 300.0 } else { 120.0 }, scale)
    });
    placement(tr, mi.rcMonitor, scale, width, left, widgets, right)
}

fn placement(
    tray: RECT, screen: RECT, scale: f32, width: i32, left: bool, widgets: bool, right: i32,
) -> Option<(i32, i32, i32, i32)> {
    let height = tray.bottom - tray.top;
    // Ignore auto-hidden, off-monitor or transient zero-sized taskbars.
    if height < px(24.0, scale) || tray.bottom > screen.bottom + 1 || tray.top < screen.top - 1 {
        return None;
    }
    let h = (height - px(12.0, scale)).max(px(24.0, scale)).min(height);
    let y = tray.top + (height - h) / 2;
    let start = tray.left.max(screen.left) + px(if widgets { 220.0 } else { 8.0 }, scale);
    let end = right.min(tray.right).min(screen.right) - px(8.0, scale);
    let x = if left { start } else { end - width };
    (x >= start && x + width <= end).then_some((x, y, width, h))
}

/// Whether a fullscreen app (game, video) is active on the taskbar's monitor.
unsafe fn fullscreen_app_active(tray: HWND) -> bool {
    let fg = GetForegroundWindow();
    if fg.is_invalid() {
        return false;
    }
    let mut cls = [0u16; 64];
    let n = GetClassNameW(fg, &mut cls) as usize;
    let cls = String::from_utf16_lossy(&cls[..n]);
    if matches!(cls.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd")
        || cls.starts_with("LoadOwl")
    {
        return false;
    }
    let mon = MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST);
    if mon != MonitorFromWindow(tray, MONITOR_DEFAULTTONEAREST) {
        return false;
    }
    let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let mut r = RECT::default();
    if !GetMonitorInfoW(mon, &mut mi).as_bool() || GetWindowRect(fg, &mut r).is_err() {
        return false;
    }
    let m = mi.rcMonitor;
    r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom
}

unsafe fn paint(hwnd: HWND) {
    let mut ps = PAINTSTRUCT::default();
    let hdc = BeginPaint(hwnd, &mut ps);
    let mut rc = RECT::default();
    let _ = GetClientRect(hwnd, &mut rc);
    let scale = GetDpiForWindow(hwnd) as f32 / 96.0;
    let l = layout(scale);

    let f = font(scale);
    let c = Canvas::new(rc.right, rc.bottom);
    c.fill(0, 0, c.w, c.h, BG);
    c.font(&f);

    let vals = with_monitor(|m| {
        let g = m.snap.main_gpu();
        [Some(m.snap.cpu), g.map(|g| g.util), g.map(|g| g.vram_pct()), Some(m.snap.ram_pct())]
    })
    .unwrap_or([None; 4]);

    let y = (c.h - c.measure("0").1) / 2;
    let mut x = l.pad;
    for (i, label) in LABELS.iter().enumerate().filter(|&(i, _)| shown(i)) {
        c.text(x, y, label, LABEL);
        x += l.label_w[i] + l.gap_label + l.value_w;
        match vals[i] {
            Some(v) => c.text_right(x, y, &format!("{v:.0}%"), load_color(v)),
            None => c.text_right(x, y, "–", LABEL),
        }
        x += l.gap_item;
    }
    c.blit(hdc);
    let _ = EndPaint(hwnd, &ps);
}

unsafe fn build_menu() -> Result<HMENU> {
    let menu = CreatePopupMenu()?;
    let item = |m: HMENU, flags: MENU_ITEM_FLAGS, id: usize, text: &str| {
        let _ = AppendMenuW(m, flags, id, &HSTRING::from(text));
    };
    item(menu, MF_STRING | MF_GRAYED, 0, concat!("LoadOwl v", env!("CARGO_PKG_VERSION")));
    item(menu, MF_SEPARATOR, 0, "");
    let check = |on: bool| if on { MF_CHECKED } else { MF_UNCHECKED };
    if let Ok(sub) = CreatePopupMenu() {
        let last = SHOWN.get().count_ones() == 1;
        for (i, label) in LABELS.iter().enumerate() {
            // The last metric left can't be turned off, or the bar would be empty
            let grayed = if last && shown(i) { MF_GRAYED } else { MF_ENABLED };
            item(sub, MF_STRING | check(shown(i)) | grayed, ID_SHOW + i, label);
        }
        item(menu, MF_POPUP, sub.0 as usize, tr!("Show on taskbar", "Hiển thị trên taskbar"));
    }
    if let Ok(sub) = CreatePopupMenu() {
        let left = on_left();
        let left_ok = if taskbar_centered() { MF_ENABLED } else { MF_GRAYED };
        item(sub, MF_STRING | check(!left), ID_POS_RIGHT, tr!("Right, next to the notification area", "Bên phải, cạnh khay hệ thống"));
        item(sub, MF_STRING | check(left) | left_ok, ID_POS_LEFT, tr!("Left edge of the taskbar", "Mép trái taskbar"));
        item(menu, MF_POPUP, sub.0 as usize, tr!("Position", "Vị trí"));
    }
    if let Ok(sub) = CreatePopupMenu() {
        item(sub, MF_STRING | check(!ALL.get()), ID_PRIMARY, tr!("Primary only", "Chỉ màn hình chính"));
        item(sub, MF_STRING | check(ALL.get()), ID_ALL, tr!("All taskbars", "Tất cả thanh tác vụ"));
        if (GetSystemMetrics(SM_CMONITORS) as usize) > bars::taskbars(true).len() {
            item(sub, MF_SEPARATOR, 0, "");
            item(sub, MF_STRING | MF_GRAYED, 0, tr!(
                "Enable taskbars on all displays in Windows Settings",
                "Bật thanh tác vụ trên mọi màn hình trong Cài đặt Windows",
            ));
        }
        item(menu, MF_POPUP, sub.0 as usize, tr!("Displays", "Màn hình"));
    }
    item(menu, MF_STRING | check(autostart::enabled()), ID_AUTOSTART, tr!("Start with Windows", "Khởi động cùng Windows"));
    if let Ok(sub) = CreatePopupMenu() {
        // Language names stay in their own language so anyone can find theirs
        let current = i18n::choice();
        item(sub, MF_STRING | check(current == Choice::Auto), ID_LANG_AUTO, tr!("Automatic (Windows)", "Tự động (theo Windows)"));
        item(sub, MF_STRING | check(current == Choice::En), ID_LANG_EN, "English");
        item(sub, MF_STRING | check(current == Choice::Vi), ID_LANG_VI, "Tiếng Việt");
        item(menu, MF_POPUP, sub.0 as usize, tr!("Language", "Ngôn ngữ"));
    }
    item(menu, MF_SEPARATOR, 0, "");
    item(menu, MF_STRING, ID_EXIT, tr!("Exit", "Thoát"));
    Ok(menu)
}

unsafe fn context_menu(hwnd: HWND) {
    popup::close();
    let Ok(menu) = build_menu() else { return };
    let mut pt = POINT::default();
    let _ = GetCursorPos(&mut pt);
    // Open above the bar: the menu is in the ordinary band, so the taskbar may be drawn over it
    let mut r = RECT::default();
    let _ = GetWindowRect(hwnd, &mut r);
    // Must be foreground or the menu won't close when clicking elsewhere
    let _ = SetForegroundWindow(host());
    let cmd = TrackPopupMenu(
        menu,
        TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN | TPM_RIGHTALIGN,
        pt.x,
        r.top,
        None,
        host(),
        None,
    );
    let _ = DestroyMenu(menu);
    handle_command(hwnd, cmd.0 as usize);
}

unsafe fn handle_command(hwnd: HWND, command: usize) {
    match command {
        ID_AUTOSTART => {
            if !autostart::set(!autostart::enabled()) {
                let text = tr!(
                    "Windows didn't allow starting with Windows. Turn LoadOwl on in Settings > Apps > Startup.",
                    "Windows không cho bật khởi động cùng Windows. Hãy bật LoadOwl trong Cài đặt > Ứng dụng > Khởi động.",
                );
                message(text, MB_OK | MB_ICONINFORMATION);
            }
        }
        id if (ID_SHOW..ID_SHOW + LABELS.len()).contains(&id) => {
            let next = SHOWN.get() ^ (1 << (id - ID_SHOW));
            if next != 0 {
                set_shown(next);
                let _ = sync();
            }
        }
        id @ (ID_POS_RIGHT | ID_POS_LEFT) => {
            LEFT.set(id == ID_POS_LEFT);
            write_setting(POSITION_VALUE, LEFT.get() as u32);
            reposition(false);
        }
        id @ (ID_PRIMARY | ID_ALL) => {
            ALL.set(id == ID_ALL);
            write_setting(ALL_VALUE, ALL.get() as u32);
            let _ = sync();
        }
        id @ (ID_LANG_AUTO | ID_LANG_EN | ID_LANG_VI) => {
            i18n::set_choice(match id {
                ID_LANG_EN => Choice::En,
                ID_LANG_VI => Choice::Vi,
                _ => Choice::Auto,
            });
            let _ = InvalidateRect(Some(hwnd), None, false);
        }
        ID_EXIT => quit(),
        _ => {}
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => paint(hwnd),
        WM_ERASEBKGND => return LRESULT(1),
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE),
        WM_LBUTTONUP => popup::toggle(hwnd),
        WM_RBUTTONUP => context_menu(hwnd),
        WM_DPICHANGED | WM_DISPLAYCHANGE | WM_SETTINGCHANGE => update_position(hwnd),
        WM_APP_APPBAR if wp.0 as u32 == ABN_FULLSCREENAPP => update_position(hwnd),
        WM_DESTROY => {
            appbar(hwnd, ABM_REMOVE);
            bars::forget(hwnd);
        }
        m if m == TASKBAR_CREATED.get() => {
            // A new Explorer has forgotten the appbar registration
            appbar(hwnd, ABM_REMOVE);
            appbar(hwnd, ABM_NEW);
            update_position(hwnd);
        }
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    LRESULT(0)
}

#[cfg(test)]
mod tests;
