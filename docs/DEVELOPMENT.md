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

## Upstream

LoadOwl starts at [Lâm Kiều’s Taskbar Monitor](https://github.com/kieusonlam/taskbar-monitor/tree/e540ca1503c6f8cf6d845a14ad8360880537eb18). The original 12 commits and [MIT notice](../LICENSE) are preserved. See Git history for the inherited screenshots. The [user guide](GUIDE.md) illustrates the current build. These implementation notes draw on the original contributor guide.

On a fresh clone, add the additional remote once. Skip the first command when the remote already exists.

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
| `src/overlay/displays.rs`, `src/overlay/menu.rs`, `src/overlay/skin.rs` | Display identity, settings, preview and Windows colors |
| `src/popup.rs`, `src/gdi.rs` | Detail panel, DPI scaling and double-buffered drawing |
| `src/features.rs`, `src/settings.rs`, `src/settings/` | Opt-in switches, display and sensor preferences, native activity tables |
| `src/sensors.rs`, `src/sensors/` | Native meters, optional CPU readers, freshness, pinning and consolidation |
| `src/network.rs`, `src/inspect.rs` | Optional interface rates and short-lived process and service inspection |
| `src/i18n.rs` | English and Vietnamese strings via `tr!` |
| `src/autostart.rs`, `src/package.rs` | Startup preference and package detection |

Keep window calls on the UI thread. Start and Quick Settings can lift the taskbar into a higher z-order band. Keep the taskbar as the initial overlay owner and use the ordinary popup window to host menus. Preserve the recreation path when Explorer exits. The appbar subscription receives fullscreen notifications without reserving desktop space.

## Multiple taskbars

The detail window owns the one-second timer even while hidden. On each tick, LoadOwl samples once, finds the selected Explorer taskbars and updates their overlays. Losing a single taskbar closes its anchored popup. The next tick can restore missing bars without resetting the history.

Under `HKCU\Software\LoadOwl`, `AllTaskbars` accepts 0 or missing for primary, 1 for all and 2 for individual selection. Each subkey under `Displays` uses a hash of the monitor interface, with the GDI name as a fallback. Global metric and position values from earlier versions seed new profiles. Highlighting a menu item temporarily changes the active bar. Only a confirmed choice writes settings.

The standard test suite uses stand-in taskbar windows on a private desktop and covers removal, recovery, popup switching, timer ownership and negative coordinates. To check real monitors, exit LoadOwl and run the following test alone. It briefly shows the overlays on the current desktop using a temporary preferences key.

```powershell
cargo test --locked -- --exact overlay::tests::connected_taskbars --ignored --nocapture
```

See the [Phase 1 verification record](PHASE-1.md) for live, hosted and simulated checks. Never run the hosted Explorer restart script on a personal machine.

## Activity and sensors

The default suite opens the real native settings window on a private desktop. Run the following local checks separately on Windows. They inspect live system data, briefly exercise one CPU thread and print the results to the console.

```powershell
cargo test --locked --release inspect::tests -- --ignored --nocapture --test-threads=1
cargo test --locked --release -- --exact sensors::tests::local_readings --ignored --nocapture
```

The service test checks exact name equality against Windows PowerShell. If a service is installed or removed during the two snapshots, repeat under stable conditions. Hardware counters vary by driver. See [Phase 2](PHASE-2.md) for measurement boundaries.

`Features` under the existing LoadOwl user key is a DWORD. Bits 0 and 1 enable power and temperature, 2 through 4 enable apps, processes and services, 5 selects Fahrenheit, 6 selects processor utility and 7 enables network speeds. A clear bit 6 uses CPU busy time. A missing value defaults to 3. Add future features as opt-in bits, expose them in Settings and test that fresh profiles and upgrades leave their collectors idle.

## Phase B checks

The Windows PDH processor-time counters provide total and per-core busy percentages from successive samples. Switching the CPU mode clears its graph. After resume the next sample establishes a fresh baseline. Missing CPU intervals leave a graph gap. Run `./scripts/Compare-Counters.ps1` for paired Windows observations of busy time, processor utility and RAM.

The sensor workers share results across displays and sample independently. Each provider allows one pending read. Slow reads over two seconds are discarded. A stalled worker cannot queue more calls, even across resets. Missing, expired or divergent power samples reset APU and socket matching. The original sensors remain available in the expanded popup. Selection preferences use `PowerSource` and `TemperatureSource` under the LoadOwl user key.

Run `cargo test --locked -- --exact overlay::tests::connected_layouts --ignored --nocapture` to measure the popup on current displays while a regular LoadOwl instance is running. The test reads the current work areas and renders into memory.

For a short local performance check, set `LOADOWL_MEASURE_IDLE=1` and `LOADOWL_MEASURE_UI=1` before running the release test `overlay::tests::isolated_windows_session` with `--nocapture`. The idle result covers the test host with a hidden stand-in tray on a private desktop, including the default collectors. It does not replace the longer interactive baseline.

## Phase C checks

The MSVC build runs the Windows SDK resource compiler. Set `RC` to the full path to `rc.exe` if the SDK is outside the default installation directory and absent from PATH. The build needs only the committed ICO and RC file. See the [asset guide](../assets/brand/README.md) for artwork regeneration.

- Run `cargo test --locked icon::embedded_icon_sizes` to check the embedded resource at 16, 20, 24, 32, 40, 48, 64 and 256 px. Inspect the [actual-size PNGs](../assets/brand/README.md#windows-icon) for the eyes, wings and feet.
- Run `cargo test --locked overlay::skin` for the default palette, contrast override and 4.5:1 text contrast checks across all skin, accent and warning combinations.
- Run `cargo test --locked overlay::tests::isolated_windows_session` for small and large icons in all three windows at simulated 100%, 125%, 150%, 200% and 225% DPI. It also checks fresh profiles, legacy choices, preview cancellation, per-display reset and popup geometry on a private desktop.
- Skin ID 4 selects Midnight Navy. Accent ID 5 follows the skin, using Amber on Midnight Navy and the Windows accent on standard Windows skins. Zero still selects Windows explicitly for each preference.

## Phase D checks

Run `cargo test --locked` and `cargo clippy --locked --all-targets -- -D warnings`. The isolated Windows session exercises actual settings controls with disposable registry data and stand-in taskbars. It verifies Tab and Enter, English and Vietnamese, startup changes, switching and reordering displays, editing a hidden display, menu synchronization, malformed and legacy preferences, reset, last-item protection, unit changes, missing sources, automatic selection and provider switches. The settings screenshots use simulated displays and sample sensors. Run the connected layout check above separately to measure the popup on physical displays.

- `src/settings/preferences.rs` builds the native controls. The display picker tracks the stable monitor ID. Both menu and GUI write through `displays::commit`. The live preview uses the overlay renderer. Only the three activity pages start inspection.
- Per-display `CpuLimits`, `GpuLimits`, `VramLimits`, `RamLimits`, `PowerLimits` and `TemperatureLimits` are DWORD pairs. The low word is warning and the high word is critical. Zero disables both. Invalid or absent pairs fall back to 60/85 for percentages and off for sensors. Values use percent, watts or ninths of a degree Celsius so integer Fahrenheit and Celsius limits convert exactly. The editor rounds for display and preserves unchanged limits.
- `DisabledProviders` under the user key mutes battery, energy, GPU temperature and thermal zones with bits 0 through 3. A missing value leaves existing readers available. Global feature switches still gate the whole category. The source dropdown and popup share pinned IDs. Disabling a reader retains its pin and clears stale data.

## Phase E checks

The shared worker reads [interface counters](https://learn.microsoft.com/en-us/windows/win32/api/netioapi/ns-netioapi-mib_if_row2) roughly once a second. It computes differences in 64-bit received and sent bytes over measured time. Automatic selection prefers a pair of complementary /1 routes over a default route, then IPv4 over IPv6, then the lowest [combined route and interface metric](https://learn.microsoft.com/en-us/windows/win32/api/netioapi/ns-netioapi-mib_ipforward_row2). A tie uses the lower interface index. A manual selection uses the interface GUID, independent of the friendly name or a reused index.

`NetworkMetrics` stores two visibility bits per display. Missing values allow both directions once the user opts in. The existing six metric bits retain their meaning. Fresh profiles and upgrades keep the network worker off. Changing interfaces, losing the link, a counter rollback, resume or an interval over three seconds requires a new baseline.

- Run `cargo test --locked` for simulated routes, stable selection, startup and shutdown, rate units, idle and reset handling, the private Windows Settings session and fixed slot widths at five scales.
- On a connected system in automatic mode, run `cargo test --release --locked network::tests -- --ignored --nocapture --test-threads=1` for a live comparison with GetIfEntry2, a simulated resume of the live sampler and a worker shutdown check. The tests generate no network traffic.
- Run the connected layout check above for both popup views and current taskbar space. The hosted Windows workflow repeats its file and network trace with the feature off and on.

## Phase F checks

Optional CPU inputs use bits 8 and 9 in `Features` for LibreHardwareMonitor and HWiNFO. The four Windows readers keep their existing defaults. A change to either category restarts the affected optional worker with the new mask. The UI rejects late replies and never waits for WMI. A blocked call may finish after disable, but its reply is discarded and a second call cannot start while it is blocked.

- [LibreHardwareMonitor WMI](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/blob/master/LibreHardwareMonitor.Windows.Forms/TestScripts/basicwmi.py) exposes sensor identifiers and values under `ROOT\LibreHardwareMonitor`. Accept only matching CPU paths, sensor types and explicit names such as [Core (Tctl/Tdie) and Package](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/blob/master/LibreHardwareMonitorLib/Hardware/Cpu/Amd17Cpu.cs). WMI sample age measures the last successful query. It cannot detect a publisher that still replies with a frozen value.
- [HWiNFO SM2 layout](https://github.com/dranben/karen-hud/blob/main/docs/hwinfo-shared-memory.md) uses little-endian packed rows. Check section sizes, offsets, signature, version, poll timestamp, CPU group, original labels and units. Reject snapshots at least ten seconds old, future timestamps, invalid units and malformed tables. Release the mapping after each poll and respect [sharing availability](https://www.hwinfo.com/licenses/).
- **Automatic** prefers battery discharge, then a supported external package wattage, then native meters. Native APU and socket stay first among Windows component meters. A RAPL package precedes individual CPU and GPU meters. Core-only channels never stand in for the package. Temperature prefers a supported package or die channel, then WDDM, then a named zone. A manual choice retains the source identity across shutdowns. The compact view shows one package per category. More sensors keeps separate choices.
- `cargo test --locked` exercises the real WMI client, an in-memory WMI sensor, disposable named mappings with two SM2 layouts, publisher disappearance, invalid samples, fallback, the Settings switches and pin persistence. CI runs a third privacy trace with both readers enabled on a clean VM without the publishers.
- For a hardware comparison, run `cargo test --locked -- --exact sensors::cpu::tests::compare_package --ignored --nocapture`. This explicit test queries both readers independently of your saved preferences and runs two worker threads for 12 seconds. Compare matching timestamps, labels, units and socket numbers with the provider under baseline and load. Stop the publisher and check automatic fallback, a missing manual pin and recovery after restart. Do not compare a CPU package against a zone or a battery.

## Stage a local preview

From PowerShell 7 on Windows x64, fetch the locked dependencies once, then run [the packaging script](../scripts/Stage-Portable.ps1).

```powershell
cargo fetch --locked
./scripts/Stage-Portable.ps1
```

The script uses Cargo's target directory, including a custom `CARGO_TARGET_DIR`. It performs a locked offline build, checks for an x64 executable, stages four files in `portable`, verifies the checksum and original license, and reports the Authenticode status. It collects MIT notices for the current dependencies and the additional Unicode notice for `unicode-ident`. An unknown license expression stops packaging for review.

The same script runs in Windows CI. In the tag workflow, `-ExpectedTag` also checks the exact Cargo version. Only a separate approved tag push can trigger the draft step. See [verification](VERIFICATION.md) and [preview notes](PREVIEW.md) before proposing a version.

## Before merging

Run the tests and release build. Exercise the popup, fullscreen hiding, both positions, Start and Quick Settings and both languages. Check the single-instance behavior. Capture only the relevant app windows with private details removed. Follow the [release checklist](PLAN.md#release-checklist) before tagging.
