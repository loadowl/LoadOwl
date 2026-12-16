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
pub(crate) use menu::{keyboard_menu, preview};
use skin::Palette;

pub(crate) unsafe fn redraw() {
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

const LABELS: [&str; 8] = ["CPU", "GPU", "VRAM", "RAM", "PWR", "TEMP", "↓", "↑"];
const BASE_MASK: u32 = 0b0011_1111;
const NETWORK_MASK: u32 = 0b1100_0000;
const ID_SHOW: usize = 120; // + index into LABELS

/// One bit per entry of LABELS. Existing global choices seed new display profiles.
const DEFAULT_SHOWN: u32 = 0b11_1011;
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

/// With left-aligned taskbar icons the Start button is at the left edge, so the bar can't go there.
pub(crate) fn taskbar_centered() -> bool {
    read_dword(EXPLORER_KEY, w!("TaskbarAl")) != Some(0)
}

pub fn sync() -> Result<()> {
    unsafe {
        fullscreen::refresh();
        bars::reconcile(&displays::selected(&displays::inventory()))
    }
}

pub fn reload_displays() {
    displays::invalidate();
}

pub(crate) fn palette(anchor: HWND) -> Palette {
    Palette::resolve(bars::find(anchor).map(|bar| bar.profile).unwrap_or_default())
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
    if let Err(err) = SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA) {
        let _ = DestroyWindow(hwnd);
        return Err(err);
    }
    round_corners(hwnd, DWMWCP_ROUNDSMALL);
    TASKBAR_CREATED.set(RegisterWindowMessageW(w!("TaskbarCreated")));
    appbar(hwnd, ABM_NEW);
    let profile = Profile::load(id);
    Ok(bars::Bar { hwnd, tray, detached, id, profile, paint_metrics: profile.bits(), paint_compact: profile.compact })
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
}

pub(crate) unsafe fn quit() {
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
    label_w: [i32; LABELS.len()],
    value_w: [i32; LABELS.len()],
    width: i32,
}

fn font(scale: f32) -> Font {
    Font::new(px(14.0, scale), 700)
}

fn layout(scale: f32, profile: Profile) -> Layout {
    let f = font(scale);
    let c = Canvas::new(1, 1);
    c.font(&f);
    let p = |v| px(v, scale);
    let mut label_w = LABELS.map(|l| c.measure(l).0);
    // Reserve the widest tag so source changes never move the overlay.
    for (i, labels) in [
        (4, &["APU", "SKT", "BAT", "PKG", "CORE", "CPU", "GPU", "SYS"][..]),
        (5, &["ZONE", "GPU°"][..]),
    ] {
        for tag in labels {
            label_w[i] = label_w[i].max(c.measure(tag).0);
        }
    }
    // Fixed slots prevent jitter as percentages, watts and temperatures change.
    let mut value_w = ["100%", "100%", "100%", "100%", "9999W", "399°F", "", ""].map(|v| c.measure(v).0);
    if profile.effective() & NETWORK_MASK != 0 {
        let rate_width = [">999 TB/s", "999 MB/s", "999 GB/s", "999 KB/s"].map(|s| c.measure(s).0).into_iter().max().unwrap();
        value_w[6..].fill(rate_width);
    }
    let (pad, gap_label, gap_item) =
        if profile.compact { (p(7.0), p(3.0), p(8.0)) } else { (p(12.0), p(6.0), p(16.0)) };
    let n = (0..LABELS.len()).filter(|&i| profile.shown(i)).count() as i32;
    let width = 2 * pad
        + (0..LABELS.len()).filter(|&i| profile.shown(i)).map(|i| label_w[i] + value_w[i]).sum::<i32>()
        + n * gap_label
        + (n - 1) * gap_item;
    Layout { pad, gap_label, gap_item, label_w, value_w, width }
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
        let mut profile = bar.profile;
        let mut rect = target_rect(tray, profile);
        // Windows may shrink the available slot on resume or after docking.
        // Try the edge without an inset, then a compact bar. Never overwrite the preference.
        if rect.is_none() && IsWindowVisible(tray).as_bool() && !fullscreen::active(tray) {
            if profile.inset != 0 {
                profile.inset = 0;
                rect = target_rect(tray, profile);
            }
            if rect.is_none() && !profile.compact {
                profile.compact = true;
                rect = target_rect(tray, profile);
            }
        }
        if rect.is_none() && profile.effective() & NETWORK_MASK != 0 {
            // Preserve the requested speeds on narrow taskbars if possible.
            let saved = profile;
            profile.metrics &= 15;
            rect = target_rect(tray, profile);
            if rect.is_none() && saved.effective() & BASE_MASK != 0 {
                profile = saved;
                profile.directions = 0;
                rect = target_rect(tray, profile);
            }
        }
        if rect.is_none() && profile.metrics & 48 != 0 && profile.metrics & 15 != 0 {
            // Retain a way to open settings on a narrow taskbar. Sensor details remain in the panel.
            profile.metrics &= 15;
            rect = target_rect(tray, profile);
        }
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

unsafe fn target_rect(tray: HWND, profile: Profile) -> Option<(i32, i32, i32, i32)> {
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
    let width = layout(scale, profile).width;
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
            (IsWindowVisible(child).as_bool() && r.left > tr.left && r.left < tr.right).then_some(r.left)
        })
        .unwrap_or_else(|| {
            let primary = mi.dwFlags & MONITORINFOF_PRIMARY != 0;
            tr.right - px(if primary { 300.0 } else { 120.0 }, scale)
        });
    let rect = placement(tr, mi.rcMonitor, scale, width, left, widgets, right)?;
    let buttons = button_strip(tray, tr);
    let position = Slot { tray: tr, centered, right, buttons, scale };
    position.inset(rect, left, profile.inset)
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
    let h = (height - px(12.0, scale)).max(px(24.0, scale)).min(height);
    let y = tray.top + (height - h) / 2;
    let start = tray.left.max(screen.left) + px(if widgets { 220.0 } else { 8.0 }, scale);
    let end = right.min(tray.right).min(screen.right) - px(8.0, scale);
    let x = if left { start } else { end - width };
    (x >= start && x + width <= end).then_some((x, y, width, h))
}

unsafe fn paint(hwnd: HWND) {
    let mut ps = PAINTSTRUCT::default();
    let hdc = BeginPaint(hwnd, &mut ps);
    let mut rc = RECT::default();
    let _ = GetClientRect(hwnd, &mut rc);
    let scale = GetDpiForWindow(hwnd) as f32 / 96.0;
    let profile = bars::find(hwnd).map(|b| Profile { compact: b.paint_compact, metrics: b.paint_metrics & BASE_MASK, directions: b.paint_metrics >> 6, ..b.profile }).unwrap_or_default();
    draw_bar(hdc, rc, scale, profile);
    let _ = EndPaint(hwnd, &ps);
}

/// Use the taskbar renderer for the live Settings preview as well.
pub(crate) fn draw_bar(hdc: HDC, rc: RECT, scale: f32, profile: Profile) {
    let mut l = layout(scale, profile);
    // A Settings preview can be narrower than the real taskbar.
    if !profile.compact && l.width > rc.right {
        l = layout(scale, Profile { compact: true, ..profile });
    }
    let colors = Palette::resolve(profile);

    let f = font(scale);
    let c = Canvas::new(rc.right, rc.bottom);
    c.fill(0, 0, c.w, c.h, colors.bg);
    if colors.contrast {
        let line = px(1.0, scale).max(1);
        c.fill(0, 0, c.w, line, colors.text);
        c.fill(0, c.h - line, c.w, line, colors.text);
    }
    c.font(&f);

    let vals = with_monitor(|m| {
        let g = m.snap.main_gpu();
        [
            m.snap.cpu,
            g.map(|g| g.util),
            g.map(|g| g.vram_pct()),
            Some(m.snap.ram_pct()),
        ]
    })
    .unwrap_or([None; 4]);

    let y = (c.h - c.measure("0").1) / 2;
    let mut x = l.pad;
    for (i, label) in LABELS.iter().enumerate().filter(|&(i, _)| profile.shown(i)) {
        let sensor = if matches!(i,4|5) {
            with_monitor(|m| m.sensors.reading(i==4))
        } else { None };
        c.text(
            x,
            y,
            sensor.as_ref().map_or(*label, |r| r.0),
            if profile.accent == 4 {
                colors.dim
            } else {
                colors.accent
            },
        );
        x += l.label_w[i] + l.gap_label + l.value_w[i];
        if i >= 6 {
            let speed = with_monitor(|m| m.network.rate(i == 7)).unwrap_or_else(|| "–".into());
            c.text_right(x, y, &speed, colors.text);
            x += l.gap_item;
            continue;
        }
        let (text, value) = if i >= 4 {
            sensor.map(|(_, text, value)| (text, value)).unwrap_or_else(|| ("–".into(), None))
        } else {
            (
                vals[i].map_or_else(|| "–".into(), |v| format!("{v:.0}%")),
                vals[i].map(f64::from),
            )
        };
        let level = value.map_or(0, |v| {
            profile.limits[i].level(if i == 5 { v * 9. } else { v })
        });
        let ink = if value.is_some() {
            colors.load_color(level)
        } else {
            colors.dim
        };
        c.text_right(x, y, &text, ink);
        if level > 0 {
            let line = px(if level == 2 { 3. } else { 1. }, scale).max(1);
            c.fill(
                x - l.value_w[i],
                y + c.measure("0").1,
                l.value_w[i],
                line,
                ink,
            );
        }
        x += l.gap_item;
    }
    c.blit(hdc);
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    crate::icon::handle(hwnd, msg, wp);
    match msg {
        WM_PAINT => paint(hwnd),
        WM_ERASEBKGND => return LRESULT(1),
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE),
        WM_LBUTTONUP => popup::toggle(hwnd),
        WM_RBUTTONUP => context_menu(hwnd, false),
        WM_DPICHANGED | WM_DISPLAYCHANGE | WM_SETTINGCHANGE => update_position(hwnd),
        WM_APP_APPBAR if wp.0 as u32 == ABN_FULLSCREENAPP => update_position(hwnd),
        WM_DESTROY => {
            appbar(hwnd, ABM_REMOVE);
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
