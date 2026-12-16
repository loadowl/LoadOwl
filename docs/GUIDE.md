<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../assets/brand/wordmark-on-dark.svg">
  <img alt="LoadOwl" width="184" src="../assets/brand/wordmark-on-light.svg">
</picture>

**Your PC's vitals, right on the taskbar.**

# User guide

[Overview](../README.md) · [Hardware compatibility](HARDWARE.md) · [Privacy](../PRIVACY.md)

Start the [portable build](../README.md#build-from-source). Look beside the notification area on the primary taskbar. New profiles use Midnight Navy. Screenshots here show the Windows UI with sample readings and fictional apps. Your sensors and available space will differ.

<img src="taskbar.png" width="466" alt="Default taskbar with CPU, GPU, RAM, power and temperature">

**Click** to see the recent CPU, RAM and GPU graphs. Choose **Settings** to customize the display or **Exit LoadOwl** to close every overlay. Use **Tab** or **Shift+Tab** to focus an action, then **Enter** or **Space** to activate it. Press **Esc** or click elsewhere to close just the panel. **Right-click** to open the dashboard or Settings, change the readings and appearance on this display, or exit.

<img src="menu.png" width="185" alt="View dashboard, Settings, Show on taskbar, Appearance and Exit">

## Read the dashboard

Turn on **Settings → General → Disk space (C:)** to replace the System section below RAM with a capacity widget. This option starts off. The bar and percentage show the fraction used. The two rows show used, total and available space in GiB for your Windows account. LoadOwl checks on opening and every ten seconds while the dashboard is in view. If C: is missing, inaccessible or not a fixed drive, the widget shows a dash. It never substitutes another drive.

With disk space enabled, **System & hardware** groups process count and uptime with battery status, selected power and the temperature table. With both sensor categories turned off, **System** still shows process count and uptime.

## Choose what runs

Open **Settings → General**. The default readings use Windows counters and drivers already available on your PC. Select English, Vietnamese or the Windows language. If the Windows language is unsupported, LoadOwl uses English.

![General with power and temperature on and optional collection off](settings-general.png)

Turn on **App ranking** to show the Apps tab. LoadOwl samples apps only while that tab is open. Leaving Apps discards the results. **Start with Windows** is optional.

Expand [General → Advanced](settings-advanced.png) for two CPU options. **Processor utility** accounts for CPU speed. Leave it off for busy time, the fraction of the interval the processors spent working. **CPU core bars** adds one dashboard bar per logical processor. Both options start off.

## Show LoadOwl on multiple monitors

Open **Settings → Taskbar**. Use **Show on** to select **Primary only** (the default), **All taskbars** or **Custom selection**. Select a monitor and toggle **Show on this display** to include or exclude it. Keep at least one selected. If all selected monitors disconnect, LoadOwl temporarily uses the first available taskbar.

Choose your display in **Taskbar** to customize it. You can also right-click its bar to change readings and appearance. Position and reset are in Settings.

| Control | What you can change |
| --- | --- |
| Show on taskbar | Toggle individual metrics for this display. |
| Position | Choose the notification area or the left edge, then move inward by 0, 16, 32 or 64 pixels at 100% scale. The left edge requires centered taskbar icons. |
| Appearance | Choose a skin, compact or comfortable spacing, accent and threshold colors. Windows contrast themes take priority. |
| Reset this display | Restore the default layout and appearance without changing other monitors or which displays are selected. |

Upgrading preserves saved choices. To use the new palette on an existing display, select **Appearance → Skin → Midnight Navy** and **Appearance → Accent → Skin default**. This keeps your layout and metrics.

Highlight an option to preview the bar. Choose it to save, or press **Esc** to cancel. Click a bar to open details in the same skin. **Ctrl+Alt+Shift+L** opens the native menu on the display under the pointer when the shortcut is available. Use the arrow keys and **Enter** to make a selection.

If a monitor has no Windows taskbar, enable **Show my taskbar on all displays** under **Settings → Personalization → Taskbar → Taskbar behaviors**.

![Display controls with the Midnight Navy preview and right-edge placement](settings-displays.png)

For example, choose **All taskbars**, set the first screen to Light and the second to Dark, then change the metrics and spacing independently. These two bars share one sampler.

| First screen · Light | Second screen · Dark |
| --- | --- |
| <img src="light.png" width="160" alt="Compact CPU and RAM bar"> | <img src="dark.png" width="171" alt="Compact GPU and VRAM bar"> |

If a selected screen disappears, LoadOwl keeps the saved choice. Connecting through another port or driver can change the Windows display identity. Reselect the screen if it appears as a new display.

## Set warning levels

![Default metrics and percentage thresholds on the primary display](settings-metrics.png)

Most changes take effect immediately. Expand **Taskbar → Advanced thresholds**. For each reading, enter both limits with the warning below the critical level. Choose **Save thresholds** or press **Enter** before changing tabs or displays. Clear both boxes to turn off highlighting for a reading. **Restore thresholds** resets all six pairs for that display and keeps your metric selection. Power and temperature highlighting starts off. The dashboard also uses the display’s CPU and temperature thresholds. Changing these limits affects highlighting only.

## Show network speeds

Open **Settings → General**, enable **Network speeds** to reveal the adapter picker, then choose **Automatic** or a specific **Network adapter**. All displays share one reading. Under **Taskbar** or the **Show on taskbar** shortcut, choose download and upload separately for each display.

- **Automatic** follows one routed adapter. A VPN and its underlying Wi-Fi or Ethernet connection can carry the same bytes, so LoadOwl never adds them together. Pin an adapter to track a particular connection, including a split-tunnel VPN or a local network without a default route.
- Rates measure all traffic on that adapter in decimal bytes per second. **0 B/s** means idle. A dash means the adapter is unavailable or the sampler needs a fresh pair of readings. A disconnected manual choice stays selected.
- Click the bar to see the adapter and both rates even when taskbar space is limited. Turn off **Network speeds** to stop sampling. Hiding individual arrows only changes the display.

<img src="speeds.png" width="578" alt="Taskbar with separate fixed-width download and upload rates">

[Adapter picker](settings-network.png) · [Per-display download and upload controls](settings-network-metrics.png)

## Read the sensor panel

In **Sensors**, each selector lists the original channels from the enabled providers. **Automatic** chooses a reading for you. The checkboxes control the Windows battery, energy meters, WDDM GPU temperature and ACPI thermal zones independently. Turning off a provider stops its reader. Hiding a metric under **Taskbar** only changes that taskbar.

The dashboard shows battery status, the selected power reading and separate CPU and GPU temperatures when enabled. Choosing a taskbar source leaves the dashboard temperature table in place. A selected ACPI zone appears separately unless it already supplies the CPU row.

| Temperature | Meaning |
| --- | --- |
| Current | Latest fresh reading. A dash means missing, unavailable or expired. |
| Peak | Highest observed sample for that source since launch. Sampling runs about every three seconds and can miss brief spikes. Changing GPU adapters resets the GPU peak. |
| Rated max | A published limit for the exact CPU model or the maximum reported by the graphics driver. A dash means no verified limit. |

**CPU · THRM** identifies a CPU-related firmware zone on [verified hardware](HARDWARE.md#dashboard-temperatures). The CPU limit applies to the processor junction. A firmware zone can lag or differ from junction temperature.

CPU load uses the display’s warning and critical colors, starting at 60% and 85% by default. With no custom temperature limits, **Current** and **Peak** are highlighted at 80% and 90% of the rated maximum in Celsius. Where the rating is unknown, the visual thresholds are 80°C and 90°C. These are display preferences only. **Taskbar → Advanced thresholds** overrides them for the selected display. Switching to Fahrenheit preserves the same limits.

| Taskbar label | Reading |
| --- | --- |
| BAT | Battery discharge in watts. Automatic power prefers this while discharging. |
| APU, SKT, PKG | APU, socket or CPU package power. Automatic power falls back to an available energy meter. |
| CPU, GPU, CORE, SYS | CPU, graphics, individual core or system power in watts. |
| GPU°, ZONE | GPU temperature or a thermal zone. Automatic temperature prefers the GPU, then the hottest available zone. A zone may cover several devices. |
| PWR, TEMP | Generic labels when the source has no short name or no reading is available. |

Choose **More sensors** or press **Enter** in the popup to see GPU Copy and Compute activity, original sensor names, sources and values. A dot marks the source in use when selection is automatic. Click a row or use the arrow keys and **Enter** to pin it across all displays. **Page Up** and **Page Down** move between pages. Choose **Automatic** for that category to reset it. **Esc** returns to the summary, then closes the popup. A missing pinned source stays selected and displays a dash.

APU and socket meters remain separate in **More sensors**. If you pin Socket Power and the raw readings match for five consecutive samples with changing power, its dashboard label includes APU until they diverge. Component readings can overlap. Adding them can overstate consumption.

<img src="inventory.png" width="664" alt="First sensor page showing sources and watts for separate APU and socket meters">

[Default sensor settings](settings-sensors.png) · [Supported hardware and limitations](HARDWARE.md)

Windows energy meters can provide CPU package watts on supported devices. Select a meter such as `RAPL_Package0_PKG` under **More sensors** to show **CPU package #0 · RAPL** on the dashboard. The taskbar shows tenths of a watt below 10 W and displays `<0.1W` for smaller positive readings. CPU Power, package power and battery draw measure different scopes. Keep them separate.

## Investigate a CPU spike

Suppose the taskbar shows **43% CPU** while you export a document. The one-minute chart can show when the increase began. To see which apps are busy, inspect them while the load is still present.

1. Turn on **App ranking** under General. Open **Apps** and wait for two samples. Click the **CPU** column to put the busiest apps first.
2. In this example, **PaperMill.exe** accounts for **25.6%** across three processes. The app name groups matching executable names, even if the programs came from different folders.

![CPU ranking with PaperMill.exe at the top with three processes](apps.png)

3. Search for **PaperMill** and watch the CPU column as the export finishes. A drop helps connect the workload to the spike. Clear the search to compare apps again.

**Partial** means some counters were inaccessible. Reads and writes include non-disk I/O. The physical disk figures at the bottom cover the entire system. A high rank is a lead for investigation. It cannot establish which app consumed the most battery. [How the counters work](PHASE-2.md#what-the-readings-mean)

## Upgrade, roll back or remove

- **Upgrade.** Keep the old executable in a separate folder. Choose **Exit** before replacing the current copy. Put the new file in the same permanent location if you use **Start with Windows**. Run it once and check your displays and sources.
- **Roll back.** Exit the new copy. Restore the previous executable if you have one. Keep your preferences and check any options the older build does not recognize. A first-time installation can simply be removed.
- **Remove.** Clear **Start with Windows**, choose **Exit** and delete the portable files. Preferences remain in your account until you remove them. See the [registry locations and reset instructions](../PRIVACY.md). LoadOwl does not own the original Taskbar Monitor settings.

Use one overlay at a time to avoid covering the same taskbar area. To report a problem, include the Windows build, display scale, selected options and steps to reproduce. Omit real process names, usernames, serial numbers and full desktop screenshots.
