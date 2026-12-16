use super::*;
use displays::Display;
pub(super) const ID_SKIN: usize = 150;
pub(super) const ID_DENSITY: usize = 160;
pub(super) const ID_ACCENT: usize = 170;
pub(super) const ID_WARN: usize = 180;
pub(super) const ID_INSET: usize = 190;
pub(super) const ID_RESET: usize = 200;
pub(super) const ID_SETTINGS: usize = 202;
const ID_DETAILS: usize = 201;
pub(super) const ID_DISPLAY: usize = 300;

thread_local! {
    pub(super) static PREVIEW: Cell<Option<bars::Bar>> = const { Cell::new(None) };
}

pub(super) unsafe fn build_menu(bar: bars::Bar, screens: &[Display]) -> Result<HMENU> {
    let profile = bar.profile;
    let menu = CreatePopupMenu()?;
    let item = |m: HMENU, flags: MENU_ITEM_FLAGS, id: usize, text: &str| {
        let _ = AppendMenuW(m, flags, id, &HSTRING::from(text));
    };
    let label = screens
        .iter()
        .find(|s| s.id == bar.id)
        .map(Display::label)
        .unwrap_or_default();
    item(
        menu,
        MF_STRING | MF_GRAYED,
        0,
        &format!("LoadOwl   ·   {label}"),
    );
    item(
        menu,
        MF_STRING,
        ID_DETAILS,
        tr!("&View details", "&Xem chi tiết"),
    );
    item(
        menu,
        MF_STRING,
        ID_SETTINGS,
        tr!("&Settings and activity…", "&Cài đặt và hoạt động…"),
    );
    item(menu, MF_SEPARATOR, 0, "");
    let check = |on: bool| if on { MF_CHECKED } else { MF_UNCHECKED };
    if let Ok(sub) = CreatePopupMenu() {
        let last = profile.effective().count_ones() == 1;
        for (i, label) in LABELS.iter().enumerate() {
            // The last metric left can't be turned off, or the bar would be empty
            let grayed = if (last && profile.shown(i))
                || (i >= 4 && !crate::features::enabled(1 << (i - 4)))
            {
                MF_GRAYED
            } else {
                MF_ENABLED
            };
            item(
                sub,
                MF_STRING | check(profile.shown(i)) | grayed,
                ID_SHOW + i,
                label,
            );
        }
        item(
            menu,
            MF_POPUP,
            sub.0 as usize,
            tr!("Show on taskbar", "Hiển thị trên taskbar"),
        );
    }
    if let Ok(sub) = CreatePopupMenu() {
        let centered = taskbar_centered();
        let left = profile.left && centered;
        let left_ok = if centered { MF_ENABLED } else { MF_GRAYED };
        item(
            sub,
            MF_STRING | check(!left),
            ID_POS_RIGHT,
            tr!(
                "Right, next to the notification area",
                "Bên phải, cạnh khay hệ thống"
            ),
        );
        item(
            sub,
            MF_STRING | check(left) | left_ok,
            ID_POS_LEFT,
            tr!("Left edge of the taskbar", "Mép trái taskbar"),
        );
        item(sub, MF_SEPARATOR, 0, "");
        for (i, offset) in [0, 16, 32, 64].iter().enumerate() {
            item(
                sub,
                MF_STRING | check(profile.inset == i as u32),
                ID_INSET + i,
                &tr!(
                    format!("Move inward · {offset} px"),
                    format!("Dịch vào trong · {offset} px")
                ),
            );
        }
        item(menu, MF_POPUP, sub.0 as usize, tr!("Position", "Vị trí"));
    }
    let choices = |parent: HMENU, title: &str, base: usize, selected: u32, names: &[&str]| {
        if let Ok(sub) = CreatePopupMenu() {
            for (i, name) in names.iter().enumerate() {
                item(
                    sub,
                    MF_STRING | check(selected as usize == i),
                    base + i,
                    name,
                );
            }
            item(parent, MF_POPUP, sub.0 as usize, title);
        }
    };
    if let Ok(sub) = CreatePopupMenu() {
        choices(
            sub,
            tr!("Skin", "Giao diện"),
            ID_SKIN,
            profile.skin,
            &[
                tr!("Follow Windows", "Theo Windows"),
                tr!("Light", "Sáng"),
                tr!("Dark", "Tối"),
                tr!("High contrast", "Tương phản cao"),
                "Midnight Navy",
            ],
        );
        choices(
            sub,
            tr!("Spacing", "Khoảng cách"),
            ID_DENSITY,
            profile.compact as u32,
            &[tr!("Comfortable", "Thoải mái"), tr!("Compact", "Thu gọn")],
        );
        choices(
            sub,
            tr!("Accent", "Màu nhấn"),
            ID_ACCENT,
            profile.accent,
            &[
                "Windows",
                tr!("Blue", "Xanh dương"),
                tr!("Violet", "Tím"),
                tr!("Teal", "Xanh ngọc"),
                tr!("Neutral", "Trung tính"),
                tr!("Skin default", "Theo giao diện"),
            ],
        );
        choices(
            sub,
            tr!("Threshold colors", "Màu cảnh báo"),
            ID_WARN,
            profile.thresholds,
            &[
                tr!("Amber and red", "Vàng và đỏ"),
                tr!("Blue and orange", "Xanh và cam"),
                tr!("Monochrome", "Đơn sắc"),
            ],
        );
        item(sub, MF_SEPARATOR, 0, "");
        item(
            sub,
            MF_GRAYED,
            0,
            tr!(
                "Highlight an option to preview",
                "Di chuyển đến tùy chọn để xem trước"
            ),
        );
        item(
            menu,
            MF_POPUP,
            sub.0 as usize,
            tr!("&Appearance", "&Hiển thị"),
        );
    }
    item(
        menu,
        MF_STRING,
        ID_RESET,
        tr!("Reset this display", "Đặt lại màn hình này"),
    );
    item(menu, MF_SEPARATOR, 0, "");
    if let Ok(sub) = CreatePopupMenu() {
        item(
            sub,
            MF_STRING | check(displays::MODE.get() == displays::PRIMARY),
            ID_PRIMARY,
            tr!("Primary only", "Chỉ màn hình chính"),
        );
        item(
            sub,
            MF_STRING | check(displays::MODE.get() == displays::ALL),
            ID_ALL,
            tr!("All taskbars", "Tất cả thanh tác vụ"),
        );
        item(sub, MF_SEPARATOR, 0, "");
        let active = displays::selected(screens);
        for (i, screen) in screens.iter().enumerate() {
            let checked = active.iter().any(|d| d.id == screen.id);
            let flags = if screen.tray.is_none() || (checked && active.len() == 1) {
                MF_GRAYED
            } else {
                MF_ENABLED
            };
            item(
                sub,
                MF_STRING | flags | check(checked),
                ID_DISPLAY + i,
                &screen.label(),
            );
        }
        if screens.iter().any(|s| s.tray.is_none()) {
            item(sub, MF_SEPARATOR, 0, "");
            item(
                sub,
                MF_STRING | MF_GRAYED,
                0,
                tr!(
                    "Enable taskbars on all displays in Windows Settings",
                    "Bật thanh tác vụ trên mọi màn hình trong Cài đặt Windows",
                ),
            );
        }
        item(menu, MF_POPUP, sub.0 as usize, tr!("Displays", "Màn hình"));
    }
    item(
        menu,
        MF_STRING | check(autostart::enabled()),
        ID_AUTOSTART,
        tr!("Start with Windows", "Khởi động cùng Windows"),
    );
    if let Ok(sub) = CreatePopupMenu() {
        // Language names stay in their own language so anyone can find theirs
        let current = i18n::choice();
        item(
            sub,
            MF_STRING | check(current == Choice::Auto),
            ID_LANG_AUTO,
            tr!("Automatic (Windows)", "Tự động (theo Windows)"),
        );
        item(
            sub,
            MF_STRING | check(current == Choice::En),
            ID_LANG_EN,
            "English",
        );
        item(
            sub,
            MF_STRING | check(current == Choice::Vi),
            ID_LANG_VI,
            "Tiếng Việt",
        );
        item(menu, MF_POPUP, sub.0 as usize, tr!("Language", "Ngôn ngữ"));
    }
    item(menu, MF_SEPARATOR, 0, "");
    item(menu, MF_STRING, ID_EXIT, tr!("Exit", "Thoát"));
    Ok(menu)
}

pub(crate) unsafe fn keyboard_menu() {
    let mut pt = POINT::default();
    let _ = GetCursorPos(&mut pt);
    let monitor = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
    let bars = bars::current();
    if let Some(bar) = bars
        .iter()
        .find(|b| MonitorFromWindow(b.tray, MONITOR_DEFAULTTONEAREST) == monitor)
        .or_else(|| bars.first())
    {
        context_menu(bar.hwnd, true);
    }
}

pub(super) unsafe fn context_menu(hwnd: HWND, keyboard: bool) {
    if PREVIEW.get().is_some() {
        return;
    }
    let Some(bar) = bars::find(hwnd) else { return };
    let screens = displays::inventory();
    popup::close();
    let Ok(menu) = build_menu(bar, &screens) else {
        return;
    };
    let mut pt = POINT::default();
    let _ = GetCursorPos(&mut pt);
    // Open above the bar: the menu is in the ordinary band, so the taskbar may be drawn over it
    let mut r = RECT::default();
    let _ = GetWindowRect(hwnd, &mut r);
    // Must be foreground or the menu won't close when clicking elsewhere
    let _ = SetForegroundWindow(host());
    PREVIEW.set(Some(bar));
    if keyboard {
        if !IsWindowVisible(hwnd).as_bool() {
            let _ = GetWindowRect(bar.tray, &mut r);
        }
        pt.x = r.right;
    }
    let cmd = TrackPopupMenu(
        menu,
        TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN | TPM_RIGHTALIGN,
        pt.x,
        r.top,
        None,
        host(),
        None,
    );
    let _ = DestroyMenu(menu);
    preview(WPARAM(0));
    PREVIEW.set(None);
    if bars::find(hwnd).is_none_or(|b| b.id != bar.id) {
        return;
    }
    let id = cmd.0 as usize;
    if id >= ID_DISPLAY {
        if let Some(screen) = screens.get(id - ID_DISPLAY) {
            displays::toggle(&displays::inventory(), screen.id);
            let _ = sync();
        }
    } else {
        handle_command(hwnd, id);
    }
}

// All previews and commits use the same transformation of the saved profile.
fn changed(mut p: Profile, id: usize) -> Option<Profile> {
    let in_group = |base, count| (base..base + count).contains(&id);
    match id {
        ID_RESET => p = Profile::default(),
        ID_POS_LEFT => p.left = true,
        ID_POS_RIGHT => p.left = false,
        _ if in_group(ID_SHOW, LABELS.len()) => {
            p.metrics ^= 1 << (id - ID_SHOW);
            if p.metrics == 0 {
                return None;
            }
        }
        _ if in_group(ID_SKIN, skin::MIDNIGHT_NAVY as usize + 1) => p.skin = (id - ID_SKIN) as u32,
        _ if in_group(ID_INSET, 4) => p.inset = (id - ID_INSET) as u32,
        _ if in_group(ID_DENSITY, 2) => p.compact = id == ID_DENSITY + 1,
        _ if in_group(ID_ACCENT, skin::SKIN_ACCENT as usize + 1) => {
            p.accent = (id - ID_ACCENT) as u32
        }
        _ if in_group(ID_WARN, 3) => p.thresholds = (id - ID_WARN) as u32,
        _ => return None,
    }
    Some(p)
}

unsafe fn fits(bar: bars::Bar, p: Profile) -> bool {
    !IsWindowVisible(bar.tray).as_bool() || target_rect(bar.tray, p).is_some()
}

unsafe fn apply(hwnd: HWND, p: Profile) {
    bars::set_profile(hwnd, p);
    update_position(hwnd);
    let _ = InvalidateRect(Some(hwnd), None, false);
    let _ = UpdateWindow(hwnd);
}

pub(crate) unsafe fn preview(wp: WPARAM) {
    let Some(bar) = PREVIEW.get() else { return };
    let Some(now) = bars::find(bar.hwnd).filter(|b| b.id == bar.id) else {
        return;
    };
    let flags = MENU_ITEM_FLAGS((wp.0 >> 16) as u32);
    let id = wp.0 & 0xffff;
    let trial = changed(bar.profile, id)
        .filter(|_| (flags & (MF_POPUP | MF_GRAYED | MF_DISABLED)).0 == 0)
        .filter(|p| fits(bar, *p))
        .unwrap_or(bar.profile);
    if trial != now.profile {
        apply(bar.hwnd, trial);
    }
}

pub(super) unsafe fn handle_command(hwnd: HWND, command: usize) {
    let Some(bar) = bars::find(hwnd) else { return };
    if let Some(next) = changed(bar.profile, command) {
        if !fits(bar, next) {
            message(
                tr!(
                    "There is not enough taskbar space. Try Compact spacing or fewer metrics.",
                    "Không đủ chỗ trên thanh tác vụ. Hãy thu gọn hoặc giảm số chỉ số."
                ),
                MB_OK | MB_ICONINFORMATION,
            );
            return;
        }
        next.save(bar.id);
        apply(hwnd, next);
        return;
    }

    match command {
        ID_AUTOSTART => {
            if !autostart::set(!autostart::enabled()) {
                let text = tr!(
                    "Windows didn't allow starting with Windows. Turn LoadOwl on in Settings > Apps > Startup.",
                    "Windows không cho bật khởi động cùng Windows. Hãy bật LoadOwl trong Cài đặt > Ứng dụng > Khởi động.",
                );
                message(text, MB_OK | MB_ICONINFORMATION);
            }
        }
        ID_DETAILS => popup::toggle(hwnd),
        ID_SETTINGS => crate::settings::open(),
        id @ (ID_PRIMARY | ID_ALL) => {
            displays::mode(if id == ID_ALL {
                displays::ALL
            } else {
                displays::PRIMARY
            });
            let _ = sync();
        }
        id @ (ID_LANG_AUTO | ID_LANG_EN | ID_LANG_VI) => {
            i18n::set_choice(match id {
                ID_LANG_EN => Choice::En,
                ID_LANG_VI => Choice::Vi,
                _ => Choice::Auto,
            });
            let _ = InvalidateRect(Some(hwnd), None, false);
        }
        ID_EXIT => quit(),
        _ => {}
    }
}
