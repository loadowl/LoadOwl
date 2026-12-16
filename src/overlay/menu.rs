use super::*;
pub(super) const ID_SKIN: usize = 150;
pub(super) const ID_DENSITY: usize = 160;
pub(super) const ID_ACCENT: usize = 170;
pub(super) const ID_WARN: usize = 180;
pub(super) const ID_LAYOUT: usize = 190;
pub(super) const ID_SETTINGS: usize = 202;
const ID_DETAILS: usize = 201;

thread_local! {
    pub(super) static PREVIEW: Cell<Option<bars::Bar>> = const { Cell::new(None) };
}

pub(super) unsafe fn build_menu(bar: bars::Bar) -> Result<HMENU> {
    let profile = bar.profile;
    let menu = CreatePopupMenu()?;
    let item = |m: HMENU, flags: MENU_ITEM_FLAGS, id: usize, text: &str| {
        let _ = AppendMenuW(m, flags, id, &HSTRING::from(text));
    };
    item(
        menu,
        MF_STRING,
        ID_DETAILS,
        tr!("&View dashboard", "&Xem bảng điều khiển"),
    );
    item(menu, MF_STRING, ID_SETTINGS, tr!("&Settings…", "&Cài đặt…"));
    item(menu, MF_SEPARATOR, 0, "");
    let check = |on: bool| if on { MF_CHECKED } else { MF_UNCHECKED };
    if let Ok(sub) = CreatePopupMenu() {
        let last = profile.effective().count_ones() == 1;
        for (i, label) in LABELS.iter().enumerate() {
            if i >= 6 && !crate::features::enabled(crate::features::NETWORK) {
                continue;
            }
            let label = match i {
                4 => tr!("Power", "Công suất"),
                5 => tr!("Temperature", "Nhiệt độ"),
                6 => tr!("Download ↓", "Tải xuống ↓"),
                7 => tr!("Upload ↑", "Tải lên ↑"),
                _ => *label,
            };
            // The last metric left can't be turned off, or the bar would be empty
            let grayed = if (last && profile.shown(i)) || (Profile::available() & (1 << i) == 0) {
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
            &displays::skins(),
        );
        choices(
            sub,
            tr!("Widget layout", "Bố cục tiện ích"),
            ID_LAYOUT,
            profile.layout as u32,
            &displays::layouts(),
        );
        if profile.layout != displays::WidgetLayout::Compact {
            choices(
                sub,
                tr!("Spacing", "Khoảng cách"),
                ID_DENSITY,
                profile.compact as u32,
                &displays::spacing(),
            );
        }
        choices(
            sub,
            tr!("Accent", "Màu nhấn"),
            ID_ACCENT,
            profile.accent,
            &displays::accents(),
        );
        choices(
            sub,
            tr!("Threshold colors", "Màu cảnh báo"),
            ID_WARN,
            profile.thresholds,
            &displays::warnings(),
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
    welcome::dismiss();
    if PREVIEW.get().is_some() {
        return;
    }
    let Some(bar) = bars::find(hwnd) else { return };
    popup::close();
    let Ok(menu) = build_menu(bar) else {
        return;
    };
    let mut pt = POINT::default();
    let _ = GetCursorPos(&mut pt);
    // Open on the desktop side of the taskbar, outside Explorer's z-order band.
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
    let mut mi = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let _ = GetMonitorInfoW(
        MonitorFromWindow(bar.tray, MONITOR_DEFAULTTONEAREST),
        &mut mi,
    );
    let screen = mi.rcMonitor;
    let (flags, x, y) = if let Some(side) = side_anchor(hwnd) {
        let y = if keyboard {
            r.top + (r.bottom - r.top) / 2
        } else {
            pt.y
        };
        if side.left - screen.left < screen.right - side.right {
            (TPM_LEFTALIGN | TPM_VCENTERALIGN, side.right, y)
        } else {
            (TPM_RIGHTALIGN | TPM_VCENTERALIGN, side.left, y)
        }
    } else if r.bottom - screen.top < screen.bottom - r.top {
        (TPM_TOPALIGN | TPM_RIGHTALIGN, pt.x, r.bottom)
    } else {
        (TPM_BOTTOMALIGN | TPM_RIGHTALIGN, pt.x, r.top)
    };
    let cmd = TrackPopupMenu(
        menu,
        TPM_RETURNCMD | TPM_RIGHTBUTTON | flags,
        x,
        y,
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
    handle_command(hwnd, cmd.0 as usize);
}

// All previews and commits use the same transformation of the saved profile.
fn changed(mut p: Profile, id: usize) -> Option<Profile> {
    let in_group = |base, count| (base..base + count).contains(&id);
    match id {
        _ if in_group(ID_SHOW, LABELS.len()) => {
            if !p.toggle_metric(id - ID_SHOW) {
                return None;
            }
        }
        _ if in_group(ID_SKIN, skin::MIDNIGHT_NAVY as usize + 1) => p.skin = (id - ID_SKIN) as u32,
        _ if in_group(ID_LAYOUT, displays::layouts().len()) => {
            p.layout = displays::WidgetLayout::from_index((id - ID_LAYOUT) as u32)
        }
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

pub(super) unsafe fn apply(hwnd: HWND, p: Profile) {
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
        if let Err(reason) = displays::commit(bar.id, next) {
            message(reason, MB_OK | MB_ICONINFORMATION);
        }
        crate::settings::preferences_changed();
        return;
    }

    match command {
        ID_DETAILS => popup::toggle(hwnd),
        ID_SETTINGS => crate::settings::open_for(bar.id),
        ID_EXIT => quit(),
        _ => {}
    }
    crate::settings::preferences_changed();
}
