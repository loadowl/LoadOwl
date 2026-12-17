//! Two-line widget shared by the Explorer overlay and the live settings preview.
use super::*;
use displays::WidgetLayout;

fn widget_font(size: i32) -> Font {
    Font::with_face(size.max(8), 400, "Segoe UI Variable Text")
}
use crate::{features, sensors};

fn value_font(size: i32) -> Font {
    Font::with_face(size.max(8), 600, "Segoe UI Variable Text")
}

pub(super) struct Layout {
    pub width: i32,
    pad: i32,
    gap: i32,
    pub(super) widths: [i32; 7], // CPU, GPU, VRAM, RAM, watts, standalone temperature, network
}

fn separate_temperature(profile: Profile, source: &str) -> bool {
    if !profile.shown(5) {
        return false;
    }
    match source {
        "CPU°" => !profile.shown(0),
        "GPU°" => !profile.shown(1),
        "ZONE" => true,
        _ => !profile.shown(0) && !profile.shown(1),
    }
}

pub(super) fn layout(scale: f32, profile: Profile) -> Layout {
    let source = if profile.shown(5) {
        with_monitor(|m| m.sensors.reading(false).0).unwrap_or("TEMP")
    } else {
        ""
    };
    slots(scale, profile, source)
}

fn slots(scale: f32, profile: Profile, source: &str) -> Layout {
    let p = |n| px(n, scale);
    let (pad, gap) = if profile.compact_spacing() {
        (p(6.), p(6.))
    } else {
        (p(11.), p(13.))
    };
    let mut widths = [0; 7];
    for (i, w) in widths[..4].iter_mut().enumerate() {
        if profile.shown(i) {
            *w = if i < 2 && profile.shown(5) {
                p(if features::enabled(features::FAHRENHEIT) {
                    66.
                } else {
                    58.
                })
            } else {
                p(45.)
            };
        }
    }
    if profile.shown(4) {
        widths[4] = p(56.);
    }
    if separate_temperature(profile, source) {
        widths[5] = p(56.);
    }
    if profile.effective() & NETWORK_MASK != 0 {
        widths[6] = p(62.);
    }
    let count = widths.iter().filter(|w| **w > 0).count() as i32;
    let width = pad * 2 + widths.iter().sum::<i32>() + gap * (count - 1);
    Layout {
        width,
        pad,
        gap,
        widths,
    }
}

impl Layout {
    pub(super) fn rows(&self) -> i32 {
        self.widths.iter().filter(|&&width| width > 0).count() as i32
    }
}

// The dashboard carries the full per-second units. Keep the same decimal
// rounding and prefixes in the widget, including the upper bound.
fn short_rate(rate: &str) -> String {
    match rate.split_once(' ') {
        Some((number, unit)) => format!("{number}{}", unit.chars().next().unwrap_or_default()),
        None => rate.into(),
    }
}

fn degrees(c: f64) -> String {
    sensors::temperature(c).trim_end_matches('C').to_owned()
}

fn center(c: &Canvas, x: i32, y: i32, w: i32, s: &str, color: COLORREF) {
    c.text(x + (w - c.measure(s).0) / 2, y, s, color);
}

pub(crate) fn draw_bar(hdc: HDC, rc: RECT, scale: f32, profile: Profile) {
    let canvas = Canvas::new(rc.right, rc.bottom);
    let colors = Palette::resolve(profile);
    let dark = colors.bg.0 & 255 < 128;
    canvas.fill(
        0,
        0,
        canvas.w,
        canvas.h,
        if dark {
            rgb(22, 33, 49)
        } else {
            rgb(217, 227, 241)
        },
    );
    let font = Font::new(px(14., scale), 600);
    canvas.font(&font);
    canvas.text(
        px(16., scale),
        (canvas.h - canvas.measure("A").1) / 2,
        tr!("Live preview", "Xem trước"),
        colors.text,
    );
    canvas.release_font();
    let width = layout(scale, profile).width;
    if let Ok(mut layer) = crate::gdi::Layer::new(width, px(38., scale)) {
        draw(layer.canvas(), scale, profile, false, colors);
        if layer
            .prepare(colors.bg, colors.contrast, scale, profile.opacity)
            .is_ok()
        {
            let x = ((canvas.w - width) / 2)
                .max(px(116., scale))
                .min(canvas.w - width);
            layer.composite(&canvas, x, (canvas.h - px(38., scale)) / 2);
        }
    }
    canvas.blit(hdc);
}

pub(super) fn present(
    hwnd: HWND,
    rc: RECT,
    scale: f32,
    profile: Profile,
    stack: bool,
) -> Result<()> {
    if rc.right <= 0 || rc.bottom <= 0 {
        return Ok(());
    }
    let mut layer = crate::gdi::Layer::new(rc.right, rc.bottom)?;
    let colors = Palette::resolve(profile);
    draw(layer.canvas(), scale, profile, stack, colors);
    layer.prepare(colors.bg, colors.contrast, scale, profile.opacity)?;
    layer.show(hwnd, 255)
}

fn draw(c: &Canvas, scale: f32, profile: Profile, stack: bool, colors: Palette) {
    let mut l = layout(scale, profile);
    if !stack && !profile.compact_spacing() && l.width > c.w {
        l = layout(
            scale,
            Profile {
                compact: true,
                ..profile
            },
        );
    }
    let row_height = if stack { c.h / l.rows().max(1) } else { c.h };
    // Trim the surface symmetrically without shrinking horizontal text or bars.
    let trim = if stack { 0 } else { px(1., scale) };
    let size = scale.min((row_height + 2 * trim) as f32 / 40.);
    let p = |n| px(n, size);
    let (label_px, value_px, value_y, thickness) = match profile.layout {
        WidgetLayout::Balanced => (12., 14., 15., 3.),
        WidgetLayout::SystemSize => (12., 12., 17., 4.),
        WidgetLayout::Compact => (11., 14., 15., 4.),
        WidgetLayout::Inline => (12., 13., 16., 4.),
    };
    let small = widget_font(p(label_px));
    let large = value_font(p(value_px));
    c.fill(0, 0, c.w, c.h, colors.bg);
    let (vals, pending, temps, rated) = with_monitor(|m| {
        let g = m.snap.main_gpu();
        let (temps, rated) = if profile.shown(5) {
            (
                m.sensors.device_temperatures(),
                m.sensors.device_limits(&m.cpu_name),
            )
        } else {
            ([None; 2], [None; 2])
        };
        (
            [
                m.snap.cpu,
                g.and_then(|g| g.util),
                g.and_then(|g| g.vram_pct()),
                m.snap.ram_pct(),
            ],
            [
                m.snap.cpu_pending,
                g.is_some() && m.snap.gpu_pending,
                false,
                false,
            ],
            temps,
            rated,
        )
    })
    .unwrap_or(([None; 4], [false; 4], [None; 2], [None; 2]));
    let mut x = (c.w - l.width) / 2 + l.pad;
    let mut offset = -trim;
    let pad = px(if c.w < px(40., scale) { 1. } else { 2. }, scale);
    let narrow = widget_font(px(9., scale));
    let tiny = widget_font(px(8., scale));
    let bar_y = p(34.).min(row_height + trim - p(thickness).max(1));
    let h = if profile.bars { p(thickness).max(1) } else { 0 };
    for (i, w) in l.widths.into_iter().enumerate() {
        if w == 0 {
            continue;
        }
        let w = if stack {
            x = pad;
            c.w - 2 * pad
        } else {
            w
        };
        if i == 6 {
            let both = profile.shown(6) && profile.shown(7);

            let rates = [7, 6].map(|j| {
                (
                    j,
                    with_monitor(|m| short_rate(&m.network.rate(j == 7)))
                        .unwrap_or_else(|| "–".into()),
                )
            });
            c.font(&large);
            // Align the two arrows as a pair, even when one value is shorter.
            let span = rates
                .iter()
                .filter(|(j, _)| profile.shown(*j))
                .map(|(j, r)| c.measure(LABELS[*j]).0 + p(3.) + c.measure(r).0)
                .max()
                .unwrap_or(w);
            let start = x + (w - span).max(0) / 2;
            for (j, rate) in rates {
                if !profile.shown(j) {
                    continue;
                }
                c.font(&large);
                if stack && c.measure(LABELS[j]).0 + c.measure(&rate).0 > w {
                    c.font(&narrow);
                }
                if stack && c.measure(LABELS[j]).0 + c.measure(&rate).0 > w {
                    c.font(&tiny);
                }
                let height = c.measure("0").1;
                let cy = if !both {
                    row_height / 2
                } else if j == 7 {
                    row_height / 4
                } else {
                    row_height * 3 / 4
                };
                let y = offset + trim + cy - height / 2;
                let available = w - c.measure(&rate).0 - c.measure(LABELS[j]).0;
                let gap = p(3.).min(available).max(0);
                c.text(start, y, LABELS[j], colors.text);
                c.text(start + c.measure(LABELS[j]).0 + gap, y, &rate, colors.text);
            }
            break;
        }
        let (label, text, value) = if i < 4 {
            let v = vals[i];
            (
                LABELS[i],
                v.map_or_else(
                    || if pending[i] { "…" } else { "—" }.into(),
                    |v| format!("{v:.0}%"),
                ),
                v.map(f64::from),
            )
        } else {
            with_monitor(|m| m.sensors.reading(i == 4))
                .unwrap_or_else(|| (LABELS[i], "–".into(), None))
        };
        let level = value.map_or(0, |v| match label {
            "CPU°" => sensors::heat_level(v, rated[0], profile.limits[5]),
            "GPU°" => sensors::heat_level(v, rated[1], profile.limits[5]),
            _ if i == 5 => profile.limits[i].level(v * 9.),
            _ => profile.limits[i].level(v),
        });
        let ink = if value.is_some() {
            colors.load_color(level)
        } else {
            colors.dim
        };
        c.font(&small);
        let y = offset + p(2.);
        if let Some(t) = temps.get(i).copied().flatten() {
            let digits = degrees(t);
            let heat = sensors::heat_level(t, rated[i], profile.limits[5]);
            let color = if heat == 0 {
                colors.dim
            } else {
                colors.load_color(heat)
            };
            let gap = if stack { p(2.) } else { p(4.) };
            if stack && c.measure(label).0 + gap + c.measure(&digits).0 > w {
                c.font(&narrow);
            }
            let span = c.measure(label).0 + gap + c.measure(&digits).0;
            // Very narrow strips cannot fit the label and temperature on one line.
            // Split rather than cutting off the unit or painting over the shell.
            if stack && span > w && row_height >= px(33., scale) {
                // Reserve the bar and its clear space before laying out text.
                let bar_top = offset + row_height - h - px(1., scale);
                let bottom = bar_top - px(1., scale);
                c.font(&small);
                if c.measure(&text).0 > w || row_height < px(39., scale) {
                    c.font(&narrow);
                }
                let value_top = bottom - c.measure(&text).1;
                center(c, x, value_top, w, &text, ink);
                c.font(&narrow);
                if c.measure(&digits).0 > w || 2 * c.measure(label).1 > value_top - offset {
                    c.font(&tiny);
                }
                center(c, x, offset, w, label, colors.dim);
                center(c, x, offset + (value_top - offset) / 2, w, &digits, color);
                if let Some(v) = value {
                    c.bar(
                        (x, bar_top, w, h),
                        v as f32,
                        if level > 0 { ink } else { colors.accent },
                        colors.track,
                    );
                }
                offset += row_height;
                continue;
            }
            if stack && span > w {
                c.font(&tiny);
            }
            let span = c.measure(label).0 + gap + c.measure(&digits).0;
            let start = x + (w - span) / 2;
            c.text(start, y, label, colors.dim);
            c.text_right(start + span, y, &digits, color);
            if heat > 0 {
                c.fill(
                    start + span - c.measure(&digits).0,
                    offset + p(15.),
                    c.measure(&digits).0,
                    p(heat as f32).max(1),
                    color,
                );
            }
        } else {
            if stack && c.measure(label).0 > w {
                c.font(&narrow);
            }
            center(c, x, y, w, label, colors.dim);
        }
        c.font(&large);
        if stack && c.measure(&text).0 > w {
            c.font(&narrow);
        }
        if stack && c.measure(&text).0 > w {
            c.font(&tiny);
        }
        let bar_color = if level > 0 { ink } else { colors.accent };
        if profile.bars
            && profile.layout == WidgetLayout::Inline
            && i < 4
            && c.measure(&text).0 + p(4.) < w
        {
            c.text(x, offset + p(18.), &text, ink);
            if let Some(v) = value {
                let start = x + c.measure(&text).0 + p(4.);
                c.bar(
                    (start, offset + p(25.), x + w - start, h),
                    v as f32,
                    bar_color,
                    colors.track,
                );
            }
        } else {
            center(
                c,
                x,
                offset + p(if profile.bars { value_y } else { value_y + 1. }),
                w,
                &text,
                ink,
            );
            if let Some(v) = value {
                if i < 4 {
                    c.bar((x, offset + bar_y, w, h), v as f32, bar_color, colors.track);
                } else if level > 0 {
                    c.fill(x, offset + bar_y, w, h, ink);
                }
            }
        }
        if stack {
            offset += row_height;
        } else {
            x += w + l.gap;
        }
    }
    c.release_font();
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fixed_columns_fit_labels_and_values_at_common_dpis() {
        for scale in [1., 1.25, 1.5, 1.75, 2., 2.25, 2.5, 3.] {
            let p = |n| px(n, scale);
            let small = widget_font(p(12.));
            let large = value_font(p(14.));
            let inline = value_font(p(13.));
            let c = Canvas::new(1, 1);
            c.font(&small);
            for label in ["CPU", "GPU"] {
                for (t, w) in [("100°", 58.), ("302°F", 66.)] {
                    let span = c.measure(label).0 + p(4.) + c.measure(t).0;
                    assert!(span <= p(w), "{scale} {label} {t}: {span} > {}", p(w));
                }
            }
            c.font(&large);
            for (value, w) in [
                ("100%", 45.),
                ("9999W", 56.),
                ("<0.1W", 56.),
                ("399°F", 56.),
            ] {
                assert!(c.measure(value).0 <= p(w), "{scale} {value}");
            }
            c.font(&inline);
            assert!(c.measure("100%").0 + p(4.) < p(45.));
            c.font(&large);
            for rate in ["0B", "9.9M", "999K", ">999T"] {
                assert!(
                    c.measure("↓").0 + c.measure(rate).0 + p(2.) <= p(62.),
                    "{scale} {rate}"
                );
            }
            c.release_font();
        }
    }

    #[test]
    fn short_rates_keep_direction_independent_units() {
        for (s, expected) in [
            ("–", "–"),
            ("0 B/s", "0B"),
            ("9.9 KB/s", "9.9K"),
            ("999 MB/s", "999M"),
            (">999 TB/s", ">999T"),
        ] {
            assert_eq!(short_rate(s), expected);
        }
    }
    #[test]
    fn inline_temperatures_do_not_hide_other_sources() {
        crate::features::network_for_layout();
        let mut profile = Profile::default();
        assert!(!separate_temperature(profile, "GPU°"));
        assert!(!separate_temperature(profile, "CPU°"));
        assert!(separate_temperature(profile, "ZONE"));
        profile.metrics &= !2;
        assert!(separate_temperature(profile, "GPU°"));
        profile.metrics = 32;
        assert!(separate_temperature(profile, "TEMP"));
        profile.metrics = 1;
        assert!(!separate_temperature(profile, "ZONE"));
    }
}
