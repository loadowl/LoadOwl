# Phase 1 verification

[Latest Windows installer](https://github.com/loadowl/LoadOwl/releases/latest/download/LoadOwl-Setup.exe) · [Current verification](VERIFICATION.md#beta-3)

16 December 2026 · LoadOwl 0.1.0-dev · Windows 11 x64

The [Phase 1 features](PRD.md#phase-1--multiple-displays-and-windows-skins) are implemented. The acceptance run combines physical displays, a disposable Windows runner and simulated topology changes. The maintainer accepted simulations for the disruptive display changes in this phase. This checkpoint preceded the [first public beta](VERIFICATION.md#public-beta-verification).

The results below cover the original horizontal layout. See [responsive taskbars](VERIFICATION.md#responsive-taskbars) for later left and right placement checks and the [four layout choices](GUIDE.md#widget-layouts) for current defaults.

Beta 2 uses a [shared design](GUIDE.md#show-loadowl-on-multiple-monitors) and restores a custom set of taskbars for each monitor setup. Earlier tests of independent appearance settings below refer to the Phase 1 build.

![Beta 2 custom display selection with a shared widget preview](settings-displays.png)

## What passed

| Scenario | Evidence |
| --- | --- |
| Three connected monitors | The Windows test found three distinct profiles and three Explorer taskbars at 120, 120 and 216 DPI (125%, 125% and 225%). It assigned CPU/RAM and GPU/VRAM layouts, different sides, spacing and three skins in a disposable profile. Removing and restoring the primary selection left one overlay per selected taskbar. |
| Shared sampler | Three ticks added three history samples across three taskbars. The isolated test also sends timer messages to the overlays and checks that only the detail window advances the sampler. |
| Fullscreen | A fullscreen window above the third taskbar suppressed only that overlay while the other bars remained visible. A private desktop test creates and removes a borderless fullscreen window and verifies recovery. |
| Profile persistence | The isolated test changes metrics, placement, spacing, accent, skin and warning colors on a second bar. It checks registry round trips, cancellation, single-display reset and preservation of the first profile. |
| Simulated docking and primary switch | Fixtures remove the only selected taskbar, check temporary fallback, reconnect it and swap primary flags, display numbers and shell handles. The chosen profile stays with the monitor identity. A simulated resume notification invalidates the inventory. |
| Layout | Tests cover negative coordinates, 100%, 150% and 200% scale, auto-hide, Widgets allowance, left-aligned Start, margins, and a shift that would overlap taskbar buttons. |
| Accessibility | The private desktop routes the hotkey message to a native menu, invokes View details by mnemonic and closes with Escape. Palette tests check light and dark backgrounds, Windows contrast overrides, accent contrast and both warning boundaries. |
| Explorer recovery | [Windows CI](https://github.com/loadowl/LoadOwl/actions/runs/49775090610) restarted Explorer on a disposable hosted VM. The original portable process recovered with one primary overlay. The isolated test exercises losing every bar and restoring two. |

## Performance and privacy

A local release run measured 30 panel opens through synchronous paint. Median time was 6.37 ms and p95 was 16.70 ms. Eight timer intervals ranged from 992 to 1,012 ms. A separate 60-second primary-only smoke test measured 0.0098% average machine CPU, 7.35 MiB peak private memory and zero matching endpoints in 12 polls. A duplicate launch exited successfully and left one instance.

Windows process I/O reported one eight-byte write. That counter includes device and pipe operations. The separate [hosted trace](../.github/scripts/Test-Privacy.ps1) checks for file and network events with positive controls. These short observations supplement the [15-minute Phase 0 baseline](PHASE-0.md#first-performance-baseline).

## Reproduce

Run from the repository root with the [MSVC toolchain](DEVELOPMENT.md). Exit any running LoadOwl before the live test. It briefly displays the bars and uses a temporary registry root.

```powershell
cargo clippy --locked --all-targets -- -D warnings
cargo build --locked --release
$env:LOADOWL_MEASURE_UI = '1'
try { cargo test --locked --release -- --nocapture }
finally { Remove-Item Env:LOADOWL_MEASURE_UI }
cargo test --locked --release -- --exact overlay::tests::connected_taskbars --ignored --nocapture
```

The [CI workflow](../.github/workflows/ci.yml) runs the account, privacy and shell restart checks on disposable GitHub-hosted Windows machines only.

## Limits of this run

- Physical cable removal, changing the primary monitor, actual sleep and OS scaling changes were not performed on the workstation. Repeat on test hardware with 100% and 150% displays and separately at 200%. Check the native hotkey with competing apps closed, both languages and a Windows contrast theme.
- Windows can report a new monitor interface after a port or driver change. Virtual displays without an interface path use the Windows display name. A changed identity can require configuring that display again.
- Some Explorer versions expose only a broad taskbar region. LoadOwl reserves space for shell controls and uses measured boundaries where available. Check crowded taskbars, Start, Quick Settings and Widgets visually on the target Windows build.
