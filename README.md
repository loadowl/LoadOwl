<h1 align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/brand/wordmark-on-dark.svg">
    <img alt="LoadOwl" width="336" src="assets/brand/wordmark-on-light.svg">
  </picture>
</h1>

<p align="center"><strong>Your PC's vitals, right on the taskbar.</strong></p>
<p align="center">Windows 11 x64 · Native Rust and Win32 · <a href="LICENSE">MIT</a> · Development build</p>
<p align="center"><img src="docs/taskbar.png" width="558" alt="Midnight Navy taskbar showing CPU 43%, GPU 18%, RAM 39%, power 47 W and temperature 55°C"></p>

LoadOwl keeps CPU, GPU, memory, power and temperature in view while you work. Click the numbers for the last minute of activity. Right-click to choose what each screen shows. Everything runs locally, without an account, telemetry or an update service.

[Build from source](#build-from-source) · [User guide](docs/GUIDE.md) · [Hardware compatibility](docs/HARDWARE.md) · [Privacy](PRIVACY.md) · [Verification](docs/VERIFICATION.md)

## What works today

<p align="center"><img src="docs/popup.png" width="664" alt="Details panel with CPU and GPU activity, memory usage, network speeds and labeled power and temperature sensors"></p>

*The screenshots use sample data. The panel above includes optional network speeds and LibreHardwareMonitor readings. Both start off.*

- **One sampler for all taskbars.** Show the same measurements everywhere or give each display its own metrics, position, spacing, skin and thresholds. LoadOwl hides the bar on a fullscreen display.
- **A source for each reading.** Open **More sensors** to see which device supplied a value and when it was sampled. A dash means a reading is pending or unavailable.
- **Optional investigation.** Rank active apps, inspect a process or find the services sharing its host. [Follow a sample CPU spike](docs/GUIDE.md#investigate-a-cpu-spike).
- **Local preferences.** Keep 60 graph samples in memory. Exit to discard them. English and Vietnamese are available.

## Settings and activity

Right-click a bar and choose **Settings and activity**. Try **Ctrl+Alt+Shift+L** for the [shortcut menu](docs/menu.png) on the display under the pointer.

| Tab | What you can change |
| --- | --- |
| [General](docs/settings-general.png) | Turn features on or off, change language or start at sign-in. |
| [Displays](docs/settings-displays.png) | Choose displays and preview placement, spacing, colors and the Midnight Navy, Windows, Light, Dark or High contrast skins. |
| [Metrics](docs/settings-metrics.png) | Pick metrics and edit warning and critical levels per screen. |
| [Sensors](docs/settings-sensors.png) | Select a shared power and temperature source, switch units or enable an optional CPU provider. |
| [Apps](docs/apps.png) · [Processes](docs/processes.png) · [Services](docs/services.png) | Inspect live activity. Each tab needs its own opt-in under General. |

### Feature defaults

Power and temperature start on alongside CPU, GPU and RAM. VRAM is available under Metrics. Windows supplies the native sensors that your hardware exposes. The default placement is the primary taskbar with the Midnight Navy skin.

Sign-in startup, processor utility, network speeds, app ranking, process inspection, service inspection and both external CPU providers are **off by default**. Only an open activity tab samples app, process or service details. [What stays on this PC](PRIVACY.md)

### Show network speeds

<p><img src="docs/speeds.png" width="634" alt="Compact widget with download at 2.4 MB/s and upload at 386 KB/s"></p>

Enable **General → Network speeds**. Follow one routed adapter automatically or pin an adapter. Choose download and upload separately on each taskbar. [Adapter selection and units](docs/GUIDE.md#show-network-speeds)

### Optional CPU readings

Under **Sensors**, enable the input for a running **LibreHardwareMonitor** or **HWiNFO** session. LoadOwl never launches either application or installs a driver. Some PCs already expose CPU package watts through Windows. Thermal zones have separate labels because they can cover several devices. [Sensor selection](docs/GUIDE.md#read-the-sensor-panel) · [Tested hardware](docs/HARDWARE.md)

## Performance baseline

Both checks ran on the same Windows 11 laptop. Phase 0 measured 15 minutes. The current check measured 60 seconds on an isolated desktop with default collectors. See the [verification record](docs/VERIFICATION.md) for a separate 15-minute run and measurement limits.

| Metric | Phase 0 | Current build | Target |
| --- | ---: | ---: | ---: |
| Average machine CPU | 0.0091% | 0.0114% | <1% |
| Peak private memory | 7.99 MiB | 8.11 MiB | <40 MiB |
| Popup opening p95 | 8.37 ms | 11.91 ms | <200 ms |
| Executable size | 235.5 KiB | 642 KiB | — |

[Phase 0 measurements](docs/PHASE-0.md#first-performance-baseline) · [Current checks and limits](docs/VERIFICATION.md) · [Windows CI](https://github.com/loadowl/loadowl/actions/workflows/ci.yml)

## Build from source

This preview is under review. There is no published release or installer. To build it on Windows 11 x64, use stable Rust for MSVC, Visual Studio C++ Build Tools and the Windows SDK.

```powershell
git clone https://github.com/loadowl/loadowl.git
Set-Location loadowl
cargo test --locked
cargo build --release --locked
.\target\release\loadowl.exe
```

Choose **Exit** from the right-click menu before replacing an existing copy. The [user guide](docs/GUIDE.md) covers startup, removal and recovery. See [development notes](docs/DEVELOPMENT.md) for the toolchain and offline builds.

## What's coming

The [roadmap](docs/PLAN.md) and [product requirements](docs/PRD.md) cover estimated battery impact, opt-in local history, a read-only local MCP interface and guided troubleshooting. These features are planned. The current build cannot recover yesterday’s activity or tell you how much battery a specific app used.

## Credit and license

LoadOwl is based on **[Taskbar Monitor by Lâm Kiều (@kieusonlam)](https://github.com/kieusonlam/taskbar-monitor)**. The upstream project provided the Win32 overlay, performance counters, GDI charts, popup and localization. LoadOwl retains its [Git history](https://github.com/kieusonlam/taskbar-monitor/commit/e540ca1503c6f8cf6d845a14ad8360880537eb18) and original copyright notice.

[MIT license](LICENSE) · [Pixel Owl artwork](assets/brand/README.md) · [Report a problem](https://github.com/loadowl/loadowl/issues)

Leave personal details, device identifiers and unrelated app names out of reports.
