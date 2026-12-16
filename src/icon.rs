//! Each top-level window owns a pair of icons at its current DPI.
use windows::core::PCWSTR;
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
use windows::Win32::UI::WindowsAndMessaging::*;

const RESOURCE: PCWSTR = PCWSTR(std::ptr::without_provenance(1)); // assets/loadowl.rc

pub(crate) unsafe fn load(size: i32) -> windows::core::Result<HICON> {
    // LR_SHARED can return a previously loaded size for this resource.
    let module = GetModuleHandleW(None)?.into();
    LoadImageW(
        Some(module),
        RESOURCE,
        IMAGE_ICON,
        size,
        size,
        LR_DEFAULTCOLOR,
    )
    .map(|image| HICON(image.0))
}

pub unsafe fn handle(hwnd: HWND, msg: u32, wp: WPARAM) {
    let dpi = match msg {
        WM_CREATE => GetDpiForWindow(hwnd),
        WM_DPICHANGED => wp.0 as u32 & 0xffff,
        WM_DESTROY => 0,
        _ => return,
    };
    for (kind, metric) in [(ICON_SMALL, SM_CXSMICON), (ICON_BIG, SM_CXICON)] {
        let icon = if dpi == 0 {
            HICON::default()
        } else if let Ok(icon) = load(GetSystemMetricsForDpi(metric, dpi)) {
            icon
        } else {
            continue;
        };
        let old = SendMessageW(
            hwnd,
            WM_SETICON,
            Some(WPARAM(kind as usize)),
            Some(LPARAM(icon.0 as isize)),
        );
        if old.0 != 0 {
            let _ = DestroyIcon(HICON(old.0 as _));
        }
    }
}

#[cfg(test)]
pub unsafe fn verify(hwnd: HWND) {
    let original = GetDpiForWindow(hwnd);
    let check = |dpi| {
        for (kind, metric) in [(ICON_SMALL, SM_CXSMICON), (ICON_BIG, SM_CXICON)] {
            let icon = SendMessageW(hwnd, WM_GETICON, Some(WPARAM(kind as usize)), None);
            assert_ne!(icon.0, 0);
            verify_size(HICON(icon.0 as _), GetSystemMetricsForDpi(metric, dpi));
        }
    };
    check(original);
    for dpi in [96, 120, 144, 192, 216, original] {
        handle(hwnd, WM_DPICHANGED, WPARAM(dpi as usize));
        check(dpi);
    }
}

#[cfg(test)]
unsafe fn verify_size(icon: HICON, size: i32) {
    use windows::Win32::Graphics::Gdi::{DeleteObject, GetObjectW, BITMAP};
    let mut info = ICONINFO::default();
    GetIconInfo(icon, &mut info).unwrap();
    let mut bmp = BITMAP::default();
    assert_ne!(
        GetObjectW(
            info.hbmColor.into(),
            size_of::<BITMAP>() as i32,
            Some(&mut bmp as *mut _ as _)
        ),
        0
    );
    assert_eq!((bmp.bmWidth, bmp.bmHeight), (size, size));
    let _ = DeleteObject(info.hbmColor.into());
    let _ = DeleteObject(info.hbmMask.into());
}

#[test]
fn embedded_icon_sizes() {
    unsafe {
        for size in [16, 20, 24, 32, 40, 48, 64, 256] {
            let icon = load(size).unwrap();
            verify_size(icon, size);
            DestroyIcon(icon).unwrap();
        }
    }
}
