//! Settings → About. Opening the page is entirely local.
mod updates;
use super::*;
use crate::{gdi::Canvas, overlay::skin::Palette};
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
pub(super) const CONTROLS: std::ops::RangeInclusive<usize> = HERO..=WELCOME;

#[derive(Default)]
struct State {
    pending: Option<Receiver<Report>>,
    result: Option<Report>,
}
thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

pub(super) unsafe fn create() -> Result<()> {
    for id in CONTROLS {
        let (class, style) = match id {
            HERO => (w!("STATIC"), WINDOW_STYLE(0x0d)), // SS_OWNERDRAW
            LINE1 | LINE2 | LINE3 => (w!("STATIC"), WINDOW_STYLE(0x10)), // SS_ETCHEDHORZ
            QUERY | RELEASES | FEEDBACK | BUG | ISSUES | STAR | WEBSITE | PROFILE | WELCOME => (w!("BUTTON"), WS_TABSTOP),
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

pub(super) unsafe fn layout(width: i32, height: i32) {
    let left = scale(24);
    let place = |id, x, y, w, h| {
        let _ = MoveWindow(control(id), left + x, scale(y), w, scale(h), true);
    };
    place(HERO, 0, 72, width, 88);
    // Compress the gaps at minimum window height, keeping buttons at full size.
    let gap = if height < scale(586) { 9 } else { 18 };
    let right = width - scale(194);
    let updates = 160 + gap;
    place(UPDATES, 0, updates + 3, width - scale(212), 24);
    place(MESSAGE, 0, updates + 30, width - scale(212), 48);
    place(QUERY, right, updates, scale(194), 35);
    place(RELEASES, right, updates + 42, scale(194), 35);
    let community = updates + 78 + 2 * gap;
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
    let _ = MoveWindow(control(WELCOME), left + right, height - scale(54), scale(194), scale(35), true);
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
        &format!("{}: {}", tr!("Author", "Tác giả"), env!("CARGO_PKG_AUTHORS")),
    );
    label(WEBSITE, "azadshaikh.com");
    label(PROFILE, "GitHub · @azadshaikh");
    label(WELCOME, tr!("Show &welcome tip", "Xem lại hướng dẫn"));
    label(STAR, tr!("☆  Star on Git&Hub", "☆  Gắn sao trên Git&Hub"));
    label(
        STATUS,
        tr!(
            "Checks are manual. No readings are sent. Links open in your browser.",
            "Kiểm tra thủ công. Không gửi chỉ số. Liên kết mở trong trình duyệt."
        ),
    );
    render();
}

unsafe fn render() {
    STATE.with_borrow(|s| {
        let pending = s.pending.is_some();
        let _ = EnableWindow(control(QUERY), !pending);
        let mut link = tr!("GitHub Releases", "Bản phát hành").to_string();
        let message = if pending {
            tr!("Checking GitHub Releases…", "Đang kiểm tra GitHub…")
        } else {
            match &s.result {
                None => tr!(
                    "Get new versions and read release notes on GitHub Releases.",
                    "Xem phiên bản mới và ghi chú phát hành trên GitHub Releases."
                ),
                Some(Report::Available(v)) => {
                    if v.to_string().len() <= 15 {
                        link = format!("{} v{v}", tr!("View", "Xem"));
                    }
                    tr!(
                        "Update available on GitHub Releases.",
                        "Đã có bản cập nhật trên GitHub Releases."
                    )
                }
                Some(Report::Current) => tr!("You’re up to date.", "Bạn đang dùng bản mới nhất."),
                Some(Report::Empty) => tr!(
                    "No releases available for this build yet.",
                    "Chưa có bản phát hành cho phiên bản này."
                ),
                Some(Report::Inaccessible) => tr!(
                    "Public releases unavailable. Open GitHub Releases to check with your account.",
                    "Không có quyền truy cập công khai. Mở GitHub Releases bằng tài khoản của bạn."
                ),
                Some(Report::Failed) => tr!(
                    "Couldn’t check for updates. Try again or open GitHub Releases.",
                    "Không kiểm tra được. Hãy thử lại hoặc mở GitHub Releases."
                ),
            }
        };
        label(RELEASES, &link);
        label(MESSAGE, message);
    });
}

pub(super) unsafe fn poll() {
    let changed = STATE.with_borrow_mut(|s| {
        let Some(rx) = &s.pending else { return false };
        let result = match rx.try_recv() {
            Ok(report) => report,
            Err(TryRecvError::Disconnected) => Report::Failed,
            Err(TryRecvError::Empty) => return false,
        };
        s.pending = None;
        s.result = Some(result);
        true
    });
    if changed {
        render();
    }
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
            label(STATUS, tr!(
                "The widget is hidden. Make room on the taskbar and try again.",
                "Tiện ích đang ẩn. Hãy tạo khoảng trống trên thanh tác vụ rồi thử lại."
            ));
        } else {
            show_page(true);
        }
    } else if id == QUERY {
        STATE.with_borrow_mut(|s| {
            if s.pending.is_some() {
                return;
            }
            let (tx, rx) = channel();
            s.pending = Some(rx);
            // If thread creation fails the sender drops and poll handles the disconnect.
            let _ = std::thread::Builder::new().spawn(move || {
                let _ = tx.send(updates::check());
            });
        });
        render();
    } else if let Some(target) = url(id) {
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
    let (tx, rx) = channel();
    STATE.with_borrow_mut(|s| s.pending = Some(rx));
    render();
    assert!(!enabled());
    click(QUERY);
    tx.send(Report::Available(semver::Version::new(2, 1, 0)))
        .unwrap();
    super::refresh();
    assert!(enabled());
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
    STATE.replace(State::default());
    render();
}
