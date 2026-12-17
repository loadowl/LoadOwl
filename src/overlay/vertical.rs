//! Vertical Explorer taskbars use XAML buttons. The legacy task-list HWND can
//! cover only a fraction of the icons, so query button bounds off the UI thread.
use super::*;
use std::{
    cell::RefCell,
    collections::HashMap,
    sync::mpsc::{self, Receiver, SyncSender},
    time::{Duration, Instant},
};
use windows::Win32::{System::Com::*, UI::Accessibility::*};

pub(super) fn is_side(r: RECT) -> bool {
    r.bottom - r.top > r.right - r.left
}

type Range = (i32, i32);

unsafe fn buttons(client: &IUIAutomation, tray: HWND) -> Result<Vec<Range>> {
    let root = client.ElementFromHandle(tray)?;
    let cache = client.CreateCacheRequest()?;
    cache.AddProperty(UIA_ControlTypePropertyId)?;
    cache.AddProperty(UIA_IsOffscreenPropertyId)?;
    cache.AddProperty(UIA_BoundingRectanglePropertyId)?;
    let elements = root.FindAllBuildCache(
        TreeScope_Descendants,
        &client.CreateTrueCondition()?,
        &cache,
    )?;
    let mut occupied = Vec::new();
    for index in 0..elements.Length()? {
        let element = elements.GetElement(index)?;
        if element.CachedControlType()? != UIA_ButtonControlTypeId
            || element.CachedIsOffscreen()?.as_bool()
        {
            continue;
        }
        let r = element.CachedBoundingRectangle()?;
        if r.right > r.left && r.bottom > r.top {
            occupied.push((r.top, r.bottom));
        }
    }
    occupied.sort_unstable();
    Ok(occupied)
}

struct Probe {
    request: SyncSender<RECT>,
    result: Receiver<(RECT, Vec<Range>)>,
    next: Instant,
    last: Option<(RECT, Vec<Range>, Instant)>,
}

impl Probe {
    fn new(hwnd: isize, owner: isize) -> Option<Self> {
        let (request, requests) = mpsc::sync_channel(1);
        let (results, result) = mpsc::channel();
        std::thread::Builder::new()
            .spawn(move || unsafe {
                if CoInitializeEx(None, COINIT_MULTITHREADED).is_err() {
                    return;
                }
                if let Ok(client) =
                    CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_INPROC_SERVER)
                {
                    let mut previous = None;
                    while let Ok(rect) = requests.recv() {
                        let Ok(ranges) = buttons(&client, HWND(hwnd as _)) else {
                            continue;
                        };
                        let changed = previous
                            .as_ref()
                            .is_none_or(|(r, v)| *r != rect || v != &ranges);
                        if changed {
                            previous = Some((rect, ranges.clone()));
                        }
                        if results.send((rect, ranges)).is_err() {
                            break;
                        }
                        if changed && owner != 0 {
                            let _ = PostMessageW(
                                Some(HWND(owner as _)),
                                WM_APP_SIDE_READY,
                                WPARAM(hwnd as usize),
                                LPARAM(0),
                            );
                        }
                    }
                }
                CoUninitialize();
            })
            .ok()?;
        Some(Self {
            request,
            result,
            next: Instant::now(),
            last: None,
        })
    }

    fn sample(&mut self, rect: RECT, restart: impl FnOnce() -> Option<Self>) -> Option<&[Range]> {
        let now = Instant::now();
        while let Ok((r, ranges)) = self.result.try_recv() {
            self.last = Some((r, ranges, now));
        }
        if now >= self.next {
            // A full queue means UI Automation is busy. Only replace a worker
            // that actually exited (e.g. COM was unavailable at logon).
            if matches!(
                self.request.try_send(rect),
                Err(mpsc::TrySendError::Disconnected(_))
            ) {
                self.last = None;
                self.next = now + Duration::from_secs(3);
                if let Some(mut worker) = restart() {
                    worker.next = self.next;
                    let _ = worker.request.try_send(rect);
                    *self = worker;
                }
                return None;
            }
            self.next = now + Duration::from_millis(900);
        }
        self.last
            .as_ref()
            // Horizontal resizing does not invalidate the measured button heights.
            .filter(|(r, _, time)| {
                r.top == rect.top
                    && r.bottom == rect.bottom
                    && time.elapsed() < Duration::from_secs(4)
            })
            .map(|(_, ranges, _)| ranges.as_slice())
    }
}

thread_local! {
    static PROBES: RefCell<HashMap<isize, Probe>> = RefCell::new(HashMap::new());
}

pub(super) fn forget(tray: HWND) {
    PROBES.with_borrow_mut(|p| {
        p.remove(&(tray.0 as isize));
    });
}

pub(super) unsafe fn target(
    tray: HWND,
    tr: RECT,
    screen: RECT,
    scale: f32,
    profile: &mut Profile,
    fallbacks: bool,
) -> Option<WidgetRect> {
    if tr.left < screen.left - 1
        || tr.right > screen.right + 1
        || tr.right - tr.left < px(32., scale)
    {
        return None;
    }
    let mut notify = RECT::default();
    let bottom = FindWindowExW(Some(tray), None, w!("TrayNotifyWnd"), PCWSTR::null())
        .ok()
        .filter(|h| {
            IsWindowVisible(*h).as_bool()
                && GetWindowRect(*h, &mut notify).is_ok()
                && notify.top > tr.top
        })
        .map_or(tr.bottom, |_| notify.top.min(tr.bottom));
    let top = profile.left && taskbar_centered();
    let key = tray.0 as isize;
    let owner = bars::current()
        .into_iter()
        .find(|b| b.tray == tray)
        .map_or(0, |b| b.hwnd.0 as isize);
    PROBES.with_borrow_mut(|probes| {
        let probe = match probes.entry(key) {
            std::collections::hash_map::Entry::Occupied(entry) => entry.into_mut(),
            std::collections::hash_map::Entry::Vacant(entry) => {
                entry.insert(Probe::new(key, owner)?)
            }
        };
        let ranges = probe.sample(tr, || Probe::new(key, owner))?;
        if ranges.is_empty() {
            return None;
        }
        let area = RECT {
            top: tr.top.max(screen.top),
            bottom: bottom.min(screen.bottom),
            ..tr
        };
        fit(profile, fallbacks, |p| {
            place(area, scale, layout(scale, p).rows(), top, p, ranges)
        })
    })
}

pub(super) fn dimensions(width: i32, scale: f32, profile: Profile) -> (i32, i32) {
    let p = |n| px(n, scale);
    // Keep both shell borders visible, including at fractional display scales.
    let margin = (width / 12).clamp(p(2.), p(8.)) + p(1.);
    let w = (width - 2 * margin).min(p(88.));
    let preferred = if w < p(36.) {
        p(42.)
    } else {
        ((w + 2 * p(1.)) / 4 + p(26.)).clamp(p(34.), p(40.))
    };
    let preferred = if profile.compact_spacing() {
        preferred - p(4.)
    } else {
        preferred
    };
    (w, preferred)
}

// Use the first suitable gap from the requested end. Compress the row height
// temporarily when another app opens, without changing the display profile.
fn place(
    area: RECT,
    scale: f32,
    rows: i32,
    top: bool,
    profile: Profile,
    occupied: &[Range],
) -> Option<(i32, i32, i32, i32)> {
    if rows < 1 {
        return None;
    }
    let p = |n| px(n, scale);
    let inset = p([0., 16., 32., 64.][profile.inset as usize]);
    let width = area.right - area.left;
    let (w, preferred) = dimensions(width, scale, profile);
    let min_row = if w < p(36.) { p(34.) } else { p(25.) };
    let mut start = area.top;
    let mut best = None;
    for &(a, b) in occupied
        .iter()
        .chain(std::iter::once(&(area.bottom, area.bottom)))
    {
        let end = a.min(area.bottom);
        let row = preferred.min((end - start - 2 * p(3.) - inset) / rows);
        if row >= min_row {
            let h = row * rows;
            let y = if top {
                start + p(3.) + inset
            } else {
                end - p(3.) - inset - h
            };
            best = Some((area.left + (area.right - area.left - w) / 2, y, w, h));
            if top {
                break;
            }
        }
        start = start.max(b);
        if start >= area.bottom {
            break;
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dead_probe_recovers_but_a_busy_probe_is_not_duplicated() {
        let make = || {
            let (request, rx) = mpsc::sync_channel(1);
            let (tx, result) = mpsc::channel();
            (
                Probe {
                    request,
                    result,
                    next: Instant::now(),
                    last: None,
                },
                rx,
                tx,
            )
        };
        let rect = RECT {
            right: 48,
            bottom: 768,
            ..Default::default()
        };
        let (mut probe, rx, _) = make();
        drop(rx);
        assert!(probe.sample(rect, || None).is_none());
        assert!(probe
            .sample(rect, || panic!("retry was not throttled"))
            .is_none());
        let (fresh, requests, results) = make();
        probe.next = Instant::now();
        assert!(probe.sample(rect, || Some(fresh)).is_none());
        probe.next = Instant::now();
        assert!(probe
            .sample(rect, || panic!("busy probe was replaced"))
            .is_none());
        assert_eq!(requests.try_recv().unwrap(), rect);
        results.send((rect, vec![(40, 90)])).unwrap();
        assert_eq!(probe.sample(rect, || None), Some([(40, 90)].as_slice()));
    }

    #[test]
    fn left_and_right_avoid_icons_and_notifications_at_multiple_dpis() {
        for scale in [1., 1.25, 1.5, 2., 2.25] {
            let p = |v| px(v, scale);
            for left in [-p(1920.), 0, p(1872.)] {
                let area = RECT {
                    left,
                    right: left + p(48.),
                    top: -p(120.),
                    bottom: p(710.),
                };
                let icons = [(area.top, p(595.)), (p(710.), p(738.))];
                let (x, y, w, h) =
                    place(area, scale, 3, false, Profile::default(), &icons).unwrap();
                assert_eq!(x - left, p(5.));
                assert_eq!(area.right - x - w, p(5.));
                assert!(y >= p(595.) + p(3.) && y + h <= area.bottom - p(3.));
                assert!(is_side(area));
                assert!(!is_side(RECT {
                    right: left + p(1920.),
                    bottom: area.top + p(48.),
                    ..area
                }));
                assert!(place(
                    area,
                    scale,
                    3,
                    false,
                    Profile::default(),
                    &[(area.top, p(665.))]
                )
                .is_none());
            }
        }
    }

    #[test]
    fn resize_maintains_gutters_and_adapts_to_available_height() {
        for scale in [1., 1.25, 1.5, 2., 2.25] {
            let p = |v| px(v, scale);
            for width in [32., 40., 48., 56., 64., 80., 96., 128., 48.] {
                let area = RECT {
                    left: -p(width),
                    right: 0,
                    top: 0,
                    bottom: p(830.),
                };
                let (x, _, w, h) =
                    place(area, scale, 3, false, Profile::default(), &[(0, p(600.))]).unwrap();
                assert!(x - area.left >= p(2.) && area.right - x - w >= p(2.));
                assert!(((x - area.left) - (area.right - x - w)).abs() <= 1);
                assert!(w <= p(88.) && h >= 3 * p(34.) && h <= 3 * p(42.));
            }
        }
    }

    #[test]
    fn centered_buttons_insets_and_compact_rows() {
        let area = RECT {
            left: 1872,
            right: 1920,
            top: 0,
            bottom: 830,
        };
        let profile = Profile {
            inset: 1,
            ..Profile::default()
        };
        let centered = [(320, 600)];
        let (_, y, _, h) = place(area, 1., 3, true, profile, &centered).unwrap();
        assert_eq!((y, h), (19, 108));
        let (_, y, _, h) = place(area, 1., 3, false, profile, &centered).unwrap();
        assert_eq!(y + h, 811);
        let (_, y, _, h) = place(area, 1., 3, false, Profile::default(), &[(0, 747)]).unwrap();
        assert_eq!((y, h), (752, 75));
        assert!(place(area, 1., 3, false, profile, &[(0, 747)]).is_none());
    }
}
