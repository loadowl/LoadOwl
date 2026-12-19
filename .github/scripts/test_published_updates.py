"""Run the public binaries on a disposable desktop with the real GitHub feed."""
import ctypes as c
from contextlib import contextmanager
from dataclasses import dataclass
import hashlib
import json
import os
from pathlib import Path
import subprocess
import tempfile
import time
from urllib.request import urlopen

if os.name != "nt" or os.getenv("GITHUB_ACTIONS") != "true" or os.getenv("LOADOWL_RUNNER") != "github-hosted":
    raise SystemExit("Requires a disposable GitHub-hosted Windows runner.")

import winreg


@dataclass(frozen=True)
class Release:
    tag: str
    exe_sha256: str
    setup_sha256: str | None


# Move CURRENT to PREVIOUS after publishing, then pin both new hashes from the release job.
PREVIOUS = Release(
    "v0.1.0-beta.3",
    "ceffe9dde8e02771dd5e53563c737bb82d84db7af17256c2520d223d7216da0e",
    "18f3a2ccb9d8e6a1f2dc3473abfba872dbcf4e9ebdc6a4785069d316db915ffc",
)
CURRENT = Release(
    "v0.1.0-beta.4",
    "5bee6ac9a013db7e9fec7ab714d9193b68669d0af557904864b1c1bb71bce6c7",
    "15341495b6ed1c85990b438376f85d1ce921204a3c9122081de8cbd0cd563f36",
)

# Native Settings control IDs shared by the published builds.
GENERAL, ABOUT = 100, 104
DISK_SPACE = 207
VERSION, STATUS, CHECK, RELEASE_LINK = 600, 602, 603, 604
INCLUDE_BETA, INSTALL = 620, 623

user = c.WinDLL("user32", use_last_error=True)
hwnd, uint, word = c.c_void_p, c.c_uint, c.c_size_t


def api(name, result, *args):
    fn = getattr(user, name)
    fn.restype, fn.argtypes = result, args
    return fn


find = api("FindWindowExW", hwnd, hwnd, hwnd, c.c_wchar_p, c.c_wchar_p)
owner = api("GetWindowThreadProcessId", uint, hwnd, c.POINTER(uint))
visible = api("IsWindowVisible", c.c_int, hwnd)
enabled = api("IsWindowEnabled", c.c_int, hwnd)
child = api("GetDlgItem", hwnd, hwnd, c.c_int)
send = api("SendMessageTimeoutW", word, hwnd, uint, word, word, uint, uint, c.POINTER(word))


def message(window, code, key=0, data=0):
    result = word()
    if not window or not send(window, code, key, data, 2, 5000, c.byref(result)):
        raise RuntimeError(f"Window message {code} failed with {c.get_last_error()}")
    return result.value


def read_label(settings, control):
    buf = c.create_unicode_buffer(512)
    message(child(settings, control), 0x000D, len(buf), c.addressof(buf))  # WM_GETTEXT
    return buf.value


def wait_for(probe, description, timeout):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        if value := probe():
            return value
        time.sleep(0.2)
    raise RuntimeError(f"Timed out waiting for {description}")


def window_pid(window):
    pid = uint()
    owner(window, c.byref(pid))
    return pid.value


def wait_window(name, pid=None, title=None, timeout=15):
    def probe():
        window = None
        while window := find(None, window, name, title):
            if visible(window) and (pid is None or pid == window_pid(window)):
                return window

    return wait_for(probe, f"{name} (pid={pid}, title={title})", timeout)


def open_settings(overlay):
    pid = window_pid(overlay)
    message(overlay, 0x0202)  # WM_LBUTTONUP
    panel = wait_window("LoadOwl.Popup", pid)
    message(panel, 0x000F)  # WM_PAINT builds the action targets
    message(panel, 0x0100, 9)  # Tab
    message(panel, 0x0100, 13)  # Enter
    return wait_window("LoadOwl.Settings", pid)


def click(settings, control):
    button = child(settings, control)
    if not button or not visible(button) or not enabled(button):
        raise RuntimeError(f"Button {control} is missing, hidden or disabled")
    message(button, 0x00F5)  # BM_CLICK


def checked(settings, control):
    return message(child(settings, control), 0x00F0) == 1  # BM_GETCHECK


def set_checked(settings, control, on):
    if checked(settings, control) != on:
        click(settings, control)
    if checked(settings, control) != on:
        raise RuntimeError(f"Checkbox {control} did not change to {on}")


def dismiss_notice(dialog):
    button = find(dialog, None, "Button", None)
    if not button or not visible(button) or not enabled(button):
        raise RuntimeError("The recovery dialog has no clickable button")
    message(button, 0x00F5)  # BM_CLICK: confirmed MB_OK on a standard MessageBox


def check_offer(settings, tag, expected_tag):
    click(settings, CHECK)

    def completed():
        text = read_label(settings, STATUS)
        return text if "Checking" not in text else None

    status = wait_for(completed, "update check result", 25)
    link = read_label(settings, RELEASE_LINK)
    print(f"{tag} | {status} | {link}")
    if expected_tag is None:
        if "up to date" not in status:
            raise RuntimeError("Expected the release to report up to date")
    elif "Update available" not in status or link != f"View {expected_tag}":
        raise RuntimeError(f"Expected an offer for {expected_tag}")


def check_channels(settings, release, beta_only):
    click(settings, ABOUT)
    newer = CURRENT.tag if release == PREVIOUS else None
    if release.tag == "v0.1.0-beta.2":  # No channel checkbox in the published Beta 2.
        check_offer(settings, release.tag, newer)
        return
    for beta in (False, True):
        set_checked(settings, INCLUDE_BETA, beta)
        print(f"Include beta releases = {beta}")
        check_offer(settings, release.tag, newer if beta or not beta_only else None)


def beta_only_release(release):
    if "-" in release.tag.partition("+")[0]:
        return True
    url = f"https://api.github.com/repos/loadowl/LoadOwl/releases/tags/{release.tag}"
    with urlopen(url, timeout=30) as response:
        return json.load(response)["prerelease"]


def download(folder, tag, name):
    path = folder / name
    with urlopen(f"https://github.com/loadowl/LoadOwl/releases/download/{tag}/{name}", timeout=30) as response:
        path.write_bytes(response.read())
    return path


def verified_download(folder, tag, name, expected):
    path = download(folder, tag, name)
    checksum = download(folder, tag, name + ".sha256")
    if (hashlib.sha256(path.read_bytes()).hexdigest() != expected
            or checksum.read_text().strip() != f"{expected}  {name}"):
        raise RuntimeError(f"Unexpected {name} or checksum for {tag}")
    print(f"Verified {tag} {name} SHA-256 {expected}")
    return path


@contextmanager
def read_lock(path):
    # Readers (including backup and restore) can open the installed checksum;
    # setup cannot replace it. Both signed releases stay byte-for-byte original.
    kernel = c.WinDLL("kernel32", use_last_error=True)
    create = kernel.CreateFileW
    create.restype, create.argtypes = hwnd, [c.c_wchar_p, uint, uint, hwnd, uint, uint, hwnd]
    kernel.CloseHandle.argtypes = [hwnd]
    handle = create(str(path), 0x80000000, 1, None, 3, 0, None)  # GENERIC_READ, SHARE_READ, OPEN_EXISTING
    if handle == c.c_void_p(-1).value:
        raise c.WinError(c.get_last_error())
    try:
        yield
    finally:
        kernel.CloseHandle(handle)


def installed_version():
    key = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\LoadOwl_is1"
    with winreg.OpenKey(winreg.HKEY_CURRENT_USER, key) as handle:
        return winreg.QueryValueEx(handle, "DisplayVersion")[0]


def restarted_settings(exe, release, previous_pid):
    overlay = wait_window("LoadOwl.Overlay")
    if (window_pid(overlay) == previous_pid
            or hashlib.sha256(exe.read_bytes()).hexdigest() != release.exe_sha256):
        raise RuntimeError(f"Expected a new process and the installed {release.tag} executable")
    if installed_version() != release.tag.removeprefix("v") or (exe.parent / ".update" / "rollback").exists():
        raise RuntimeError(f"Unexpected installed version or outstanding rollback after restarting {release.tag}")
    settings = open_settings(overlay)
    click(settings, GENERAL)
    if not checked(settings, DISK_SPACE):
        raise RuntimeError("App preference lost on restart")
    click(settings, ABOUT)
    if read_label(settings, VERSION) != f"LoadOwl {release.tag} · MIT" or not checked(settings, INCLUDE_BETA):
        raise RuntimeError("Unexpected running version or beta preference after restart")
    return settings


def installed_upgrade(folder, beta_only):
    setup = verified_download(folder, PREVIOUS.tag, "LoadOwl-Setup.exe", PREVIOUS.setup_sha256)
    exe = Path(os.environ["LOCALAPPDATA"]) / "Programs" / "LoadOwl" / "loadowl.exe"
    if exe.parent.exists():
        raise RuntimeError("Expected a fresh installation directory on the disposable runner")
    subprocess.run(
        [str(setup), "/CURRENTUSER", "/VERYSILENT", "/NORESTART", "/SUPPRESSMSGBOXES", "/SP-"],
        check=True, timeout=90,
    )
    if hashlib.sha256(exe.read_bytes()).hexdigest() != PREVIOUS.exe_sha256:
        raise RuntimeError("Previous installer did not install the pinned executable")
    companion_files = [exe.parent / name for name in ("loadowl.exe.sha256", "LICENSE", "THIRD-PARTY.txt")]
    before = {path: path.read_bytes() for path in companion_files}
    app = subprocess.Popen([str(exe)])
    try:
        settings = open_settings(wait_window("LoadOwl.Overlay", app.pid))
        click(settings, GENERAL)
        set_checked(settings, DISK_SPACE, True)
        check_channels(settings, PREVIOUS, beta_only)
        with read_lock(exe.with_suffix(".exe.sha256")):
            click(settings, INSTALL)
            app.wait(timeout=210)
            dialog = wait_window("#32770", title="LoadOwl", timeout=120)
            if not find(dialog, None, "Static", "LoadOwl could not update. The previous version was restored."):
                raise RuntimeError("The updater did not confirm a successful rollback")
            dismiss_notice(dialog)
        settings = restarted_settings(exe, PREVIOUS, app.pid)
        if any(path.read_bytes() != original for path, original in before.items()):
            raise RuntimeError("Rollback did not restore the full installed payload")
        print(f"Verified recovery to installed {PREVIOUS.tag} with preferences intact")
        restored_pid = window_pid(settings)
        check_offer(settings, PREVIOUS.tag, CURRENT.tag)
        click(settings, INSTALL)
        wait_for(lambda: installed_version() == CURRENT.tag.removeprefix("v"), "updated installation", 240)
        settings = restarted_settings(exe, CURRENT, restored_pid)
        check_offer(settings, CURRENT.tag, None)
        print(f"Verified installed {PREVIOUS.tag} → {CURRENT.tag}, restart and preferences")
    finally:
        if app.poll() is None:
            app.terminate()
            app.wait(timeout=10)
        # Recovery and update launch replacement processes from the installed copy.
        # Stop only on this disposable runner after exercising their windows.
        subprocess.run(
            ["taskkill.exe", "/IM", "loadowl.exe", "/F"],
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )


with tempfile.TemporaryDirectory() as folder:
    folder = Path(folder)
    beta_only = beta_only_release(CURRENT)
    for release in (PREVIOUS, CURRENT):
        if release.tag != "v0.1.0-beta.2" and not release.setup_sha256:
            raise RuntimeError(f"Missing published installer pin for {release.tag}")
        for name in ("LICENSE", "THIRD-PARTY.txt"):
            download(folder, release.tag, name)
        exe = verified_download(folder, release.tag, "loadowl.exe", release.exe_sha256)
        app = subprocess.Popen([str(exe)])
        try:
            settings = open_settings(wait_window("LoadOwl.Overlay", app.pid))
            check_channels(settings, release, beta_only)
        finally:
            if app.poll() is None:
                app.terminate()
            app.wait(timeout=10)
    if PREVIOUS.setup_sha256:
        installed_upgrade(folder, beta_only)
