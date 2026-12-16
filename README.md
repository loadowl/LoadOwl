# LoadOwl

**See what your Windows 11 machine is doing without opening Task Manager.**

LoadOwl shows CPU, GPU, memory, power and temperature on the taskbar. Click the numbers to see the last minute of activity. Right-click to choose what stays visible. The app runs locally without an account, telemetry or automatic update checks.

**Development build · Windows 11 x64 · Rust · [MIT](LICENSE)**

[Build from source](#build-from-source) · [Roadmap](docs/PLAN.md) · [Product requirements](docs/PRD.md) · [Privacy](PRIVACY.md)

![Taskbar overlay showing resource usage](docs/taskbar.png)

## What works today

- Show CPU, GPU, VRAM, RAM, power and temperature on the primary taskbar, every taskbar or a selection of displays. All bars share one sampler.
- A detail panel with per-thread CPU load, clock speed, memory, process counts, uptime and per-adapter GPU graphs.
- In-memory graphs for the last 60 samples. Elevated usage starts at 60% and high usage at 85%.
- Per-display metrics, position, spacing and colors. Follow the Windows taskbar theme or choose light, dark or high contrast.
- Optional app rankings, process details and read-only Windows service inspection.
- Fullscreen hiding, optional start at sign-in and English or Vietnamese menus.

![Detail panel with CPU, memory and GPU charts](docs/popup.png)

The screenshots show the interface inherited from [Taskbar Monitor](https://github.com/kieusonlam/taskbar-monitor). LoadOwl is an independent project in development. There is no LoadOwl installer or stable release yet.

## Settings and activity

Right-click the bar and choose **Settings and activity**. Changes apply across displays. Use **Show on taskbar** on each display to choose which readings appear there.

| Feature | Default | What you can do |
| --- | --- | --- |
| Power | On | See battery status and available power meters in watts. Click the bar to identify the source. |
| Temperature | On | See GPU temperature or a reported thermal zone. Switch from °C to °F in Settings. |
| App ranking | Off | Rank executable names by CPU, working set, reads, writes or GPU. Select a column to sort. |
| Process inspection | Off | Search individual processes by name or PID. With app ranking enabled, double-click an app to see its instances. |
| Service inspection | Off | Find running and stopped services, filter by state and check startup type and shared hosts. Enable process inspection to follow links in both directions. |

Power and temperature depend on the hardware and driver. **PWR** prioritizes battery draw when discharging, then a named power meter. **TEMP** prioritizes the main GPU, then the hottest reported thermal zone. Neither reading represents a guaranteed whole-machine measurement. Existing display layouts are preserved. On narrow bars, check the detail panel for sensor values.

Activity is live and local. Returning to Settings or closing the window discards the inspection data. Windows can restrict access to some counters. A dash means a value is pending or unavailable. Process read and write rates include non-disk I/O. Physical disk totals appear separately when available. See the [Phase 2 checks and limitations](docs/PHASE-2.md).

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

Right-click a bar and open **Displays**. Pick **Primary only** (the default), **All taskbars**, or toggle individual displays. Keep at least one selected. If all selected monitors disconnect, LoadOwl temporarily uses the first available taskbar.

Right-click the bar on the screen you want to customize. For example, keep CPU and RAM on your laptop and GPU and VRAM on an external display.

| Menu | What you can change |
| --- | --- |
| Show on taskbar | Toggle individual metrics for this display. |
| Position | Choose the notification area or the left edge, then move inward by 0, 16, 32 or 64 pixels at 100% scale. The left edge requires centered taskbar icons. |
| Appearance | Choose a skin, compact or comfortable spacing, accent and threshold colors. Windows contrast themes take priority. |
| Reset this display | Restore the default layout and appearance without changing other monitors or which displays are selected. |

Highlight an option to preview the bar. Choose it to save, or press **Esc** to cancel. Click a bar to open details in the same skin. **Ctrl+Alt+Shift+L** opens the native menu on the display under the pointer when the shortcut is available. Use the arrow keys and **Enter** to make a selection.

If a monitor has no Windows taskbar, enable **Show my taskbar on all displays** under **Settings → Personalization → Taskbar → Taskbar behaviors**.

The app stores preferences separately from Taskbar Monitor. Both overlays can occupy the same spot, so use one at a time. See [development notes](docs/DEVELOPMENT.md) for local setup and upstream synchronization.

## Credit and license

LoadOwl is based on **[Taskbar Monitor by Lâm Kiều (@kieusonlam)](https://github.com/kieusonlam/taskbar-monitor)**. The original project provided the Win32 taskbar overlay, performance counters, GDI charts, popup and localization. We retained its [Git history](https://github.com/kieusonlam/taskbar-monitor/commit/e540ca1503c6f8cf6d845a14ad8360880537eb18) and original copyright notice.

LoadOwl is open source under the [MIT License](LICENSE). Please report LoadOwl issues [here](https://github.com/loadowl/loadowl/issues) without including private system data.
