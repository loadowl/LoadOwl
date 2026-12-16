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

LoadOwl starts at [Lâm Kiều’s Taskbar Monitor](https://github.com/kieusonlam/taskbar-monitor/tree/e540ca1503c6f8cf6d845a14ad8360880537eb18). The original 12 commits, [MIT notice](../LICENSE) and screenshots are preserved. These implementation notes draw on the original contributor guide.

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

`Features` under the existing LoadOwl user key is a DWORD. Bits 0 and 1 enable power and temperature, 2 through 4 enable apps, processes and services, and 5 selects Fahrenheit. A missing value defaults to 3. Add future features as opt-in bits, expose them in Settings and test that fresh profiles and upgrades leave their collectors idle.

## Before merging

Run the tests and release build. Exercise the popup, fullscreen hiding, both positions, Start and Quick Settings and both languages. Check the single-instance behavior. Capture only the relevant app windows with private details removed. Follow the [release checklist](PLAN.md#release-checklist) before tagging.
