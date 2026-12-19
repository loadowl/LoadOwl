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
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE, DWMWA_NCRENDERING_POLICY,
    DWMWCP_DONOTROUND, DWMNCRP_DISABLED,
};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::System::Registry::*;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::gdi::{px, rgb, round_corners, Canvas, Font};
use crate::{popup, with_monitor};

mod bars;
pub(crate) mod displays;
mod fullscreen;
mod menu;
pub(crate) mod skin;
use displays::Profile;
use menu::context_menu;
#[cfg(test)]
use menu::*;
pub(crate) use menu::{keyboard_menu, menu_key, toggle_reading};
use skin::Palette;

pub(crate) unsafe fn redraw() {
    widget::invalidate();
    for b in bars::current() {
        let _ = InvalidateRect(Some(b.hwnd), None, false);
    }
}

const CLASS: PCWSTR = w!("LoadOwl.Overlay");
const ALL_VALUE: PCWSTR = w!("AllTaskbars");
const ID_EXIT: usize = 102;
const MA_NOACTIVATE: isize = 3;
/// Appbar notifications from the shell. wParam: ABN_* code.
const WM_APP_APPBAR: u32 = WM_APP + 4;
const WM_APP_SIDE_READY: u32 = WM_APP + 5;
const WM_APP_TRAY_MOVED: u32 = WM_APP + 6;
const TRAY_SETTLE_TIMER: usize = 91;

const LABELS: [&str; 8] = ["CPU", "GPU", "VRAM", "RAM", "PWR", "TEMP", "↓", "↑"];
pub(crate) const BASE_MASK: u32 = 0b0011_1111;
pub(crate) const NETWORK_MASK: u32 = 0b1100_0000;
const ID_SHOW: usize = 120; // + index into LABELS

/// One bit per base reading. Network directions use a separate pair of bits.
const DEFAULT_SHOWN: u32 = 0b10_1011; // CPU, GPU, RAM and temperature
const SETTINGS_KEY: PCWSTR = w!("Software\\LoadOwl");
const SHOWN_VALUE: PCWSTR = w!("Metrics");
/// Where the bar sits on the taskbar: 0 = right, next to the notification area; 1 = left edge.
const POSITION_VALUE: PCWSTR = w!("Position");
const EXPLORER_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced");

thread_local! {
    static TASKBAR_CREATED: Cell<u32> = const { Cell::new(0) };
}

pub(crate) fn read_dword(key: PCWSTR, name: PCWSTR) -> Option<u32> {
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

pub(crate) fn write_setting(key: PCWSTR, name: PCWSTR, v: u32) {
    unsafe {
        let _ = RegSetKeyValueW(HKEY_CURRENT_USER, key, name, REG_DWORD.0, Some(&v as *const u32 as _), 4);
    }
}

fn load_shown() -> u32 {
    match read_dword(SETTINGS_KEY, SHOWN_VALUE).map(|v| v & 0b1111) {
        Some(bits) if bits != 0 => bits,
        _ => DEFAULT_SHOWN,
    }
}

thread_local! {
    static SHELL_ALIGNMENT: Cell<Option<(std::time::Instant, bool)>> = const { Cell::new(None) };
}

/// With left-aligned taskbar icons the Start button is at the left edge, so the bar can't go there.
pub(crate) fn taskbar_centered() -> bool {
    if let Some((at, value)) = SHELL_ALIGNMENT.get() {
        if at.elapsed().as_secs() < 5 {
            return value;
        }
    }
    let value = read_dword(EXPLORER_KEY, w!("TaskbarAl")) != Some(0);
    SHELL_ALIGNMENT.set(Some((std::time::Instant::now(), value)));
    value
}

pub fn sync() -> Result<()> {
    unsafe {
        fullscreen::refresh_if_due();
        // Recheck Windows while docking, even if it sends no final broadcast.
        if displays::settling() {
            displays::invalidate();
        }
        let screens = displays::inventory();
        displays::observe(&screens, std::time::Instant::now());
        if bars::current().is_empty() {
            displays::migrate(&screens);
        }
        bars::reconcile(&displays::selected(&screens))
    }
}

pub fn reload_displays() {
    fullscreen::invalidate();
    SHELL_ALIGNMENT.set(None);
    displays::invalidate();
}

pub(crate) fn profile(anchor: HWND) -> Profile {
    bars::find(anchor).map(|bar| bar.profile).unwrap_or_default()
}

unsafe fn create(tray: HWND, id: u64) -> Result<bars::Bar> {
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
    let make_window = |owner| {
        CreateWindowExW(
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
        )
    };
    // Explorer in another logon context may reject ownership.
    let (hwnd, detached) = match make_window(Some(tray)) {
        Err(e) if e.code() == E_ACCESSDENIED => (make_window(None)?, true),
        result => (result?, false),
    };
    // The taskbar widget is a flat strip. Only the dashboard uses a window frame.
    round_corners(hwnd, DWMWCP_DONOTROUND);
    let _ = DwmSetWindowAttribute(
        hwnd, DWMWA_BORDER_COLOR, std::ptr::from_ref(&DWMWA_COLOR_NONE).cast(),
        size_of_val(&DWMWA_COLOR_NONE) as u32,
    );
    let _ = DwmSetWindowAttribute(
        hwnd, DWMWA_NCRENDERING_POLICY, std::ptr::from_ref(&DWMNCRP_DISABLED).cast(),
        size_of_val(&DWMNCRP_DISABLED) as u32,
    );
    TASKBAR_CREATED.set(RegisterWindowMessageW(w!("TaskbarCreated")));
    appbar(hwnd, ABM_NEW);
    let profile = Profile::load();
    Ok(bars::Bar {
        hwnd, tray, detached, id, profile,
        paint_metrics: profile.bits(), paint_compact: profile.compact,
        geometry: bars::Geometry::watch(tray),
    })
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

pub(crate) unsafe fn dashboard_settings(hwnd: HWND) {
    menu::handle_command(hwnd, menu::ID_SETTINGS);
    crate::settings::show_update_if_available();
}

/// Both exit actions go through this dialog. The hidden dashboard owns it
/// because Explorer's taskbar windows cannot own ordinary dialogs.
pub(crate) unsafe fn request_exit() {
    use windows::Win32::UI::Controls::{
        TaskDialogIndirect, TASKDIALOGCONFIG, TASKDIALOG_BUTTON, TDF_ALLOW_DIALOG_CANCELLATION,
    };
    let buttons = [
        TASKDIALOG_BUTTON {
            nButtonID: ID_EXIT as i32,
            pszButtonText: tr!(w!("Exit LoadOwl"), w!("Thoát LoadOwl")),
        },
        TASKDIALOG_BUTTON {
            nButtonID: IDCANCEL.0,
            pszButtonText: tr!(w!("Cancel"), w!("Hủy")),
        },
    ];
    let config = TASKDIALOGCONFIG {
        cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
        hwndParent: host(),
        dwFlags: TDF_ALLOW_DIALOG_CANCELLATION,
        pszWindowTitle: w!("LoadOwl"),
        pszMainInstruction: tr!(w!("Exit LoadOwl?"), w!("Thoát LoadOwl?")),
        pszContent: tr!(
            w!("Monitoring will stop and the widget will disappear from all taskbars."),
            w!("LoadOwl sẽ dừng theo dõi và ẩn tiện ích trên tất cả thanh tác vụ."),
        ),
        cButtons: buttons.len() as u32,
        pButtons: buttons.as_ptr(),
        nDefaultButton: IDCANCEL.0,
        #[cfg(test)]
        pfCallback: Some(tests::answer_exit_prompt),
        ..Default::default()
    };
    let mut answer = IDCANCEL.0;
    if TaskDialogIndirect(&config, Some(&mut answer), None, None).is_ok() && answer == ID_EXIT as i32 {
        quit();
    }
}

pub(crate) unsafe fn quit() {
    alerts::shutdown();
    welcome::dismiss();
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

// The taskbar windows are still enabled during a modal dialog. Route a
// second click or hotkey back to the dialog instead of opening another UI.
unsafe fn focus_modal() -> bool {
    if windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled(host()).as_bool() {
        return false;
    }
    let _ = SetForegroundWindow(GetLastActivePopup(host()));
    true
}

fn message(text: &str, flags: MESSAGEBOX_STYLE) -> MESSAGEBOX_RESULT {
    unsafe { MessageBoxW(Some(host()), &HSTRING::from(text), w!("LoadOwl"), flags) }
}

pub(crate) mod alerts;
pub(crate) mod welcome;
mod vertical;
mod widget;
pub(crate) use widget::Preview;
use widget::layout;

/// Fit the shared profile to the available space on each taskbar.
pub fn update_position(hwnd: HWND) {
    unsafe {
        let visible = IsWindowVisible(hwnd).as_bool();
        let Some(bar) = bars::find(hwnd) else { return };
        let tray = bar.tray;
        if !bars::settled(bar) {
            vertical::forget(tray);
            if visible {
                popup::detach(hwnd);
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
            let _ = SetTimer(Some(hwnd), TRAY_SETTLE_TIMER, 260, None);
            return;
        }
        let mut profile = bar.profile;
        let rect = locate_widget(tray, &mut profile, true);
        bars::set_layout(hwnd, profile.compact, profile.bits());
        let Some((x, y, w, h)) = rect else {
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
        let _ = InvalidateRect(Some(hwnd), None, false);
    }
}

/// Some top-level window changed z-order (fires often): only do the full update when the taskbar
/// has just come over the bar.
pub fn reposition(reorder_only: bool) {
    if !reorder_only {
        fullscreen::invalidate();
    }
    for bar in bars::current() {
        if !reorder_only || unsafe { IsWindowVisible(bar.hwnd).as_bool() && is_above(bar.tray, bar.hwnd) } {
            update_position(bar.hwnd);
        }
    }
}

// If Explorer dropped ownership without lifting this bar, recreate it once
// both windows are back in the ordinary desktop band.
unsafe fn needs_owner(bar: bars::Bar) -> bool {
    !bar.detached
        && band(bar.hwnd) == Some(1)
        && band(bar.tray) == Some(1)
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

pub(crate) unsafe fn vertical_taskbar(tray: HWND) -> bool {
    let mut rect = RECT::default();
    GetWindowRect(tray, &mut rect).is_ok() && vertical::is_side(rect)
}

pub(crate) unsafe fn side_anchor(hwnd: HWND) -> Option<RECT> {
    let mut rect = RECT::default();
    GetWindowRect(bars::find(hwnd)?.tray, &mut rect).ok()?;
    vertical::is_side(rect).then_some(rect)
}

pub(crate) unsafe fn anchor_screen_rect(anchor: HWND) -> RECT {
    let mut rect = RECT::default();
    if IsWindowVisible(anchor).as_bool()
        && GetWindowRect(anchor, &mut rect).is_ok()
        && rect.right > rect.left
        && rect.bottom > rect.top
    {
        return rect;
    }
    let mut tray = RECT::default();
    let _ = bars::find(anchor)
        .and_then(|bar| GetWindowRect(bar.tray, &mut tray).ok().map(|_| tray))
        .unwrap_or_default();
    tray
}

pub(crate) unsafe fn anchor_dpi(anchor: HWND) -> u32 {
    let window = if IsWindowVisible(anchor).as_bool() {
        anchor
    } else {
        bars::find(anchor).map_or(anchor, |bar| bar.tray)
    };
    GetDpiForWindow(window).max(96) as u32
}

pub(crate) unsafe fn dashboard_apps(anchor: HWND, sort: usize) {
    if let Some(bar) = bars::find(anchor) {
        crate::settings::open_apps_for(bar.id, sort);
    }
}

type WidgetRect = (i32, i32, i32, i32);

// Try layout fallbacks against a single snapshot of the shell, even on a
// crowded taskbar. Only the local paint profile can be changed here.
fn fit(requested: &mut Profile, fallbacks: bool, locate: impl Fn(Profile) -> Option<WidgetRect>) -> Option<WidgetRect> {
    let mut profile = *requested;
    let mut rect = locate(profile);
    if !fallbacks {
        return rect;
    }
    // Windows may shrink the available slot on resume or after docking.
    // Try the edge without an inset, then a compact bar. Never overwrite the preference.
    if rect.is_none() {
        if profile.inset != 0 {
            profile.inset = 0;
            rect = locate(profile);
        }
        if rect.is_none() && !profile.compact {
            profile.compact = true;
            rect = locate(profile);
        }
    }
    if rect.is_none() && profile.effective() & NETWORK_MASK != 0 {
        // Preserve the requested speeds on narrow taskbars if possible.
        let saved = profile;
        profile.metrics &= 15;
        rect = locate(profile);
        if rect.is_none() && saved.effective() & BASE_MASK != 0 {
            profile = saved;
            profile.directions = 0;
            rect = locate(profile);
        }
    }
    if rect.is_none() && profile.metrics & 48 != 0 && profile.metrics & 15 != 0 {
        // Retain a way to open settings on a narrow taskbar. Sensor details remain in the panel.
        profile.metrics &= 15;
        rect = locate(profile);
    }
    if rect.is_none() {
        // Keep the leading selected metrics when more app buttons consume the gap.
        // The saved profile is used again on every tick.
        let mut bits = profile.effective();
        while rect.is_none() && bits.count_ones() > 1 {
            bits &= !(1 << (31 - bits.leading_zeros()));
            profile.metrics = bits & BASE_MASK;
            profile.directions = bits >> 6;
            rect = locate(profile);
        }
    }
    if rect.is_some() {
        *requested = profile;
    }
    rect
}

#[cfg(test)]
unsafe fn target_rect(tray: HWND, mut profile: Profile) -> Option<WidgetRect> {
    locate_widget(tray, &mut profile, false)
}

unsafe fn locate_widget(tray: HWND, profile: &mut Profile, fallbacks: bool) -> Option<WidgetRect> {
    if !IsWindowVisible(tray).as_bool() || fullscreen::active(tray) {
        return None;
    }
    let mut tr = RECT::default();
    GetWindowRect(tray, &mut tr).ok()?;

    let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    if !GetMonitorInfoW(MonitorFromWindow(tray, MONITOR_DEFAULTTONEAREST), &mut mi).as_bool() {
        return None;
    }
    let scale = GetDpiForWindow(tray).max(96) as f32 / 96.0;
    if vertical::is_side(tr) {
        return vertical::target(tray, tr, mi.rcMonitor, scale, profile, fallbacks);
    }
    vertical::forget(tray);
    // Secondary taskbars often expose only a clock, with no TrayNotifyWnd.
    let centered = taskbar_centered();
    let left = profile.left && centered;
    let widgets = left && read_dword(EXPLORER_KEY, w!("TaskbarDa")) != Some(0);
    let right = [w!("TrayNotifyWnd"), w!("ClockButton")]
        .into_iter()
        .find_map(|class| {
            let child = FindWindowExW(Some(tray), None, class, PCWSTR::null()).ok()?;
            let mut r = RECT::default();
            GetWindowRect(child, &mut r).ok()?;
            (IsWindowVisible(child).as_bool() && r.left > tr.left && r.left < tr.right
                && r.right > r.left && r.top < tr.bottom && r.bottom > tr.top
                && r.bottom - r.top <= tr.bottom - tr.top + 2).then_some(r.left)
        })
        .unwrap_or_else(|| {
            let primary = mi.dwFlags & MONITORINFOF_PRIMARY != 0;
            tr.right - px(if primary { 384.0 } else { 120.0 }, scale)
        });
    let buttons = button_strip(tray, tr);
    let position = Slot { tray: tr, centered, right, buttons, scale };
    fit(profile, fallbacks, |p| {
        let width = layout(scale, p).width;
        let rect = placement(tr, mi.rcMonitor, scale, width, left, widgets, right)?;
        position.inset(rect, left, p.inset)
    })
}

struct Slot {
    tray: RECT,
    centered: bool,
    right: i32,
    buttons: Option<RECT>,
    scale: f32,
}

impl Slot {
    fn inset(&self, mut target: (i32, i32, i32, i32), left: bool, inset: u32) -> Option<(i32, i32, i32, i32)> {
        let Self { tray: tr, centered, right, buttons, scale } = *self;
        let width = target.2;
        let shift = px([0., 16., 32., 64.][inset as usize], scale);
        target.0 += if left { shift } else { -shift };
        let center = tr.left + (tr.right - tr.left) / 2;
        // Reserve the Start area and the notification boundary. Some builds expose
        // a narrower button strip, while others report the whole taskbar.
        let mut start = if centered { center - px(64., scale) } else { tr.left };
        let mut end = if centered { center + px(64., scale) } else { tr.left + px(180., scale) };
        if let Some(buttons) = buttons {
            start = start.min(buttons.left);
            end = end.max(buttons.right);
        }
        if (left && target.0 + width > start) || (!left && target.0 < end) {
            return None;
        }
        if target.0 < tr.left || target.0 + width > right {
            return None;
        }
        Some(target)
    }
}

unsafe fn button_strip(tray: HWND, bounds: RECT) -> Option<RECT> {
    let rebar = FindWindowExW(Some(tray), None, w!("ReBarWindow32"), PCWSTR::null()).unwrap_or(tray);
    let host = FindWindowExW(Some(rebar), None, w!("MSTaskSwWClass"), PCWSTR::null()).unwrap_or(rebar);
    let list = FindWindowExW(Some(host), None, w!("MSTaskListWClass"), PCWSTR::null()).ok()?;
    let mut r = RECT::default();
    GetWindowRect(list, &mut r).ok()?;
    (IsWindowVisible(list).as_bool()
        && r.right > r.left
        && r.right - r.left < (bounds.right - bounds.left) * 3 / 4)
        .then_some(r)
}

fn placement(
    tray: RECT,
    screen: RECT,
    scale: f32,
    width: i32,
    left: bool,
    widgets: bool,
    right: i32,
) -> Option<(i32, i32, i32, i32)> {
    let height = tray.bottom - tray.top;
    // Ignore auto-hidden, off-monitor or transient zero-sized taskbars.
    if height < px(24.0, scale) || tray.bottom > screen.bottom + 1 || tray.top < screen.top - 1 {
        return None;
    }
    // Match the 5 DIP Quick Settings gutters on a standard 48 DIP taskbar.
    let h = px(38., scale).min(height - 2 * px(1., scale));
    let y = tray.top + (height - h) / 2;
    let start = tray.left.max(screen.left) + px(if widgets { 220.0 } else { 8.0 }, scale);
    let end = right.min(tray.right).min(screen.right) - px(8.0, scale);
    let x = if left { start } else { end - width };
    (x >= start && x + width <= end).then_some((x, y, width, h))
}

unsafe fn paint(hwnd: HWND) {
    let mut ps = PAINTSTRUCT::default();
    let _ = BeginPaint(hwnd, &mut ps);
    let mut rc = RECT::default();
    let _ = GetClientRect(hwnd, &mut rc);
    let scale = GetDpiForWindow(hwnd) as f32 / 96.0;
    let bar = bars::find(hwnd);
    let profile = bar.map(bars::Bar::fitted).unwrap_or_default();
    let stack = bar.is_some_and(|b| vertical_taskbar(b.tray));
    let _ = widget::present(hwnd, rc, scale, profile, stack);
    let _ = EndPaint(hwnd, &ps);
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    crate::icon::handle(hwnd, msg, wp);
    match msg {
        WM_PAINT => paint(hwnd),
        WM_ERASEBKGND => return LRESULT(1),
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE),
        WM_LBUTTONUP if !focus_modal() => {menu::detach(hwnd); popup::toggle(hwnd);}
        WM_RBUTTONUP => context_menu(hwnd, false),
        WM_DPICHANGED | WM_DISPLAYCHANGE | WM_SETTINGCHANGE => {
            SHELL_ALIGNMENT.set(None);
            skin::invalidate();
            update_position(hwnd);
        }
        WM_APP_TRAY_MOVED => {
            bars::set_pending(hwnd, false);
            update_position(hwnd);
        }
        WM_TIMER if wp.0 == TRAY_SETTLE_TIMER => {
            let _ = KillTimer(Some(hwnd), TRAY_SETTLE_TIMER);
            update_position(hwnd);
        }
        WM_APP_SIDE_READY => {
            if bars::find(hwnd).is_some_and(|b| b.tray.0 as usize == wp.0) {
                update_position(hwnd);
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
        }
        WM_APP_APPBAR if matches!(wp.0 as u32, ABN_FULLSCREENAPP | ABN_POSCHANGED) => {
            fullscreen::invalidate();
            update_position(hwnd);
        }
        WM_SHOWWINDOW if wp.0 == 0 => welcome::detach(hwnd),
        WM_MOVE | WM_SIZE => welcome::detach(hwnd),
        WM_DESTROY => {
            menu::detach(hwnd);
            welcome::detach(hwnd);
            appbar(hwnd, ABM_REMOVE);
            if let Some(bar) = bars::find(hwnd) {
                bar.geometry.stop();
                vertical::forget(bar.tray);
            }
            bars::forget(hwnd);
        }
        m if m == TASKBAR_CREATED.get() => {
            reload_displays();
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
