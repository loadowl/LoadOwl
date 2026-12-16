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

<p align="center"><img src="docs/popup.png" width="664" alt="Details panel with CPU and GPU activity, memory usage, C: disk space, system and hardware readings, Settings and Exit LoadOwl"></p>

*Screenshots use sample data. The dashboard shows the optional C: widget.* Choose **Settings** at the bottom of the dashboard to customize the display. **Exit LoadOwl** closes the app on all screens.

- **One sampler for all taskbars.** Show the same measurements everywhere or give each display its own metrics, position, spacing, skin and thresholds. LoadOwl hides the bar on a fullscreen display.
- **C: disk space.** Enable **General → Disk space (C:)** to see used and available space below RAM. Process count and uptime sit beside battery, power and temperature under **System & hardware**.
- **See the source at a glance.** For example, **APU 47W** shows chip power and **GPU° 55°C** shows graphics temperature. Open **More sensors** for the original meters, sources and GPU engine activity. A dash means a reading is pending or unavailable.
- **CPU and GPU temperatures.** Compare the latest sample, the peak since launch and the rated maximum on the dashboard. [Check hardware coverage](docs/HARDWARE.md#dashboard-temperatures) for which readings are available.
- **Optional app ranking.** See which apps use the most CPU, memory, GPU or I/O. [Follow a sample CPU spike](docs/GUIDE.md#investigate-a-cpu-spike).
- **Local preferences.** Keep 60 graph samples in memory. Exit to discard them. English and Vietnamese are available.

## Settings

Click **Settings** on the dashboard or right-click a bar and choose **Settings**. Try **Ctrl+Alt+Shift+L** for the [shortcut menu](docs/menu.png) on the display under the pointer.

| Tab | What you can change |
| --- | --- |
| [General](docs/settings-general.png) | Turn features on or off, change language or start at sign-in. Expand [Advanced](docs/settings-advanced.png) for processor utility and CPU core bars. |
| [Taskbar](docs/settings-displays.png) | Choose a display, position, skin, spacing and readings. Preview changes and edit [advanced thresholds](docs/settings-metrics.png) for that display. |
| [Sensors](docs/settings-sensors.png) | Select shared power and temperature sources, choose Windows readers and switch units. |
| [Apps](docs/apps.png) | Appears when you enable App ranking in General. Search and sort grouped resource totals. |

### Feature defaults

Power and temperature start on alongside CPU, GPU and RAM. VRAM is available under Taskbar. Windows supplies the native sensors that your hardware exposes. The default placement is the primary taskbar with the Midnight Navy skin.

Sign-in startup, processor utility, CPU core bars, disk space, network speeds and app ranking are **off by default**. Only the open Apps tab samples app activity. [What stays on this PC](PRIVACY.md)

### Show network speeds

<p><img src="docs/speeds.png" width="634" alt="Compact widget with download at 2.4 MB/s and upload at 386 KB/s"></p>

Enable **General → Network speeds**. Follow one routed adapter automatically or pin an adapter. Choose download and upload separately on each taskbar. [Adapter selection and units](docs/GUIDE.md#show-network-speeds)

### Windows sensors

Open **Sensors** to choose from Windows battery, Energy Meter, GPU temperature and thermal zones. CPU package watts are available on some PCs. A thermal zone can span several components. [Sensor selection](docs/GUIDE.md#read-the-sensor-panel) · [Tested hardware](docs/HARDWARE.md)

## Performance baseline

The Phase 0 check ran for 15 minutes. The two preview checks shown here each ran for 60 seconds with default collectors on a private desktop on the same laptop. The latest preview used default preferences with the optional disk widget off. Each popup measurement covers 30 opens through synchronous paint.

| Metric | Phase 0 | Phase G | Temperature preview | Target |
| --- | ---: | ---: | ---: | ---: |
| Average machine CPU | 0.0091% | 0.0114% | 0.0171% | <1% |
| Peak private memory | 7.99 MiB | 8.11 MiB | 7.44 MiB | <40 MiB |
| Popup opening p95 | 8.37 ms | 11.91 ms | 39.06 ms | <200 ms |
| Executable size | 235.5 KiB | 642 KiB | 590.5 KiB | — |

[Phase 0 measurements](docs/PHASE-0.md#first-performance-baseline) · [Preview checks and limits](docs/VERIFICATION.md) · [Windows CI](https://github.com/loadowl/loadowl/actions/workflows/ci.yml)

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
