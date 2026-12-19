//! One anonymous HTTPS request per check. All links stay on the LoadOwl repository.
use semver::Version;
use std::{
    ffi::c_void,
    ptr,
    time::{Duration, Instant},
};
use windows::{
    core::{factory, w, Interface, Type, HSTRING, PCWSTR},
    Data::Json::{IJsonArrayStatics, JsonArray},
    Win32::{
        Networking::WinHttp::*,
        System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED},
    },
};

#[derive(Debug, PartialEq)]
pub(super) enum Report {
    Available(String),
    Current,
    Empty,
    Inaccessible,
    Failed,
}

pub(super) fn version(tag: &str) -> Option<Version> {
    if tag.len() > 96 {
        return None;
    }
    Version::parse(tag.strip_prefix('v').unwrap_or(tag)).ok()
}

// JsonArray::Parse caches its WinRT factory across calls. A short-lived
// worker may tear down the last COM apartment, invalidating that cache.
// Acquire the same interface per request and drop it before CoUninitialize.
fn parse_array(body: &str) -> Option<JsonArray> {
    let parser = factory::<JsonArray, IJsonArrayStatics>().ok()?;
    let input = HSTRING::from(body);
    let mut result = ptr::null_mut();
    unsafe {
        // Match the generated Parse ABI. Both input and parser outlive the
        // call, and from_abi takes ownership only on success.
        (parser.vtable().Parse)(
            parser.as_raw(),
            std::mem::transmute_copy(&input),
            &mut result,
        )
        .and_then(|| JsonArray::from_abi(result))
        .ok()
    }
}

fn compare(body: &str, installed: &str, include_beta: bool) -> Option<Report> {
    let mut local = Version::parse(installed).ok()?;
    // A development build precedes even the first alpha of the same version.
    if local.pre.as_str() == "dev" {
        local.pre = semver::Prerelease::new("0").ok()?;
    }
    let releases = parse_array(body)?;
    let mut best: Option<(Version, String)> = None;
    let mut found_local = false;
    let mut invalid = false;
    for i in 0..releases.Size().ok()? {
        let release = releases.GetObjectAt(i).ok()?;
        if release.GetNamedBoolean(&HSTRING::from("draft")).ok()? {
            continue;
        }
        let tag = release
            .GetNamedString(&HSTRING::from("tag_name"))
            .ok()?
            .to_string();
        let Some(version) = version(&tag) else {
            invalid = true;
            continue;
        };
        // A GitHub "Latest" release can still carry a beta version tag.
        found_local |= version.cmp_precedence(&local).is_eq();
        if !include_beta
            && (!version.pre.is_empty()
                || release.GetNamedBoolean(&HSTRING::from("prerelease")).ok()?)
        {
            continue;
        }
        if best
            .as_ref()
            .is_none_or(|(v, _)| version.cmp_precedence(v).is_gt())
        {
            best = Some((version, tag));
        }
    }
    match best {
        Some((v, tag)) if v.cmp_precedence(&local).is_gt() => Some(Report::Available(tag)),
        _ if invalid => None,
        Some(_) => Some(Report::Current),
        None if found_local => Some(Report::Current),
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

enum Response {
    Missing,
    Data(Vec<u8>),
    Redirect(String),
}

unsafe fn get(host: &str, path: &str, limit: usize, timeout: u64) -> Option<Response> {
    let start = Instant::now();
    let session = Handle::new(WinHttpOpen(
        w!("LoadOwl"),
        WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
        PCWSTR::null(),
        PCWSTR::null(),
        0,
    ))?;
    // The asset CDN can have multiple routes. Give Windows enough time to
    // try another address when the first one stalls. Keep feed checks short.
    if host == "api.github.com" {
        WinHttpSetTimeouts(session.0, 3000, 3000, 3000, 5000).ok()?;
    } else {
        WinHttpSetTimeouts(session.0, 5000, 30000, 15000, 15000).ok()?;
    }
    let connection = Handle::new(WinHttpConnect(session.0, &HSTRING::from(host), 443, 0))?;
    let request = Handle::new(WinHttpOpenRequest(
        connection.0,
        w!("GET"),
        &HSTRING::from(path),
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
        404 => return Some(Response::Missing),
        301 | 302 | 303 | 307 | 308 => {
            let mut url = [0u16; 8192];
            let mut size = size_of_val(&url) as u32;
            WinHttpQueryHeaders(
                request.0,
                WINHTTP_QUERY_LOCATION,
                PCWSTR::null(),
                Some(url.as_mut_ptr().cast()),
                &mut size,
                ptr::null_mut(),
            )
            .ok()?;
            return Some(Response::Redirect(
                String::from_utf16(&url[..url.iter().position(|&c| c == 0)?]).ok()?,
            ));
        }
        200 => (),
        _ => return None,
    }
    let mut body = Vec::new();
    let mut chunk = [0u8; 8192];
    while start.elapsed() < Duration::from_secs(timeout) {
        let mut count = 0;
        WinHttpReadData(
            request.0,
            chunk.as_mut_ptr().cast(),
            chunk.len() as u32,
            &mut count,
        )
        .ok()?;
        if count == 0 {
            return Some(Response::Data(body));
        }
        if body.len() + count as usize > limit {
            break;
        }
        body.extend_from_slice(&chunk[..count as usize]);
    }
    None
}

// Only the release-asset endpoint can redirect, and only once to GitHub's HTTPS storage.
fn storage(url: &str) -> Option<(&str, &str)> {
    let rest = url.strip_prefix("https://")?;
    let (host, path) = rest.split_at(rest.find('/')?);
    matches!(
        host,
        "release-assets.githubusercontent.com" | "objects.githubusercontent.com"
    )
    .then_some((host, path))
}

pub(super) fn asset(tag: &str, name: &str, limit: usize) -> Option<Vec<u8>> {
    version(tag)?;
    let path = format!("/loadowl/LoadOwl/releases/download/{tag}/{name}");
    let first = unsafe { get("github.com", &path, limit, 90)? };
    let response = if let Response::Redirect(url) = first {
        let (host, path) = storage(&url)?;
        unsafe { get(host, path, limit, 90)? }
    } else {
        first
    };
    if let Response::Data(data) = response {
        Some(data)
    } else {
        None
    }
}

unsafe fn fetch(include_beta: bool) -> Option<Report> {
    match get(
        "api.github.com",
        "/repos/loadowl/LoadOwl/releases?per_page=30",
        2 * 1024 * 1024,
        15,
    )? {
        Response::Missing => Some(Report::Inaccessible),
        Response::Data(data) => compare(
            std::str::from_utf8(&data).ok()?,
            env!("CARGO_PKG_VERSION"),
            include_beta,
        ),
        Response::Redirect(_) => None,
    }
}

pub(super) fn check(include_beta: bool) -> Report {
    unsafe {
        if CoInitializeEx(None, COINIT_MULTITHREADED).is_err() {
            return Report::Failed;
        }
        let result = fetch(include_beta);
        CoUninitialize();
        result.unwrap_or(Report::Failed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redirects_are_scoped_to_github_assets() {
        assert!(storage("https://release-assets.githubusercontent.com/blob?sig=1").is_some());
        for bad in [
            "http://release-assets.githubusercontent.com/a",
            "https://objects.githubusercontent.com.evil/a",
            "https://objects.githubusercontent.com@evil/a",
            "file:///a",
        ] {
            assert!(storage(bad).is_none());
        }
    }

    #[test]
    #[ignore = "requests the published beta checksum from GitHub"]
    fn live_asset() {
        let bytes = asset("v0.1.0-beta.2", "loadowl.exe.sha256", 512).unwrap();
        assert!(
            bytes.starts_with(b"f9608cd293b82d63fbddd0b81af76414e5c080884dffa8de79a40f992dd9dd72")
        );
        assert!(asset("v0.1.0-beta.2", "loadowl.exe.sha256", 16).is_none());
    }

    #[test]
    fn successive_workers_can_parse_after_apartment_shutdown() {
        for _ in 0..4 {
            std::thread::spawn(|| unsafe {
                CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap();
                let report = compare("[]", "0.1.0", false);
                CoUninitialize();
                assert_eq!(report, Some(Report::Empty));
            })
            .join()
            .unwrap();
        }
    }

    #[test]
    #[ignore = "contacts the public LoadOwl GitHub release feed"]
    fn live_release_feed() {
        for include_beta in [false, true] {
            let report = check(include_beta);
            println!("Include beta releases = {include_beta}, GitHub reported {report:?}");
            assert!(matches!(
                report,
                Report::Current | Report::Available(_) | Report::Empty
            ));
        }
    }

    #[test]
    fn release_channels_and_precedence() {
        let feed = r#"[
            {"draft":true,"tag_name":"v3.0.0"},
            {"draft":false,"prerelease":true,"tag_name":"v1.0.0-beta.1"},
            {"draft":false,"prerelease":false,"tag_name":"0.10.0+portable"},
            {"draft":false,"prerelease":false,"tag_name":"v0.9.0"}
        ]"#;
        assert_eq!(
            compare(feed, "0.9.0", false),
            Some(Report::Available("0.10.0+portable".into()))
        );
        assert_eq!(compare(feed, "0.10.0", false), Some(Report::Current));
        assert_eq!(
            compare(feed, "1.0.0-dev", true),
            Some(Report::Available("v1.0.0-beta.1".into()))
        );
        assert_eq!(compare(feed, "1.0.0-beta.2", true), Some(Report::Current));
        let beta = r#"[{"draft":false,"prerelease":false,"tag_name":"v2.0.0-rc.1"}]"#;
        assert_eq!(compare(beta, "1.0.0", false), Some(Report::Empty));
        assert_eq!(compare(beta, "2.0.0-rc.1", false), Some(Report::Current));
        assert_eq!(compare(beta, "1.0.0-beta.1", false), Some(Report::Empty));
        assert_eq!(
            compare(beta, "1.0.0", true),
            Some(Report::Available("v2.0.0-rc.1".into()))
        );
        let flagged = r#"[{"draft":false,"prerelease":true,"tag_name":"v3.0.0"}]"#;
        assert_eq!(compare(flagged, "2.0.0", false), Some(Report::Empty));
        assert!(version("v1.2.3/../../login").is_none());
    }

    #[test]
    fn a_published_beta_update_requires_opt_in_even_if_marked_latest() {
        let feed = r#"[
            {"draft":false,"prerelease":false,"tag_name":"v0.1.0-beta.4"},
            {"draft":false,"prerelease":false,"tag_name":"v0.1.0-beta.3"}
        ]"#;
        assert_eq!(compare(feed, "0.1.0-beta.3", false), Some(Report::Current));
        assert_eq!(
            compare(feed, "0.1.0-beta.3", true),
            Some(Report::Available("v0.1.0-beta.4".into()))
        );
        for include_beta in [false, true] {
            assert_eq!(
                compare(feed, "0.1.0-beta.4", include_beta),
                Some(Report::Current)
            );
        }
    }

    #[test]
    fn empty_or_invalid_feed_is_never_current() {
        assert_eq!(compare("[]", "0.1.0", false), Some(Report::Empty));
        for body in [
            "invalid",
            "{}",
            "[{}]",
            r#"[{"draft":false,"prerelease":false,"tag_name":"https://example.com"}]"#,
        ] {
            assert_eq!(compare(body, "0.1.0", false), None);
        }
    }
}
