"""Run the public binaries on a disposable desktop with the real GitHub feed."""
import ctypes as c
import hashlib
import os
from pathlib import Path
import subprocess
import tempfile
import time
from urllib.request import urlopen

# Update these pairs after publishing a new beta. Never run an unpinned download.
PREVIOUS = ("v0.1.0-beta.2", "f9608cd293b82d63fbddd0b81af76414e5c080884dffa8de79a40f992dd9dd72")
CURRENT = ("v0.1.0-beta.3", "ceffe9dde8e02771dd5e53563c737bb82d84db7af17256c2520d223d7216da0e")

if os.getenv("GITHUB_ACTIONS") != "true" or os.getenv("LOADOWL_RUNNER") != "github-hosted":
    raise SystemExit("Requires a disposable GitHub-hosted Windows runner.")

user = c.WinDLL("user32", use_last_error=True)
hwnd, uint, word = c.c_void_p, c.c_uint, c.c_size_t


def api(name, result, *args):
    fn = getattr(user, name)
    fn.restype, fn.argtypes = result, args
    return fn


find = api("FindWindowExW", hwnd, hwnd, hwnd, c.c_wchar_p, c.c_wchar_p)
owner = api("GetWindowThreadProcessId", uint, hwnd, c.POINTER(uint))
visible = api("IsWindowVisible", c.c_int, hwnd)
child = api("GetDlgItem", hwnd, hwnd, c.c_int)
send = api("SendMessageTimeoutW", word, hwnd, uint, word, word, uint, uint, c.POINTER(word))


def message(window, code, key=0, data=0):
    result = word()
    if not window or not send(window, code, key, data, 2, 5000, c.byref(result)):
        raise RuntimeError(f"Window message {code} failed with {c.get_last_error()}")


def read_label(settings, control):
    buf = c.create_unicode_buffer(512)
    message(child(settings, control), 0x000D, len(buf), c.addressof(buf))  # WM_GETTEXT
    return buf.value


def wait_window(app, name):
    deadline = time.monotonic() + 15
    while time.monotonic() < deadline and app.poll() is None:
        window = None
        while window := find(None, window, name, None):
            pid = uint()
            owner(window, c.byref(pid))
            if pid.value == app.pid and visible(window):
                return window
        time.sleep(0.1)
    raise RuntimeError(f"Missing {name}, process status {app.poll()}")


def check_about(app, tag):
    # Use the dashboard's first Tab stop (Settings) on both versions.
    message(wait_window(app, "LoadOwl.Overlay"), 0x0202)  # WM_LBUTTONUP
    panel = wait_window(app, "LoadOwl.Popup")
    message(panel, 0x000F)  # WM_PAINT builds the action targets
    message(panel, 0x0100, 9)  # Tab
    message(panel, 0x0100, 13)  # Enter
    settings = wait_window(app, "LoadOwl.Settings")
    for control in (104, 603):  # About, Check for updates
        button = child(settings, control)
        if not button or not visible(button):
            raise RuntimeError(f"Missing button {control}")
        message(button, 0x00F5)  # BM_CLICK
    deadline = time.monotonic() + 25
    while time.monotonic() < deadline:
        status = read_label(settings, 602)
        if "Checking" not in status:
            break
        time.sleep(0.2)
    link = read_label(settings, 604)
    print(f"{tag} | {status} | {link}")
    if tag == CURRENT[0]:
        if "up to date" not in status:
            raise RuntimeError("Current release did not report up to date")
    elif "Update available" not in status or link != f"View {CURRENT[0]}":
        raise RuntimeError("Previous release did not offer the current version")


with tempfile.TemporaryDirectory() as folder:
    exe = Path(folder) / "loadowl.exe"
    for tag, expected in (PREVIOUS, CURRENT):
        base = f"https://github.com/loadowl/LoadOwl/releases/download/{tag}/"
        for name in ("LICENSE", "THIRD-PARTY.txt", "loadowl.exe.sha256", "loadowl.exe"):
            with urlopen(base + name, timeout=30) as response:
                (exe.parent / name).write_bytes(response.read())
        if hashlib.sha256(exe.read_bytes()).hexdigest() != expected:
            raise RuntimeError(f"Unexpected executable for {tag}")
        if exe.with_suffix(".exe.sha256").read_text().strip() != f"{expected}  loadowl.exe":
            raise RuntimeError(f"Unexpected checksum for {tag}")
        print(f"Verified {tag} SHA-256 {expected}")
        app = subprocess.Popen([str(exe)])
        try:
            check_about(app, tag)
        finally:
            if app.poll() is None:
                app.terminate()
            app.wait(timeout=10)
