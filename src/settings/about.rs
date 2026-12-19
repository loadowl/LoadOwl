//! Settings → About. Opening the page is entirely local.
mod auth;
pub(crate) mod install;
mod policy;
mod updates;
use super::*;
use crate::{gdi::Canvas, overlay::skin::Palette};
use policy::{now, Policy};
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use updates::Report;
use windows::Win32::UI::Shell::ShellExecuteW;

pub(super) const HERO: usize = 600;
const UPDATES: usize = 601;
const MESSAGE: usize = 602;
const QUERY: usize = 603;
const RELEASES: usize = 604;
const LINE1: usize = 605;
const COMMUNITY: usize = 606;
const FEEDBACK: usize = 607;
const BUG: usize = 608;
const ISSUES: usize = 609;
const LINE2: usize = 610;
const STAR_TITLE: usize = 611;
const INVITE: usize = 612;
const STAR: usize = 613;
const LINE3: usize = 614;
const AUTHOR: usize = 615;
const WEBSITE: usize = 616;
const PROFILE: usize = 617;
const WELCOME: usize = 618;
const DAILY: usize = 619;
const BETA: usize = 620;
const SKIP: usize = 621;
const LATER: usize = 622;
const INSTALL: usize = 623;
pub(super) const CONTROLS: std::ops::RangeInclusive<usize> = HERO..=INSTALL;

#[derive(Default)]
struct State {
    policy: Policy,
    transfer: Option<Receiver<Option<install::Handoff>>>,
    failed_update: bool,
    pending: Option<Receiver<Report>>,
    notified: bool,
    result: Option<Report>,
}
thread_local! {
    static STATE: RefCell<State> = RefCell::new(State {policy: Policy::load(), ..State::default()});
}

pub(super) unsafe fn create() -> Result<()> {
    // Keep the update actions together in keyboard navigation order.
    for id in (HERO..=RELEASES)
        .chain(DAILY..=INSTALL)
        .chain(LINE1..=WELCOME)
    {
        let (class, style) = match id {
            HERO => (w!("STATIC"), WINDOW_STYLE(0x0d)), // SS_OWNERDRAW
            LINE1 | LINE2 | LINE3 => (w!("STATIC"), WINDOW_STYLE(0x10)), // SS_ETCHEDHORZ
            DAILY | BETA => (w!("BUTTON"), WS_TABSTOP | WINDOW_STYLE(BS_CHECKBOX as u32)),
            QUERY | RELEASES | SKIP | LATER | INSTALL | FEEDBACK | BUG | ISSUES | STAR
            | WEBSITE | PROFILE | WELCOME => (w!("BUTTON"), WS_TABSTOP),
            _ => (w!("STATIC"), WINDOW_STYLE(0x80)), // SS_NOPREFIX
        };
        add(id, class, "", style)?;
    }
    Ok(())
}

pub(super) fn heading(id: usize) -> bool {
    matches!(id, UPDATES | COMMUNITY | STAR_TITLE | AUTHOR)
}

pub(super) unsafe fn draw(item: &DRAWITEMSTRUCT) {
    let c = Canvas::new(item.rcItem.right, item.rcItem.bottom);
    let p = Palette::brand();
    c.fill(0, 0, c.w, c.h, p.bg);
    let name = Font::new(scale(26), 600);
    let version = Font::new(scale(18), 600);
    let text = Font::new(scale(15), 400);
    c.font(&name);
    c.text(scale(94), scale(13), "LoadOwl", p.text);
    c.font(&version);
    c.text_right(
        c.w - scale(22),
        scale(20),
        concat!("v", env!("CARGO_PKG_VERSION")),
        p.accent,
    );
    c.font(&text);
    c.text(
        scale(95),
        scale(49),
        tr!(
            env!("CARGO_PKG_DESCRIPTION"),
            "Thông số máy tính ngay trên thanh tác vụ."
        ),
        p.dim,
    );
    c.text_right(c.w - scale(22), scale(49), "Windows  ·  MIT", p.dim);
    c.release_font();
    c.blit(item.hDC);
    let size = scale(56);
    if let Ok(icon) = crate::icon::load(size) {
        let _ = DrawIconEx(
            item.hDC,
            scale(20),
            (c.h - size) / 2,
            icon,
            size,
            size,
            0,
            None,
            DI_NORMAL,
        );
        let _ = DestroyIcon(icon);
    }
}

fn has_release() -> bool {
    STATE.with_borrow(|s| s.policy.available.is_some())
}

pub(super) fn notify() -> bool {
    STATE.with_borrow(|s| s.policy.available.is_some() && s.policy.notify(now()))
}

pub(super) fn minimum_height() -> i32 {
    if has_release() {
        586
    } else {
        542
    }
}

pub(super) unsafe fn layout(width: i32, height: i32) {
    let left = scale(24);
    let place = |id, x, y, w, h| {
        viewport::place(id, left + x, scale(y), w, scale(h));
    };
    place(HERO, 0, 72, width, 88);
    // Compress the gaps at minimum window height, keeping buttons at full size.
    let gap = if height < scale(minimum_height() + 80) {
        8
    } else {
        16
    };
    let right = width - scale(194);
    let updates = 160 + gap;
    place(UPDATES, 0, updates + 3, width - scale(212), 24);
    place(MESSAGE, 0, updates + 30, width - scale(212), 48);
    place(QUERY, right, updates, scale(194), 35);
    place(RELEASES, right, updates + 42, scale(194), 35);
    let options = updates + 80;
    let half = (width - scale(10)) / 2;
    place(DAILY, 0, options, half, 28);
    place(BETA, half + scale(10), options, half, 28);
    let action = if has_release() && install::supported() {
        (width - scale(20)) / 3
    } else {
        half
    };
    place(SKIP, 0, options + 34, action, 34);
    place(LATER, action + scale(10), options + 34, action, 34);
    place(INSTALL, width - action, options + 34, action, 34);
    let community = options + 30 + 2 * gap + if has_release() { 42 } else { 0 };
    place(LINE1, 0, community - gap, width, 2);
    place(COMMUNITY, 0, community, width, 25);
    let step = (width + scale(10)) / 3;
    let buttons = community + 25 + gap / 2;
    for (i, id) in [FEEDBACK, BUG, ISSUES].into_iter().enumerate() {
        place(id, i as i32 * step, buttons, step - scale(10), 37);
    }
    let star = buttons + 37 + 2 * gap;
    place(LINE2, 0, star - gap, width, 2);
    place(STAR_TITLE, 0, star, width - scale(212), 24);
    place(INVITE, 0, star + 25, width - scale(212), 25);
    place(STAR, right, star + 6, scale(194), 38);
    viewport::place(
        WELCOME,
        left + right,
        height - scale(54),
        scale(194),
        scale(35),
    );
    let author = star + 50 + 2 * gap;
    place(LINE3, 0, author - gap, width, 2);
    place(AUTHOR, 0, author + 7, step - scale(10), 25);
    place(WEBSITE, step, author, step - scale(10), 37);
    place(PROFILE, 2 * step, author, step - scale(10), 37);
}

pub(super) unsafe fn show_page(active: bool) {
    show(TITLE, !active);
    show(INFO, !active);
    for id in CONTROLS {
        show(id, active);
    }
    if !active {
        return;
    }
    label(
        HERO,
        concat!("LoadOwl v", env!("CARGO_PKG_VERSION"), " · MIT"),
    );
    label(UPDATES, tr!("Updates", "Bản cập nhật"));
    label(QUERY, tr!("Check for &updates", "&Kiểm tra cập nhật"));
    label(
        DAILY,
        tr!(
            "Check GitHub daily for updates",
            "Kiểm tra GitHub hằng ngày"
        ),
    );
    label(BETA, tr!("Include beta releases", "Bao gồm các bản beta"));
    label(LATER, tr!("Remind me in 24 hours", "Nhắc lại sau 24 giờ"));
    label(
        INSTALL,
        tr!("Update && restart", "Cập nhật và khởi động lại"),
    );
    label(COMMUNITY, tr!("Help improve LoadOwl", "Góp ý cho LoadOwl"));
    label(FEEDBACK, tr!("Share &feedback", "Gửi gó&p ý"));
    label(BUG, tr!("&Report an issue", "Báo &lỗi"));
    label(ISSUES, tr!("Browse &issues", "&Xem các vấn đề"));
    label(STAR_TITLE, tr!("Enjoying LoadOwl?", "Bạn thích LoadOwl?"));
    label(
        INVITE,
        tr!(
            "Give the project a star to help others find it.",
            "Gắn sao cho dự án để mọi người dễ tìm thấy hơn."
        ),
    );
    label(
        AUTHOR,
        &format!(
            "{}: {}",
            tr!("Author", "Tác giả"),
            env!("CARGO_PKG_AUTHORS")
        ),
    );
    label(WEBSITE, "azadshaikh.com");
    label(PROFILE, "GitHub · @azadshaikh");
    label(WELCOME, tr!("Show &welcome tip", "Xem lại hướng dẫn"));
    label(STAR, tr!("☆  Star on Git&Hub", "☆  Gắn sao trên Git&Hub"));
    label(
        STATUS,
        tr!(
            "Checks contact GitHub. No readings are sent.",
            "Kiểm tra qua GitHub. Không gửi chỉ số."
        ),
    );
    render();
}

unsafe fn render() {
    STATE.with_borrow(|s| {
        let installing = s.transfer.is_some();
        let pending = s.pending.is_some() || installing;
        for id in [INSTALL, SKIP, LATER] {
            let _ = EnableWindow(control(id), !pending);
        }
        let _ = EnableWindow(control(QUERY), !pending);
        let _ = EnableWindow(control(BETA), !pending);
        let p = &s.policy;
        send(DAILY, BM_SETCHECK, p.daily as usize, 0);
        send(BETA, BM_SETCHECK, p.beta as usize, 0);
        let available = p.available.as_deref();
        let notify = p.notify(now());
        show(INSTALL, available.is_some() && install::supported());
        show(SKIP, available.is_some());
        show(LATER, notify);
        label(
            SKIP,
            if notify {
                tr!("Skip this version", "Bỏ qua phiên bản này")
            } else {
                tr!("Restore notification", "Bật lại thông báo")
            },
        );
        let link = match available {
            Some(tag) if tag.len() <= 16 => format!("{} {tag}", tr!("View", "Xem")),
            Some(_) => tr!("Release notes", "Ghi chú phát hành").into(),
            None => tr!("GitHub Releases", "Bản phát hành").into(),
        };
        let message = if installing {
            tr!(
                "Downloading and verifying the installer…",
                "Đang tải và xác minh trình cài đặt…"
            )
        } else if s.failed_update {
            tr!(
                "Update stopped. Check the release files on GitHub.",
                "Đã dừng cập nhật. Hãy kiểm tra bản phát hành trên GitHub."
            )
        } else if pending {
            tr!("Checking GitHub Releases…", "Đang kiểm tra GitHub…")
        } else if matches!(s.result, Some(Report::Failed | Report::Inaccessible)) {
            tr!(
                "Couldn’t check for updates. Try again later.",
                "Chưa thể kiểm tra cập nhật. Hãy thử lại sau."
            )
        } else if available.is_some() {
            if notify {
                tr!(
                    "Update available. View release notes on GitHub.",
                    "Có bản cập nhật. Xem ghi chú trên GitHub."
                )
            } else if p.skipped() {
                tr!("You skipped this version.", "Bạn đã bỏ qua phiên bản này.")
            } else {
                tr!(
                    "Reminder set for this version.",
                    "Đã đặt lời nhắc cho phiên bản này."
                )
            }
        } else {
            match s.result {
                Some(Report::Current) => tr!("You’re up to date.", "Bạn đang dùng bản mới nhất."),
                Some(Report::Empty) => tr!(
                    "No matching releases yet.",
                    "Chưa có bản phát hành phù hợp."
                ),
                _ => tr!(
                    "Check for new versions and read release notes on GitHub.",
                    "Kiểm tra bản mới và xem ghi chú trên GitHub."
                ),
            }
        };
        label(RELEASES, &link);
        label(MESSAGE, message);
    });
}

impl State {
    fn download(&mut self) {
        if self.transfer.is_some() || self.pending.is_some() || !install::supported() {
            return;
        }
        let Some(tag) = self.policy.available.clone() else {
            return;
        };
        let (tx, rx) = channel();
        self.transfer = Some(rx);
        self.failed_update = false;
        let _ = std::thread::Builder::new().spawn(move || {
            let _ = tx.send(install::prepare(&tag));
        });
    }

    fn start(&mut self, time: u32) {
        if self.pending.is_some() || self.transfer.is_some() {
            return;
        }
        let (tx, rx) = channel();
        self.pending = Some(rx);
        self.failed_update = false;
        self.policy.started(time);
        let beta = self.policy.beta;
        // If thread creation fails poll handles the disconnected channel.
        let _ = std::thread::Builder::new().spawn(move || {
            let _ = tx.send(updates::check(beta));
        });
    }

    fn tick(&mut self) -> bool {
        if self.pending.is_none() && !self.policy.daily && self.policy.available.is_none() {
            return false;
        }
        let time = now();
        let mut changed = false;
        if let Some(rx) = &self.pending {
            let result = match rx.try_recv() {
                Ok(report) => report,
                Err(TryRecvError::Disconnected) => Report::Failed,
                Err(TryRecvError::Empty) => return false,
            };
            self.pending = None;
            self.policy.received(&result);
            self.result = Some(result);
            changed = true;
        } else if self.policy.due(time) {
            self.start(time);
            changed = true;
        }
        let notify = self.policy.notify(time);
        changed |= notify != self.notified;
        self.notified = notify;
        changed
    }
}

pub(super) unsafe fn poll() {
    let mut restart = false;
    let changed = STATE.with_borrow_mut(|s| {
        let Some(rx) = &s.transfer else {
            return s.tick();
        };
        match rx.try_recv() {
            Err(TryRecvError::Empty) => return false,
            Ok(Some(handoff)) => restart = handoff.commit(),
            _ => {}
        }
        s.transfer = None;
        s.failed_update = !restart;
        true
    });
    if restart {
        crate::overlay::quit();
        return;
    }
    if changed && !WINDOW.get().is_invalid() && page() == ABOUT {
        render();
        super::layout();
    }
}

fn release_url() -> String {
    STATE.with_borrow(|s| {
        let base = url(RELEASES).unwrap();
        match &s.policy.available {
            Some(tag) if updates::version(tag).is_some() => format!("{base}/tag/{tag}"),
            _ => base.to_owned(),
        }
    })
}

// Only open fixed project and author URLs. No logs, hardware information or settings in the forms.
fn url(id: usize) -> Option<&'static str> {
    Some(match id {
        RELEASES => concat!(env!("CARGO_PKG_REPOSITORY"),"/releases"),
        ISSUES => concat!(env!("CARGO_PKG_REPOSITORY"),"/issues"),
        FEEDBACK => concat!(env!("CARGO_PKG_REPOSITORY"),"/issues/new?title=%5BFeedback%5D%20&body=What%20would%20make%20LoadOwl%20more%20useful%20to%20you%3F%0A%0A"),
        BUG => concat!(env!("CARGO_PKG_REPOSITORY"),"/issues/new?title=%5BBug%5D%20&body=Steps%20to%20reproduce%0A%0AExpected%20result%0A%0AActual%20result%0A%0A"),
        STAR => env!("CARGO_PKG_REPOSITORY"),
        WEBSITE => "https://azadshaikh.com",
        PROFILE => "https://github.com/azadshaikh",
        _ => return None,
    })
}

pub(super) unsafe fn click(id: usize) {
    if id == WELCOME {
        if !crate::overlay::welcome::replay(WINDOW.get()) {
            label(
                STATUS,
                tr!(
                    "The widget is hidden. Make room on the taskbar and try again.",
                    "Tiện ích đang ẩn. Hãy tạo khoảng trống trên thanh tác vụ rồi thử lại."
                ),
            );
        } else {
            show_page(true);
        }
    } else if matches!(id, QUERY | DAILY | BETA | SKIP | LATER | INSTALL) {
        STATE.with_borrow_mut(|s| {
            if s.transfer.is_some() && id != DAILY {
                return;
            }
            match id {
                INSTALL => s.download(),
                QUERY => s.start(now()),
                DAILY => s.policy.toggle_daily(),
                BETA if s.pending.is_none() => {
                    s.failed_update = false;
                    s.policy.toggle_beta();
                    s.result = None;
                }
                SKIP => s.policy.skip_or_restore(now()),
                LATER => s.policy.remind(now()),
                _ => {}
            }
            s.notified = s.policy.notify(now());
        });
        if id == LATER {
            let _ = SetFocus(Some(control(SKIP)));
        }
        render();
        super::layout();
    } else if let Some(target) = url(id) {
        let target = if id == RELEASES {
            release_url()
        } else {
            target.to_owned()
        };
        let result = ShellExecuteW(
            Some(WINDOW.get()),
            w!("open"),
            &HSTRING::from(target),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
        if result.0 as usize <= 32 {
            label(
                STATUS,
                tr!(
                    "Couldn’t open the link. Check your default browser.",
                    "Không thể mở liên kết. Kiểm tra trình duyệt mặc định."
                ),
            );
        }
    }
}

#[cfg(test)]
pub(super) unsafe fn exercise() {
    assert!(IsWindowVisible(control(HERO)).as_bool());
    let mut version = [0u16; 128];
    let len = send(HERO, WM_GETTEXT, version.len(), version.as_mut_ptr() as isize) as usize;
    assert_eq!(
        String::from_utf16_lossy(&version[..len]),
        concat!("LoadOwl v", env!("CARGO_PKG_VERSION"), " · MIT")
    );
    assert!(!IsWindowVisible(control(TITLE)).as_bool());
    assert!(STATE.with_borrow(|s| s.pending.is_none() && s.result.is_none()));
    assert!(url(QUERY).is_none());
    assert!(IsWindowVisible(control(WELCOME)).as_bool());
    assert!(url(WELCOME).is_none());
    for id in [RELEASES, FEEDBACK, BUG, ISSUES, STAR] {
        assert!(IsWindowVisible(control(id)).as_bool());
        assert!(url(id)
            .unwrap()
            .starts_with("https://github.com/loadowl/LoadOwl"));
    }
    assert_ne!(url(FEEDBACK), url(BUG));
    for id in [AUTHOR, WEBSITE, PROFILE] {
        assert!(IsWindowVisible(control(id)).as_bool());
    }
    assert_eq!(url(WEBSITE), Some("https://azadshaikh.com"));
    assert_eq!(url(PROFILE), Some("https://github.com/azadshaikh"));
    assert!(url(AUTHOR).is_none());
    let enabled =
        || windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled(control(QUERY)).as_bool();
    assert!(enabled());
    assert!(!notify() && !has_release());
    assert!(!Policy::load().daily && !Policy::load().beta);
    click(BETA);
    assert!(Policy::load().beta);
    click(BETA);
    // Simulate a completed check today before opting in so the test remains offline.
    STATE.with_borrow_mut(|s| s.policy.started(now()));
    click(DAILY);
    assert!(Policy::load().daily && !Policy::load().due(now()));
    click(DAILY);
    assert!(!Policy::load().daily);
    let (tx, rx) = channel();
    STATE.with_borrow_mut(|s| s.pending = Some(rx));
    render();
    assert!(!enabled());
    click(QUERY);
    tx.send(Report::Available("v2.1.0".into())).unwrap();
    super::refresh();
    assert!(enabled());
    let rect = |id| {
        let mut bounds = RECT::default();
        GetWindowRect(control(id), &mut bounds).unwrap();
        bounds
    };
    let verify_layout = || {
        for (above, below) in [
            (RELEASES, BETA),
            (DAILY, SKIP),
            (LATER, LINE1),
            (PROFILE, WELCOME),
            (AUTHOR, STATUS),
        ] {
            assert!(
                rect(above).bottom <= rect(below).top,
                "overlapping controls {above} and {below}"
            );
        }
        assert!(rect(DAILY).right < rect(BETA).left);
        assert!(rect(SKIP).right < rect(LATER).left);
    };
    verify_layout();
    let mut original = RECT::default();
    GetWindowRect(WINDOW.get(), &mut original).unwrap();
    let resize = |width, height| {
        SetWindowPos(
            WINDOW.get(),
            None,
            0,
            0,
            width,
            height,
            SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
        )
        .unwrap();
    };
    resize(scale(560), scale(360));
    verify_layout();
    resize(
        original.right - original.left,
        original.bottom - original.top,
    );
    let mut text = [0u16; 64];
    let n = GetWindowTextW(control(RELEASES), &mut text) as usize;
    assert!(String::from_utf16_lossy(&text[..n]).contains("v2.1.0"));
    assert!(STATE
        .with_borrow(|s| s.pending.is_none() && matches!(s.result, Some(Report::Available(_)))));
    let (tx, rx) = channel();
    STATE.with_borrow_mut(|s| s.pending = Some(rx));
    drop(tx);
    super::refresh();
    assert!(enabled());
    assert!(STATE.with_borrow(|s| matches!(s.result, Some(Report::Failed))));
    assert!(notify(), "a failed refresh should keep the known release");
    assert_eq!(
        release_url(),
        "https://github.com/loadowl/LoadOwl/releases/tag/v2.1.0"
    );
    assert!(IsWindowVisible(control(LATER)).as_bool());
    assert!(
        !IsWindowVisible(control(INSTALL)).as_bool(),
        "portable test copy"
    );
    let (tx, rx) = channel();
    STATE.with_borrow_mut(|s| s.transfer = Some(rx));
    render();
    assert!(!enabled());
    drop(tx);
    super::refresh();
    assert!(enabled());
    assert!(STATE.with_borrow(|s| s.failed_update && s.transfer.is_none()));
    assert!(
        notify(),
        "a failed download should leave the release available"
    );
    click(LATER);
    assert!(!notify() && !IsWindowVisible(control(LATER)).as_bool());
    click(BETA);
    click(BETA);
    STATE.with_borrow_mut(|s| s.policy.received(&Report::Available("v2.1.0".into())));
    let saved = Policy::load();
    assert!(!saved.notify(now()) && saved.notify(now() + 86_401));
    click(SKIP); // restore
    assert!(notify());
    click(SKIP);
    assert!(!notify() && Policy::load().skipped());
    click(BETA);
    STATE.with_borrow_mut(|s| {
        s.policy.received(&Report::Available("v2.2.0-beta.1".into()));
        assert!(s.policy.notify(now()), "a different tag has its own notification");
    });
    click(SKIP);
    click(BETA);
    STATE.with_borrow_mut(|s| {
        s.policy = Policy::load();
        s.policy.received(&Report::Available("v2.1.0".into()));
        assert!(s.policy.skipped() && Policy::load().skipped());
    });
    click(SKIP); // restoring stable does not restore the skipped beta
    assert!(notify());
    click(BETA);
    STATE.with_borrow_mut(|s| {
        s.policy.received(&Report::Available("v2.2.0-beta.1".into()));
        assert!(s.policy.skipped());
        s.policy.received(&Report::Available("v2.2.0-BETA.1".into()));
        assert!(s.policy.notify(now()), "release tags are case-sensitive");
    });
    click(BETA);
    STATE.with_borrow_mut(|s| {
        s.policy.received(&Report::Available("v2.2.0".into()));
    });
    assert!(notify() && Policy::load().notify(now()));
    // Simulate the cached tag + MutedUntil pair written by a Beta 3 profile.
    crate::overlay::write_setting(w!("Software\\LoadOwl\\Updates"), w!("MutedUntil"), u32::MAX);
    STATE.with_borrow_mut(|s| {
        s.policy = Policy::load();
        assert!(s.policy.skipped());
        s.policy.received(&Report::Current);
        s.policy.received(&Report::Available("v2.2.0".into()));
        assert!(s.policy.skipped());
    });
    click(BETA);
    assert!(!notify() && !has_release());
    click(BETA);
    let (tx, rx) = channel();
    STATE.with_borrow_mut(|s| s.pending = Some(rx));
    DestroyWindow(WINDOW.get()).unwrap();
    tx.send(Report::Available("v2.3.0".into())).unwrap();
    super::refresh();
    assert!(super::update_available());
    super::open(0);
    assert_eq!(page(), 0);
    super::show_update_if_available();
    assert_eq!(page(), ABOUT);
    assert!(IsWindowVisible(control(SKIP)).as_bool());
    STATE.with_borrow_mut(|s| s.policy.received(&Report::Current));
    assert!(!notify() && Policy::load().available.is_none());
    STATE.replace(State::default());
    render();
}
