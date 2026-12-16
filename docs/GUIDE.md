<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../assets/brand/wordmark-on-dark.svg">
  <img alt="LoadOwl" width="184" src="../assets/brand/wordmark-on-light.svg">
</picture>

**Your PC's vitals, right on the taskbar.**

# User guide

[Overview](../README.md) · [Hardware compatibility](HARDWARE.md) · [Privacy](../PRIVACY.md)

Start the [portable build](../README.md#build-from-source). Look beside the notification area on the primary taskbar. New profiles use Midnight Navy. Screenshots here show the Windows UI with sample readings, fictional apps and demonstration IDs. Your sensors and available space will differ.

<img src="taskbar.png" width="466" alt="Default taskbar with CPU, GPU, RAM, power and temperature">

**Click** to see the recent CPU, RAM and GPU graphs. Press **Esc** or click elsewhere to close the panel. **Right-click** for display shortcuts, **Settings and activity** or **Exit**.

<img src="menu.png" width="334" alt="LoadOwl menu for the primary display with View details, Settings and activity, appearance and startup controls">

## Choose what runs

Open **Settings and activity → General**. The default readings use Windows counters and drivers already available on your PC. Select English, Vietnamese or the Windows language. If the Windows language is unsupported, LoadOwl uses English.

![General with power and temperature on and optional collection off](settings-general.png)

**Processor utility** accounts for CPU speed. Leave it off for busy time, the fraction of the interval the processors spent working. The two percentages can differ. **App ranking**, **Process inspection** and **Service inspection** each unlock one tab. These readers operate only while an activity tab is open. Close Settings or return to General to discard the activity view.

## Show LoadOwl on multiple monitors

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

![Display controls with the Midnight Navy preview and right-edge placement](settings-displays.png)

For example, choose **All taskbars**, set the first screen to Light and the second to Dark, then change the metrics and spacing independently. These two bars share one sampler.

| First screen · Light | Second screen · Dark |
| --- | --- |
| <img src="light.png" width="160" alt="Compact CPU and RAM bar"> | <img src="dark.png" width="171" alt="Compact GPU and VRAM bar"> |

If a selected screen disappears, LoadOwl keeps the saved choice. Connecting through another port or driver can change the Windows display identity. Reselect the screen if it appears as a new display.

## Set warning levels

![Default metrics and percentage thresholds on the primary display](settings-metrics.png)

Most changes take effect immediately. On **Metrics**, enter both limits with the warning below the critical level. Choose **Save thresholds** or press **Enter** before changing tabs or displays. Clear both boxes to turn off highlighting for a reading. **Restore thresholds** resets all six pairs for that display and keeps your metric selection. Power and temperature highlighting starts off. These thresholds only affect taskbar colors and underlines.

## Show network speeds

Open **Settings and activity → General**, enable **Network speeds**, then choose **Automatic** or a specific **Network adapter**. All displays share one reading. Under **Metrics** or the **Show on taskbar** shortcut, choose download and upload separately for each display.

- **Automatic** follows one routed adapter. A VPN and its underlying Wi-Fi or Ethernet connection can carry the same bytes, so LoadOwl never adds them together. Pin an adapter to track a particular connection, including a split-tunnel VPN or a local network without a default route.
- Rates measure all traffic on that adapter in decimal bytes per second. **0 B/s** means idle. A dash means the adapter is unavailable or the sampler needs a fresh pair of readings. A disconnected manual choice stays selected.
- Click the bar to see the adapter and both rates even when taskbar space is limited. Turn off **Network speeds** to stop sampling. Hiding individual arrows only changes the display.

<img src="speeds.png" width="578" alt="Taskbar with separate fixed-width download and upload rates">

[Adapter picker](settings-network.png) · [Per-display download and upload controls](settings-network-metrics.png)

## Read the sensor panel

In **Sensors**, each selector lists the original channels from the enabled providers. **Automatic** chooses a reading for you. The checkboxes control the Windows battery, energy meters, WDDM GPU temperature and ACPI thermal zones independently. Turning off a provider stops its reader. Hiding a metric under **Metrics** only changes that taskbar.

Click the bar to see **Power** and **Temperature**. A small square marks the sources used on the taskbar. In automatic mode, **PWR** prefers battery draw while discharging, then an enabled CPU package source, then a Windows component meter. **TEMP** prefers a supported CPU reading, then the main GPU, then the hottest reported thermal zone. An unavailable CPU package sensor shows a dash. A thermal zone can cover several devices.

Choose **More sensors** or press **Enter** in the popup to see the original sensor names, sources, sample ages and values. Click a row or use the arrow keys and **Enter** to pin it across all displays. **Page Up** and **Page Down** move between pages. Choose **Automatic** for that category to reset it. **Esc** returns to the summary, then closes the popup. A missing pinned source stays selected and displays a dash.

On hardware that reports identical APU and Socket Power, the summary combines them after five consecutive matches with changing power. Both remain in **More sensors** and separate again on the first difference. Component readings can overlap. Adding them can overstate consumption. Existing display layouts are preserved. On narrow bars, check the detail panel for sensor values.

<img src="inventory.png" width="664" alt="First sensor page showing source, age and watts for separate APU and socket meters">

[Default sensor settings](settings-sensors.png) · [Supported hardware and limitations](HARDWARE.md)

## Optional CPU readings

Open **Settings and activity → Sensors**. Both checkboxes below are off on fresh installs and upgrades. LoadOwl never starts another monitor, requests elevation or installs drivers.

- **LibreHardwareMonitor · WMI** reads CPU channels published by a running [LibreHardwareMonitor](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor) instance with local WMI support.
- **HWiNFO · shared memory** reads an existing local HWiNFO sensor session. Enable **Shared Memory Support** in HWiNFO if your [edition and license](https://www.hwinfo.com/licenses/) allow it. Sharing can expire.

The status below each switch shows available values or explains when data is missing. With both enabled, Automatic tries LibreHardwareMonitor first for each reading. Select a specific sensor to override it. A missing automatic source falls back to the next available reading. Turning off Power or Temperature in General also applies to these readers.

Windows energy meters can provide CPU package watts without either add-on. Look for **CPU package #0 · RAPL** in the popup and the original meter such as `RAPL_Package0_PKG` under **More sensors**. The taskbar shows tenths of a watt below 10 W and displays `<0.1W` for smaller positive readings. CPU Power, package power and battery draw measure different scopes. Keep them separate.

![Example of LibreHardwareMonitor selected with simulated CPU package watts and Tctl/Tdie temperature](settings-cpu.png)

If a provider is unavailable, check that it is already publishing locally. Try **Automatic** to return to available readings. A GPU or thermal-zone reading is labeled separately. Do not use it as a CPU temperature.

## Investigate a CPU spike

Suppose the taskbar shows **43% CPU** while you export a document. The one-minute chart can show when the increase began. To see which apps are busy, inspect them while the load is still present.

1. Turn on **App ranking** and **Process inspection** under General. Open **Apps** and wait for two samples. Click the **CPU** column to put the busiest apps first.
2. In this example, **PaperMill.exe** accounts for **25.6%** across three processes. The app name groups matching executable names, even if the programs came from different folders.

![CPU ranking with PaperMill.exe at the top with three processes](apps.png)

3. Double-click **PaperMill.exe**. PID **4216** accounts for **18.7%**, more than the other two combined. Wait for the export to finish and watch whether CPU usage falls. Click **Processes** again to clear the filter.

![Filtered process list with PaperMill PIDs 4216, 5984 and 6240](processes.png)

4. For a Windows host, also enable **Service inspection**. Double-click a running service to find its process, then double-click the process to see its services. **Media index** and **Project catalog** share PID **9504** below. The process reading covers them together. Counting it twice would overstate usage.

![Services with running and stopped examples and two services in one host](services.png)

**Partial** means some counters were inaccessible. Reads and writes include non-disk I/O. The physical disk figures at the bottom cover the entire system. A high rank is a lead for investigation. It cannot establish which app consumed the most battery. [How the counters work](PHASE-2.md#what-the-readings-mean)

## Upgrade, roll back or remove

- **Upgrade.** Keep the old executable in a separate folder. Choose **Exit** before replacing the current copy. Put the new file in the same permanent location if you use **Start with Windows**. Run it once and check your displays and sources.
- **Roll back.** Exit the new copy. Restore the previous executable if you have one. Keep your preferences and check any options the older build does not recognize. A first-time installation can simply be removed.
- **Remove.** Clear **Start with Windows**, choose **Exit** and delete the portable files. Preferences remain in your account until you remove them. See the [registry locations and reset instructions](../PRIVACY.md). LoadOwl does not own the original Taskbar Monitor settings.

Use one overlay at a time to avoid covering the same taskbar area. To report a problem, include the Windows build, display scale, selected options and steps to reproduce. Omit real process names, usernames, serial numbers and full desktop screenshots.
