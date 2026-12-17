//! Thin drawing layer over GDI: everything is drawn into an in-memory bitmap and BitBlt'd once, so nothing flickers.

use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWM_WINDOW_CORNER_PREFERENCE,
};
use windows::Win32::Graphics::Gdi::*;

use crate::metrics::{Ring, HISTORY_LEN};

pub const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    COLORREF(r as u32 | (g as u32) << 8 | (b as u32) << 16)
}

/// Blend `a` into `b` by `t` (0 = b, 1 = a).
pub fn blend(a: COLORREF, b: COLORREF, t: f32) -> COLORREF {
    let ch = |c: COLORREF, s: u32| ((c.0 >> s) & 0xff) as f32;
    let mix = |s| (ch(a, s) * t + ch(b, s) * (1.0 - t)).round() as u32;
    COLORREF(mix(0) | mix(8) << 8 | mix(16) << 16)
}

pub fn px(v: f32, scale: f32) -> i32 {
    (v * scale).round() as i32
}

// Taskbar labels and rates are short. Keep them on the stack, with no
// truncation for long device names or translated dashboard text.
fn with_wide<T>(s: &str, f: impl FnOnce(&mut [u16]) -> T) -> T {
    let mut buf = [0u16; 96];
    if s.len() > buf.len() {
        return f(&mut s.encode_utf16().collect::<Vec<_>>());
    }
    let mut len = 0;
    for unit in s.encode_utf16() {
        buf[len] = unit;
        len += 1;
    }
    f(&mut buf[..len])
}

pub fn round_corners(hwnd: HWND, pref: DWM_WINDOW_CORNER_PREFERENCE) {
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &pref as *const _ as *const _,
            size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32,
        );
    }
}

pub struct Font(pub(crate) HFONT);

impl Font {
    pub fn new(px: i32, weight: i32) -> Self {
        Self::with_face(px, weight, "Segoe UI")
    }
    pub fn with_face(px: i32, weight: i32, face: &str) -> Self {
        let mut lf = LOGFONTW {
            lfHeight: -px,
            lfWeight: weight,
            lfCharSet: DEFAULT_CHARSET,
            lfQuality: CLEARTYPE_QUALITY,
            ..Default::default()
        };
        for (slot, c) in lf.lfFaceName.iter_mut().zip(face.encode_utf16()) {
            *slot = c;
        }
        Font(unsafe { CreateFontIndirectW(&lf) })
    }
}

impl Drop for Font {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteObject(self.0.into());
        }
    }
}

/// Top-down BGRA bitmap for per-pixel blending on the taskbar.
pub(crate) struct Layer {
    canvas: Canvas,
    pixels: *mut u32,
}

impl Layer {
    pub fn canvas(&self) -> &Canvas {
        &self.canvas
    }

    pub fn new(w: i32, h: i32) -> windows::core::Result<Self> {
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut pixels = std::ptr::null_mut();
        unsafe {
            let bmp = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut pixels, None, 0)?;
            let dc = CreateCompatibleDC(None);
            if dc.is_invalid() {
                let _ = DeleteObject(bmp.into());
                return Err(windows::core::Error::from_thread());
            }
            SaveDC(dc);
            SelectObject(dc, bmp.into());
            SetBkMode(dc, TRANSPARENT);
            Ok(Self {
                canvas: Canvas { dc, bmp, w, h },
                pixels: pixels.cast(),
            })
        }
    }

    pub fn prepare(
        &mut self,
        bg: COLORREF,
        solid: bool,
        scale: f32,
        opacity: u32,
    ) -> windows::core::Result<()> {
        let width = self.canvas.w as usize;
        blend_background(
            self.pixels()?,
            width,
            bg,
            solid,
            scale,
            (opacity * 255 + 50) / 100,
        );
        Ok(())
    }

    pub fn composite(&self, dst: &Canvas, x: i32, y: i32) {
        let c = &self.canvas;
        unsafe {
            let _ = AlphaBlend(
                dst.dc,
                x,
                y,
                c.w,
                c.h,
                c.dc,
                0,
                0,
                c.w,
                c.h,
                BLENDFUNCTION {
                    BlendOp: AC_SRC_OVER as u8,
                    BlendFlags: 0,
                    SourceConstantAlpha: 255,
                    AlphaFormat: AC_SRC_ALPHA as u8,
                },
            );
        }
    }

    pub(crate) fn pixels(&mut self) -> windows::core::Result<&mut [u32]> {
        // Finish GDI operations before accessing this layer's DIB directly.
        unsafe {
            GdiFlush().ok()?;
            Ok(std::slice::from_raw_parts_mut(
                self.pixels,
                self.canvas.w as usize * self.canvas.h as usize,
            ))
        }
    }

    pub(crate) fn show(&self, hwnd: HWND, opacity: u8) -> windows::core::Result<()> {
        use windows::Win32::UI::WindowsAndMessaging::{UpdateLayeredWindow, ULW_ALPHA};
        let size = SIZE {
            cx: self.canvas.w,
            cy: self.canvas.h,
        };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: opacity,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        unsafe {
            UpdateLayeredWindow(
                hwnd,
                None,
                None,
                Some(&size),
                Some(self.canvas.dc),
                Some(&POINT::default()),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            )
        }
    }
}

pub(crate) fn premultiplied(tint: u32, alpha: u32) -> u32 {
    let channel = |shift: u32| (((tint >> shift) & 255) * alpha + 127) / 255;
    (alpha << 24) | (channel(16) << 16) | (channel(8) << 8) | channel(0)
}

fn blend_background(
    pixels: &mut [u32],
    width: usize,
    color: COLORREF,
    solid: bool,
    scale: f32,
    alpha: u32,
) {
    // COLORREF is 0x00BBGGRR. Layered windows require premultiplied ARGB.
    let bg = color.0.swap_bytes() >> 8;
    // Tint only the flat surface, preserving the skin's original rasterized
    // text, tracks and usage bars, including the anti-aliased glyph edges.
    let tint = match bg {
        0xf6f6f6 => 0xffffff,
        0x1e1e1e => 0x262b34,
        _ => bg,
    };
    let surface = premultiplied(tint, alpha);
    for pixel in pixels.iter_mut() {
        *pixel = if !solid && (*pixel & 0x00ffffff) == bg {
            surface
        } else {
            *pixel | 0xff000000
        };
    }
    if solid {
        return;
    }
    let height = pixels.len() / width;
    let radius = (px(5., scale) as usize).min(width / 2).min(height / 2);
    // Apply subpixel coverage only in the four small corner squares.
    for y in 0..radius {
        for x in 0..radius {
            let dx = (radius - x) as f32 - 0.5;
            let dy = (radius - y) as f32 - 0.5;
            let coverage = (radius as f32 + 0.5 - (dx * dx + dy * dy).sqrt()).clamp(0., 1.);
            let pixel = premultiplied(tint, (alpha as f32 * coverage).round() as u32);
            for row in [y, height - 1 - y] {
                for col in [x, width - 1 - x] {
                    let dst = &mut pixels[row * width + col];
                    if *dst == surface {
                        *dst = pixel;
                    }
                }
            }
        }
    }
}

#[test]
fn user_opacity_does_not_dim_foreground() {
    for alpha in [64, 128, 191, 255] {
        let mut pixels = [0xf6f6f6, 0x181818, 0x0078d4];
        blend_background(&mut pixels, 3, rgb(246, 246, 246), false, 1., alpha);
        assert_eq!(
            pixels,
            [premultiplied(0xffffff, alpha), 0xff181818, 0xff0078d4]
        );
    }
}

#[test]
fn only_background_pixels_are_translucent() {
    let mut pixels = [0x00080f27, 0xff080f27, 0x00ffaa00, 0x00fff6e2, 0x002d3b56];
    blend_background(&mut pixels, 5, rgb(8, 15, 39), false, 1., 128);
    assert_eq!(
        pixels,
        [0x80040814, 0x80040814, 0xffffaa00, 0xfffff6e2, 0xff2d3b56]
    );
    let mut contrast = [0x00000000, 0x00ffffff];
    blend_background(&mut contrast, 2, rgb(0, 0, 0), true, 1., 128);
    assert_eq!(contrast, [0xff000000, 0xffffffff]);
}

#[test]
fn light_and_dark_taskbar_tints_preserve_foreground() {
    for (bg, ink, track, tint) in [
        (0xf6f6f6, 0x181818, 0xd7d7d7, 0x80808080),
        (0x1e1e1e, 0xf5f5f5, 0x535353, 0x8013161a),
    ] {
        let mut pixels = [bg, ink, track];
        blend_background(&mut pixels, 3, COLORREF(bg), false, 1., 128);
        assert_eq!(pixels, [tint, ink | 0xff000000, track | 0xff000000]);
    }
}

#[test]
fn rounded_widget_corners_only_affect_the_surface() {
    for scale in [1., 1.25, 1.5, 2., 2.25] {
        let w = px(38., scale) as usize;
        let mut p = vec![0xf6f6f6; w * w];
        p[1] = 0x123456;
        blend_background(&mut p, w, rgb(246, 246, 246), false, scale, 128);
        assert_eq!(p[1], 0xff123456);
        for i in [0, w - 1, w * (w - 1), w * w - 1] {
            assert_eq!(p[i], 0);
        }
        assert_eq!(p[w / 2], 0x80808080);
        assert!(p.iter().any(|v| (1..128).contains(&(v >> 24))));
    }
}

/// In-memory bitmap. Create fonts BEFORE the Canvas so they are dropped AFTER it:
/// Canvas's Drop restores the DC, deselecting the font so it can then be deleted.
pub struct Canvas {
    dc: HDC,
    bmp: HBITMAP,
    pub w: i32,
    pub h: i32,
}

impl Canvas {
    pub fn new(w: i32, h: i32) -> Self {
        let (w, h) = (w.max(1), h.max(1));
        unsafe {
            let screen = GetDC(None);
            let dc = CreateCompatibleDC(Some(screen));
            let bmp = CreateCompatibleBitmap(screen, w, h);
            ReleaseDC(None, screen);
            SaveDC(dc);
            SelectObject(dc, bmp.into());
            SetBkMode(dc, TRANSPARENT);
            Self { dc, bmp, w, h }
        }
    }

    pub(crate) fn owl(&self, x: i32, y: i32, size: i32) {
        use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, DrawIconEx, DI_NORMAL};
        unsafe {
            if let Ok(icon) = crate::icon::load(size) {
                let _ = DrawIconEx(self.dc, x, y, icon, size, size, 0, None, DI_NORMAL);
                let _ = DestroyIcon(icon);
            }
        }
    }

    pub fn blit(&self, dst: HDC) {
        unsafe {
            let _ = BitBlt(dst, 0, 0, self.w, self.h, Some(self.dc), 0, 0, SRCCOPY);
        }
    }

    pub fn font(&self, f: &Font) {
        unsafe { SelectObject(self.dc, f.0.into()) };
    }

    /// Select a stock font into the DC so the current font can be deleted.
    pub fn release_font(&self) {
        unsafe { SelectObject(self.dc, GetStockObject(DEFAULT_GUI_FONT)) };
    }

    pub fn measure(&self, s: &str) -> (i32, i32) {
        let mut size = SIZE::default();
        unsafe {
            let _ = with_wide(s, |text| GetTextExtentPoint32W(self.dc, text, &mut size));
        }
        (size.cx, size.cy)
    }

    pub fn text(&self, x: i32, y: i32, s: &str, color: COLORREF) {
        unsafe {
            SetTextColor(self.dc, color);
            let _ = with_wide(s, |text| TextOutW(self.dc, x, y, text));
        }
    }

    pub fn text_right(&self, right: i32, y: i32, s: &str, color: COLORREF) {
        let (w, _) = self.measure(s);
        self.text(right - w, y, s, color);
    }

    /// Single line, truncated with "…" if wider than `w`.
    pub fn text_fit(&self, x: i32, y: i32, w: i32, h: i32, s: &str, color: COLORREF) {
        let mut r = RECT {
            left: x,
            top: y,
            right: x + w,
            bottom: y + h,
        };
        unsafe {
            SetTextColor(self.dc, color);
            with_wide(s, |text| {
                DrawTextW(
                    self.dc,
                    text,
                    &mut r,
                    DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
                )
            });
        }
    }

    pub fn rounded(&self, rect: RECT, radius: i32, color: COLORREF) {
        unsafe {
            let brush = CreateSolidBrush(color);
            let old = SelectObject(self.dc, brush.into());
            let pen = SelectObject(self.dc, GetStockObject(NULL_PEN));
            let _ = RoundRect(
                self.dc,
                rect.left,
                rect.top,
                rect.right + 1,
                rect.bottom + 1,
                2 * radius,
                2 * radius,
            );
            SelectObject(self.dc, pen);
            SelectObject(self.dc, old);
            let _ = DeleteObject(brush.into());
        }
    }

    pub fn fill(&self, x: i32, y: i32, w: i32, h: i32, color: COLORREF) {
        if w <= 0 || h <= 0 {
            return;
        }
        unsafe {
            // DC_BRUSH belongs to this drawing context. No handle churn for
            // each bar, graph column or separator.
            SetDCBrushColor(self.dc, color);
            let b = HBRUSH(GetStockObject(DC_BRUSH).0);
            FillRect(
                self.dc,
                &RECT {
                    left: x,
                    top: y,
                    right: x + w,
                    bottom: y + h,
                },
                b,
            );
        }
    }

    /// Horizontal bar, `pct` 0..100.
    pub fn bar(&self, (x, y, w, h): (i32, i32, i32, i32), pct: f32, fg: COLORREF, track: COLORREF) {
        self.fill(x, y, w, h, track);
        let fw = (w as f32 * pct.clamp(0.0, 100.0) / 100.0).round() as i32;
        self.fill(x, y, fw, h, fg);
    }

    /// 60-second graph, newest sample at the right edge. `area`: fill below the line.
    pub fn spark(
        &self,
        (x, y, w, h): (i32, i32, i32, i32),
        data: &Ring,
        color: COLORREF,
        area: Option<COLORREF>,
        thick: i32,
    ) {
        if data.len() < 2 {
            return;
        }
        let step = (w - 1) as f32 / (HISTORY_LEN - 1) as f32;
        let off = HISTORY_LEN - data.len();
        let pts: Vec<POINT> = data
            .iter()
            .enumerate()
            .map(|(i, v)| POINT {
                x: x + ((off + i) as f32 * step).round() as i32,
                y: y + h - 1 - ((v / 100.0).clamp(0.0, 1.0) * (h - 1) as f32).round() as i32,
            })
            .collect();
        // Preserve time gaps. Never draw a line to zero for a missing sample.
        let mut first = 0;
        while first < data.len() {
            if !data[first].is_finite() {
                first += 1;
                continue;
            }
            let mut end = first + 1;
            while end < data.len() && data[end].is_finite() {
                end += 1;
            }
            let pts = &pts[first..end];
            first = end;
            if pts.len() < 2 {
                continue;
            }
            unsafe {
                if let Some(fc) = area {
                    let mut poly = pts.to_vec();
                    poly.push(POINT {
                        x: pts[pts.len() - 1].x,
                        y: y + h,
                    });
                    poly.push(POINT {
                        x: pts[0].x,
                        y: y + h,
                    });
                    let brush = CreateSolidBrush(fc);
                    let old_b = SelectObject(self.dc, brush.into());
                    let old_p = SelectObject(self.dc, GetStockObject(NULL_PEN));
                    let _ = Polygon(self.dc, &poly);
                    SelectObject(self.dc, old_p);
                    SelectObject(self.dc, old_b);
                    let _ = DeleteObject(brush.into());
                }
                let pen = CreatePen(PS_SOLID, thick.max(1), color);
                let old = SelectObject(self.dc, pen.into());
                let _ = Polyline(self.dc, pts);
                SelectObject(self.dc, old);
                let _ = DeleteObject(pen.into());
            }
        }
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            let _ = RestoreDC(self.dc, -1);
            let _ = DeleteObject(self.bmp.into());
            let _ = DeleteDC(self.dc);
        }
    }
}
