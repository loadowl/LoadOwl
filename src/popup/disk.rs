//! Only query the fixed C: volume while the dashboard is visible.
use super::{gb, pct, Doc};
use std::cell::Cell;
use windows::{
    core::{w, PCWSTR},
    Win32::{
        Storage::FileSystem::{GetDiskFreeSpaceExW, GetDriveTypeW},
        System::WindowsProgramming::DRIVE_FIXED,
    },
};

const ROOT: PCWSTR = w!("C:\\");
const INTERVAL_MS: u64 = 10_000;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Space {
    total: u64,
    available: u64,
}

impl Space {
    fn new(total: u64, available: u64) -> Option<Self> {
        (total > 0 && available <= total).then_some(Self { total, available })
    }

    fn used(self) -> u64 {
        self.total - self.available
    }

    fn percent(self) -> f32 {
        (self.used() as f64 / self.total as f64 * 100.) as f32
    }
}

fn read() -> Option<Space> {
    let (mut total, mut available) = (0, 0);
    unsafe {
        if GetDriveTypeW(ROOT) != DRIVE_FIXED {
            return None;
        }
        // Use the caller's quota for both values, including on managed machines.
        GetDiskFreeSpaceExW(ROOT, Some(&mut available), Some(&mut total), None).ok()?;
    }
    Space::new(total, available)
}

#[derive(Clone, Copy)]
struct Sample {
    at: u64,
    space: Option<Space>,
}

thread_local! {
    static SAMPLE: Cell<Option<Sample>> = const { Cell::new(None) };
}

// Share a single sample across layout passes and paints. Cache failures too.
fn update(now: u64, query: impl FnOnce() -> Option<Space>) {
    if SAMPLE
        .get()
        .is_none_or(|s| now.saturating_sub(s.at) >= INTERVAL_MS)
    {
        SAMPLE.set(Some(Sample {
            at: now,
            space: query(),
        }));
    }
}

pub(super) fn refresh(now: u64) {
    update(now, read);
}

pub(super) fn clear() {
    SAMPLE.set(None);
}

#[cfg(test)]
pub(super) fn sampled() -> bool {
    SAMPLE.get().is_some()
}

pub(super) fn draw(d: &mut Doc) {
    let label = tr!("Disk (C:)", "Ổ đĩa (C:)");
    let Some(space) = SAMPLE.get().and_then(|s| s.space) else {
        d.header(label, "—", d.colors.dim);
        d.line(tr!("Space unavailable", "Không có dữ liệu dung lượng"), "");
        // Keep the buttons stationary if the next read succeeds.
        d.y += d.p(19.) + d.p(14.);
        return;
    };
    let color = d.colors.vram;
    d.header(label, &pct(space.percent()), color);
    d.line(
        tr!("In use", "Đang dùng"),
        &format!("{} / {} GiB", gb(space.used()), gb(space.total)),
    );
    d.line(
        tr!("Available", "Còn trống"),
        &format!("{} GiB", gb(space.available)),
    );
    d.thin_bar(Some(space.percent()), color);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capacity_handles_full_empty_large_and_invalid_volumes() {
        assert!(Space::new(0, 0).is_none());
        assert!(Space::new(100, 101).is_none());
        assert_eq!(Space::new(100, 0).unwrap().percent(), 100.);
        assert_eq!(Space::new(100, 100).unwrap().percent(), 0.);
        let disk = Space::new(4 << 40, 1 << 40).unwrap();
        assert_eq!(disk.percent(), 75.);
        assert_eq!(gb(disk.used()), "3072.0");
    }

    #[test]
    fn failed_queries_drop_stale_values_and_reopen_samples_immediately() {
        clear();
        update(1, || Space::new(100, 40));
        update(INTERVAL_MS, || panic!("extra query"));
        assert_eq!(SAMPLE.get().unwrap().space.unwrap().used(), 60);
        update(INTERVAL_MS + 1, || None);
        assert!(SAMPLE.get().unwrap().space.is_none());
        update(INTERVAL_MS + 2, || panic!("retry too early"));
        clear();
        update(INTERVAL_MS + 3, || Space::new(100, 30));
        assert_eq!(SAMPLE.get().unwrap().space.unwrap().used(), 70);
        clear();
    }
}
