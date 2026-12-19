<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../assets/brand/wordmark-on-dark.svg">
  <img alt="LoadOwl" width="184" src="../assets/brand/wordmark-on-light.svg">
</picture>

**Your PC's vitals, right on the taskbar.**

# Developing LoadOwl

Start with the [build instructions](../README.md#build-from-source). If another Rust distribution takes priority, select the installed stable MSVC toolchain for this PowerShell session. Use a fresh target directory when switching toolchains.

```powershell
$toolchain = Split-Path (rustup which --toolchain stable-x86_64-pc-windows-msvc rustc)
$env:Path = "$toolchain;$env:Path"
rustc -Vv
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo build --locked --release
```

Check that the host is `x86_64-pc-windows-msvc`. Exit your own running build before replacing it.

See the [Phase 0 verification record](PHASE-0.md) for offline tests, popup timing, counter comparison and overhead measurements. The account and event-trace scripts under `.github/scripts` run only on disposable GitHub-hosted Windows runners.

## Local installer preview

[Download the latest Windows installer](https://github.com/loadowl/LoadOwl/releases/latest/download/LoadOwl-Setup.exe) or [verify the published files](PREVIEW.md#files-and-verification). The [installer source](../installer/LoadOwl.iss) wraps the four portable files in a per-user Windows setup. Use PowerShell 7.2 or newer, the x64 MSVC toolchain above and [Inno Setup](https://jrsoftware.org/isinfo.php) 6.7.3. Fetch Cargo dependencies once before building offline.

```powershell
cargo fetch --locked
./scripts/Stage-Installer.ps1
./scripts/Test-Installer.ps1
```

Both scripts accept `-Compiler` for a custom path to `ISCC.exe`. To reuse a verified payload of the exact version in Cargo.toml, supply `-PayloadDir` with the executable, its checksum and both notices. Verify the origin and version yourself before using this option. The build script checks file consistency and cannot authenticate the publisher.

The build places `LoadOwl-Setup.exe` and its SHA-256 file in the Cargo target directory under `installer`. The test script builds a separate installer with a unique app name, temporary shortcuts, a test registry key and no automatic launch. It exercises installation, startup defaults, opting out, reinstalling and uninstalling. It does not modify the real startup entry.

To review the real installer, exit LoadOwl first. The single screen offers startup, daily update checks and a desktop shortcut. Installation writes to `%LOCALAPPDATA%\Programs\LoadOwl`, creates a Start menu shortcut, registers an uninstaller under **Settings → Apps → Installed apps** and launches the widget. Silent installation skips launch. Removal retains widget preferences and removes the startup entry only if it still points to the installed app.

### Portable migration

Setup uses the current user's LoadOwl startup entry and profile. It never scans the disk or launches an old command. Exit any running widget before installation. The app and installer each have a single-instance lock.

- For an existing path to `loadowl.exe` or a browser download such as `LoadOwl (2).exe`, setup offers to move startup to the installed executable. A missing old executable does not prevent repair. Clearing the checkbox removes the recognized old entry.
- An existing profile with startup off stays off. A custom command is preserved unless the user selects startup. Changes made while setup is open take precedence. Setup leaves other copies and saved monitor selections in place.
- The app checks the current user's LoadOwl uninstall record against `%LOCALAPPDATA%\Programs\LoadOwl` and verifies that the executable exists. When enabled from a portable copy, startup uses that installation. **Settings → General → Repair startup** resolves later conflicts. Portable-only users retain **Use this version**. Older published binaries retain their original behavior.

Run `./scripts/Test-Installer.ps1` to check migration, opt-out, stale paths, renamed downloads, custom commands, uninstall and preserved widget and display data. The isolated Windows session in `cargo test --locked` also checks the General page against a disposable profile.

The installer has no Authenticode signature. The [in-app updater](UPDATES.md) uses a separately signed manifest and a temporary helper. Run `./scripts/Test-Update.ps1` to test installation and recovery with a disposable key and isolated Windows fixtures.

## Upstream

See the [upstream credit](PLAN.md#credit) and [MIT notice](../LICENSE). To compare changes with the original project, add its read-only remote once in a new checkout.

```powershell
git remote add upstream https://github.com/kieusonlam/taskbar-monitor.git
git remote set-url --push upstream DISABLED
git fetch upstream --no-tags
git log --oneline HEAD..upstream/main
```

Review fixes on a topic branch and preserve attribution. Keep `main` tracking `origin/main`. Check changes for updater code, registry keys and publishing identity before merging. The upstream Store tools, original publisher identity, updater and assistant release presets remain in the imported history.

## Windows implementation notes

| Source | Responsibility |
| --- | --- |
| `src/main.rs` | Single instance, message loop and shared sampler |
| `src/metrics.rs` | PDH counters, DXGI adapters, memory and bounded graphs |
| `src/overlay.rs`, `src/overlay/bars.rs`, `src/overlay/fullscreen.rs` | Taskbar windows, position and per-monitor fullscreen handling |
| `src/overlay/displays.rs`, `src/overlay/displays/setups.rs` | Display identity, shared widget preferences, migration and saved taskbar selections |
| `src/overlay/menu.rs`, `src/overlay/welcome.rs`, `src/overlay/skin.rs` | Quick toggles, keyboard navigation, launch tip and Windows colors |
| `src/overlay/vertical.rs`, `src/overlay/widget.rs` | Side taskbar button bounds, available gaps and horizontal or stacked readings |
| `src/popup.rs`, `src/gdi.rs` | Responsive dashboard, DPI scaling and double-buffered drawing |
| `src/features.rs`, `src/settings.rs`, `src/settings/` | Opt-in switches, display and sensor preferences, native activity tables |
| `src/sensors.rs`, `src/sensors/` | Windows sensors, freshness, pinning and consolidation |
| `src/network.rs`, `src/apps.rs` | Single-adapter rates and opt-in app ranking |
| `src/i18n.rs` | English and Vietnamese strings via `tr!` |
| `src/autostart.rs`, `src/package.rs` | Startup preference and package detection |

Keep window calls on the UI thread. Start and Quick Settings can lift the taskbar into a higher z-order band. Keep the taskbar as the initial overlay owner and use the ordinary popup window to host menus. Preserve the recreation path when Explorer exits. The appbar subscription receives fullscreen notifications without reserving desktop space.

## Manual update checks

In Beta 3, **Settings → About → Check for updates** still works without enabling scheduled checks. Both **Check GitHub daily for updates** and **Include beta releases** default to off. Setup also offers the daily preference and retains it on reinstall.

While LoadOwl runs, the existing one-second tick starts a single WinHTTP worker when a check is due. A manual or automatic attempt, including a failed attempt, starts a new 24-hour interval. Closing Settings does not interrupt the worker. It reads at most 30 public releases from the fixed GitHub repository. Only tags that parse as semantic versions can become release links. Drafts are always ignored. Beta opt-in admits both GitHub prereleases and prerelease version tags.

A dot on the dashboard gear opens About. **View** takes you to the matching release notes. **Skip this version** mutes just that tag and **Remind me in 24 hours** temporarily hides its dot. **Restore notification** reverses either choice. A newer release gets its own notification. Portable builds and builds without a pinned update key use GitHub Releases. For eligible installations, **Update & restart** starts a [verified update](UPDATES.md) on request.

Run `cargo test --locked settings::about` for offline version comparisons. The isolated Settings test injects a result into the worker channel to check the UI without contacting GitHub. Run `cargo test --locked -- --ignored --exact settings::about::updates::tests::live_release_feed --nocapture` to check both release filters against GitHub. For a live UI check, open About in the portable build, confirm it shows the installed version, press **Check for updates** once and compare the result with the public Releases page. A private repository can return 404 to anonymous requests.

### Verify the published update path

After publishing, check the [public assets](https://github.com/loadowl/LoadOwl/releases/latest) against the release job, detached checksums and [signed manifest](UPDATES.md). Move `CURRENT` to `PREVIOUS` in [the Windows test](../.github/scripts/test_published_updates.py) and pin the new tag, `loadowl.exe` hash and `LoadOwl-Setup.exe` hash. The [published update workflow](../.github/workflows/published-updates.yml) runs when its files change on `main` and can also run manually.

The disposable Windows runner checks both public executables through **Settings → About**. [Beta 2 discovers Beta 3](https://github.com/loadowl/LoadOwl/actions/runs/50060983464) without a channel preference. Starting with Beta 3, the previous version must offer a newer beta only with **Include beta releases** enabled; a newer stable release must be offered either way. The current version must report it is up to date with both settings.

For the first published Beta 3 → Beta 4 pair, the same job also installs the pinned Beta 3 setup, enables a non-default app setting and updates from About. It holds the installed checksum file open on the first attempt to exercise recovery, checks the restarted Beta 3, releases the lock and retries. A pass requires the expected running version, installed executable hash, Windows installed version, preserved app and beta preferences, and no remaining rollback folder. The [first published Beta 3 → Beta 4 run](https://github.com/loadowl/LoadOwl/actions/runs/50469258986) passed.

## Multiple taskbars

The detail window owns the one-second timer even while hidden. On each tick, LoadOwl samples once, finds the selected Explorer taskbars and updates their overlays. Losing a single taskbar closes its anchored popup. The next tick can restore missing bars without resetting the history.

Under `HKCU\Software\LoadOwl`, the `Widget` subkey holds one design. `WidgetLayout` is 0 for Balanced, 1 for System size, 2 for Compact or 3 for Inline. Compact leaves the saved spacing preference intact. `Opacity` ranges from 25 to 100 and defaults to 75. Contrast mode temporarily forces full opacity. The renderer keeps text and bars opaque. Menu toggles commit immediately. Opacity changes preview in memory during a drag.

The sorted group of monitor identity hashes selects a binary value under `MonitorSetups`. The first byte stores Primary, All or Custom. One byte per display retains the custom selection even in another mode. The identity comes from the Windows monitor interface with the GDI name as a fallback. Allow two seconds for topology changes to settle. Missing taskbars can trigger a temporary fallback without changing the saved mask.

Migration reads the former primary display’s design, `AllTaskbars` and legacy visibility values under `Displays`. Keep those preferences for rollback. Test a partial inventory at startup, returning to the office setup and disconnecting all selected taskbars. See [the user-facing behavior](GUIDE.md#show-loadowl-on-multiple-monitors).

The standard test suite uses stand-in taskbar windows on a private desktop and covers removal, recovery, popup switching, timer ownership and negative coordinates. To check real monitors, exit LoadOwl and run the following test alone. It briefly shows the overlays on the current desktop using a temporary preferences key.

```powershell
cargo test --locked -- --exact overlay::tests::connected_taskbars --ignored --nocapture
```

See the [Phase 1 verification record](PHASE-1.md) for live, hosted and simulated checks. Never run the hosted Explorer restart script on a personal machine.

### Side taskbar checks

A location hook on the Explorer taskbar thread tracks tray and notification changes. When an edge changes, the widget waits for 250 ms of stable geometry before showing again. A vertical tray starts a background UI Automation query for button bounds. Keep queries off the UI thread and cache only geometry. The renderer uses a 32-bit DIB and per-pixel alpha. Applying a single opacity to the window would also fade the text and usage bars.

Run `cargo test --locked overlay::vertical` for gap selection and sizing and `cargo test --locked only_background_pixels_are_translucent` for blending. On a test desktop, move the taskbar to each edge, resize it and add or close apps. Verify clear gutters, upright text, room between values and bars, menu access and a dashboard inside the work area. Check 32, 48, 64 and 80 logical pixels using the [reference renders](GUIDE.md#vertical-taskbars). Switch back to a horizontal edge and confirm the selected layout returns.

## Activity and sensors

The default suite opens the real native settings window on a private desktop. Run the following local checks separately on Windows. They inspect live system data, briefly exercise one CPU thread and print the results to the console.

```powershell
cargo test --locked --release apps::tests -- --ignored --nocapture --test-threads=1
cargo test --locked --release -- --exact sensors::tests::local_readings --ignored --nocapture
```

The app tests check that the sample workload rises and falls in the ranking. Hardware counters vary by driver. See [Phase 2](PHASE-2.md) for measurement boundaries.

`Features` under the existing LoadOwl user key is a DWORD. Bits 0 and 1 enable power and temperature, 2 enables app ranking, 5 selects Fahrenheit, 6 selects processor utility, 7 enables network speeds, 10 enables CPU core bars and 11 enables the C: disk space widget. A clear bit 6 uses CPU busy time. A missing value defaults to 131 for power, temperature and network speeds. Existing values retain their saved flags. Keep bits 3, 4, 8 and 9 reserved for compatibility with earlier profiles. Add future features as opt-in bits, expose them in Settings and test that fresh profiles and upgrades leave their collectors idle.

## Performance verification

Windows interface and route notifications invalidate the network inventory. The worker checks the chosen interface by index and verifies its GUID on every fast read. It refreshes discovery every 15 seconds while connected and every three seconds offline. It discovers adapters every second if the notifications are unavailable. A manual selection skips route enumeration. Disabling network speeds drops the worker and its notification handles.

The taskbar checks foreground fullscreen coverage immediately. A background window scan follows relevant shell events and runs at least every five seconds while the sampler is active. Check a fullscreen application on one display while switching focus to another. Confirm that leaving fullscreen restores the widget.

Run the isolated benchmark from PowerShell.

```powershell
$env:LOADOWL_MEASURE_IDLE = '1'
$env:LOADOWL_MEASURE_UI = '1'
try {
    cargo test --release --locked -- --exact overlay::tests::isolated_windows_session --nocapture
} finally {
    Remove-Item Env:LOADOWL_MEASURE_IDLE, Env:LOADOWL_MEASURE_UI
}
```

## Phase B checks

The Windows PDH processor-time counters provide total busy time from successive samples. LoadOwl adds the wildcard counter for logical processors only while CPU core bars are enabled. Switching the CPU mode clears its graph. After resume the next sample establishes a fresh baseline. Missing CPU intervals leave a graph gap. Run `./scripts/Compare-Counters.ps1` for paired Windows observations of busy time, processor utility and RAM.

The optional disk space widget queries only the fixed C: volume via GetDiskFreeSpaceExW. Both capacity and free space use the caller’s quota. Layout and paint share a sample, refreshed every ten seconds while the summary is open. Closing the dashboard clears the sample.

The sensor workers share results across displays and sample independently. Each provider allows one pending read. Slow reads over two seconds are discarded. A stalled worker cannot queue more calls, even across resets. Missing, expired or divergent power samples reset APU and socket matching. The original sensors remain available in the expanded popup. Selection preferences use `PowerSource` and `TemperatureSource` under the LoadOwl user key.

Run `cargo test --locked -- --exact overlay::tests::connected_layouts --ignored --nocapture` to measure the popup on current displays while a regular LoadOwl instance is running. The test reads the current work areas and renders into memory.

For a short local performance check, set `LOADOWL_MEASURE_IDLE=1` and `LOADOWL_MEASURE_UI=1` before running the release test `overlay::tests::isolated_windows_session` with `--nocapture`. The idle result covers the test host with a hidden stand-in tray on a private desktop, including the default collectors. It does not replace the longer interactive baseline.

## Phase C checks

The MSVC build runs the Windows SDK resource compiler. Set `RC` to the full path to `rc.exe` if the SDK is outside the default installation directory and absent from PATH. The build needs only the committed ICO and RC file. See the [asset guide](../assets/brand/README.md) for artwork regeneration.

- Run `cargo test --locked icon::embedded_icon_sizes` to check the embedded resource at 16, 20, 24, 32, 40, 48, 64 and 256 px. Inspect the [actual-size PNGs](../assets/brand/README.md#windows-icon) for the eyes, wings and feet.
- Run `cargo test --locked overlay::skin` for the default palette, contrast override and 4.5:1 text contrast checks across all skin, accent and warning combinations.
- Run `cargo test --locked overlay::tests::isolated_windows_session` for small and large icons in all three windows at simulated 100%, 125%, 150%, 200% and 225% DPI. It also checks fresh profiles, legacy choices, orientation previews, shared widget reset and popup geometry on a private desktop.
- Skin ID 4 selects Midnight Navy. Accent ID 5 follows the skin, using Amber on Midnight Navy and the Windows accent on standard Windows skins. Zero selects Windows explicitly for each preference. The default skin is 0 and the default accent is 1 (Blue).

## Phase D checks

Run `cargo test --locked` and `cargo clippy --locked --all-targets -- -D warnings`. The isolated Windows session exercises actual settings controls with disposable registry data and stand-in taskbars. It verifies Tab and Enter, English and Vietnamese, startup changes, switching and reordering displays, changing the custom display selection, menu synchronization, malformed and legacy preferences, reset, last-item protection, unit changes, missing sources, automatic selection and provider switches. The settings screenshots use simulated displays and sample sensors. Run the connected layout check above separately to measure the popup on physical displays.

- `src/settings/preferences.rs` builds the native controls. The display picker tracks the stable monitor ID. Both menu and GUI write through `displays::commit`. The live preview uses the overlay renderer. Only the Apps tab starts the optional ranking worker. Leaving that tab or minimizing Settings stops sampling and discards the grouped totals. Restore a minimized Apps tab to check that search and sort persist while the readings start fresh.
- Shared `CpuLimits`, `GpuLimits`, `VramLimits`, `RamLimits`, `PowerLimits` and `TemperatureLimits` are DWORD pairs. The low word is warning and the high word is critical. Zero disables both. Invalid or absent pairs fall back to 60/85 for percentages and off for sensors. Values use percent, watts or ninths of a degree Celsius so integer Fahrenheit and Celsius limits convert exactly. The editor rounds for display and preserves unchanged limits.
- `DisabledProviders` under the user key mutes battery, energy, GPU temperature and thermal zones with bits 0 through 3. A missing value leaves existing readers available. Global feature switches still gate the whole category. The source dropdown and popup share pinned IDs. Disabling a reader retains its pin and clears stale data.

## Phase E checks

The shared worker reads [interface counters](https://learn.microsoft.com/en-us/windows/win32/api/netioapi/ns-netioapi-mib_if_row2) roughly once a second. It computes differences in 64-bit received and sent bytes over measured time. Automatic selection prefers a pair of complementary /1 routes over a default route, then IPv4 over IPv6, then the lowest [combined route and interface metric](https://learn.microsoft.com/en-us/windows/win32/api/netioapi/ns-netioapi-mib_ipforward_row2). A tie uses the lower interface index. A manual selection uses the interface GUID, independent of the friendly name or a reused index.

`Widget\NetworkMetrics` stores the download and upload visibility bits for all taskbars. Missing values allow both directions. The existing six metric bits retain their meaning. A fresh profile starts the network worker. A saved `Features` value takes precedence on upgrade. The widget shows upload first. Changing interfaces, losing the link, a counter rollback, resume or an interval over three seconds requires a new baseline.

- Run `cargo test --locked` for simulated routes, stable selection, startup and shutdown, rate units, idle and reset handling, the private Windows Settings session and fixed slot widths at five scales.
- On a connected system in automatic mode, run `cargo test --release --locked network::tests -- --ignored --nocapture --test-threads=1` for a live comparison with GetIfEntry2, a simulated resume of the live sampler and a worker shutdown check. The tests generate no network traffic.
- Run the connected layout check above for both popup views and current taskbar space. The hosted Windows workflow repeats its file and network trace with the feature off and on.

## Windows sensor checks

Automatic power prefers battery discharge, then native energy meters. APU and socket precede the RAPL package and individual CPU and GPU meters. Core-only channels never stand in for the package. Temperature prefers WDDM, then a named thermal zone. Existing Windows pins remain selected during disconnects. Unrecognized pins fall back to Automatic.

## Screenshot checks

Use a disposable Windows desktop and a temporary user key as in `overlay::tests::isolated_windows_session`. The [gallery](GUIDE.md) uses the widget renderer against simulated backgrounds, the native dashboard and controls, sample sensor and adapter data and fictional workloads. Keep the capture fixtures out of the packaged application.

- Check all four layouts at the same values, including upload above download. Compare light and dark, a narrow dashboard and vertical taskbars at 32, 48, 64 and 80 logical pixels.
- Compare the General defaults with `features.rs`. Capture the custom display picker, vertical preview, both threshold directions, sensor pinning, Apps and About. Confirm About shows the version from Cargo.
- Check both languages, private fields and the image descriptions. Verify relative paths, heading anchors and filenames on a case-sensitive checkout.

## Stage a local preview

From PowerShell 7 on Windows x64, fetch the locked dependencies once, then run [the packaging script](../scripts/Stage-Portable.ps1).

```powershell
cargo fetch --locked
./scripts/Stage-Portable.ps1
```

The script uses Cargo's target directory, including a custom `CARGO_TARGET_DIR`. It performs a locked offline build, checks for an x64 executable, stages four files in `portable`, verifies the checksum and original license, and reports the Authenticode status. It collects MIT notices for the current dependencies and the additional Unicode notice for `unicode-ident`. An unknown license expression stops packaging for review.

For the complete installer and ZIP, follow [release packaging](RELEASING.md). Windows CI runs the packaging and simulated signing tests. In the tag workflow, `-ExpectedTag` checks the exact Cargo version. Run Windows CI on the intended commit first. A matching `v*` tag triggers the [draft workflow](../.github/workflows/release.yml), which reads `docs/releases/<tag>.md`. Review the notes, downloaded assets and [verification record](VERIFICATION.md) before approving publication. Keep public download links on the last published build until the new files are available.

## Before merging

Run the tests and release build. Exercise the popup, fullscreen hiding, both positions, Start and Quick Settings and both languages. Check the single-instance behavior. Capture only the relevant app windows with private details removed. Follow the [release checklist](PLAN.md#release-checklist) before tagging.
