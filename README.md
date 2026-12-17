<h1 align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/brand/wordmark-on-dark.svg">
    <img alt="LoadOwl" width="336" src="assets/brand/wordmark-on-light.svg">
  </picture>
</h1>

<p align="center"><strong>Your PC's vitals, right on the taskbar.</strong></p>
<p align="center">Windows 11 x64 · Rust and Win32 · <a href="LICENSE">MIT</a> · Portable beta</p>

<p align="center">
  <strong><a href="https://github.com/loadowl/LoadOwl/releases/download/v0.1.0-beta.1/loadowl.exe">Download LoadOwl v0.1.0-beta.1 for Windows 11 x64</a></strong><br>
  <a href="https://github.com/loadowl/LoadOwl/releases/tag/v0.1.0-beta.1">Release notes and all files</a> · <a href="https://github.com/loadowl/LoadOwl/releases/download/v0.1.0-beta.1/loadowl.exe.sha256">SHA-256</a> · <a href="#quick-start">Quick start</a>
</p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/layout-a-dark.png">
    <img src="docs/taskbar.png" width="314" alt="LoadOwl taskbar widget showing CPU at 18% and 48°C, GPU at 6% and 46°C, and RAM at 43%">
  </picture>
</p>

**LoadOwl is a lightweight, open-source Windows 11 taskbar monitor.** See CPU usage, GPU load and RAM usage at a glance, with CPU and GPU temperatures on supported PCs. Click the widget to see what changed over the last minute. Add a network speed meter, VRAM usage or power draw to any monitor’s taskbar.

It runs as a standard Windows user. Monitoring works offline, without an account, telemetry or a separate hardware monitoring app.

[Build from source](#build-from-source) · [Widget layouts](#widget-layouts) · [Settings](#settings) · [Sensors](#cpu-and-gpu-temperature) · [Network speeds](#show-network-speeds) · [App ranking](#app-ranking) · [Performance](#performance-baseline)

**Testing a build from source?** This page describes the published beta. The [development guide](docs/GUIDE.md) covers automatic monitor setup detection, shared widget settings, quick toggles and the responsive dashboard. LoadOwl remembers which taskbars to use at home and at work. Temperature and network speeds start enabled on new profiles.

[User guide](docs/GUIDE.md) · [Hardware compatibility](docs/HARDWARE.md) · [Privacy](PRIVACY.md) · [Roadmap](docs/PLAN.md)

## Quick start

1. Download [`loadowl.exe`](https://github.com/loadowl/LoadOwl/releases/download/v0.1.0-beta.1/loadowl.exe), its [SHA-256 checksum](https://github.com/loadowl/LoadOwl/releases/download/v0.1.0-beta.1/loadowl.exe.sha256), the [license](https://github.com/loadowl/LoadOwl/releases/download/v0.1.0-beta.1/LICENSE) and [third-party notices](https://github.com/loadowl/LoadOwl/releases/download/v0.1.0-beta.1/THIRD-PARTY.txt) into a permanent folder. This portable beta is unsigned. [Verify your download](docs/PREVIEW.md#files-and-verification) before running it.
2. Run `loadowl.exe` as a standard Windows user. If LoadOwl is already running, choose **Exit LoadOwl** in the dashboard before replacing the file.
3. Click the readings on the taskbar to open the dashboard, or right-click to open **Settings**. **Start with Windows** is on by default. Turn it off under **General** if you prefer to launch manually.

## What works today

Click the numbers beside the notification area to open the dashboard on that display. The graphs keep up to 60 samples in memory, so you can see whether a spike just started or has been building for a minute.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/dashboard-dark.png">
    <img src="docs/dashboard.png" width="664" alt="LoadOwl dashboard with CPU, GPU, video memory and RAM graphs, uptime, battery, APU power and a temperature table">
  </picture>
</p>

*These screenshots show the Windows interface with sample readings and fictional app names. Available sensors depend on your [hardware and drivers](docs/HARDWARE.md).*

| Reading | What to look for |
| --- | --- |
| CPU | Busy time, processor model and clock speed. Enable per-core bars to see whether a few logical processors are doing most of the work. |
| GPU and VRAM | Compare graphics usage with dedicated video memory and shared memory. **More sensors** breaks activity down by engine, including 3D, Copy and Compute where available. |
| RAM | Compare physical memory in use with the amount still available. The graph shows how quickly usage is changing. |
| System | Check process count and Windows uptime. Enable **Disk space (C:)** to put drive capacity below RAM and move system details into **System & hardware**. |
| Battery and power | See battery level, AC status and the selected power meter in watts on supported PCs. |
| Temperature | Compare current CPU and GPU temperatures with their peaks since launch and known rated limits. |

**Right-click** the widget to change readings or appearance on that display. **Ctrl+Alt+Shift+L** opens the same menu on the display under the pointer when the shortcut is available.

<img src="docs/menu.png" width="185" alt="Taskbar shortcut menu with View dashboard, Settings, Show on taskbar, Appearance and Exit">

In the dashboard, use **Tab** and **Shift+Tab** to move between actions, then **Enter** or **Space** to activate one. **Esc** or a click outside closes the panel. **Exit LoadOwl** closes the app across all monitors.

## Widget layouts

Open **Settings → Taskbar → Widget layout** to try four designs. Each uses regular-weight Segoe UI Variable Text and a flat surface without a border or shadow. The samples use identical readings so you can compare the type and bars directly.

| Layout | Light | Dark |
| --- | --- | --- |
| **A · Balanced** · default | <img src="docs/taskbar.png" width="209" alt="Balanced light widget with larger percentages and thin bars"> | <img src="docs/layout-a-dark.png" width="209" alt="Balanced dark widget with larger percentages and thin bars"> |
| **B · System size** | <img src="docs/layout-b-light.png" width="209" alt="Light widget with matching label and value sizes"> | <img src="docs/layout-b-dark.png" width="209" alt="Dark widget with matching label and value sizes"> |
| **C · Compact** | <img src="docs/layout-c-light.png" width="185" alt="Compact light widget with narrower gaps"> | <img src="docs/layout-c-dark.png" width="185" alt="Compact dark widget with narrower gaps"> |
| **D · Inline** | <img src="docs/layout-d-light.png" width="209" alt="Light widget with usage bars beside the numbers"> | <img src="docs/layout-d-dark.png" width="209" alt="Dark widget with usage bars beside the numbers"> |

- **Balanced** puts 14 px percentages under 12 px labels. A 3 px bar gives each number a visual scale.
- **System size** uses 12 px for both rows, close to the Windows language indicator. Thicker 4 px bars make changes easy to spot.
- **Compact** keeps the 14 px values, trims labels to 11 px and narrows the gaps. With the readings shown, it takes 185 px instead of 209 px. Switching away restores your spacing choice.
- **Inline** puts a short 4 px bar beside each 13 px value. Choose it if you prefer reading the percentage and its bar on the same line.

Sizes refer to 100% Windows scaling. [Compare all four beside a sample Windows language indicator](docs/widget-layouts.png).

## Settings

Open **Settings** from the dashboard or the right-click menu. **General** controls what runs across the PC. **Taskbar** controls what appears on each screen. Hiding a reading on one display leaves it available on others.

### General settings and defaults

![General settings with power, temperature and startup enabled, and Language aligned with the option descriptions](docs/settings-general.png)

- **On by default** · Power, temperature and **Start with Windows**. The portable app adds a sign-in entry for your Windows account on first run. Clear the checkbox to remove it.
- **Off by default** · Disk space, app ranking, network speeds, processor utility and CPU core bars. The **Apps** tab appears when you enable ranking.
- **Language** · Follow Windows automatically or select English or Vietnamese. Unsupported Windows languages fall back to English.

<details>
<summary>Advanced CPU settings and Vietnamese interface</summary>

The default **CPU · Busy** reading measures the share of time the processors spent working. Enable **Processor utility** for a speed-adjusted percentage. Enable **CPU core bars** to add a separate activity bar for each logical processor.

![General settings expanded to show Processor utility and CPU core bars](docs/settings-advanced.png)

![Vietnamese settings with automatic network adapter selection and expanded CPU options](docs/settings-vietnamese.png)

</details>

### Multiple monitors and taskbar position

![Taskbar settings with display selection, placement, skin, spacing, widget layout, metric checkboxes and a live preview](docs/settings-displays.png)

New profiles show CPU, GPU, RAM and available temperatures on **All taskbars**. They use **A · Balanced**, **Follow Windows**, **Neutral** and **Comfortable** spacing. A single sampler supplies all displays.

1. Choose **Primary only**, **All taskbars** or **Custom selection**. For a custom setup, pick a display and toggle **Show on this display**. Windows needs to show a taskbar there.
2. On a horizontal taskbar, choose **Right edge** or, with centered icons, **Left edge**. On a vertical taskbar the same choices become **Bottom edge** and **Top edge**. Move the widget inward by 0, 16, 32 or 64 pixels at 100% scale.
3. Choose the readings for each display. For example, keep CPU and RAM on a laptop screen and put GPU, VRAM and temperatures on an external monitor. The preview shows the result at taskbar size.

LoadOwl hides the widget on a screen running a fullscreen app. If all selected monitors disconnect, it temporarily uses an available taskbar. **Reset this display** restores one display’s layout and appearance while keeping the other profiles intact.

### Vertical taskbars on the left or right

LoadOwl stacks readings upright on either side of the screen. The widget leaves space along both borders and adjusts to the width of the taskbar and the gap between buttons. On narrow taskbars, the temperature can move below its label. Click to open the dashboard beside the taskbar.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/side-sizes-dark.png">
    <img src="docs/side-sizes.png" width="566" alt="Vertical LoadOwl widget on simulated 32, 48, 64 and 80 pixel Windows taskbars">
  </picture>
</p>

On a 48 px taskbar at 100% scaling, the widget leaves 5 px clear on both sides, or above and below on a horizontal taskbar. The rounded widget background is 50% opaque. Text and bars stay fully opaque. High contrast keeps a solid background. [How LoadOwl handles limited space](docs/GUIDE.md#vertical-taskbars)

### Windows skins, colors and warning levels

**Follow Windows** tracks the system theme. You can also choose **Light**, **Dark**, **High contrast** or **Midnight Navy**. Windows contrast themes take priority. Pick a Windows, Blue, Violet, Teal, Neutral or skin-specific accent and choose Comfortable or Compact spacing.

<p align="center"><img src="docs/navy.png" width="314" alt="Midnight Navy taskbar widget with the skin’s amber activity bars"></p>

The dashboard uses the same skin as the widget you clicked. Here, **Midnight Navy** with **Skin default** accents shows the optional **C:** disk space widget. It checks used, total and available capacity on the fixed C: drive while the dashboard is open. It skips other drives and never scans folders.

<p align="center"><img src="docs/popup.png" width="664" alt="Midnight Navy dashboard showing C: drive space below RAM and process count and uptime next to the hardware readings"></p>

<details>
<summary>Set warning and critical colors for each reading</summary>

![Advanced threshold editor with warning and critical levels for CPU, GPU, VRAM, RAM, power and temperature](docs/settings-metrics.png)

Under **Taskbar → Advanced thresholds**, set a warning below the critical level and choose **Save thresholds** or press **Enter**. CPU, GPU, VRAM and RAM start at 60% and 85%. Power highlighting starts off. Choose amber and red, blue and orange or monochrome. **Restore thresholds** resets all six pairs on that display. These controls change the colors only.

</details>

## CPU and GPU temperature

**Settings → Sensors** lets you choose a temperature source, switch between Celsius and Fahrenheit and turn individual Windows readers on or off. The source and units apply to all displays. On the taskbar, **CPU 48°** above **18%** means a temperature of 48°C and CPU usage of 18%.

![Sensors settings with automatic power and temperature sources, Windows battery, energy meters, GPU temperature, thermal zones and Fahrenheit](docs/settings-sensors.png)

| Dashboard column | Meaning |
| --- | --- |
| Current | The latest fresh reading. A dash means a value is pending, unavailable or stale. |
| Peak | The highest sample observed since launch for that source. Sampling about every three seconds can miss brief spikes. |
| Rated max | The published junction limit for a verified CPU model or the maximum reported by the GPU driver. An unknown rating stays blank. |

**Why is my CPU temperature missing?** Windows can expose ACPI thermal zones that cover several components. LoadOwl labels a zone **CPU · THRM** only on [verified hardware and firmware](docs/HARDWARE.md#dashboard-temperatures). Its reading may lag the CPU die temperature. Other zones keep their own labels. GPU temperature comes from the Windows graphics driver through WDDM.

Automatic temperature selection prefers the GPU, then the hottest available zone. Both CPU and GPU readings appear beside their respective usage labels when available. Pinning a different zone gives it a separate column. The dashboard keeps both temperature rows.

By default, temperature colors change at 80% and 90% of the rated limit in Celsius, or at 80°C and 90°C when the limit is unknown. Custom temperature thresholds apply to both the widget and dashboard on that display.

## Battery and power consumption

**Automatic** power selection prefers battery discharge while unplugged, then an available Windows Energy Meter. Enable **Power (W)** under **Taskbar** to keep that reading visible. Depending on the PC, you may see APU, socket, CPU package, individual core, GPU or system power.

<p align="center"><img src="docs/inventory.png" width="664" alt="More sensors lists GPU engines, the active power source, separate APU and socket meters, CPU package, GPU and individual core watts"></p>

Choose **More sensors** to see the original names, sources and readings. A dot marks the automatic choice. Click a row or use **↑**, **↓** and **Enter** to pin a meter across all displays. **Page Up** and **Page Down** switch pages. Choose **Automatic** to unpin it.

**Why do APU and socket power sometimes match?** Firmware can expose overlapping measurements. LoadOwl keeps one selected power reading on the dashboard and both original channels in More sensors. A pinned socket reading gets an APU label too after five matching samples with changing power. The combined label goes away when they diverge. Adding these readings together can overstate power use.

[Sensor labels and units](docs/GUIDE.md#read-the-sensor-panel) · [Tested hardware](docs/HARDWARE.md) · [CPU package power checks](docs/BESZEL-REVIEW.md#f--package-power)

## Show network speeds

Turn on **Settings → General → Network speeds** to add a live download and upload meter to the Windows taskbar. In this example, **↓ 2.4M** means 2.4 MB/s received and **↑ 386K** means 386 KB/s sent.

<p align="center"><img src="docs/speeds.png" width="426" alt="Taskbar with CPU, GPU, RAM and stacked download and upload speeds"></p>

**Automatic** follows one routed adapter to avoid counting the same traffic twice through a VPN and Wi-Fi. Pick a specific Wi-Fi, Ethernet or VPN adapter to follow that interface even if the route changes. A disconnected manual selection stays pinned. A dash means the rate is unavailable or still warming up.

![Network speeds enabled with Wi-Fi transfer rates and the automatic network adapter picker](docs/settings-network.png)

The meter reads Windows byte counters. It shows current traffic on the selected adapter, without inspecting packets or running an internet speed test. Choose **Download** and **Upload** separately under **Taskbar** for each display. Click the widget to see both rates and the adapter name. Turn off **Network speeds** in General to stop sampling.

<details>
<summary>See the per-display network controls and dashboard</summary>

![Taskbar preview with independent download and upload checkboxes](docs/settings-network-metrics.png)

<p align="center"><img src="docs/network-popup.png" width="664" alt="Dark dashboard with a Wi-Fi section showing download and upload in bytes per second"></p>

</details>

## App ranking

**Which apps are using the most CPU, RAM or GPU right now?** Turn on **General → App ranking**, open **Apps** and wait for two samples. Click a column to sort by CPU, memory, GPU, reads or writes. Search by executable name to follow one app.

![Apps sorted by CPU usage with three PaperMill processes grouped in one row at 25.6% CPU](docs/apps.png)

Here, three instances of **PaperMill.exe** together use 25.6% CPU. LoadOwl groups matching executable names, even across different folders. **Count** shows how many processes share that name. Watch the row as an export finishes to see whether CPU usage falls.

**Partial** means some counters were inaccessible. Read and write rates include non-disk transfers. The physical disk totals at the bottom cover the whole PC. Leaving the Apps tab stops collection and discards the rankings. [Follow a CPU spike](docs/GUIDE.md#investigate-a-cpu-spike)

## Privacy and local storage

LoadOwl keeps graphs and temperature peaks in memory. Closing the app clears them. It saves preferences in your Windows account, including display choices and pinned sensors. It writes no monitoring history and sends no analytics or crash reports.

Monitoring works offline. [Read about optional GitHub requests, saved preferences and reset instructions](PRIVACY.md).

## Performance baseline

The original baseline ran for 15 minutes. The [17 December preview](docs/VERIFICATION.md#december-preview) ran for 60 seconds with default collectors on a private Windows desktop. Each popup result covers 30 opens through synchronous paint. These measurements predate the vertical layout.

| Metric | Phase 0 | 17 December preview | Target |
| --- | ---: | ---: | ---: |
| Average machine CPU | 0.0091% | 0.0179% | <1% |
| Peak private memory | 7.99 MiB | 8.04 MiB | <40 MiB |
| Popup opening p95 | 8.37 ms | 10.54 ms | <200 ms |
| Local executable size | 235.5 KiB | 635 KiB | — |

[Phase 0 measurements](docs/PHASE-0.md#first-performance-baseline) · [Preview checks and limits](docs/VERIFICATION.md) · [Windows CI](https://github.com/loadowl/LoadOwl/actions/workflows/ci.yml)

## Build from source

To build LoadOwl on Windows 11 x64, use stable Rust for MSVC, Visual Studio C++ Build Tools and the Windows SDK.

```powershell
git clone https://github.com/loadowl/LoadOwl.git
Set-Location LoadOwl
cargo test --locked
cargo build --release --locked
.\target\release\loadowl.exe
```

If you move the executable after its first run, disable startup first and re-enable it from the new location.

The [user guide](docs/GUIDE.md#upgrade-roll-back-or-remove) covers upgrades, removal and recovery. See [development notes](docs/DEVELOPMENT.md) for the toolchain and offline builds.

## What's coming

Read the [first beta notes](docs/releases/v0.1.0-beta.1.md) for installation steps and known limitations. See the [roadmap and release checklist](docs/PLAN.md) for hardware tests and packaging. Estimated battery impact, saved history, read-only local MCP access and guided troubleshooting are [longer-term plans](docs/PRD.md).

[MIT license](LICENSE) · [Pixel Owl artwork](assets/brand/README.md)
