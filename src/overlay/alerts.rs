//! Opt-in Windows notification-balloon integration for recorder alerts.
use super::*;
use crate::features::{enabled, ALERTS, RECORDER};
use crate::icon;
use std::cell::Cell;
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_INFO, NIIF_RESPECT_QUIET_TIME,
    NIM_ADD, NIM_DELETE, NIM_MODIFY, NIN_BALLOONUSERCLICK, NOTIFYICONDATAW,
};

pub(crate) const CALLBACK: u32 = WM_APP + 8;
const ID: u32 = 0x4c4f;

thread_local! {
    static ICON: Cell<isize> = const { Cell::new(0) };
}

fn wide(dst: &mut [u16], text: &str) {
    dst.fill(0);
    for (out, c) in dst.iter_mut().zip(text.encode_utf16()) {
        *out = c;
    }
}

unsafe fn datum() -> Option<NOTIFYICONDATAW> {
    let icon = ICON.get();
    if icon == 0 {
        return None;
    }
    let mut nid = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: crate::POPUP.get(),
        uID: ID,
        uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
        uCallbackMessage: CALLBACK,
        hIcon: HICON(icon as *mut _),
        ..Default::default()
    };
    wide(&mut nid.szTip, "LoadOwl");
    Some(nid)
}

unsafe fn remove() {
    let icon = ICON.replace(0);
    if icon == 0 {
        return;
    }
    let nid = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: crate::POPUP.get(),
        uID: ID,
        ..Default::default()
    };
    let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
    let _ = DestroyIcon(HICON(icon as *mut _));
}

pub(crate) fn tick() {
    let wanted = enabled(RECORDER) && enabled(ALERTS);
    unsafe {
        if !wanted {
            remove();
            return;
        }
        if ICON.get() != 0 || crate::POPUP.get().is_invalid() {
            return;
        }
        let Ok(handle) = icon::load(32) else {
            return;
        };
        ICON.set(handle.0 as isize);
        if let Some(nid) = datum() {
            if !Shell_NotifyIconW(NIM_ADD, &nid).as_bool() {
                let _ = DestroyIcon(handle);
                ICON.set(0);
            }
        } else {
            let _ = DestroyIcon(handle);
            ICON.set(0);
        }
    }
}

pub(crate) fn notify(alert: &crate::recorder::Alert) {
    if !enabled(RECORDER) || !enabled(ALERTS) {
        return;
    }
    tick();
    unsafe {
        let Some(mut nid) = datum() else {
            return;
        };
        nid.uFlags = NIF_INFO;
        nid.dwInfoFlags = NIIF_INFO | NIIF_RESPECT_QUIET_TIME;
        wide(&mut nid.szInfoTitle, tr!("LoadOwl threshold", "Ngưỡng LoadOwl"));
        wide(&mut nid.szInfo, &alert.text());
        let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
    }
}

pub(crate) fn shutdown() {
    unsafe { remove() }
}

pub(crate) fn callback(lp: LPARAM) -> bool {
    let event = lp.0 as u32 & 0xffff;
    if event == NIN_BALLOONUSERCLICK || event == WM_LBUTTONUP {
        if let Some(bar) = bars::current().first().copied() {
            crate::popup::present_for(bar.hwnd);
        }
        true
    } else {
        false
    }
}
