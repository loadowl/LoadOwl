//! Two-line widget shared by the Explorer overlay and the live settings preview.
use super::*;
use displays::WidgetLayout;
use std::cell::{OnceCell, RefCell};

#[derive(Default)]
struct Fonts {
    small: Option<(i32, Font)>,
    large: Option<(i32, Font)>,
    narrow: OnceCell<Font>,
    tiny: OnceCell<Font>,
}

fn sized_font(entry: &mut Option<(i32, Font)>, pixels: i32, make: fn(i32) -> Font) -> &Font {
    if entry.as_ref().is_none_or(|(size, _)| *size != pixels) {
        *entry = Some((pixels, make(pixels)));
    }
    &entry.as_ref().unwrap().1
}

// Keep at most one overlay surface per recent size and DPI, bounded even
// during continuous resizing. Identical displays share one rendering per tick.
struct Surface {
    scale: f32,
    layer: crate::gdi::Layer,
    fonts: Fonts,
    painted: Option<(Profile, bool, Palette)>,
}

thread_local! {
    #[cfg(test)]
    static PAINTS: Cell<usize> = const { Cell::new(0) };
    static SURFACES: RefCell<Vec<Surface>> = const {RefCell::new(Vec::new())};
}

pub(super) fn invalidate() {
    SURFACES.with_borrow_mut(|cache| {
        cache.retain(|s| s.painted.is_some());
        for surface in cache {
            surface.painted = None;
        }
    });
}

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
        with_monitor(|m| m.sensors.temperature_tag()).unwrap_or("TEMP")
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

fn reading_level(
    metric: usize,
    label: &str,
    value: f64,
    limits: displays::Limits,
    rated: [Option<f64>; 2],
) -> u8 {
    if metric != 5 {
        return limits.level(value);
    }
    let rated = match label {
        "CPU°" => rated[0],
        "GPU°" => rated[1],
        _ => None,
    };
    sensors::heat_level(value, rated, limits)
}

fn center(c: &Canvas, x: i32, y: i32, w: i32, s: &str, color: COLORREF) {
    c.text(x + (w - c.measure(s).0) / 2, y, s, color);
}

/// Use the same effective profile and row sizes as the actual overlay. A
/// hidden display still gets a preview of the requested layout. Never probe
/// Explorer's buttons or change its placement from the Settings paint path.
pub(crate) struct Preview {
    profile: Profile,
    stack: bool,
    width: i32,
    height: i32,
    scale: f32,
    adjusted: bool,
}

impl Preview {
    pub(crate) unsafe fn new(tray: Option<HWND>, requested: Profile, scale: f32) -> Self {
        let mut rect = RECT::default();
        let tray = tray.filter(|&h| GetWindowRect(h, &mut rect).is_ok());
        let stack = vertical::is_side(rect);
        let source_scale = tray.map_or(scale, |h| GetDpiForWindow(h).max(96) as f32 / 96.);
        let actual = tray
            .and_then(|tray| {
                bars::current()
                    .into_iter()
                    .find(|bar| bar.tray == tray && IsWindowVisible(bar.hwnd).as_bool())
            })
            .and_then(|bar| {
                let mut rc = RECT::default();
                GetClientRect(bar.hwnd, &mut rc).ok()?;
                // While Explorer rotates a taskbar its old overlay can survive
                // for a frame. Do not use the previous orientation's geometry.
                let fits = if stack {
                    rc.right <= px(89., source_scale)
                } else {
                    rc.bottom <= px(39., source_scale)
                };
                (rc.right > 0 && rc.bottom > 0 && fits).then_some((bar.fitted(), rc))
            });
        let profile = actual.map_or(requested, |(p, _)| p);
        let l = layout(scale, profile);
        let scaled = |n| px(n as f32 / source_scale, scale);
        let (width, height) = if stack {
            if let Some((_, rc)) = actual {
                (scaled(rc.right), scaled(rc.bottom))
            } else {
                let (w, row) = vertical::dimensions(
                    scaled(rect.right - rect.left).max(px(24., scale)),
                    scale,
                    profile,
                );
                (w, row * l.rows())
            }
        } else {
            (
                l.width,
                actual.map_or(px(38., scale), |(_, rc)| scaled(rc.bottom)),
            )
        };
        Self {
            profile,
            stack,
            width,
            height,
            scale,
            adjusted: requested.effective() != profile.effective()
                || requested.compact_spacing() != profile.compact_spacing(),
        }
    }

    pub(crate) fn draw(&self, hdc: HDC, rc: RECT) {
        let Self {
            profile,
            stack,
            width,
            height,
            scale,
            ..
        } = *self;
        let canvas = Canvas::new(rc.right, rc.bottom);
        let colors = Palette::resolve(profile);
        let bg = if colors.contrast {
            colors.bg
        } else if colors.bg.0 & 255 < 128 {
            rgb(22, 33, 49)
        } else {
            rgb(217, 227, 241)
        };
        canvas.fill(0, 0, canvas.w, canvas.h, bg);
        let font = Font::new(px(14., scale), 600);
        canvas.font(&font);
        let title = if self.adjusted {
            tr!("Auto-fit", "Tự thu gọn")
        } else {
            tr!("Live preview", "Xem trước")
        };
        let (tw, th) = canvas.measure(title);
        let (label_x, label_y, x, y) = if stack {
            let header = px(28., scale);
            (
                (canvas.w - tw) / 2,
                (header - th) / 2,
                (canvas.w - width) / 2,
                header + (canvas.h - header - height) / 2,
            )
        } else {
            let margin = px(16., scale);
            (
                margin,
                (canvas.h - th) / 2,
                ((canvas.w - width) / 2)
                    .max(tw + 2 * margin)
                    .min(canvas.w - width),
                (canvas.h - height) / 2,
            )
        };
        if stack || label_x + tw < x {
            canvas.text(label_x, label_y, title, colors.text);
        }
        canvas.release_font();
        if let Ok(mut layer) = crate::gdi::Layer::new(width, height) {
            draw(
                layer.canvas(),
                scale,
                profile,
                stack,
                colors,
                &mut Fonts::default(),
            );
            if layer
                .prepare(colors.bg, colors.contrast, scale, profile.opacity)
                .is_ok()
            {
                layer.composite(&canvas, x, y);
            }
        }
        canvas.blit(hdc);
    }
}

pub(super) fn present(
    hwnd: HWND,
    rc: RECT,
    scale: f32,
    profile: Profile,
    stack: bool,
) -> Result<()> {
    render(rc, scale, profile, stack, |layer| layer.show(hwnd, 255))
}

fn render(
    rc: RECT,
    scale: f32,
    profile: Profile,
    stack: bool,
    present: impl FnOnce(&crate::gdi::Layer) -> Result<()>,
) -> Result<()> {
    if rc.right <= 0 || rc.bottom <= 0 {
        return Ok(());
    }
    // Never hold a RefCell borrow across GDI calls that can dispatch messages.
    let existing = SURFACES.with_borrow_mut(|cache| {
        let i = cache.iter().position(|s| {
            let c = s.layer.canvas();
            (c.w, c.h, s.scale) == (rc.right, rc.bottom, scale)
        })?;
        Some(cache.swap_remove(i))
    });
    let mut surface = match existing {
        Some(s) => s,
        None => Surface {
            scale,
            layer: crate::gdi::Layer::new(rc.right, rc.bottom)?,
            fonts: Fonts::default(),
            painted: None,
        },
    };
    let colors = Palette::resolve(profile);
    let key = (profile, stack, colors);
    if surface.painted != Some(key) {
        #[cfg(test)]
        PAINTS.set(PAINTS.get() + 1);
        draw(
            surface.layer.canvas(),
            scale,
            profile,
            stack,
            colors,
            &mut surface.fonts,
        );
        surface
            .layer
            .prepare(colors.bg, colors.contrast, scale, profile.opacity)?;
        surface.painted = Some(key);
    }
    let result = present(&surface.layer);
    SURFACES.with_borrow_mut(|cache| {
        if cache.len() == 4 {
            cache.remove(0);
        }
        cache.push(surface);
    });
    result
}

fn draw(c: &Canvas, scale: f32, profile: Profile, stack: bool, colors: Palette, fonts: &mut Fonts) {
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
    let small = sized_font(&mut fonts.small, p(label_px), widget_font);
    let large = sized_font(&mut fonts.large, p(value_px), value_font);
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
    let narrow = || fonts.narrow.get_or_init(|| widget_font(px(9., scale)));
    let tiny = || fonts.tiny.get_or_init(|| widget_font(px(8., scale)));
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
            c.font(large);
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
                c.font(large);
                if stack && c.measure(LABELS[j]).0 + c.measure(&rate).0 > w {
                    c.font(narrow());
                }
                if stack && c.measure(LABELS[j]).0 + c.measure(&rate).0 > w {
                    c.font(tiny());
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
        let level = value.map_or(0, |v| reading_level(i, label, v, profile.limits[i], rated));
        let ink = if value.is_some() {
            colors.load_color(level)
        } else {
            colors.dim
        };
        c.font(small);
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
                c.font(narrow());
            }
            let span = c.measure(label).0 + gap + c.measure(&digits).0;
            // Very narrow strips cannot fit the label and temperature on one line.
            // Split rather than cutting off the unit or painting over the shell.
            if stack && span > w && row_height >= px(33., scale) {
                // Reserve the bar and its clear space before laying out text.
                let bar_top = offset + row_height - h - px(1., scale);
                let bottom = bar_top - px(1., scale);
                c.font(small);
                if c.measure(&text).0 > w || row_height < px(39., scale) {
                    c.font(narrow());
                }
                let value_top = bottom - c.measure(&text).1;
                center(c, x, value_top, w, &text, ink);
                c.font(narrow());
                if c.measure(&digits).0 > w || 2 * c.measure(label).1 > value_top - offset {
                    c.font(tiny());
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
                c.font(tiny());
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
                c.font(narrow());
            }
            center(c, x, y, w, label, colors.dim);
        }
        c.font(large);
        if stack && c.measure(&text).0 > w {
            c.font(narrow());
        }
        if stack && c.measure(&text).0 > w {
            c.font(tiny());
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
    fn standalone_zone_uses_the_dashboard_heat_levels() {
        let limits = Profile::default().limits[5];
        let rated = [Some(90.), Some(85.)];
        for (celsius, expected) in [(75., 0), (85., 1), (95., 2)] {
            assert_eq!(reading_level(5, "ZONE", celsius, limits, rated), expected);
            assert_eq!(sensors::heat_level(celsius, None, limits), expected);
        }
        assert_eq!(reading_level(5, "GPU°", 77., limits, rated), 2);
        assert_eq!(reading_level(5, "CPU°", 77., limits, rated), 1);
    }

    #[test]
    fn shared_frames_expire_on_tick_and_cache_is_bounded_across_resizes() {
        let paint = |width, scale, profile| {
            let mut presented = false;
            render(
                RECT {
                    right: width,
                    bottom: 48,
                    ..Default::default()
                },
                scale,
                profile,
                false,
                |layer| {
                    assert_eq!(layer.canvas().w, width);
                    presented = true;
                    Ok(())
                },
            )
            .unwrap();
            assert!(presented);
        };
        let p = Profile::default();
        paint(300, 1., p);
        paint(300, 1., p);
        assert_eq!(PAINTS.get(), 1);
        assert_eq!(SURFACES.with_borrow(|cache| cache.len()), 1);
        paint(300, 1.25, p);
        paint(300, 1., Profile { opacity: 25, ..p });
        assert_eq!(PAINTS.get(), 3);
        SURFACES.with_borrow(|cache| {
            assert_eq!(cache.len(), 2);
            assert_eq!(cache.last().unwrap().painted.unwrap().0.opacity, 25);
        });
        invalidate();
        assert!(SURFACES.with_borrow(|cache| cache.iter().all(|s| s.painted.is_none())));
        for width in 300..312 {
            paint(width, 1., p);
        }
        assert_eq!(SURFACES.with_borrow(|cache| cache.len()), 4);
        invalidate();
        invalidate();
        assert!(SURFACES.with_borrow(|cache| cache.is_empty()));
    }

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
