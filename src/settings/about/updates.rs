//! One anonymous HTTPS request per explicit check. Only version tags are used.
use semver::Version;
use std::{
    ffi::c_void,
    ptr,
    time::{Duration, Instant},
};
use windows::{
    core::{w, HSTRING, PCWSTR},
    Data::Json::JsonArray,
    Win32::{
        Networking::WinHttp::*,
        System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED},
    },
};

#[derive(Debug, PartialEq)]
pub(super) enum Report {
    Available(Version),
    Current,
    Empty,
    Inaccessible,
    Failed,
}

fn compare(body: &str, installed: &str) -> Option<Report> {
    let mut local = Version::parse(installed).ok()?;
    // A development build precedes even the first alpha of the same version.
    if local.pre.as_str() == "dev" {
        local.pre = semver::Prerelease::new("0").ok()?;
    }
    let releases = JsonArray::Parse(&HSTRING::from(body)).ok()?;
    let mut best: Option<Version> = None;
    let mut invalid = false;
    for i in 0..releases.Size().ok()? {
        let release = releases.GetObjectAt(i).ok()?;
        if release.GetNamedBoolean(&HSTRING::from("draft")).ok()?
            || (local.pre.is_empty()
                && release.GetNamedBoolean(&HSTRING::from("prerelease")).ok()?)
        {
            continue;
        }
        let tag = release
            .GetNamedString(&HSTRING::from("tag_name"))
            .ok()?
            .to_string();
        let Ok(version) = Version::parse(tag.strip_prefix('v').unwrap_or(&tag)) else {
            invalid = true;
            continue;
        };
        if local.pre.is_empty() && !version.pre.is_empty() {
            continue;
        }
        if best
            .as_ref()
            .is_none_or(|v| version.cmp_precedence(v).is_gt())
        {
            best = Some(version);
        }
    }
    match best {
        Some(v) if v.cmp_precedence(&local).is_gt() => Some(Report::Available(v)),
        _ if invalid => None,
        Some(_) => Some(Report::Current),
        None => Some(Report::Empty),
    }
}

struct Handle(*mut c_void);
impl Handle {
    fn new(raw: *mut c_void) -> Option<Self> {
        if raw.is_null() {
            None
        } else {
            Some(Self(raw))
        }
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            let _ = WinHttpCloseHandle(self.0);
        }
    }
}

unsafe fn fetch() -> Option<Report> {
    let start = Instant::now();
    let session = Handle::new(WinHttpOpen(
        w!("LoadOwl"),
        WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
        PCWSTR::null(),
        PCWSTR::null(),
        0,
    ))?;
    WinHttpSetTimeouts(session.0, 3000, 3000, 3000, 5000).ok()?;
    let connection = Handle::new(WinHttpConnect(session.0, w!("api.github.com"), 443, 0))?;
    let request = Handle::new(WinHttpOpenRequest(
        connection.0,
        w!("GET"),
        w!("/repos/loadowl/LoadOwl/releases?per_page=30"),
        PCWSTR::null(),
        PCWSTR::null(),
        ptr::null(),
        WINHTTP_FLAG_SECURE,
    ))?;
    let disable =
        WINHTTP_DISABLE_AUTHENTICATION | WINHTTP_DISABLE_REDIRECTS | WINHTTP_DISABLE_COOKIES;
    WinHttpSetOption(
        Some(request.0),
        WINHTTP_OPTION_DISABLE_FEATURE,
        Some(&disable.to_ne_bytes()),
    )
    .ok()?;
    WinHttpSendRequest(request.0, None, None, 0, 0, 0).ok()?;
    WinHttpReceiveResponse(request.0, ptr::null_mut()).ok()?;
    let mut status = 0u32;
    let mut size = size_of::<u32>() as u32;
    WinHttpQueryHeaders(
        request.0,
        WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
        PCWSTR::null(),
        Some(ptr::addr_of_mut!(status).cast()),
        &mut size,
        ptr::null_mut(),
    )
    .ok()?;
    match status {
        404 => return Some(Report::Inaccessible),
        200 => (),
        _ => return None,
    }
    let mut body = Vec::new();
    let mut chunk = [0u8; 8192];
    while start.elapsed() < Duration::from_secs(15) {
        let mut count = 0;
        WinHttpReadData(
            request.0,
            chunk.as_mut_ptr().cast(),
            chunk.len() as u32,
            &mut count,
        )
        .ok()?;
        if count == 0 {
            return compare(std::str::from_utf8(&body).ok()?, env!("CARGO_PKG_VERSION"));
        }
        if body.len() + count as usize > 2 * 1024 * 1024 {
            break;
        }
        body.extend_from_slice(&chunk[..count as usize]);
    }
    None
}

pub(super) fn check() -> Report {
    unsafe {
        if CoInitializeEx(None, COINIT_MULTITHREADED).is_err() {
            return Report::Failed;
        }
        let result = fetch();
        CoUninitialize();
        result.unwrap_or(Report::Failed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn release_channels_and_precedence() {
        let feed = r#"[
            {"draft":true,"tag_name":"v3.0.0"},
            {"draft":false,"prerelease":true,"tag_name":"v1.0.0-beta.1"},
            {"draft":false,"prerelease":false,"tag_name":"0.10.0+portable"},
            {"draft":false,"prerelease":false,"tag_name":"v0.9.0"}
        ]"#;
        assert_eq!(
            compare(feed, "0.9.0"),
            Some(Report::Available(
                Version::parse("0.10.0+portable").unwrap()
            ))
        );
        assert_eq!(compare(feed, "0.10.0"), Some(Report::Current));
        assert_eq!(
            compare(feed, "1.0.0-dev"),
            Some(Report::Available(Version::parse("1.0.0-beta.1").unwrap()))
        );
        assert_eq!(compare(feed, "1.0.0-beta.2"), Some(Report::Current));
        let beta = r#"[{"draft":false,"prerelease":false,"tag_name":"v2.0.0-rc.1"}]"#;
        assert_eq!(compare(beta, "1.0.0"), Some(Report::Empty));
    }

    #[test]
    fn empty_or_invalid_feed_is_never_current() {
        assert_eq!(compare("[]", "0.1.0"), Some(Report::Empty));
        for body in [
            "invalid",
            "{}",
            "[{}]",
            r#"[{"draft":false,"prerelease":false,"tag_name":"https://example.com"}]"#,
        ] {
            assert_eq!(compare(body, "0.1.0"), None);
        }
    }
}
