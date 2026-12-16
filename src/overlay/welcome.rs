//! A single, non-activating first-run hint. Its entire animation lives on the UI thread.
use super::*;
use crate::gdi::{premultiplied, Layer};
use std::{cell::RefCell, time::Instant};

const PENDING: PCWSTR = w!("WelcomePending");
const TIP_CLASS: PCWSTR = w!("LoadOwl.Welcome");
const FRAME: usize = 1;
const LIFE: u64 = 10_000;
const FADE: u64 = 200;
const PULSE: u64 = 850;

thread_local! {
    static WAITING: Cell<bool> = const { Cell::new(false) };
    static ACTIVE: RefCell<Option<Tip>> = const { RefCell::new(None) };
}

// Check before any other setup can create the preferences key. An existing
// profile without this marker predates the hint and should never be prompted.
pub(crate) unsafe fn initialize() {
    let mut key = HKEY::default();
    let fresh = match RegOpenKeyExW(HKEY_CURRENT_USER, SETTINGS_KEY, None, KEY_READ, &mut key) {
        ERROR_SUCCESS => {
            let _ = RegCloseKey(key);
            read_dword(SETTINGS_KEY, PENDING) == Some(1)
        }
        ERROR_FILE_NOT_FOUND => {
            write_setting(SETTINGS_KEY, PENDING, 1);
            true
        }
        _ => false,
    };
    WAITING.set(fresh);
}

fn acknowledge() {
    if WAITING.replace(false) {
        write_setting(SETTINGS_KEY, PENDING, 0);
    }
}

pub(crate) fn tick() {
    if WAITING.get() {
        unsafe {
            show(HWND::default());
        }
    }
}

pub(crate) unsafe fn replay(settings: HWND) -> bool {
    close();
    show(settings)
}

pub(crate) fn dismiss() {
    // Someone who already found the widget doesn't need a delayed hint.
    acknowledge();
    close();
}

pub(super) fn detach(anchor: HWND) {
    if ACTIVE.with_borrow(|slot| slot.as_ref().is_some_and(|t| t.anchor == anchor)) {
        close();
    }
}

fn close() {
    if let Some(tip) = ACTIVE.take() {
        unsafe {
            let _ = KillTimer(Some(tip.window), FRAME);
            let _ = DestroyWindow(tip.window);
        }
    }
}

unsafe fn show(settings: HWND) -> bool {
    let preferred = MonitorFromWindow(settings, MONITOR_DEFAULTTOPRIMARY);
    let mut candidates = bars::current();
    candidates
        .sort_by_key(|bar| MonitorFromWindow(bar.tray, MONITOR_DEFAULTTONEAREST) != preferred);
    for bar in candidates {
        if !IsWindowVisible(bar.hwnd).as_bool() || fullscreen::active(bar.tray) {
            continue;
        }
        if let Ok(tip) = Tip::new(bar) {
            ACTIVE.replace(Some(tip));
            acknowledge();
            return true;
        }
    }
    false
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Edge {
    Top,
    Bottom,
    Left,
    Right,
}

#[derive(Clone, Copy)]
struct Layout {
    edge: Edge,
    card: RECT,
    anchor: RECT,
    bounds: RECT,
}

fn layout(screen: RECT, work: RECT, tray: RECT, anchor: RECT, s: f32) -> Option<Layout> {
    let p = |v| px(v, s);
    let edge = if vertical::is_side(tray) {
        if tray.left - screen.left < screen.right - tray.right {
            Edge::Left
        } else {
            Edge::Right
        }
    } else if tray.top - screen.top < screen.bottom - tray.bottom {
        Edge::Top
    } else {
        Edge::Bottom
    };
    let (w, h, gap, pad) = (p(320.), p(148.), p(14.), p(10.));
    let cx = (anchor.left + anchor.right) / 2;
    let cy = (anchor.top + anchor.bottom) / 2;
    if work.right - work.left < w + 2 * pad || work.bottom - work.top < h + 2 * pad {
        return None;
    }
    let x = match edge {
        Edge::Left => tray.right.max(work.left) + gap,
        Edge::Right => tray.left.min(work.right) - gap - w,
        _ => (cx - w / 2).clamp(work.left + pad, work.right - w - pad),
    };
    let y = match edge {
        Edge::Top => tray.bottom.max(work.top) + gap,
        Edge::Bottom => tray.top.min(work.bottom) - gap - h,
        _ => (cy - h / 2).clamp(work.top + pad, work.bottom - h - pad),
    };
    if x < work.left || x + w > work.right || y < work.top || y + h > work.bottom {
        return None;
    }
    let card = RECT {
        left: x,
        top: y,
        right: x + w,
        bottom: y + h,
    };
    let bounds = RECT {
        left: (x - pad).min(anchor.left - p(5.)).max(screen.left),
        top: (y - pad).min(anchor.top - p(5.)).max(screen.top),
        right: (x + w + pad).max(anchor.right + p(5.)).min(screen.right),
        bottom: (y + h + pad).max(anchor.bottom + p(5.)).min(screen.bottom),
    };
    Some(Layout {
        edge,
        card,
        anchor,
        bounds,
    })
}

// Signed distance from a rounded rectangle, negative on the inside.
fn distance(r: RECT, x: f32, y: f32, radius: f32) -> f32 {
    let dx = (r.left as f32 - x).max(x - r.right as f32) + radius;
    let dy = (r.top as f32 - y).max(y - r.bottom as f32) + radius;
    dx.max(0.).hypot(dy.max(0.)) + dx.max(dy).min(0.) - radius
}

struct Tip {
    window: HWND,
    anchor: HWND,
    origin: RECT,
    started: Instant,
    animated: bool,
    layer: Layer,
    glow: Vec<(usize, u8)>,
    accent: u32,
    card: RECT,
}

fn animation(ms: u64, animated: bool) -> (u8, f32) {
    if !animated {
        return (255, 0.);
    }
    let opacity = ms.min(LIFE.saturating_sub(ms)).min(FADE) * 255 / FADE;
    let strength = if (FADE..FADE + PULSE * 2).contains(&ms) {
        let phase = (ms - FADE) as f32 / PULSE as f32;
        (phase * std::f32::consts::PI).sin().powi(2)
    } else {
        0.
    };
    (opacity as u8, strength)
}

impl Tip {
    unsafe fn new(bar: bars::Bar) -> Result<Self> {
        let s = GetDpiForWindow(bar.hwnd).max(96) as f32 / 96.;
        let mut anchor = RECT::default();
        let mut tray = RECT::default();
        GetWindowRect(bar.hwnd, &mut anchor)?;
        GetWindowRect(bar.tray, &mut tray)?;
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        GetMonitorInfoW(
            MonitorFromWindow(bar.tray, MONITOR_DEFAULTTONEAREST),
            &mut info,
        )
        .ok()?;
        let l = layout(info.rcMonitor, info.rcWork, tray, anchor, s)
            .ok_or_else(|| windows::core::Error::from(E_FAIL))?;
        let b = l.bounds;
        let (w, h) = (b.right - b.left, b.bottom - b.top);
        let mut layer = Layer::new(w, h)?;
        let colors = Palette::resolve(bar.profile);
        let mut motion = BOOL(0);
        let animated = !colors.contrast
            && SystemParametersInfoW(
                SPI_GETCLIENTAREAANIMATION,
                0,
                Some(std::ptr::from_mut(&mut motion).cast()),
                Default::default(),
            )
            .is_ok()
            && motion.as_bool();
        let glow = render(&mut layer, l, s, colors, animated)?;
        let instance = GetModuleHandleW(None)?.into();
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(proc),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            hInstance: instance,
            lpszClassName: TIP_CLASS,
            ..Default::default()
        };
        RegisterClassExW(&wc);
        let title = HSTRING::from(tr!(
            "Welcome to LoadOwl! Click the widget for the dashboard. Right-click for settings.",
            "Chào mừng đến với LoadOwl! Nhấp để xem tổng quan. Nhấp chuột phải để mở cài đặt."
        ));
        let window = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_LAYERED | WS_EX_TOOLWINDOW,
            TIP_CLASS,
            &title,
            WS_POPUP,
            b.left,
            b.top,
            w,
            h,
            None,
            None,
            Some(instance),
            None,
        )?;
        let tip = Self {
            window,
            anchor: bar.hwnd,
            origin: anchor,
            started: Instant::now(),
            animated,
            layer,
            glow,
            accent: skin::system_accent().0.swap_bytes() >> 8,
            card: l.card,
        };
        if let Err(e) = tip
            .layer
            .show(window, if animated { 1 } else { 255 })
            .and_then(|_| {
                SetWindowPos(
                    window,
                    Some(HWND_TOPMOST),
                    b.left,
                    b.top,
                    w,
                    h,
                    SWP_NOACTIVATE | SWP_SHOWWINDOW,
                )
            })
        {
            let _ = DestroyWindow(window);
            return Err(e);
        }
        if SetTimer(
            Some(window),
            FRAME,
            if animated { 30 } else { LIFE as u32 },
            None,
        ) == 0
        {
            let _ = DestroyWindow(window);
            return Err(windows::core::Error::from_thread());
        }
        Ok(tip)
    }

    unsafe fn frame(&mut self) -> bool {
        let ms = self.started.elapsed().as_millis() as u64;
        let mut rect = RECT::default();
        if ms >= LIFE
            || !IsWindowVisible(self.anchor).as_bool()
            || GetWindowRect(self.anchor, &mut rect).is_err()
            || rect != self.origin
        {
            return false;
        }
        let (alpha, strength) = animation(ms, self.animated);
        let Ok(pixels) = self.layer.pixels() else {
            return false;
        };
        for &(index, weight) in &self.glow {
            pixels[index] = premultiplied(self.accent, (weight as f32 * strength).round() as u32);
        }
        // Sleep through the static part, then wake just for the fade-out.
        let interval = if !self.animated {
            LIFE - ms
        } else if (FADE + 2 * PULSE..LIFE - FADE).contains(&ms) {
            LIFE - FADE - ms
        } else {
            30
        };
        self.layer.show(self.window, alpha).is_ok()
            && SetTimer(Some(self.window), FRAME, interval as u32, None) != 0
    }
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_TIMER if wp.0 == FRAME => {
            let Some(mut tip) = ACTIVE.take() else {
                return LRESULT(0);
            };
            let keep = tip.window != hwnd || tip.frame();
            ACTIVE.replace(Some(tip));
            if !keep {
                close();
            }
        }
        WM_NCHITTEST => {
            let point = POINT {
                x: lp.0 as i16 as i32,
                y: (lp.0 >> 16) as i16 as i32,
            };
            let inside = ACTIVE.with_borrow(|a| {
                a.as_ref()
                    .is_some_and(|t| PtInRect(&t.card, point).as_bool())
            });
            return LRESULT(if inside {
                HTCLIENT as isize
            } else {
                HTTRANSPARENT as isize
            });
        }
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE),
        WM_LBUTTONUP | WM_RBUTTONUP | WM_CLOSE => close(),
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    LRESULT(0)
}

fn render(
    layer: &mut Layer,
    l: Layout,
    s: f32,
    colors: Palette,
    animated: bool,
) -> Result<Vec<(usize, u8)>> {
    let Layout {
        edge,
        card,
        anchor,
        bounds,
    } = l;
    let c = layer.canvas();
    let p = |v| px(v, s);
    let x = card.left - bounds.left;
    let y = card.top - bounds.top;
    let w = card.right - card.left;
    let title = Font::new(p(tr!(17., 15.)), 600);
    let regular = Font::new(p(14.), 400);
    let bold = Font::new(p(14.), 600);
    let close = Font::new(p(20.), 400);
    c.fill(0, 0, c.w, c.h, colors.bg);
    c.owl(x + p(14.), y + p(12.), p(28.));
    c.font(&title);
    c.text(
        x + p(50.),
        y + p(14.),
        tr!("Welcome to LoadOwl!", "Chào mừng đến với LoadOwl!"),
        colors.text,
    );
    c.font(&close);
    c.text_right(x + w - p(14.), y + p(9.), "×", colors.dim);
    c.font(&regular);
    c.text(
        x + p(18.),
        y + p(46.),
        tr!(
            env!("CARGO_PKG_DESCRIPTION"),
            "Thông số máy tính ngay trên thanh tác vụ."
        ),
        colors.dim,
    );
    c.fill(
        x + p(18.),
        y + p(76.),
        w - 2 * p(18.),
        p(1.),
        colors.divider,
    );
    for (row, gesture, action) in [
        (
            86.,
            tr!("Click", "Nhấp chuột"),
            tr!("Open dashboard", "Mở bảng tổng quan"),
        ),
        (
            113.,
            tr!("Right-click", "Nhấp chuột phải"),
            tr!("Settings and more", "Cài đặt và tùy chọn"),
        ),
    ] {
        c.font(&bold);
        c.text(x + p(18.), y + p(row), gesture, colors.text);
        c.font(&regular);
        c.text(x + p(147.), y + p(row), action, colors.text);
    }
    c.release_font();
    let width = c.w as usize;
    let mut glow = Vec::new();
    let cx =
        ((anchor.left + anchor.right) / 2).clamp(card.left + p(20.), card.right - p(20.)) as f32;
    let cy =
        ((anchor.top + anchor.bottom) / 2).clamp(card.top + p(20.), card.bottom - p(20.)) as f32;
    let bg = colors.bg.0.swap_bytes() >> 8;
    let stroke = colors.divider.0.swap_bytes() >> 8;
    for (index, pixel) in layer.pixels()?.iter_mut().enumerate() {
        let x = bounds.left as f32 + (index % width) as f32 + 0.5;
        let y = bounds.top as f32 + (index / width) as f32 + 0.5;
        let (outward, along) = match edge {
            Edge::Left => (card.left as f32 - x, y - cy),
            Edge::Right => (x - card.right as f32, y - cy),
            Edge::Top => (card.top as f32 - y, x - cx),
            Edge::Bottom => (y - card.bottom as f32, x - cx),
        };
        let mut d = distance(card, x, y, p(9.) as f32);
        if outward >= -2. * s && along.abs() <= 12. * s {
            d = d.min((outward + along.abs() - 9. * s) * std::f32::consts::FRAC_1_SQRT_2);
        }
        if d <= -s {
            *pixel |= 0xff000000;
        } else if d < 0.5 {
            let alpha = ((0.5 - d).min(1.) * 255.) as u32;
            *pixel = premultiplied(if d < -0.85 * s { bg } else { stroke }, alpha);
        } else {
            let shadow = if colors.contrast {
                0.
            } else {
                (1. - d / (9. * s)).max(0.).powi(2) * 45.
            };
            *pixel = (shadow as u32) << 24;
            if animated {
                let rim = distance(anchor, x, y, 4. * s) / s;
                if (0.0..4.5).contains(&rim) {
                    glow.push((
                        index,
                        ((1. - (rim - 1.).max(0.) / 3.5).powi(2) * 190.) as u8,
                    ));
                }
            }
        }
    }
    Ok(glow)
}

#[cfg(test)]
pub(super) unsafe fn exercise(tray: HWND, anchor: HWND) {
    let active = || ACTIVE.with_borrow(|a| a.as_ref().map(|tip| tip.window));
    assert!(WAITING.get());
    tick();
    assert!(active().is_none());
    assert_eq!(read_dword(SETTINGS_KEY, PENDING), Some(1));
    initialize();
    let before = GetForegroundWindow();
    SetWindowPos(
        tray,
        None,
        0,
        0,
        0,
        0,
        SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW,
    )
    .unwrap();
    update_position(anchor);
    assert!(IsWindowVisible(anchor).as_bool(), "Test overlay is hidden");
    tick();
    let tip = active().expect("First visible overlay gets a welcome tip");
    assert!(IsWindowVisible(tip).as_bool());
    assert_eq!(GetForegroundWindow(), before);
    assert_eq!(read_dword(SETTINGS_KEY, PENDING), Some(0));
    tick();
    assert_eq!(active(), Some(tip));
    SendMessageW(tip, WM_LBUTTONUP, None, None);
    assert!(active().is_none());
    assert!(!IsWindow(Some(tip)).as_bool());
    initialize();
    tick();
    assert!(active().is_none());
    assert!(replay(HWND::default()));
    let replayed = active().unwrap();
    ACTIVE
        .with_borrow_mut(|a| a.as_mut().unwrap().started -= std::time::Duration::from_millis(LIFE));
    SendMessageW(replayed, WM_TIMER, Some(WPARAM(FRAME)), None);
    assert!(active().is_none());
    assert!(replay(HWND::default()));
    let _ = ShowWindow(tray, SW_HIDE);
    update_position(anchor);
    assert!(active().is_none());
    // Prior releases already have settings and no welcome marker.
    RegDeleteKeyValueW(HKEY_CURRENT_USER, SETTINGS_KEY, PENDING)
        .ok()
        .unwrap();
    initialize();
    assert!(!WAITING.get());
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn two_pulses_then_rest_and_fade() {
        let frame = |ms| animation(ms, true);
        assert_eq!(frame(0), (0, 0.));
        assert_eq!(frame(FADE), (255, 0.));
        assert!(frame(FADE + PULSE / 2).1 > 0.99);
        assert!(frame(FADE + PULSE).1 < 0.001);
        assert!(frame(FADE + PULSE + PULSE / 2).1 > 0.99);
        assert_eq!(frame(FADE + 2 * PULSE), (255, 0.));
        assert_eq!(frame(LIFE - FADE), (255, 0.));
        assert_eq!(frame(LIFE), (0, 0.));
        for ms in [0, 625, 1475, 3000, 9900] {
            assert_eq!(animation(ms, false), (255, 0.));
        }
    }
    #[test]
    fn keeps_card_in_work_area_on_every_edge() {
        for scale in [1., 1.25, 1.5, 2., 2.25] {
            let p = |n| px(n, scale);
            let screen = RECT {
                left: -p(1280.),
                top: -p(120.),
                right: 0,
                bottom: p(600.),
            };
            for edge in [Edge::Top, Edge::Bottom, Edge::Left, Edge::Right] {
                let mut tray = screen;
                let mut work = screen;
                match edge {
                    Edge::Top => {
                        tray.bottom = tray.top + p(48.);
                        work.top = tray.bottom;
                    }
                    Edge::Bottom => {
                        tray.top = tray.bottom - p(48.);
                        work.bottom = tray.top;
                    }
                    Edge::Left => {
                        tray.right = tray.left + p(48.);
                        work.left = tray.right;
                    }
                    Edge::Right => {
                        tray.left = tray.right - p(48.);
                        work.right = tray.left;
                    }
                }
                let mut anchor = tray;
                if vertical::is_side(tray) {
                    anchor.top = anchor.bottom - p(88.);
                } else {
                    anchor.left = anchor.right - p(124.);
                }
                let l = layout(screen, work, tray, anchor, scale).unwrap();
                assert_eq!(l.edge, edge);
                assert!(
                    l.card.left >= work.left
                        && l.card.top >= work.top
                        && l.card.right <= work.right
                        && l.card.bottom <= work.bottom
                );
                assert!(
                    l.bounds.left >= screen.left
                        && l.bounds.top >= screen.top
                        && l.bounds.right <= screen.right
                        && l.bounds.bottom <= screen.bottom
                );
            }
        }
    }
}
