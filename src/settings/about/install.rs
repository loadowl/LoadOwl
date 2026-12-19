//! A one-shot copy of LoadOwl supervises setup. No service or scheduled task.
use super::{
    auth::{self, sha, Manifest},
    updates,
};
use crate::autostart::installed_exe;
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    os::windows::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    process::{self, Child, Command},
    thread,
    time::{Duration, Instant},
};
use windows::{
    core::{w, HSTRING},
    Win32::{
        Foundation::{CloseHandle, WAIT_OBJECT_0},
        System::{Registry::*, Threading::*},
        UI::WindowsAndMessaging::{MessageBoxW, MB_ICONWARNING, MB_OK},
    },
};

const WORK: &str = ".update";
const FILES: [&str; 4] = [
    "loadowl.exe",
    "loadowl.exe.sha256",
    "LICENSE",
    "THIRD-PARTY.txt",
];
const SETUP: &str = "LoadOwl-Setup.exe";
const META: &str = "LoadOwl-x64.update";
const APPLY: &str = "--apply-loadowl-update";

pub(super) fn supported() -> bool {
    auth::public_key().is_some()
        && installed_exe()
            .is_some_and(|exe| std::env::current_exe().is_ok_and(|current| current == exe))
}

fn save(path: &Path, bytes: &[u8]) -> Option<()> {
    let mut file = File::create_new(path).ok()?;
    file.write_all(bytes).ok()?;
    file.sync_all().ok()
}

fn locked(path: &Path, limit: usize) -> Option<(File, Vec<u8>)> {
    let file = OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(path)
        .ok()?;
    let mut bytes = Vec::new();
    (&file)
        .take(limit as u64 + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    (bytes.len() <= limit).then_some((file, bytes))
}

fn stage(root: &Path) -> Option<PathBuf> {
    let work = root.join(WORK);
    if !work.exists() {
        fs::create_dir(&work).ok()?;
    }
    if !work.is_dir()
        || work.canonicalize().ok()? != root.canonicalize().ok()?.join(WORK)
        || work.join("rollback").exists()
    {
        return None;
    }
    for name in [SETUP, META, "apply.exe", "ready", "commit"] {
        let path = work.join(name);
        if path.exists() {
            fs::remove_file(path).ok()?;
        }
    }
    if let Ok(entries) = fs::read_dir(&work) {
        for entry in entries.flatten() {
            if entry.file_name().to_string_lossy().starts_with("started-") {
                let _ = fs::remove_file(entry.path());
            }
        }
    }
    Some(work)
}

fn cleanup(work: &Path) {
    for name in [SETUP, META, "apply.exe", "ready", "commit"] {
        let _ = fs::remove_file(work.join(name));
    }
}

pub(super) struct Handoff {
    helper: Child,
    work: PathBuf,
}

impl Handoff {
    pub fn commit(mut self) -> bool {
        matches!(self.helper.try_wait(), Ok(None)) && save(&self.work.join("commit"), b"").is_some()
    }
}

// Only invoked by an explicit user click. The original app remains running
// until the helper has independently verified the setup and opened the parent.
pub(super) fn prepare(tag: &str) -> Option<Handoff> {
    if !supported() {
        return None;
    }
    let exe = installed_exe()?;
    let metadata = updates::asset(tag, META, auth::MAX_METADATA)?;
    let manifest = auth::verify(&metadata, tag, &auth::public_key()?)?;
    let bytes = updates::asset(tag, SETUP, manifest.size)?;
    if !manifest.matches(&bytes) {
        return None;
    }
    handoff(&exe, &metadata, &bytes, |cmd| {
        cmd.args([APPLY, &process::id().to_string(), tag]);
    })
}

fn handoff(
    exe: &Path,
    metadata: &[u8],
    bytes: &[u8],
    configure: impl FnOnce(&mut Command),
) -> Option<Handoff> {
    let work = stage(exe.parent()?)?;
    save(&work.join(META), metadata)?;
    save(&work.join(SETUP), bytes)?;
    let helper = work.join("apply.exe");
    let current = fs::read(exe).ok()?;
    save(&helper, &current)?;
    let (_lock, copy) = locked(&helper, current.len())?;
    if current != copy {
        return None;
    }
    let mut cmd = Command::new(&helper);
    configure(&mut cmd);
    let mut child = cmd.current_dir(&work).spawn().ok()?;
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(15) {
        if child.try_wait().ok()?.is_some() {
            cleanup(&work);
            return None;
        }
        if work.join("ready").is_file() {
            return Some(Handoff {
                helper: child,
                work,
            });
        }
        thread::sleep(Duration::from_millis(100));
    }
    let _ = child.kill();
    let _ = child.wait();
    cleanup(&work);
    None
}

fn verify_setup(root: &Path, tag: &str, key: &[u8; 64]) -> Option<(File, Manifest)> {
    let work = root.join(WORK);
    let (_, meta) = locked(&work.join(META), auth::MAX_METADATA)?;
    let manifest = auth::verify(&meta, tag, key)?;
    // Keep the read-only handle open through process creation so the
    // validated installer cannot be replaced before Windows loads it.
    let (guard, data) = locked(&work.join(SETUP), manifest.size)?;
    manifest.matches(&data).then_some((guard, manifest))
}

fn backup(root: &Path) -> Option<PathBuf> {
    let dir = root.join(WORK).join("rollback");
    fs::create_dir(&dir).ok()?;
    for name in FILES {
        let saved = fs::read(root.join(name))
            .ok()
            .and_then(|data| save(&dir.join(name), &data));
        if saved.is_none() {
            discard(&dir);
            return None;
        }
    }
    Some(dir)
}

fn discard(dir: &Path) {
    for name in FILES {
        let _ = fs::remove_file(dir.join(name));
    }
    let _ = fs::remove_dir(dir);
}

fn restore(root: &Path, dir: &Path) -> bool {
    for name in FILES.iter().rev() {
        let from = dir.join(name);
        let to = root.join(name);
        let Ok(bytes) = fs::read(&from) else {
            return false;
        };
        if fs::read(&to).is_ok_and(|current| current == bytes) {
            continue;
        }
        let temp = dir.join("restore.tmp");
        if save(&temp, &bytes).is_none() || fs::rename(&temp, &to).is_err() {
            return false;
        }
    }
    true
}

fn started(root: &Path, id: u32) -> PathBuf {
    root.join(WORK).join(format!("started-{id}"))
}

// Called after the replacement has initialized its overlay and processed a timer tick.
pub(crate) fn signal_ready() {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(root) = exe.parent() {
            let _ = save(&started(root, process::id()), b"");
        }
    }
}

fn launch(root: &Path, timeout: Duration, expected: auth::Hash) -> bool {
    let Some((guard, bytes)) = locked(&root.join(FILES[0]), auth::MAX_SETUP) else {
        return false;
    };
    if sha(&bytes) != Some(expected) {
        return false;
    }
    if let Ok(entries) = fs::read_dir(root.join(WORK)) {
        for entry in entries.flatten() {
            if entry.file_name().to_string_lossy().starts_with("started-") {
                let _ = fs::remove_file(entry.path());
            }
        }
    }
    let Ok(mut child) = Command::new(root.join(FILES[0]))
        .current_dir(root)
        .arg("--loadowl-health")
        .spawn()
    else {
        return false;
    };
    drop(guard);
    let path = started(root, child.id());
    let start = Instant::now();
    while start.elapsed() < timeout {
        if !matches!(child.try_wait(), Ok(None)) {
            let _ = fs::remove_file(&path);
            return false;
        }
        if path.is_file() {
            let _ = fs::remove_file(path);
            return true;
        }
        thread::sleep(Duration::from_millis(100));
    }
    // Only the new process created above may be stopped on a failed startup.
    if child.kill().is_ok() {
        let _ = child.wait();
    }
    let _ = fs::remove_file(path);
    false
}

#[derive(Debug, PartialEq)]
enum Outcome {
    Updated,
    Restored,
    RecoveryNeeded,
}

fn replace(root: &Path, dir: &Path, manifest: &Manifest, timeout: Duration) -> Outcome {
    let Some(previous) = fs::read(root.join(FILES[0]))
        .ok()
        .and_then(|bytes| sha(&bytes))
    else {
        return Outcome::RecoveryNeeded;
    };
    if fs::read(dir.join(FILES[0]))
        .ok()
        .and_then(|bytes| sha(&bytes))
        != Some(previous)
    {
        return Outcome::RecoveryNeeded;
    }
    let ok = Command::new(root.join(WORK).join(SETUP))
        .current_dir(root.join(WORK))
        .args([
            "/VERYSILENT",
            "/NORESTART",
            "/SUPPRESSMSGBOXES",
            "/SP-",
            "/LOADOWLUPDATE=1",
        ])
        .arg(format!("/DIR={}", root.display()))
        .status()
        .is_ok_and(|s| s.success());
    if ok && launch(root, timeout, manifest.app) {
        discard(dir);
        return Outcome::Updated;
    }
    if restore(root, dir) && launch(root, timeout, previous) {
        discard(dir);
        return Outcome::Restored;
    }
    Outcome::RecoveryNeeded
}

fn record_version(tag: &str) {
    let version = tag.trim_start_matches('v');
    let name = format!("LoadOwl version {version}");
    for (field, value) in [
        (w!("DisplayName"), name.as_str()),
        (w!("DisplayVersion"), version),
    ] {
        let text = HSTRING::from(value);
        unsafe {
            let _ = RegSetKeyValueW(
                HKEY_CURRENT_USER,
                w!("Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\LoadOwl_is1"),
                field,
                REG_SZ.0,
                Some(text.as_ptr().cast()),
                ((text.len() + 1) * 2) as u32,
            );
        }
    }
}

fn supervise(exe: &Path, parent: u32, tag: &str, key: &[u8; 64]) -> Option<Outcome> {
    let root = exe.parent()?;
    let work = root.join(WORK);
    if std::env::current_exe().ok()? != work.join("apply.exe")
        || work.canonicalize().ok()? != root.canonicalize().ok()?.join(WORK)
    {
        return None;
    }
    let (guard, manifest) = verify_setup(root, tag, key)?;
    // Reject stale helpers, unrelated process IDs and overlapping handoffs.
    if fs::read(exe).ok()? != fs::read(work.join("apply.exe")).ok()?
        || work.join("commit").exists()
        || work.join("ready").exists()
    {
        return None;
    }
    let parent = unsafe {
        OpenProcess(
            PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION,
            false,
            parent,
        )
        .ok()?
    };
    let mut path = vec![0u16; 32768];
    let mut len = path.len() as u32;
    let valid = unsafe {
        QueryFullProcessImageNameW(
            parent,
            PROCESS_NAME_WIN32,
            windows::core::PWSTR(path.as_mut_ptr()),
            &mut len,
        )
    }
    .is_ok()
        && String::from_utf16_lossy(&path[..len as usize])
            .eq_ignore_ascii_case(&exe.to_string_lossy());
    let Some(dir) = valid.then(|| backup(root)).flatten() else {
        unsafe {
            let _ = CloseHandle(parent);
        }
        return None;
    };
    let ready = save(&work.join("ready"), b"").is_some();
    let exited = ready && unsafe { WaitForSingleObject(parent, 60_000) } == WAIT_OBJECT_0;
    unsafe {
        let _ = CloseHandle(parent);
    }
    if !exited || !work.join("commit").is_file() {
        discard(&dir);
        return None;
    }
    let outcome = replace(root, &dir, &manifest, Duration::from_secs(30));
    drop(guard);
    for name in [META, SETUP, "ready", "commit"] {
        let _ = fs::remove_file(work.join(name));
    }
    Some(outcome)
}

fn apply(parent: u32, tag: &str) -> Option<()> {
    let exe = installed_exe()?;
    let outcome = supervise(&exe, parent, tag, &auth::public_key()?)?;
    let dir = exe.parent()?.join(WORK).join("rollback");
    let message = match outcome {
        Outcome::Updated => {
            record_version(tag);
            return Some(());
        }
        Outcome::Restored => {
            "LoadOwl could not update. The previous version was restored.".to_owned()
        }
        Outcome::RecoveryNeeded => format!(
            "LoadOwl could not restart. Your previous files are in {}.",
            dir.display()
        ),
    };
    unsafe {
        let _ = MessageBoxW(
            None,
            &HSTRING::from(message),
            w!("LoadOwl"),
            MB_OK | MB_ICONWARNING,
        );
    }
    None
}

pub(crate) fn helper() -> bool {
    let mut args = std::env::args_os().skip(1);
    if args.next().as_deref() != Some(std::ffi::OsStr::new(APPLY)) {
        return false;
    }
    if let (Some(pid), Some(tag)) = (args.next(), args.next()) {
        if let (Ok(id), Some(tag)) = (pid.to_string_lossy().parse::<u32>(), tag.to_str()) {
            let _ = apply(id, tag);
        }
    }
    true
}

// Script supplies disposable fixtures and an ephemeral public key. No release
// private key or live application registry is needed for these integration tests.
#[cfg(test)]
mod tests {
    use super::*;

    const PROCESS_TEST: &str = "settings::about::install::tests::handoff_process";

    // Run the same test executable as the installed parent and its staged helper.
    // Only test builds read fixture paths and keys from the test environment.
    #[test]
    #[ignore = "subprocess of signed_installer"]
    fn handoff_process() {
        let fixtures = PathBuf::from(std::env::var_os("LOADOWL_TEST_FIXTURES").unwrap());
        let case = std::env::var("LOADOWL_CASE").unwrap();
        assert!(matches!(case.as_str(), "commit" | "cancel"));
        let root = fixtures.join(&case);
        let exe = root.join(FILES[0]);
        if std::env::current_exe().unwrap() == exe {
            let meta = fs::read(fixtures.join(META)).unwrap();
            let setup = fs::read(fixtures.join(SETUP)).unwrap();
            let ready = handoff(&exe, &meta, &setup, |cmd| {
                cmd.args(["--ignored", "--exact", PROCESS_TEST])
                    .env("LOADOWL_PARENT", process::id().to_string());
            })
            .expect("helper ready");
            if case == "commit" {
                assert!(ready.commit());
            }
        } else {
            let key = fs::read(fixtures.join("test.pub"))
                .unwrap()
                .try_into()
                .unwrap();
            let id = std::env::var("LOADOWL_PARENT").unwrap().parse().unwrap();
            let outcome = supervise(&exe, id, "v99.0.0", &key);
            assert_eq!(outcome, (case == "commit").then_some(Outcome::Updated));
            fs::write(root.join("helper.ok"), b"").unwrap();
        }
    }

    #[test]
    #[ignore = "run scripts/Test-Update.ps1 to build and sign isolated fixtures"]
    fn signed_installer() {
        let fixtures = PathBuf::from(std::env::var_os("LOADOWL_TEST_FIXTURES").unwrap());
        let key: [u8; 64] = fs::read(fixtures.join("test.pub"))
            .unwrap()
            .try_into()
            .unwrap();
        let meta = fs::read(fixtures.join(META)).unwrap();
        let setup = fs::read(fixtures.join(SETUP)).unwrap();
        let tag = "v99.0.0";
        let signed = auth::verify(&meta, tag, &key).expect("valid signature");
        assert!(signed.matches(&setup));
        assert!(!signed.matches(&setup[1..]));
        assert!(auth::verify(&meta, "v99.0.1", &key).is_none());
        assert!(auth::verify(&meta, tag, &[0; 64]).is_none());
        for i in [0, 64, meta.len() - 1] {
            let mut bad = meta.clone();
            bad[i] ^= 1;
            assert!(auth::verify(&bad, tag, &key).is_none());
        }
        let older = fs::read(fixtures.join("older.update")).unwrap();
        assert!(auth::verify(&older, "v0.0.1", &key).is_none());

        for case in ["commit", "cancel"] {
            let root = fixtures.join(case);
            fs::create_dir(&root).unwrap();
            let exe = root.join(FILES[0]);
            let current = std::env::current_exe().unwrap();
            fs::copy(&current, &exe).unwrap();
            for name in &FILES[1..] {
                fs::write(root.join(name), b"old").unwrap();
            }
            let status = Command::new(&exe)
                .args(["--ignored", "--exact", PROCESS_TEST])
                .env("LOADOWL_CASE", case)
                .status()
                .unwrap();
            assert!(status.success());
            let start = Instant::now();
            while !root.join("helper.ok").is_file() {
                assert!(
                    start.elapsed() < Duration::from_secs(45),
                    "helper timed out"
                );
                thread::sleep(Duration::from_millis(100));
            }
            assert!(!root.join(WORK).join("rollback").exists());
            if case == "commit" {
                assert_eq!(sha(&fs::read(exe).unwrap()), Some(signed.app));
            } else {
                assert_eq!(fs::read(exe).unwrap(), fs::read(current).unwrap());
                assert!(!root.join("candidate.ok").exists());
            }
            println!("handoff {case} passed");
        }

        for case in [
            "healthy",
            "exit",
            "hang",
            "wrong-hash",
            "missing-setup",
            "locked-checksum",
            "locked-restore",
        ] {
            let root = fixtures.join(case);
            fs::create_dir(&root).unwrap();
            let old = fs::read(fixtures.join("previous.exe")).unwrap();
            for file in FILES {
                fs::write(
                    root.join(file),
                    if file == FILES[0] {
                        old.as_slice()
                    } else {
                        b"previous content"
                    },
                )
                .unwrap();
            }
            let work = stage(&root).unwrap();
            save(&work.join(META), &meta).unwrap();
            let mut corrupt = setup.clone();
            corrupt[0] ^= 1;
            fs::write(work.join(SETUP), corrupt).unwrap();
            assert!(verify_setup(&root, tag, &key).is_none());
            fs::write(work.join(SETUP), &setup).unwrap();
            let (guard, mut manifest) = verify_setup(&root, tag, &key).unwrap();
            assert!(OpenOptions::new()
                .write(true)
                .open(work.join(SETUP))
                .is_err());
            if case == "wrong-hash" {
                manifest.app[0] ^= 1;
            }
            let dir = backup(&root).unwrap();
            assert!(
                stage(&root).is_none(),
                "never replace an outstanding backup"
            );
            // Simulate a partial installation with a file held open by Windows.
            let blocked = if case == "locked-restore" {
                let path = root.join("LICENSE");
                fs::write(&path, b"partial").unwrap();
                Some(locked(&path, 64).unwrap().0)
            } else {
                None
            };
            // Same sharing violation used by the published installed-upgrade check.
            let _checksum_lock = (case == "locked-checksum")
                .then(|| locked(&root.join("loadowl.exe.sha256"), 512).unwrap().0);
            let lock = if case == "missing-setup" || blocked.is_some() {
                drop(guard);
                fs::remove_file(work.join(SETUP)).unwrap();
                None
            } else {
                Some(guard)
            };
            let result = replace(&root, &dir, &manifest, Duration::from_secs(3));
            drop(lock);
            if blocked.is_some() {
                assert_eq!(result, Outcome::RecoveryNeeded);
                assert_eq!(fs::read(dir.join("LICENSE")).unwrap(), b"previous content");
                assert_eq!(fs::read(dir.join(FILES[0])).unwrap(), old);
                assert!(stage(&root).is_none(), "must retain manual recovery files");
                println!("{case} => {result:?}");
                continue;
            }
            if case == "healthy" {
                assert_eq!(result, Outcome::Updated);
                assert_eq!(
                    sha(&fs::read(root.join(FILES[0])).unwrap()),
                    Some(signed.app)
                );
            } else {
                assert_eq!(result, Outcome::Restored);
                assert_eq!(fs::read(root.join(FILES[0])).unwrap(), old);
                for file in &FILES[1..] {
                    assert_eq!(fs::read(root.join(file)).unwrap(), b"previous content");
                }
                for _ in 0..50 {
                    if root.join("restored.ok").exists() {
                        break;
                    }
                    thread::sleep(Duration::from_millis(50));
                }
                assert!(
                    root.join("restored.ok").exists(),
                    "previous build must actually restart"
                );
            }
            if matches!(case, "exit" | "hang") {
                assert!(root.join("candidate.ok").exists());
            }
            assert!(!dir.exists());
            println!("{case} => {result:?}");
        }
    }
}
