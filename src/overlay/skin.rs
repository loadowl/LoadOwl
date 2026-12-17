use super::*;
use windows::Win32::Graphics::Dwm::DwmGetColorizationColor;
use windows::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};

// Append to the persisted menu IDs. Zero is an explicit Windows choice.
pub(super) const MIDNIGHT_NAVY: u32 = 4;
pub(super) const SKIN_ACCENT: u32 = 5;
const NAVY: COLORREF = rgb(8, 15, 39);
const AMBER: COLORREF = rgb(255, 170, 0);
const IVORY: COLORREF = rgb(255, 246, 226);
const SLATE: COLORREF = rgb(100, 116, 139);

#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Palette {
    pub bg: COLORREF,
    pub panel: COLORREF,
    pub track: COLORREF,
    pub divider: COLORREF,
    pub text: COLORREF,
    pub dim: COLORREF,
    pub accent: COLORREF,
    pub ram: COLORREF,
    pub gpu: COLORREF,
    pub vram: COLORREF,
    pub warn: COLORREF,
    pub hot: COLORREF,
    pub contrast: bool,
}

pub(crate) fn system_contrast() -> bool {
    let mut p = HIGHCONTRASTW {
        cbSize: size_of::<HIGHCONTRASTW>() as u32,
        ..Default::default()
    };
    unsafe {
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            p.cbSize,
            Some(&mut p as *mut _ as _),
            Default::default(),
        )
        .is_ok()
            && p.dwFlags.contains(HCF_HIGHCONTRASTON)
    }
}

pub(super) fn system_accent() -> COLORREF {
    let mut color = 0;
    unsafe {
        if DwmGetColorizationColor(&mut color, &mut BOOL(0)).is_ok() {
            rgb((color >> 16) as u8, (color >> 8) as u8, color as u8)
        } else {
            COLORREF(GetSysColor(COLOR_HIGHLIGHT))
        }
    }
}

fn luminance(c: COLORREF) -> f32 {
    let channel = |shift: u32| {
        let n = ((c.0 >> shift) & 255) as f32 / 255.0;
        if n <= 0.04045 {
            n / 12.92
        } else {
            ((n + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(0) + 0.7152 * channel(8) + 0.0722 * channel(16)
}

fn ratio(a: COLORREF, b: COLORREF) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

fn readable(color: COLORREF, bg: COLORREF, text: COLORREF) -> COLORREF {
    for i in 0..10 {
        let c = crate::gdi::blend(text, color, i as f32 / 10.0);
        if ratio(c, bg) >= 4.5 {
            return c;
        }
    }
    text
}

// All displays share a skin. Shell broadcasts invalidate this immediately,
// with a periodic refresh for shells that miss the broadcast.
type CachedPalette = ((u32, u32, u32), std::time::Instant, Palette);
thread_local! { static CACHE: Cell<Option<CachedPalette>> = const { Cell::new(None) }; }

pub(crate) fn invalidate() {
    CACHE.set(None);
}

impl Palette {
    pub(crate) fn brand() -> Self {
        Self::resolve(Profile {
            skin: MIDNIGHT_NAVY,
            accent: SKIN_ACCENT,
            ..Profile::default()
        })
    }

    pub fn resolve(profile: Profile) -> Self {
        let key = (profile.skin, profile.accent, profile.thresholds);
        if let Some((saved, at, palette)) = CACHE.get() {
            if key == saved && at.elapsed().as_secs() < 15 {
                return palette;
            }
        }
        let light = read_dword(
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("SystemUsesLightTheme"),
        ) == Some(1);
        let palette = Self::make(profile, light, system_contrast(), system_accent());
        CACHE.set(Some((key, std::time::Instant::now(), palette)));
        palette
    }

    fn make(p: Profile, system_light: bool, hc: bool, accent: COLORREF) -> Self {
        if hc || p.skin == 3 {
            let (bg, text, mark) = if hc {
                unsafe {
                    (
                        COLORREF(GetSysColor(COLOR_WINDOW)),
                        COLORREF(GetSysColor(COLOR_WINDOWTEXT)),
                        COLORREF(GetSysColor(COLOR_HOTLIGHT)),
                    )
                }
            } else {
                (rgb(0, 0, 0), rgb(255, 255, 255), rgb(255, 237, 0))
            };
            let mark = readable(mark, bg, text);
            return Self {
                bg,
                panel: bg,
                track: crate::gdi::blend(bg, text, 0.28),
                divider: text,
                text,
                dim: text,
                accent: mark,
                ram: text,
                gpu: mark,
                vram: text,
                warn: mark,
                hot: mark,
                contrast: true,
            };
        }
        let light = p.skin == 1 || (p.skin == 0 && system_light);
        let mut colors = if p.skin == MIDNIGHT_NAVY {
            Self {
                bg: NAVY,
                panel: rgb(18, 29, 57),
                track: rgb(45, 59, 86),
                divider: SLATE,
                text: IVORY,
                dim: rgb(178, 193, 215),
                accent: AMBER,
                ram: rgb(193, 174, 255),
                gpu: rgb(96, 220, 196),
                vram: rgb(122, 189, 255),
                warn: AMBER,
                hot: rgb(255, 127, 120),
                contrast: false,
            }
        } else if light {
            Self {
                bg: rgb(246, 246, 246),
                panel: rgb(235, 235, 235),
                track: rgb(215, 215, 215),
                divider: rgb(204, 204, 204),
                text: rgb(24, 24, 24),
                dim: rgb(84, 84, 84),
                accent,
                ram: rgb(104, 48, 173),
                gpu: rgb(0, 107, 78),
                vram: rgb(151, 76, 0),
                warn: rgb(139, 84, 0),
                hot: rgb(188, 23, 34),
                contrast: false,
            }
        } else {
            Self {
                bg: rgb(30, 30, 30),
                panel: rgb(43, 43, 43),
                track: rgb(83, 83, 83),
                divider: rgb(76, 76, 76),
                text: rgb(245, 245, 245),
                dim: rgb(188, 188, 188),
                accent,
                ram: rgb(191, 153, 255),
                gpu: rgb(61, 214, 140),
                vram: rgb(245, 165, 36),
                warn: rgb(255, 209, 102),
                hot: rgb(255, 116, 116),
                contrast: false,
            }
        };
        colors.accent = readable(
            match p.accent {
                1 => {
                    if light {
                        rgb(0, 120, 212)
                    } else {
                        rgb(40, 155, 255)
                    }
                }
                2 => rgb(151, 95, 238),
                3 => rgb(0, 164, 138),
                4 => colors.text,
                SKIN_ACCENT => colors.accent,
                _ => accent,
            },
            colors.bg,
            colors.text,
        );
        if p.thresholds == 1 {
            colors.warn = readable(rgb(0, 139, 221), colors.bg, colors.text);
            colors.hot = readable(rgb(231, 93, 0), colors.bg, colors.text);
        } else if p.thresholds == 2 {
            colors.warn = colors.text;
            colors.hot = colors.text;
        }
        colors
    }

    pub fn load_color(self, level: u8) -> COLORREF {
        match level {
            2 => self.hot,
            1 => self.warn,
            _ => self.text,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fresh_profile_follows_windows_and_navy_remains_available() {
        let mut p = Profile::default();
        for light in [true, false] {
            let c = Palette::make(p, light, false, rgb(0, 180, 240));
            assert_ne!(c.accent, c.text);
            assert_eq!(
                c.bg,
                if light {
                    rgb(246, 246, 246)
                } else {
                    rgb(30, 30, 30)
                }
            );
        }
        p.skin = MIDNIGHT_NAVY;
        p.accent = SKIN_ACCENT;
        let windows = rgb(0, 180, 240);
        for light in [false, true] {
            let c = Palette::make(p, light, false, windows);
            assert_eq!(
                (c.bg, c.text, c.accent, c.divider),
                (NAVY, IVORY, AMBER, SLATE)
            );
            assert_eq!(c.load_color(p.limits[0].level(60.)), AMBER);
            assert!(Palette::make(p, light, true, windows).contrast);
        }
        p.accent = 0;
        assert_eq!(Palette::make(p, true, false, windows).accent, windows);
    }

    #[test]
    fn accents_and_thresholds_remain_legible() {
        for skin in 0..=MIDNIGHT_NAVY {
            for accent in 0..=SKIN_ACCENT {
                for thresholds in 0..=2 {
                    let p = Profile {
                        skin,
                        accent,
                        thresholds,
                        ..Default::default()
                    };
                    for light in [false, true] {
                        let c = Palette::make(p, light, false, rgb(127, 127, 127));
                        for ink in [c.text, c.dim, c.accent, c.warn, c.hot, c.ram, c.gpu, c.vram] {
                            assert!(ratio(ink, c.bg) >= 4.5, "{p:?}, {ink:?}");
                        }
                        assert_eq!(c.load_color(p.limits[0].level(59.9)), c.text);
                        assert_eq!(c.load_color(p.limits[0].level(60.0)), c.warn);
                        assert_eq!(c.load_color(p.limits[0].level(85.0)), c.hot);
                        assert_eq!(c.contrast, skin == 3);
                        if skin == 0 {
                            assert_eq!(luminance(c.bg) > 0.5, light);
                        }
                        assert!(Palette::make(p, light, true, rgb(0, 0, 0)).contrast);
                    }
                }
            }
        }
    }
}
