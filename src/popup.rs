//! Detail panel shown when the bar is clicked. CPU, RAM and C: on the left, GPUs and system details on the right.
//! Closes on focus loss or Esc.

mod disk;
mod sensors;
#[cfg(test)]
pub(crate) use sensors::{exercise_actions, exercise_sensors, measure_sensors};
use std::cell::Cell;

use windows::core::{w, Result, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::DWMWCP_ROUND;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::UI::HiDpi::GetDpiForWindow;

use windows::Win32::UI::WindowsAndMessaging::*;

use crate::gdi::{blend, px, round_corners, Canvas, Font};
use crate::metrics::{Monitor, Ring, ENGINE_LABELS};
use crate::{with_monitor, POPUP};

const CLASS: PCWSTR = w!("LoadOwl.Popup");

use crate::overlay::{self, skin::Palette};

const COL_W: f32 = 300.0;
const GUTTER: f32 = 32.0;
const PAD: f32 = 16.0;

// This window lives for the whole session, even when hidden or between displays.
pub(crate) const TIMER_TICK: usize = 1;

thread_local! {
    static DRAW_SCALE: Cell<f32> = const { Cell::new(1.0) };
    static ANCHOR: Cell<HWND> = Cell::new(HWND::default());
    static HIDDEN_AT: Cell<u64> = const { Cell::new(0) };
}

pub unsafe fn create(hinst: HINSTANCE) -> Result<HWND> {
    let wc = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        lpfnWndProc: Some(wndproc),
        hInstance: hinst,
        hCursor: LoadCursorW(None, IDC_ARROW)?,
        lpszClassName: CLASS,
        ..Default::default()
    };
    RegisterClassExW(&wc);
    let hwnd = CreateWindowExW(
        WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
        CLASS,
        w!("LoadOwl"),
        WS_POPUP,
        0,
        0,
        10,
        10,
        None,
        None,
        Some(hinst),
        None,
    )?;
    round_corners(hwnd, DWMWCP_ROUND);
    if SetTimer(Some(hwnd), TIMER_TICK, 1000, None) == 0 {
        let error = windows::core::Error::from_thread();
        let _ = DestroyWindow(hwnd);
        return Err(error);
    }
    Ok(hwnd)
}

pub fn detach(bar: HWND) {
    if ANCHOR.get() == bar {
        close();
        ANCHOR.set(HWND::default());
    }
}

pub fn toggle(bar: HWND) {
    let p = POPUP.get();
    unsafe {
        if ANCHOR.get() == bar {
            if IsWindowVisible(p).as_bool() {
                hide(p);
                return;
            }
            // A click can first deactivate the panel. Debounce only the same bar.
            if GetTickCount64().saturating_sub(HIDDEN_AT.get()) < 250 {
                return;
            }
        }
        sensors::reset();
        ANCHOR.set(bar);
        place(p);
        let _ = InvalidateRect(Some(p), None, false);
        let _ = ShowWindow(p, SW_SHOW);
        let _ = SetForegroundWindow(p);
    }
}

/// Close if open (the menu hangs off this window, so it must not stay on top of it).
pub fn close() {
    let p = POPUP.get();
    unsafe {
        if IsWindowVisible(p).as_bool() {
            hide(p);
        }
    }
}

/// Called every second: refresh if open.
pub fn refresh() {
    let p = POPUP.get();
    unsafe {
        if IsWindowVisible(p).as_bool() {
            place(p);
            let _ = InvalidateRect(Some(p), None, false);
        }
    }
}

unsafe fn hide(p: HWND) {
    disk::clear();
    sensors::reset();
    let _ = ShowWindow(p, SW_HIDE);
    HIDDEN_AT.set(GetTickCount64());
}

fn scale() -> f32 {
    unsafe { GetDpiForWindow(ANCHOR.get()).max(96) as f32 / 96.0 }
}

fn width(s: f32) -> i32 {
    px(2.0 * PAD + 2.0 * COL_W + GUTTER, s)
}

/// Place the popup just above the bar, aligned with its outer edge, kept inside the work area.
unsafe fn place(p: HWND) {
    if crate::features::enabled(crate::features::DISK_SPACE) && !sensors::expanded() {
        disk::refresh(GetTickCount64());
    }
    let mut a = RECT::default();
    let _ = GetWindowRect(ANCHOR.get(), &mut a);
    let mut mi = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let _ = GetMonitorInfoW(MonitorFromRect(&a, MONITOR_DEFAULTTONEAREST), &mut mi);
    let work = mi.rcWork;
    let mut s = scale();
    let gap = px(8.0, s);
    let available_w = (work.right - work.left - 2 * gap).max(1);
    let available_h = (a.top.min(work.bottom) - work.top - 2 * gap).max(1);
    let measure = |s| {
        let c = Canvas::new(width(s), 1);
        with_monitor(|m| draw(&c, s, m)).unwrap_or(px(200.0, s))
    };
    let mut h = measure(s);
    if available_h > 1 && (h > available_h || width(s) > available_w) {
        // Fit the details to short laptop screens and tall multi-GPU panels.
        let fit = (available_h as f32 / h as f32).min(available_w as f32 / width(s) as f32);
        s = (s * fit * 0.97).max(0.5);
        h = measure(s);
    }
    DRAW_SCALE.set(s);
    let w = width(s);
    let mon = mi.rcMonitor;
    let x = if a.left - mon.left < mon.right - a.right {
        a.left
    } else {
        a.right - w
    };
    let x = x.min(work.right - w - gap).max(work.left + gap);
    let y = (a.top.min(work.bottom) - h - gap).max(work.top + gap);
    let _ = SetWindowPos(p, Some(HWND_TOPMOST), x, y, w, h, SWP_NOACTIVATE);
}

unsafe fn paint(hwnd: HWND) {
    let mut ps = PAINTSTRUCT::default();
    let hdc = BeginPaint(hwnd, &mut ps);
    let mut rc = RECT::default();
    let _ = GetClientRect(hwnd, &mut rc);
    let c = Canvas::new(rc.right, rc.bottom);
    with_monitor(|m| draw(&c, DRAW_SCALE.get(), m));
    c.blit(hdc);
    let _ = EndPaint(hwnd, &ps);
}

/// Draw all content and return the height needed. Call with a 1px-tall canvas to measure.
fn draw(c: &Canvas, s: f32, m: &Monitor) -> i32 {
    let profile = overlay::profile(ANCHOR.get());
    let colors = Palette::resolve(profile);
    let snap = &m.snap;
    c.fill(0, 0, c.w, c.h, colors.bg);
    let pad = px(PAD, s);
    let col_w = px(COL_W, s);
    let mut d = Doc::new(c, s, pad, col_w, colors);

    if sensors::expanded() {
        return sensors::details(&mut d, m, pad);
    }
    sensors::begin_dashboard(&d);
    // Left column
    let cpu = if snap.utility {
        tr!("CPU · Utility", "CPU · Hiệu năng")
    } else {
        tr!("CPU · Busy", "CPU · Bận")
    };
    if let Some(value) = snap.cpu {
        let level = profile.limits[0].level(value as f64);
        d.header(cpu, &load_status(value, level), colors.load_color(level));
    } else {
        d.header(cpu, "—", colors.dim);
    }
    let ghz = if snap.cpu_mhz > 0.0 {
        format!("{:.2} GHz", snap.cpu_mhz / 1000.0)
    } else {
        String::new()
    };
    let cpu_name = m.cpu_name.split_once(" w/ Radeon").map_or(m.cpu_name.as_str(), |v| v.0);
    d.line(cpu_name, &ghz);
    d.spark(&m.cpu_hist, colors.accent, None);
    if !snap.cores.is_empty() {
        d.cores(&snap.cores);
    }
    d.divider();
    d.header("RAM", &status(snap.ram_pct()), colors.ram);
    d.line(
        tr!("In use", "Đang dùng"),
        &format!("{} / {} GB", gb(snap.ram_used), gb(snap.ram_total)),
    );
    d.line(
        tr!("Available", "Còn trống"),
        &format!("{} GB", gb(snap.ram_total.saturating_sub(snap.ram_used))),
    );
    d.spark(&m.ram_hist, colors.ram, None);
    d.divider();
    let disk_space = crate::features::enabled(crate::features::DISK_SPACE);
    let system = tr!("System", "Hệ thống");
    let system_details = |d: &mut Doc| {
        d.line(tr!("Processes", "Tiến trình"), &thousands(snap.processes as u64));
        d.line(tr!("Up time", "Thời gian chạy"), &uptime(snap.uptime_s));
    };
    if disk_space {
        disk::draw(&mut d);
    } else {
        d.header(system, "", colors.text);
        system_details(&mut d);
    }
    if crate::features::enabled(crate::features::NETWORK) {
        d.divider();
        d.header(tr!("Network", "Mạng"), "", colors.accent);
        d.line(m.network.name(), "");
        d.line(tr!("Download", "Tải xuống"), &m.network.rate(false));
        d.line(tr!("Upload", "Tải lên"), &m.network.rate(true));
    }
    let left_h = d.y;

    // Right column
    d.x = pad + col_w + px(GUTTER, s);
    d.y = pad;
    if snap.gpus.is_empty() {
        d.header("GPU", "–", colors.dim);
        d.line(tr!("GPU information unavailable", "Không đọc được thông tin GPU"), "");
    }
    for (i, g) in snap.gpus.iter().enumerate() {
        if i > 0 {
            d.divider();
        }
        let title = if snap.gpus.len() > 1 {
            format!("GPU {i}")
        } else {
            "GPU".into()
        };
        d.header(&title, &status(g.util), colors.gpu);
        d.line(&g.name, "");
        for &(k, v) in &g.engines {
            if k == 0 {
                d.meter(ENGINE_LABELS[k], v, colors.gpu);
            }
        }
        d.line("VRAM", &format!("{} / {} GB", gb(g.vram_used), gb(g.vram_total)));
        d.thin_bar(g.vram_pct(), colors.vram);
        d.line(
            tr!("Shared memory", "Bộ nhớ dùng chung"),
            &format!("{} GB", gb(g.shared_used)),
        );
        d.spark(&m.gpu_hist[i], colors.gpu, Some((&m.vram_hist[i], colors.vram)));
    }
    let sensors = crate::features::enabled(crate::features::SENSORS);
    if disk_space || sensors {
        d.divider();
        let heading = match (disk_space, sensors) {
            (true, true) => tr!("System & hardware", "Hệ thống và phần cứng"),
            (true, false) => system,
            _ => tr!("Hardware", "Phần cứng"),
        };
        d.header(heading, "", colors.text);
        if disk_space {
            system_details(&mut d);
        }
        if sensors {
            sensors::summary(&mut d, m, profile.limits[5]);
        }
    }
    // Reserve one aligned action row below both columns, including network
    // speeds and multi-GPU layouts. The sensor controls are optional.
    d.y = (left_h + d.p(12.)).max(d.y + d.p(7.));
    sensors::dashboard(&d, pad, m);
    let h = d.y + d.p(32.) + pad;
    // Column divider
    c.fill(
        pad + col_w + px(GUTTER / 2.0, s),
        pad,
        px(1.0, s).max(1),
        h - 2 * pad,
        colors.divider,
    );
    h
}

/// Line-by-line drawing cursor within a column.
struct Doc<'a> {
    c: &'a Canvas,
    colors: Palette,
    s: f32,
    x: i32,
    y: i32,
    w: i32,
    title: Font,
    big: Font,
    body: Font,
}

impl<'a> Doc<'a> {
    fn new(c: &'a Canvas, s: f32, pad: i32, w: i32, colors: Palette) -> Self {
        Self {
            c,
            colors,
            s,
            x: pad,
            y: pad,
            w,
            title: Font::new(px(14.0, s), 700),
            big: Font::new(px(20.0, s), 700),
            body: Font::new(px(12.5, s), 400),
        }
    }

    fn p(&self, v: f32) -> i32 {
        px(v, self.s)
    }

    fn header(&mut self, label: &str, value: &str, color: COLORREF) {
        self.c.font(&self.title);
        self.c.text(self.x, self.y + self.p(5.0), label, self.colors.text);
        self.c.font(&self.big);
        self.c.text_right(self.x + self.w, self.y, value, color);
        self.y += self.p(30.0);
    }

    /// Dim label on the left, bright value on the right.
    fn line(&mut self, left: &str, right: &str) {
        self.c.font(&self.body);
        let rw = if right.is_empty() {
            0
        } else {
            self.c.measure(right).0 + self.p(8.0)
        };
        self.c
            .text_fit(self.x, self.y, self.w - rw, self.p(18.0), left, self.colors.dim);
        if !right.is_empty() {
            self.c.text_right(self.x + self.w, self.y, right, self.colors.text);
        }
        self.y += self.p(19.0);
    }

    fn meter(&mut self, label: &str, v: f32, color: COLORREF) {
        self.c.font(&self.body);
        self.c.text(self.x, self.y, label, self.colors.dim);
        let (bx, bw, bh) = (self.x + self.p(96.0), self.w - self.p(96.0 + 44.0), self.p(6.0));
        self.c
            .bar((bx, self.y + self.p(7.0), bw, bh), v, color, self.colors.track);
        self.c.text_right(self.x + self.w, self.y, &pct(v), self.colors.text);
        self.y += self.p(20.0);
    }

    fn thin_bar(&mut self, v: f32, color: COLORREF) {
        self.c.bar(
            (self.x, self.y + self.p(2.0), self.w, self.p(6.0)),
            v,
            color,
            self.colors.track,
        );
        self.y += self.p(14.0);
    }

    fn spark(&mut self, data: &Ring, color: COLORREF, second: Option<(&Ring, COLORREF)>) {
        let (y, h) = (self.y + self.p(6.0), self.p(44.0));
        self.c.fill(self.x, y, self.w, h, self.colors.panel);
        let thick = self.p(1.5);
        let bounds = (self.x, y, self.w, h);
        self.c
            .spark(bounds, data, color, Some(blend(color, self.colors.panel, 0.22)), thick);
        if let Some((d2, c2)) = second {
            self.c.spark(bounds, d2, c2, None, thick);
        }
        self.y = y + h + self.p(8.0);
    }

    /// One vertical bar per CPU thread, wrapping to more rows when there are many.
    fn cores(&mut self, cores: &[f32]) {
        let n = cores.len();
        if n == 0 {
            return;
        }
        let gap = self.p(2.0).max(1);
        let per_row = (((self.w + gap) / (self.p(6.0) + gap)).max(1) as usize).min(n);
        let rows = n.div_ceil(per_row);
        let bw = (self.w - gap * (per_row as i32 - 1)) / per_row as i32;
        let bh = if rows == 1 { self.p(28.0) } else { self.p(18.0) };
        for (i, &v) in cores.iter().enumerate() {
            let bx = self.x + (i % per_row) as i32 * (bw + gap);
            let by = self.y + (i / per_row) as i32 * (bh + gap);
            self.c.fill(bx, by, bw, bh, self.colors.track);
            let fh = (bh as f32 * v / 100.0).round() as i32;
            self.c.fill(bx, by + bh - fh, bw, fh, self.colors.accent);
        }
        self.y += rows as i32 * (bh + gap) + self.p(2.0);
    }

    fn divider(&mut self) {
        self.y += self.p(10.0);
        self.c
            .fill(self.x, self.y, self.w, self.p(1.0).max(1), self.colors.divider);
        self.y += self.p(12.0);
    }
}

impl Drop for Doc<'_> {
    // Deselect Doc's fonts before they are deleted (DeleteObject fails on a selected font)
    fn drop(&mut self) {
        self.c.release_font();
    }
}

fn status(v: f32) -> String {
    load_status(v, u8::from(v >= 60.) + u8::from(v >= 85.))
}

fn load_status(v: f32, level: u8) -> String {
    let label = if level == 2 {
        tr!("High", "Cao")
    } else if level == 1 {
        tr!("Elevated", "Tăng")
    } else {
        return pct(v);
    };
    format!("{label} · {}", pct(v))
}

fn pct(v: f32) -> String {
    format!("{v:.0}%")
}

fn gb(bytes: u64) -> String {
    format!("{:.1}", bytes as f64 / (1u64 << 30) as f64)
}

fn thousands(n: u64) -> String {
    let s = n.to_string();
    let sep = tr!(',', '.');
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(sep);
        }
        out.push(ch);
    }
    out
}

fn uptime(secs: u64) -> String {
    let (d, h, m, s) = (secs / 86400, secs / 3600 % 24, secs / 60 % 60, secs % 60);
    if d > 0 {
        let days = tr!(if d == 1 { "day" } else { "days" }, "ngày");
        format!("{d} {days} {h:02}:{m:02}:{s:02}")
    } else {
        format!("{h:02}:{m:02}:{s:02}")
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    crate::icon::handle(hwnd, msg, wp);
    match msg {
        WM_TIMER if wp.0 == TIMER_TICK => crate::tick(),
        // Alt+F4 closes the panel, but its window must keep the session timer.
        WM_CLOSE => hide(hwnd),
        WM_DISPLAYCHANGE | WM_DEVICECHANGE | WM_POWERBROADCAST => {
            if msg == WM_POWERBROADCAST && matches!(wp.0 as u32, PBT_APMRESUMEAUTOMATIC | PBT_APMRESUMESUSPEND) {
                disk::clear();
                crate::MONITOR.with(|m| {
                    if let Ok(mut m) = m.try_borrow_mut() {
                        if let Some(m) = m.as_mut() {
                            m.resume();
                        }
                    }
                });
            }
            overlay::reload_displays();
            return DefWindowProcW(hwnd, msg, wp, lp);
        }
        WM_MENUSELECT => overlay::preview(wp),
        WM_HOTKEY => overlay::keyboard_menu(),
        WM_SYSCOLORCHANGE | WM_THEMECHANGED | WM_SETTINGCHANGE | WM_DWMCOLORIZATIONCOLORCHANGED => {
            overlay::redraw();
            refresh();
        }
        WM_PAINT => paint(hwnd),
        WM_ERASEBKGND => return LRESULT(1),
        WM_ACTIVATE if (wp.0 & 0xffff) as u32 == WA_INACTIVE => hide(hwnd),
        WM_KEYDOWN if sensors::keyboard(wp, lp) => (),
        WM_KEYDOWN if wp.0 == 27 => hide(hwnd),
        WM_LBUTTONDOWN => sensors::press(lp),
        WM_LBUTTONUP => sensors::click(lp),
        WM_MOUSEMOVE if sensors::interactive(lp) => {
            if let Ok(cursor) = LoadCursorW(None, IDC_HAND) {
                SetCursor(Some(cursor));
            }
        }
        WM_MOUSEWHEEL if sensors::expanded() => sensors::wheel(wp),
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    LRESULT(0)
}
