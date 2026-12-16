<h1>
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/brand/wordmark-on-dark.svg">
    <img alt="LoadOwl" width="294" src="assets/brand/wordmark-on-light.svg">
  </picture>
</h1>

**Your PC's vitals, right on the taskbar.**

LoadOwl shows CPU, GPU, memory, power and temperature on the taskbar. Click the numbers to see the last minute of activity. Right-click to choose what stays visible. The app runs locally without an account, telemetry or automatic update checks.

**Development build · Windows 11 x64 · Rust · [MIT](LICENSE)**

[Build from source](#build-from-source) · [Roadmap](docs/PLAN.md) · [Product requirements](docs/PRD.md) · [Privacy](PRIVACY.md) · [Brand assets](assets/brand/README.md)

![Taskbar overlay showing resource usage](docs/taskbar.png)

## What works today

- Show CPU, GPU, VRAM, RAM, power and temperature on the primary taskbar, every taskbar or a selection of displays. All bars share the same readings.
- A detail panel with per-thread CPU load, clock speed, memory, process counts, uptime and per-adapter GPU graphs.
- In-memory graphs for the last 60 samples. For percentage readings, warning and critical colors start at 60% and 85% by default.
- Per-display metrics, position, spacing and colors. New displays use Midnight Navy. You can also follow Windows or choose Light, Dark or High contrast.
- Optional fixed-width download and upload speeds with automatic or manual adapter selection.
- Optional app rankings, process details and read-only Windows service inspection.
- Fullscreen hiding, optional start at sign-in and English or Vietnamese menus.

![Detail panel with CPU, memory and GPU charts](docs/popup.png)

These previews show the Midnight Navy skin with sample power and temperature readings. Sensor availability varies by hardware. LoadOwl is in development. There is no installer or stable release yet.

## Settings and activity

Right-click a bar and choose **Settings and activity**. The display you opened it from is selected. The right-click shortcuts and Settings share your preferences.

| Tab | What you can change |
| --- | --- |
| [General](docs/settings-general.png) | Enable features, select a network adapter, choose English, Vietnamese or the Windows language, and start LoadOwl at sign-in. |
| [Displays](docs/settings-displays.png) | Choose which taskbars show the widget. Select a display to change its position, inset, spacing, skin, accent and threshold colors. Check the live preview or reset just that display. |
| [Metrics](docs/settings-metrics.png) | Pick readings and thresholds for each display. Keep at least one reading visible. |
| [Sensors](docs/settings-sensors.png) | Choose the power and temperature readings shared by all taskbars, switch units and manage Windows readers and optional CPU providers. |

![Displays and appearance with a live preview and sample sensor values](docs/settings-displays.png)

Most changes take effect immediately. On **Metrics**, enter both limits with the warning below the critical level. Choose **Save thresholds** or press **Enter** before changing tabs or displays. Clear both boxes to turn off highlighting for a reading. **Restore thresholds** resets all six pairs for that display and keeps your metric selection. Power and temperature highlighting starts off. These thresholds only affect taskbar colors and underlines.

### Feature defaults

| Feature | Default | What you can do |
| --- | --- | --- |
| Processor utility | Off | CPU busy time is the default. Enable processor utility for a speed-adjusted reading on the bar and in the CPU graphs. |
| Power | On | See battery status and available power meters in watts. Click the bar to identify the source. |
| Temperature | On | See GPU temperature or a reported thermal zone. Switch from °C to °F in Sensors. |
| [CPU providers](docs/settings-cpu.png) | Off | Read CPU package power and supported package or die temperatures from an existing local provider. |
| [Network speeds](docs/settings-network.png) | Off | Show download ↓ and upload ↑ for one adapter. Choose Automatic or pin a specific adapter. |
| App ranking | Off | Rank executable names by CPU, working set, reads, writes or GPU. Select a column to sort. |
| Process inspection | Off | Search individual processes by name or PID. With app ranking enabled, double-click an app to see its instances. |
| Service inspection | Off | Find running and stopped services, filter by state and check startup type and shared hosts. Enable process inspection to follow links in both directions. |

### Show network speeds

Open **Settings and activity → General**, enable **Network speeds**, then choose **Automatic** or a specific **Network adapter**. All displays share one reading. Under **Metrics** or the **Show on taskbar** shortcut, choose download and upload separately for each display.

- **Automatic** follows one routed adapter. A VPN and its underlying Wi-Fi or Ethernet connection can carry the same bytes, so LoadOwl never adds them together. Pin an adapter to track a particular connection, including a split-tunnel VPN or a local network without a default route.
- Rates measure all traffic on that adapter in decimal bytes per second. **0 B/s** means idle. A dash means the adapter is unavailable or the sampler needs a fresh pair of readings. A disconnected manual choice stays selected.
- Click the bar to see the adapter and both rates even when taskbar space is limited. Turn off **Network speeds** to stop sampling. Hiding individual arrows only changes the display.

### Read the sensor panel

In **Sensors**, each selector lists the original channels from the enabled providers. **Automatic** chooses a reading for you. The checkboxes control the Windows battery, energy meters, WDDM GPU temperature and ACPI thermal zones independently. Turning off a provider stops its reader. Hiding a metric under **Metrics** only changes that taskbar.

Click the bar to see **Power** and **Temperature**. A small square marks the sources used on the taskbar. In automatic mode, **PWR** prefers battery draw while discharging, then an enabled CPU package source, then a Windows component meter. **TEMP** prefers a supported CPU reading, then the main GPU, then the hottest reported thermal zone. An unavailable CPU package sensor shows a dash. A thermal zone can cover several devices.

Choose **More sensors** or press **Enter** in the popup to see the original sensor names, sources, sample ages and values. Click a row or use the arrow keys and **Enter** to pin it across all displays. **Page Up** and **Page Down** move between pages. Choose **Automatic** for that category to reset it. **Esc** returns to the summary, then closes the popup. A missing pinned source stays selected and displays a dash.

On hardware that reports identical APU and Socket Power, the summary combines them after five consecutive matches with changing power. Both remain in **More sensors** and separate again on the first difference. Component readings can overlap. Adding them can overstate consumption. Existing display layouts are preserved. On narrow bars, check the detail panel for sensor values.

### Optional CPU readings

Open **Settings and activity → Sensors**. Both checkboxes below are off on fresh installs and upgrades. LoadOwl never starts another monitor, requests elevation or installs drivers.

- **LibreHardwareMonitor · WMI** reads CPU channels published by a running [LibreHardwareMonitor](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor) instance with local WMI support.
- **HWiNFO · shared memory** reads an existing local HWiNFO sensor session. Enable **Shared Memory Support** in HWiNFO if your [edition and license](https://www.hwinfo.com/licenses/) allow it. Sharing can expire.

The status below each switch shows available values or explains when data is missing. With both enabled, Automatic tries LibreHardwareMonitor first for each reading. Select a specific sensor to override it. A missing automatic source falls back to the next available reading. Turning off Power or Temperature in General also applies to these readers.

Windows energy meters can provide CPU package watts without either add-on. Look for **CPU package #0 · RAPL** in the popup and the original meter such as `RAPL_Package0_PKG` under **More sensors**. The taskbar shows tenths of a watt below 10 W and displays `<0.1W` for smaller positive readings. CPU Power, package power and battery draw measure different scopes. Keep them separate.

Activity is live and local. Leaving the activity tabs or closing the window discards the inspection data. Windows can restrict access to some counters. A dash means a value is pending or unavailable. Process read and write rates include non-disk I/O. Physical disk totals appear separately when available. See the [inspection checks](docs/PHASE-2.md) and [sensor verification](docs/BESZEL-REVIEW.md#local-verification-of-checkpoint-b).

## Performance baseline

These Phase 0 measurements come from one Windows 11 laptop with three displays attached and one active taskbar overlay.

| Metric | Measured | Target |
| --- | ---: | ---: |
| Average CPU | 0.0091% | <1% |
| Peak private memory | 7.99 MiB | <40 MiB |
| Popup opening p95 | 8.37 ms | <200 ms |
| Executable size | 235.5 KiB | — |

CPU and memory were measured over 15 minutes with the popup closed. The popup time is the 95th percentile across 30 opens through the first synchronous paint. See the [Phase 0 test record](docs/PHASE-0.md#first-performance-baseline) for hardware, build versions and reproduction steps.

## What's coming

The goal is to answer questions like *“What made the fans spin up during my call?”* even after the spike has passed.

| Planned milestone | What you'll be able to do |
| --- | --- |
| Battery impact and sensor coverage | Compare apps by estimated energy impact when evidence is available and expand hardware support. |
| Local history | Revisit a slowdown, inspect the processes active at that time, and pause or delete saved history. |
| Local MCP | Let a trusted local agent query live and historical readings through an optional read-only interface. |
| Guided fixes | Review likely causes and open the relevant Windows controls. Reversible tuning actions are planned after 1.0. |

See the [delivery plan](docs/PLAN.md) for release scope and the [phased PRD](docs/PRD.md) for acceptance tests. Upcoming features will be optional and off by default. Persistent history and MCP are **not available yet**.

## Build from source

Use Windows 11 x64 with stable Rust for MSVC, Visual Studio C++ Build Tools and a Windows SDK. In PowerShell, run

```powershell
git clone https://github.com/loadowl/loadowl.git
Set-Location loadowl
cargo test --locked
cargo build --release --locked
.\target\release\loadowl.exe
```

Click the bar to open the panel. Press **Esc** or click elsewhere to close it. Right-click the bar for settings or **Exit**. Exit before replacing the executable. If you enable **Start with Windows**, keep the executable in a permanent location.

### Show LoadOwl on multiple monitors

Open **Settings and activity → Displays**. Use **Show on** to select **Primary only** (the default), **All taskbars** or **Custom selection**. Select a monitor and toggle **Show on this display** to include or exclude it. Keep at least one selected. If all selected monitors disconnect, LoadOwl temporarily uses the first available taskbar.

You can also right-click a bar for these shortcuts. For example, keep CPU and RAM on your laptop and GPU and VRAM on an external display.

| Menu | What you can change |
| --- | --- |
| Show on taskbar | Toggle individual metrics for this display. |
| Position | Choose the notification area or the left edge, then move inward by 0, 16, 32 or 64 pixels at 100% scale. The left edge requires centered taskbar icons. |
| Appearance | Choose a skin, compact or comfortable spacing, accent and threshold colors. Windows contrast themes take priority. |
| Reset this display | Restore the default layout and appearance without changing other monitors or which displays are selected. |

Upgrading preserves saved choices. To use the new palette on an existing display, select **Appearance → Skin → Midnight Navy** and **Appearance → Accent → Skin default**. This keeps your layout and metrics.

Highlight an option to preview the bar. Choose it to save, or press **Esc** to cancel. Click a bar to open details in the same skin. **Ctrl+Alt+Shift+L** opens the native menu on the display under the pointer when the shortcut is available. Use the arrow keys and **Enter** to make a selection.

If a monitor has no Windows taskbar, enable **Show my taskbar on all displays** under **Settings → Personalization → Taskbar → Taskbar behaviors**.

The app stores preferences separately from Taskbar Monitor. Both overlays can occupy the same spot, so use one at a time. See [development notes](docs/DEVELOPMENT.md) for local setup and upstream synchronization.

## Credit and license

LoadOwl is based on **[Taskbar Monitor by Lâm Kiều (@kieusonlam)](https://github.com/kieusonlam/taskbar-monitor)**. The original project provided the Win32 taskbar overlay, performance counters, GDI charts, popup and localization. We retained its [Git history](https://github.com/kieusonlam/taskbar-monitor/commit/e540ca1503c6f8cf6d845a14ad8360880537eb18) and original copyright notice.

LoadOwl is open source under the [MIT License](LICENSE). Please report LoadOwl issues [here](https://github.com/loadowl/loadowl/issues) without including private system data.
