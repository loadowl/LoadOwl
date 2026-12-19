//! The expanded list replaces the entire panel, so long inventories do not
//! shrink the graphs or overflow a short laptop display.
use super::*;
use crate::{
    features::{enabled, POWER, RECORDER, SENSORS, TEMPERATURE},
    overlay::displays::Limits,
    sensors::{heat_level, temperature, BatteryInfo, Pin, Row, ThermalRow},
};
use std::cell::RefCell;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

const PAGE: usize = 10;
#[derive(Default)]
struct Panel {
    open: bool,
    page_size: usize,
    saved_offset: i32,
    selected: usize,
    choices: Vec<Pin>,
    targets: Vec<(RECT, Action)>,
    failed: bool,
    focus: Option<Action>,
    pressed: Option<Action>,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Action {
    Settings,
    Exit,
    Toggle,
    Choose(usize),
    Prev,
    Next,
    Investigate(usize),
    Event(u64),
}
thread_local! {
    static PANEL:RefCell<Panel>=RefCell::new(Panel::default());
    static SELECTED_EVENT:Cell<Option<u64>>=const{Cell::new(None)};
    static PENDING_INVESTIGATE:RefCell<Vec<(RECT, Action)>>=const{RefCell::new(Vec::new())};
}

pub(super) fn reset() {
    PANEL.replace(Panel::default());
    SELECTED_EVENT.set(None);
    PENDING_INVESTIGATE.with_borrow_mut(|p| p.clear());
}
pub(super) fn selected_event() -> Option<u64> {
    SELECTED_EVENT.get()
}
pub(super) fn expanded() -> bool {
    PANEL.with_borrow(|p| p.open)
}

fn queue_target(d: &Doc, x: i32, y: i32, w: i32, h: i32, action: Action) {
    if d.c.h > 1 && h > 0 {
        PENDING_INVESTIGATE.with_borrow_mut(|p| {
            p.push((
                RECT {
                    left: x,
                    top: y,
                    right: x + w,
                    bottom: y + h,
                },
                action,
            ))
        });
    }
}

pub(super) fn investigate(d: &Doc, x: i32, y: i32, w: i32, h: i32, sort: usize) {
    queue_target(d, x, y, w, h, Action::Investigate(sort));
}
pub(super) fn flush_investigate() {
    let pending = PENDING_INVESTIGATE.with_borrow_mut(std::mem::take);
    PANEL.with_borrow_mut(|p| p.targets.extend(pending));
}

fn target(d: &Doc, x: i32, y: i32, w: i32, h: i32, action: Action) {
    if d.c.h > 1 {
        PANEL.with_borrow_mut(|p| {
            p.targets.push((
                RECT {
                    left: x,
                    top: y,
                    right: x + w,
                    bottom: y + h,
                },
                action,
            ))
        });
    }
}
fn button(d: &Doc, x: i32, w: i32, text: &str, action: Action) {
    let h = d.p(28.);
    d.c.fill(x, d.y, w, h, d.colors.panel);
    d.c.font(&d.title);
    d.c.text_fit(
        x + d.p(9.),
        d.y + d.p(4.),
        w - d.p(14.),
        h,
        text,
        d.colors.accent,
    );
    target(d, x, d.y, w, h, action);
}
pub(super) fn summary(d: &mut Doc, m: &Monitor, limits: Limits) {
    let hub = &m.sensors;
    if enabled(POWER) && crate::features::provider(crate::features::BATTERY) {
        if let Some(info) = hub.battery_info() {
            let text = battery_detail(info, m.battery_discharge_average());
            d.line(tr!("Battery", "Pin"), &text);
            if enabled(RECORDER) {
                let activity = m.recorder.battery_activity();
                let label = if activity.is_empty() {
                    tr!("Collecting during discharge…", "Đang thu thập khi xả pin…").into()
                } else {
                    activity
                        .iter()
                        .map(|(name, share)| format!("{name} {share:.0}%"))
                        .collect::<Vec<_>>()
                        .join(" · ")
                };
                d.line(tr!("App activity (est.)", "Hoạt động ứng dụng (ước tính)"), &label);
            }
        } else if hub.battery_text() != "—" {
            d.line(tr!("Battery", "Pin"), hub.battery_text());
        }
    }
    if enabled(POWER) {
        if let Some(row) = hub.selected(true) {
            d.line(&hub.dashboard_label(&row), &row.display());
        } else {
            d.line(tr!("Power", "Công suất"), "—");
        }
    }
    if enabled(TEMPERATURE) {
        let rows = hub.dashboard_temperatures(&m.cpu_name);
        if !rows.is_empty() {
            thermal_table(d, &rows, limits);
        }
    }
}

fn battery_detail(info: BatteryInfo, avg: Option<f64>) -> String {
    let mut out = String::new();
    if let Some(pct) = info.percent {
        out.push_str(&format!("{pct}% · "));
    }
    out.push_str(if info.charging {
        tr!("Charging", "Đang sạc")
    } else if info.discharging {
        tr!("Discharging", "Đang xả")
    } else if info.ac {
        "AC"
    } else {
        tr!("On battery", "Dùng pin")
    });
    if let Some(rate) = info.rate_w.filter(|w| w.is_finite() && *w > 0.0) {
        out.push_str(&format!(" · {rate:.1} W"));
    }
    if info.discharging {
        if let (Some(wh), Some(w)) = (
            info.remaining_wh,
            avg.or(info.rate_w).filter(|w| w.is_finite() && *w > 0.0),
        ) {
            let hours = wh / w;
            if hours.is_finite() && hours > 0.0 && hours < 100.0 {
                let mins = (hours * 60.0).round() as u64;
                out.push_str(&format!(
                    " · ~{}h {:02}m {}",
                    mins / 60,
                    mins % 60,
                    tr!("left", "còn lại")
                ));
            }
        }
    }
    out
}

pub(super) fn recorder_summary(d: &mut Doc, m: &Monitor) {
    if !enabled(RECORDER) {
        return;
    }
    d.y += d.p(10.);
    d.c.font(&d.title);
    d.c.text(
        d.x,
        d.y,
        tr!("Spike recorder", "Ghi nhận đợt tăng vọt"),
        d.colors.text,
    );
    d.y += d.p(24.);
    let events: Vec<_> = m.recorder.events().iter().take(3).collect();
    if events.is_empty() {
        d.line(
            tr!(
                "Watching for sustained critical levels",
                "Đang theo dõi ngưỡng nguy cấp kéo dài"
            ),
            "",
        );
        return;
    }
    for event in events {
        let y = d.y;
        let top = event
            .top_line()
            .unwrap_or_else(|| tr!("no app attribution", "không có ứng dụng").into());
        let left = format!("{} · {top}", event.title());
        d.line(&left, &event.age_text());
        queue_target(d, d.x, y, d.w, d.p(19.), Action::Event(event.id));
        if SELECTED_EVENT.get() == Some(event.id) {
            for (name, value) in event.contributors(3) {
                d.line(&name, &value);
            }
            d.line(&event.coverage(), "");
        }
    }
}

fn thermal_table(d: &mut Doc, rows: &[ThermalRow], limits: Limits) {
    let right = d.x + d.w;
    let ends = [right - d.p(143.), right - d.p(84.), right];
    d.y += d.p(5.);
    d.c.font(&d.body);
    d.c.text(d.x, d.y, tr!("Temperature", "Nhiệt độ"), d.colors.dim);
    for (x, heading) in ends.into_iter().zip([
        tr!("Current", "Hiện tại"),
        tr!("Peak", "Đỉnh"),
        tr!("Rated max", "Giới hạn"),
    ]) {
        d.c.text_right(x, d.y, heading, d.colors.dim);
    }
    d.y += d.p(20.);
    for row in rows {
        d.c.text_fit(d.x, d.y, d.p(94.), d.p(18.), &row.label, d.colors.text);
        if row.unmapped {
            d.c.text_right(
                ends[1],
                d.y,
                tr!("No verified sensor", "Chưa xác minh"),
                d.colors.dim,
            );
        }
        for (i, value) in [row.current, row.peak, row.rated].into_iter().enumerate() {
            if row.unmapped && i < 2 {
                continue;
            }
            let Some(c) = value else {
                d.c.text_right(ends[i], d.y, "—", d.colors.dim);
                continue;
            };
            let level = if i == 2 {
                0
            } else {
                heat_level(c, row.rated, limits)
            };
            let text = temperature(c);
            let color = if i == 2 {
                d.colors.dim
            } else {
                d.colors.load_color(level)
            };
            d.c.text_right(ends[i], d.y, &text, color);
            if level > 0 {
                let w = d.c.measure(&text).0;
                d.c.fill(
                    ends[i] - w,
                    d.y + d.p(16.),
                    w,
                    d.p(level as f32).max(1),
                    color,
                );
            }
        }
        d.y += d.p(20.);
    }
}

#[test]
fn alerts_use_celsius_and_respect_display_overrides() {
    let auto = Limits::default();
    assert_eq!(heat_level(75., Some(100.), auto), 0);
    assert_eq!(heat_level(80., Some(100.), auto), 1);
    assert_eq!(heat_level(90., Some(100.), auto), 2);
    assert_eq!(heat_level(81., Some(90.), auto), 2);
    assert_eq!(heat_level(79., None, auto), 0);
    let custom = Limits {
        warning: 50 * 9,
        critical: 70 * 9,
    };
    assert_eq!(heat_level(70., None, custom), 2);
    assert_eq!(heat_level(60., Some(100.), custom), 1);
    let battery = BatteryInfo {
        percent: Some(64),
        discharging: true,
        rate_w: Some(12.5),
        remaining_wh: Some(32.0),
        ..Default::default()
    };
    let text = battery_detail(battery, Some(10.0));
    assert!(text.contains("64%"));
    assert!(text.contains("12.5 W"));
    assert!(text.contains("~3h 12m"));
}

pub(super) fn has_details(m: &Monitor) -> bool {
    enabled(SENSORS) || m.snap.gpus.iter().any(|g| !g.engines.is_empty())
}

pub(super) fn begin_dashboard(d: &Doc) {
    if d.c.h > 1 {
        PANEL.with_borrow_mut(|p| p.targets.clear());
        PENDING_INVESTIGATE.with_borrow_mut(|p| p.clear());
    }
}

pub(super) fn dashboard(d: &mut Doc, pad: i32, footer: i32, more_y: i32, m: &Monitor) {
    let focus = PANEL.with_borrow(|p| p.focus);
    let show_more = has_details(m);
    if show_more {
        let text = if enabled(SENSORS) {
            tr!("More sensors   ›", "Thêm cảm biến   ›")
        } else {
            tr!("GPU details   ›", "Chi tiết GPU   ›")
        };
        d.c.font(&d.title);
        d.c.text(d.x, more_y + d.p(6.), text, d.colors.accent);
        if focus == Some(Action::Toggle) {
            d.c.fill(
                d.x,
                more_y + d.p(25.),
                d.c.measure(text).0,
                d.p(2.),
                d.colors.accent,
            );
        }
    }
    d.c.fill(0, footer, d.c.w, d.c.h - footer, d.colors.bg);
    d.c.fill(
        pad,
        footer,
        d.c.w - 2 * pad,
        d.p(1.).max(1),
        d.colors.divider,
    );
    let h = d.p(32.);
    let gap = d.p(8.);
    let w = ((d.w - gap) / 2).min(d.p(137.));
    let y = footer + d.p(12.);
    let icons = Font::with_face(d.p(14.), 400, "Segoe MDL2 Assets");
    for (action, x, glyph, label) in [
        (
            Action::Settings,
            d.c.w - pad - w * 2 - gap,
            "\u{e713}",
            tr!("Settings", "Cài đặt"),
        ),
        (
            Action::Exit,
            d.c.w - pad - w,
            "\u{e7e8}",
            tr!("Exit LoadOwl", "Thoát LoadOwl"),
        ),
    ] {
        let focused = focus == Some(action);
        let border = if focused { d.p(2.) } else { d.p(1.).max(1) };
        let rect = |i| RECT {
            left: x + i,
            top: y + i,
            right: x + w - i,
            bottom: y + h - i,
        };
        d.c.rounded(
            rect(0),
            d.p(5.),
            if focused {
                d.colors.accent
            } else {
                d.colors.divider
            },
        );
        let surface = if d.colors.contrast {
            d.colors.bg
        } else if d.colors.bg.0 & 255 > 128 {
            crate::gdi::rgb(255, 255, 255)
        } else {
            d.colors.panel
        };
        d.c.rounded(rect(border), d.p(4.), surface);
        d.c.font(&d.title);
        let (tw, th) = d.c.measure(label);
        let color = if action == Action::Settings {
            d.colors.accent
        } else {
            d.colors.text
        };
        d.c.font(&icons);
        let (iw, ih) = d.c.measure(glyph);
        let tx = x + (w - tw - iw - gap) / 2;
        d.c.text(tx, y + (h - ih) / 2, glyph, color);
        if action == Action::Settings && crate::settings::update_available() {
            let radius = d.p(4.).max(2);
            let cx = tx + iw;
            let cy = y + (h - ih) / 2;
            for (r, fill) in [(radius + d.p(1.).max(1), surface), (radius, color)] {
                d.c.rounded(
                    RECT { left: cx - r, top: cy - r, right: cx + r, bottom: cy + r },
                    r,
                    fill,
                );
            }
        }
        d.c.font(&d.title);
        d.c.text(tx + iw + gap, y + (h - th) / 2, label, color);
        target(d, x, y, w, h, action);
    }
    if show_more {
        target(
            d,
            d.x,
            more_y,
            d.w,
            (footer - more_y).clamp(0, d.p(30.)),
            Action::Toggle,
        );
    }
}

pub(super) fn row_count(hub: &crate::sensors::Hub) -> usize {
    [(POWER, true), (TEMPERATURE, false)]
        .into_iter()
        .filter(|(flag, _)| enabled(*flag))
        .map(|(_, power)| 1 + hub.row_count(power))
        .sum::<usize>()
        .min(PAGE)
}

// Prefer fewer rows to shrinking the whole table on a short desktop.
fn capacity(available: i32, row_height: i32, count: usize) -> usize {
    (available.max(0) as usize / row_height.max(1) as usize).clamp(1, count.clamp(1, PAGE))
}

pub(super) fn details(d: &mut Doc, m: &Monitor, pad: i32, available_height: i32) -> i32 {
    let hub = &m.sensors;
    d.w = d.c.w - 2 * pad;
    let mut rows = Vec::new();
    for power in [true, false] {
        if !enabled(if power { POWER } else { TEMPERATURE }) {
            continue;
        }
        let items = hub.rows(power);
        let auto = hub.automatic(power);
        let current = items.iter().find(|r| r.chosen);
        rows.push(Row {
            pin: Pin {
                power,
                id: String::new(),
            },
            label: if power {
                tr!("Power · Automatic", "Công suất · Tự động")
            } else {
                tr!("Temperature · Automatic", "Nhiệt độ · Tự động")
            }
            .into(),
            source: tr!("Automatic", "Tự động"),
            value: if auto {
                current.and_then(|r| r.value)
            } else {
                None
            },
            status: if auto {
                tr!("Unavailable", "Không có dữ liệu")
            } else {
                "—"
            },
            chosen: auto,
        });
        rows.extend(items.into_iter().map(|mut r| {
            // Only the selected preference gets a check. In automatic mode,
            // keep the live source identifiable without implying a second pin.
            if auto && r.chosen {
                r.chosen = false;
                r.label = format!("{}  •", r.label);
            }
            r
        }));
    }
    let (selected, failed) = PANEL.with_borrow_mut(|p| {
        if d.c.h > 1 {
            p.targets.clear();
            // Meter rows can change between mouse-down and mouse-up.
            // A click must never pin the new occupant of the pressed row.
            if let Some(Action::Choose(i)) = p.pressed {
                if p.choices.get(i) != rows.get(i).map(|row| &row.pin) {
                    p.pressed = None;
                }
            }
            let previous = p.choices.get(p.selected);
            p.selected = previous
                .and_then(|pin| rows.iter().position(|r| &r.pin == pin))
                .unwrap_or(0);
            p.choices = rows.iter().map(|r| r.pin.clone()).collect();
        }
        (p.selected, p.failed)
    });
    // GPU counters are read-only. Keep them outside the pinnable rows.
    for (i, gpu) in m.snap.gpus.iter().enumerate() {
        if gpu.engines.is_empty() {
            continue;
        }
        let name = if m.snap.gpus.len() > 1 {
            format!("GPU {i}")
        } else {
            "GPU".into()
        };
        d.load_header(
            &name,
            gpu.util,
            m.snap.gpu_pending,
            overlay::profile(ANCHOR.get()).limits[1],
            d.colors.gpu,
        );
        let engines = gpu
            .engines
            .iter()
            .map(|&(k, v)| {
                format!(
                    "{}  {}",
                    ENGINE_LABELS[k],
                    v.map_or_else(|| missing(m.snap.gpu_pending).into(), pct)
                )
            })
            .collect::<Vec<_>>();
        for chunk in engines.chunks(3) {
            d.line(&chunk.join("     ·     "), "");
        }
        d.y += d.p(10.);
    }
    if rows.is_empty() {
        button(
            d,
            d.x,
            d.p(178.),
            tr!("‹  Back    Esc", "‹  Quay lại    Esc"),
            Action::Toggle,
        );
        return d.y + d.p(28.) + pad;
    }
    let narrow = d.w < d.p(580.);
    let row_h = d.p(if narrow { 38. } else { 32. });
    // Header, instructions, column titles and navigation are always visible.
    let chrome = d.y + d.p(30.) + d.p(19.) + 2 * d.p(10.) + d.p(23.) + d.p(28.) + pad;
    let page_size = capacity(available_height - chrome, row_h, rows.len());
    if d.c.h > 1 {
        PANEL.with_borrow_mut(|p| p.page_size = page_size);
    }
    let start = selected / page_size * page_size;
    let pages = rows.len().div_ceil(page_size);
    d.header(
        tr!("Hardware sensors", "Cảm biến"),
        &format!("{} / {pages}", start / page_size + 1),
        d.colors.accent,
    );
    d.line(
        if failed {
            tr!(
                "Windows could not save this choice.",
                "Windows không thể lưu tùy chọn này."
            )
        } else {
            tr!(
                "Click or use ↑ ↓ and Enter.  •  Auto source",
                "Chọn bằng chuột hoặc ↑ ↓ và Enter.  •  Tự động"
            )
        },
        "",
    );
    d.y += d.p(10.);
    let x = d.x;
    let source = x + d.p(338.);
    let right = x + d.w - d.p(9.);
    d.c.font(&d.title);
    for (pos, label) in [
        (x + d.p(9.), tr!("Sensor", "Cảm biến")),
        (source, tr!("Source", "Nguồn")),
    ] {
        if !narrow || pos != source {
            d.c.text(pos, d.y, label, d.colors.text);
        }
    }
    d.c.text_right(right, d.y, tr!("Reading", "Giá trị"), d.colors.text);
    d.y += d.p(23.);
    for (i, row) in rows.iter().enumerate().skip(start).take(page_size) {
        d.c.font(&d.body);
        let y = d.y + (row_h - d.c.measure("0").1) / 2;
        if i == selected {
            d.c.fill(x, d.y, d.w, row_h, d.colors.panel);
            d.c.fill(x, d.y, d.p(3.).max(1), row_h, d.colors.accent);
        }
        target(d, x, d.y, d.w, row_h, Action::Choose(i));
        if row.chosen {
            d.c.text(x + d.p(8.), y, "✓", d.colors.accent);
        }
        if narrow {
            let label_w = d.w - d.p(130.);
            d.c.text_fit(
                x + d.p(24.),
                d.y,
                label_w,
                d.p(18.),
                &row.label,
                d.colors.text,
            );
            d.c.text_fit(
                x + d.p(24.),
                d.y + d.p(18.),
                label_w,
                d.p(18.),
                row.source,
                d.colors.dim,
            );
        } else {
            d.c.text_fit(x + d.p(28.), y, d.p(302.), row_h, &row.label, d.colors.text);
            d.c.text_fit(source, y, d.p(145.), row_h, row.source, d.colors.dim);
        }
        if row.value.is_some() {
            d.c.text_right(right, y, &row.display(), d.colors.text);
        } else {
            d.c.text_right(right, y, row.status, d.colors.dim);
        }
        d.y += row_h;
    }
    d.y += row_h * (page_size - rows.len().saturating_sub(start).min(page_size)) as i32 + d.p(10.);
    button(
        d,
        x,
        if narrow { d.w / 3 } else { d.p(178.) },
        tr!("‹  Back    Esc", "‹  Quay lại    Esc"),
        Action::Toggle,
    );
    if start > 0 {
        button(
            d,
            x + d.w - 2 * (d.w / 3).min(d.p(152.)),
            (d.w / 3).min(d.p(152.)) - d.p(5.),
            tr!("‹  Previous", "‹  Trang trước"),
            Action::Prev,
        );
    }
    if start + page_size < rows.len() {
        button(
            d,
            x + d.w - (d.w / 3).min(d.p(142.)),
            (d.w / 3).min(d.p(142.)),
            tr!("Next  ›", "Tiếp  ›"),
            Action::Next,
        );
    }
    d.y + d.p(28.) + pad
}
#[test]
fn short_displays_page_at_the_original_font_size() {
    assert_eq!(capacity(160, 32, 40), 5);
    assert_eq!(capacity(160, 38, 40), 4);
    assert_eq!(capacity(1000, 32, 3), 3);
    assert_eq!(capacity(1000, 32, 40), 10);
    assert_eq!(capacity(-8, 32, 40), 1);
}

fn move_by(n: isize) {
    PANEL.with_borrow_mut(|p| {
        p.selected = p
            .selected
            .saturating_add_signed(n)
            .min(p.choices.len().saturating_sub(1));
        p.failed = false;
    });
    refresh();
}
fn act(action: Action) {
    match action {
        Action::Settings => {
            close();
            unsafe { overlay::dashboard_settings(ANCHOR.get()) };
            return;
        }
        Action::Exit => {
            close();
            unsafe { overlay::request_exit() };
            return;
        }
        Action::Investigate(sort) => {
            close();
            unsafe { overlay::dashboard_apps(ANCHOR.get(), sort) };
            return;
        }
        Action::Event(id) => {
            SELECTED_EVENT.set(if SELECTED_EVENT.get() == Some(id) {
                None
            } else {
                Some(id)
            });
            refresh();
            return;
        }
        Action::Toggle => {
            let open = !expanded();
            let offset = if open {
                OFFSET.get()
            } else {
                PANEL.with_borrow(|p| p.saved_offset)
            };
            reset();
            PANEL.with_borrow_mut(|p| {
                p.open = open;
                p.saved_offset = offset;
                p.focus = (!open).then_some(Action::Toggle);
            });
            OFFSET.set(if open { 0 } else { offset });
        }
        Action::Choose(i) => {
            let Some(pin) = PANEL.with_borrow(|p| p.choices.get(i).cloned()) else {
                return;
            };
            let ok =
                crate::MONITOR.with_borrow_mut(|m| m.as_mut().is_some_and(|m| m.sensors.pin(pin)));
            PANEL.with_borrow_mut(|p| {
                p.selected = i;
                p.failed = !ok;
            });
            unsafe { crate::overlay::redraw() };
            crate::settings::preferences_changed();
        }
        Action::Prev | Action::Next => {
            let step = PANEL.with_borrow(|p| p.page_size.max(1)) as isize;
            return move_by(if action == Action::Prev { -step } else { step });
        }
    }
    refresh();
}
fn hit(lp: LPARAM) -> Option<Action> {
    let x = lp.0 as i16 as i32;
    let y = (lp.0 >> 16) as i16 as i32;
    PANEL.with_borrow(|p| {
        p.targets
            .iter()
            .find(|(r, _)| x >= r.left && x < r.right && y >= r.top && y < r.bottom)
            .map(|t| t.1)
    })
}
pub(super) fn interactive(lp: LPARAM) -> bool {
    hit(lp).is_some()
}
pub(super) fn press(lp: LPARAM) {
    let action = hit(lp);
    PANEL.with_borrow_mut(|p| p.pressed = action);
}
pub(super) fn click(lp: LPARAM) {
    let down = PANEL.with_borrow_mut(|p| p.pressed.take());
    if let Some(action) = down.filter(|a| Some(*a) == hit(lp)) {
        act(action);
    }
}
pub(super) fn wheel(wp: WPARAM) {
    move_by(if (wp.0 >> 16) as i16 > 0 { -3 } else { 3 });
}
pub(super) fn keyboard(wp: WPARAM, lp: LPARAM) -> bool {
    let key = VIRTUAL_KEY(wp.0 as u16);
    let first = lp.0 & (1 << 30) == 0;
    if !expanded() {
        let focus = PANEL.with_borrow(|p| p.focus);
        match key {
            VK_TAB => {
                let backwards = unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0;
                PANEL.with_borrow_mut(|p| {
                    let len = p.targets.len();
                    if len == 0 {
                        return;
                    }
                    let index = p.targets.iter().position(|t| Some(t.1) == focus);
                    let next = if backwards {
                        (index.unwrap_or(0) + len - 1) % len
                    } else {
                        index.map_or(0, |i| (i + 1) % len)
                    };
                    p.focus = Some(p.targets[next].1);
                });
                if PANEL.with_borrow(|p| p.focus) == Some(Action::Toggle) {
                    scroll(i32::MAX);
                }
                refresh();
            }
            VK_RETURN | VK_SPACE if first => {
                if let Some(action) = focus.or_else(|| {
                    with_monitor(has_details)
                        .unwrap_or(false)
                        .then_some(Action::Toggle)
                }) {
                    act(action);
                }
            }
            _ => return false,
        }
        return true;
    }
    match key {
        VK_RETURN | VK_SPACE if first => act(Action::Choose(PANEL.with_borrow(|p| p.selected))),
        VK_ESCAPE | VK_BACK => act(Action::Toggle),
        VK_UP => move_by(-1),
        VK_DOWN => move_by(1),
        VK_TAB => move_by(if unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0 {
            -1
        } else {
            1
        }),
        VK_PRIOR => act(Action::Prev),
        VK_NEXT => act(Action::Next),
        VK_HOME => move_by(isize::MIN),
        VK_END => move_by(isize::MAX),
        _ => return false,
    }
    true
}

#[cfg(test)]
pub(crate) unsafe fn exercise_actions(bar: HWND, exit: bool) {
    let panel = POPUP.get();
    if exit {
        for bit in [POWER, TEMPERATURE] {
            assert!(crate::features::toggle(bit));
        }
        assert!(!enabled(SENSORS));
        assert!(crate::features::toggle(crate::features::DISK_SPACE));
    }
    detach(bar);
    toggle(bar);
    let _ = UpdateWindow(panel);
    assert_eq!(disk::sampled(), enabled(crate::features::DISK_SPACE));
    let (settings, quit) = PANEL.with_borrow(|p| {
        assert_eq!(
            p.targets.len(),
            footer_targets() + 2 + with_monitor(|m| m.snap.gpus.len()).unwrap()
        );
        assert_eq!(p.targets[0].1, Action::Settings);
        assert_eq!(p.targets[1].1, Action::Exit);
        let center = |r: RECT| {
            LPARAM((((r.left + r.right) / 2) | (((r.top + r.bottom) / 2) << 16)) as isize)
        };
        (center(p.targets[0].0), center(p.targets[1].0))
    });
    // A press outside Exit that ends over Exit must not quit.
    SendMessageW(panel, WM_LBUTTONDOWN, None, Some(settings));
    SendMessageW(panel, WM_LBUTTONUP, None, Some(quit));
    assert!(IsWindowVisible(panel).as_bool());
    SendMessageW(panel, WM_KEYDOWN, Some(WPARAM(VK_TAB.0 as usize)), None);
    assert_eq!(PANEL.with_borrow(|p| p.focus), Some(Action::Settings));
    let pt = if exit { quit } else { settings };
    SendMessageW(panel, WM_LBUTTONDOWN, None, Some(pt));
    SendMessageW(panel, WM_LBUTTONUP, None, Some(pt));
    assert!(!IsWindowVisible(panel).as_bool());
    assert!(!disk::sampled());
}

#[cfg(test)]
pub(super) fn footer_targets() -> usize {
    2 + usize::from(with_monitor(has_details).unwrap())
}

#[cfg(test)]
pub(crate) unsafe fn exercise_sensors(bar: HWND) {
    use crate::MONITOR;
    let panel = POPUP.get();
    let paint = || {
        let _ = UpdateWindow(panel);
    };
    let key = |k: VIRTUAL_KEY| {
        SendMessageW(panel, WM_KEYDOWN, Some(WPARAM(k.0 as usize)), None);
        paint();
    };
    let click = |i: usize| {
        let r = PANEL.with_borrow(|p| p.targets[i].0);
        let pt = ((r.left + r.right) / 2) | (((r.top + r.bottom) / 2) << 16);
        SendMessageW(panel, WM_LBUTTONDOWN, None, Some(LPARAM(pt as isize)));
        SendMessageW(panel, WM_LBUTTONUP, None, Some(LPARAM(pt as isize)));
        paint();
    };
    MONITOR.with_borrow_mut(|m| m.as_mut().unwrap().sensors.fixture());
    assert!(crate::features::toggle(crate::features::DISK_SPACE));
    detach(bar);
    toggle(bar);
    paint();
    assert_eq!(
        PANEL.with_borrow(|p| p.targets.len()),
        footer_targets() + 2 + with_monitor(|m| m.snap.gpus.len()).unwrap()
    );
    let verify_size = || {
        with_monitor(|m| {
            for scale in [1., 1.25, 1.5, 2., 2.25] {
                let w = width(scale);
                let h = draw(&Canvas::new(w, 1), scale, m);
                assert!(h > 0 && h < px(700., scale));
                let canvas = Canvas::new(w, h);
                assert_eq!(draw(&canvas, scale, m), h);
                PANEL.with_borrow(|p| {
                    for (r, _) in &p.targets {
                        assert!(r.left >= 0 && r.top >= 0 && r.right <= w && r.bottom <= h);
                    }
                });
            }
        })
        .unwrap()
    };
    verify_size();
    // Reflow at full text size on narrow high-DPI monitors. The readings
    // scroll independently of the action buttons, even at the bottom.
    with_monitor(|m| {
        for s in [1., 1.25, 1.5, 2., 2.25] {
            let w = responsive_width(px(392., s), s);
            let h = px(480., s);
            let needed = draw(&Canvas::new(w, 1), s, m);
            assert!(needed > h);
            let max = MAX_SCROLL.replace(needed - h);
            let offset = OFFSET.replace(0);
            let actions = || PANEL.with_borrow(|p| p.targets.clone());
            draw(&Canvas::new(w, h), s, m);
            let start = actions();
            assert!(start[0].0.left > 0 && start[1].0.right <= w);
            assert!(start[1].0.left > start[0].0.right);
            assert!(start[0].0.bottom <= h);
            scroll(i32::MAX);
            assert_eq!(OFFSET.get(), needed - h);
            draw(&Canvas::new(w, h), s, m);
            let end = actions();
            assert_eq!(start[..2], end[..2]);
            assert!(end[2].0.bottom <= end[0].0.top && end[2].0.bottom > end[2].0.top);
            MAX_SCROLL.set(max);
            OFFSET.set(offset);
        }
    })
    .unwrap();
    MONITOR.with_borrow_mut(|m| m.as_mut().unwrap().sensors.fixture());
    refresh();
    paint();
    click(2);
    assert!(expanded());
    disk::clear();
    refresh();
    assert!(!disk::sampled());
    assert!(PANEL.with_borrow(|p| p.choices.len() > 20));
    // A live refresh can reorder sensors between mouse down and mouse up.
    PANEL.with_borrow_mut(|p| {
        p.choices.swap(1, 2);
        p.pressed = Some(Action::Choose(2));
    });
    verify_size();
    assert!(PANEL.with_borrow(|p| p.pressed.is_none()));
    assert_eq!(with_monitor(|m| m.sensors.automatic(true)), Some(true));
    refresh();
    paint();
    with_monitor(|m| {
        for s in [1., 1.25, 1.5, 2., 2.25] {
            let w = px(392., s);
            let h = px(416., s);
            let measured = draw_with_limit(&Canvas::new(w, 1), s, m, h);
            assert!(measured <= h);
            assert_eq!(draw(&Canvas::new(w, measured), s, m), measured);
            PANEL.with_borrow(|p| {
                assert!(p.page_size > 0 && p.page_size < PAGE);
                assert!(p
                    .targets
                    .iter()
                    .all(|(r, _)| r.left >= 0 && r.right <= w && r.top >= 0 && r.bottom <= h));
            });
        }
    })
    .unwrap();
    refresh();
    paint();
    let count = PANEL.with_borrow(|p| p.page_size);
    key(VK_NEXT);
    assert_eq!(PANEL.with_borrow(|p| p.selected), count);
    key(VK_PRIOR);
    assert_eq!(PANEL.with_borrow(|p| p.selected), 0);
    key(VK_END);
    assert!(PANEL.with_borrow(|p| p.selected >= 20));
    key(VK_RETURN);
    assert_eq!(with_monitor(|m| m.sensors.automatic(false)), Some(false));
    // The final group contains automatic temperature, GPU and two ACPI zones.
    for _ in 0..3 {
        key(VK_UP);
    }
    key(VK_RETURN);
    assert_eq!(with_monitor(|m| m.sensors.automatic(false)), Some(true));
    key(VK_HOME);
    key(VK_DOWN);
    key(VK_DOWN);
    key(VK_RETURN);
    assert_eq!(with_monitor(|m| m.sensors.automatic(true)), Some(false));
    assert!(!crate::sensors::Hub::default().automatic(true));
    MONITOR.with_borrow_mut(|m| {
        let hub = &mut m.as_mut().unwrap().sensors;
        hub.reset();
        assert_eq!(hub.short(true), "–");
        let row = hub.selected(true).unwrap();
        assert_eq!(row.name(), "APU Power");
        assert!(row.value.is_none());
        hub.fixture();
    });
    key(VK_ESCAPE);
    assert!(!expanded());
    assert!(disk::sampled());
    assert!(IsWindowVisible(panel).as_bool());
    key(VK_RETURN);
    assert!(expanded());
    click(0);
    assert_eq!(with_monitor(|m| m.sensors.automatic(true)), Some(true));
    assert!(crate::sensors::Hub::default().automatic(true));
    key(VK_ESCAPE);
    key(VK_ESCAPE);
    assert!(!IsWindowVisible(panel).as_bool());
    assert!(crate::features::toggle(crate::features::DISK_SPACE));
    MONITOR.with_borrow_mut(|m| m.as_mut().unwrap().sensors.reset());
}

#[cfg(test)]
pub(crate) fn measure_sensors(m: &Monitor, scale: f32) -> (i32, i32, i32) {
    reset();
    let w = width(scale);
    let canvas = Canvas::new(w, 1);
    disk::refresh(0);
    let summary = draw(&canvas, scale, m);
    disk::clear();
    PANEL.with_borrow_mut(|p| p.open = true);
    let expanded = draw(&canvas, scale, m);
    reset();
    (w, summary, expanded)
}
