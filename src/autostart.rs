//! Toggle start-with-Windows: via HKCU\...\Run (no admin rights needed), or through the package's
//! StartupTask when installed from the Store.

use std::path::PathBuf;

use windows::core::{w, HSTRING, PCWSTR};
use windows::ApplicationModel::{StartupTask, StartupTaskState};
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows::Win32::System::Registry::*;

use crate::package::packaged;

const RUN_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const VALUE: PCWSTR = w!("LoadOwl");
/// TaskId of the StartupTask in the package manifest.
const TASK_ID: &str = "LoadOwl";

fn task() -> Option<StartupTask> {
    StartupTask::GetAsync(&HSTRING::from(TASK_ID)).ok()?.join().ok()
}

fn is_on(s: StartupTaskState) -> bool {
    s == StartupTaskState::Enabled || s == StartupTaskState::EnabledByPolicy
}

pub fn enabled() -> bool {
    if packaged() {
        return task().and_then(|t| t.State().ok()).is_some_and(is_on);
    }
    unsafe {
        RegGetValueW(HKEY_CURRENT_USER, RUN_KEY, VALUE, RRF_RT_REG_SZ, None, None, None) == ERROR_SUCCESS
    }
}

fn read_string(key: PCWSTR, value: PCWSTR) -> Option<String> {
    let mut size = 0;
    let read = |buffer, size| unsafe {
        RegGetValueW(HKEY_CURRENT_USER, key, value, RRF_RT_REG_SZ, None, buffer, Some(size))
    };
    if read(None, &mut size) != ERROR_SUCCESS || !(2..=65536).contains(&size) {
        return None;
    }
    let mut data = vec![0u16; (size as usize).div_ceil(2)];
    if read(Some(data.as_mut_ptr().cast()), &mut size) != ERROR_SUCCESS {
        return None;
    }
    data.truncate(data.iter().position(|&ch| ch == 0)?);
    String::from_utf16(&data).ok()
}

/// Use the installer registration only as evidence of an installation.
/// Never take a startup command directly from the uninstall registry.
pub(crate) fn installed_exe() -> Option<PathBuf> {
    const INSTALL: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\LoadOwl_is1");
    let location = read_string(INSTALL, w!("InstallLocation"))?;
    let folder = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join(r"Programs\LoadOwl");
    if !folder.is_absolute()
        || !folder.to_str()?.eq_ignore_ascii_case(location.trim_end_matches('\\'))
    {
        return None;
    }
    let exe = folder.join("loadowl.exe");
    exe.is_file().then_some(exe)
}

pub fn installed() -> bool {
    !packaged() && installed_exe().is_some()
}

/// Launching a portable copy is never an instruction to move startup.
pub fn other_copy() -> bool {
    if packaged() {
        return false;
    }
    let Some(cmd) = read_string(RUN_KEY, VALUE) else { return false };
    let command = cmd.trim();
    let path = command
        .strip_prefix('"')
        .and_then(|v| v.strip_suffix('"'))
        .unwrap_or(command);
    startup_target().is_some_and(|exe| !exe.to_string_lossy().eq_ignore_ascii_case(path))
}

/// Register once. The Run value itself is not a preference marker: the user
/// can delete it outside LoadOwl, and later launches must respect that.
pub fn initialize() {
    const KEY: PCWSTR = w!("Software\\LoadOwl");
    const INITIALIZED: PCWSTR = w!("StartupInitialized");
    if packaged() || crate::overlay::read_dword(KEY, INITIALIZED).is_some() {
        return;
    }
    crate::overlay::write_setting(KEY, INITIALIZED, 1);
    if crate::overlay::read_dword(KEY, INITIALIZED) == Some(1) && !enabled() {
        let _ = set(true);
    }
}

/// Returns false if Windows refused, e.g. the user turned the app off in Settings > Apps > Startup,
/// which only they can undo.
pub fn set(on: bool) -> bool {
    if packaged() {
        let Some(t) = task() else { return false };
        return if on {
            t.RequestEnableAsync().and_then(|op| op.join()).is_ok_and(is_on)
        } else {
            t.Disable().is_ok()
        };
    }
    unsafe {
        if !on {
            return matches!(
                RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN_KEY, VALUE),
                ERROR_SUCCESS | ERROR_FILE_NOT_FOUND
            );
        }
        let Some(exe) = startup_target() else { return false };
        let cmd: Vec<u16> = format!("\"{}\"", exe.display())
            .encode_utf16()
            .chain([0])
            .collect();
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            RUN_KEY,
            VALUE,
            REG_SZ.0,
            Some(cmd.as_ptr() as _),
            (cmd.len() * 2) as u32,
        ) == ERROR_SUCCESS
            && !other_copy()
    }
}

/// Prefer the installed copy even when the user opened a newer portable preview.
fn startup_target() -> Option<PathBuf> {
    if let Some(installed) = installed_exe() {
        return Some(installed);
    }
    let exe = std::env::current_exe().ok()?;
    let real = std::fs::canonicalize(&exe).unwrap_or(exe);
    // canonicalize returns \\?\C:\...; strip the prefix for the registry and for display
    let s = real.to_string_lossy();
    match s.strip_prefix(r"\\?\") {
        Some(rest) if !rest.starts_with(r"UNC\") => Some(PathBuf::from(rest)),
        _ => Some(real),
    }
}
