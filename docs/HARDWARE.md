<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../assets/brand/wordmark-on-dark.svg">
  <img alt="LoadOwl" width="184" src="../assets/brand/wordmark-on-light.svg">
</picture>

**Your PC's vitals, right on the taskbar.**

# Hardware compatibility

[User guide](GUIDE.md) · [Verification](VERIFICATION.md) · [Report an issue](https://github.com/loadowl/LoadOwl/issues)

The [latest installer](https://github.com/loadowl/LoadOwl/releases/latest/download/LoadOwl-Setup.exe) and [portable ZIP](https://github.com/loadowl/LoadOwl/releases/latest/download/LoadOwl-Portable-x64.zip) target **Windows 11 x64**. LoadOwl runs as a standard user. Available counters depend on the device, Windows configuration, firmware and drivers. An ellipsis marks a CPU or GPU counter warming up. A dash indicates an unavailable reading. A measured 0% means idle. Coverage is limited to the configurations below.

## Physical hardware

Tested on **16 December 2026** on an **ASUS ProArt PX13 HN7306EAC**, Windows 11 Home Single Language build 26300, Standard power plan, on AC. The tests below ran without elevation. Some evidence comes from earlier checkpoints on this same laptop.

| Device or feature | Source | Observed | Limits |
| --- | --- | --- | --- |
| AMD Ryzen AI MAX+ 395, 32 logical processors | Windows PDH processor counters | Busy time, optional utility, logical processor activity and frequency | Utility and busy time use different definitions. A refresh in another app can cover a different interval. |
| System memory | Windows memory and performance APIs | Physical memory usage and available RAM | The dashboard shows physical memory in use and available. |
| AMD Radeon 8060S, driver 32.0.32015.7029 | DXGI, Windows GPU engine counters and WDDM | Engine activity, dedicated and shared memory, GPU temperature | The taskbar uses the adapter with the most dedicated video memory. Engine percentages are not additive. |
| Ryzen package, APU, CPU and GPU power | Windows Energy Meter | Package watts under `RAPL_Package0_PKG`, component meters and per-core channels | An individual core is only part of the CPU. Some meters overlap. [Package comparison](BESZEL-REVIEW.md#f--package-power) |
| CPU temperature and thermal zones | Firmware interfaces and Windows thermal counters | THRM, THZ0 and TZ01 were available. No verified native CPU die reading. | The manufacturer query yielded no usable CPU value for this account. Do not treat the hottest zone as the CPU. |
| Built-in battery | Windows battery state | Battery level, AC/charge state, discharge rate, recent-session average and estimated time left; relative app activity when Spike recorder is enabled | A live unplugged discharge test is pending. Relative app activity is a CPU/GPU proxy, not measured per-app watts. |
| MediaTek Wi-Fi 7 MT7925 | Windows IP Helper tables and a second per-interface counter read | Automatic route and receive/transmit counters | The rate covers traffic on one adapter. It does not measure the speed of the internet connection. |
| Explorer taskbar | Windows display and taskbar APIs | Current session exposed one 1920 × 1080 work surface at 100% scaling. Both bar densities fit. [Earlier physical checks](PHASE-1.md) found three taskbars at 125%, 125% and 225%. | A crowded or fullscreen display can hide the widget. The current run did not reproduce physical docking. |

## Beta 2 coverage

The [beta 2 checks](VERIFICATION.md#beta-2) exercise live Windows counters and in-memory layout on connected monitors. The [screenshots](GUIDE.md) use sample readings. They illustrate the controls and supported sensor types. See the dated tests above for physical observations.

| What you see | How to interpret it |
| --- | --- |
| **No verified sensor** | The firmware mapping is unknown. A rated CPU limit can still be available. |
| **—** for a pinned meter or adapter | LoadOwl keeps the selection through a disconnect. Choose Automatic to use another available source. |
| **Auto-fit** | The widget used less space than requested. Saved readings return as space becomes available. |
| New monitor setup | A different dock, port or driver may change the identity Windows reports. A new group defaults to all available taskbars. |

[Sensor sources and units](GUIDE.md#read-the-sensor-panel) · [Vertical live preview](settings-side.png) · [Adapter selection](GUIDE.md#show-network-speeds)

## Taskbar orientation

On 17 December 2026 the live Windows taskbar was checked at the left and bottom of a 1920 × 1080 screen at 100% scaling. Windows UI Automation exposed the actual button positions on the left. The older task-list window reported a shorter span than the visible icons. The side widget uses the button positions to find room and leaves both borders clear.

The [layout checks](VERIFICATION.md#responsive-taskbars) use simulated right and left taskbars and synthetic size changes. Widths in the [comparison](GUIDE.md#vertical-taskbars) are logical pixels. Windows controls which taskbar positions and sizes are available. A hidden, crowded or inaccessible taskbar may have no usable gap.

## Simulated cases

These checks used the same account on 16 December 2026.

| Input | Verified | Still needs a live test |
| --- | --- | --- |
| Ethernet and VPN | Route costs, paired VPN routes, manual pin, disconnect, counter rollback and resume in tests | Physical Ethernet, VPN handover and a real sleep cycle. |
| Display changes | Simulated disconnect, reconnect, primary switch, DPI and contrast checks | Physical cable changes, primary switch and OS contrast theme changes on a dedicated test setup. |

Automatic temperature selection tries GPU temperature first, then a labeled zone. Battery discharge has priority for automatic power. A pinned source stays selected when unavailable. See [the sensor guide](GUIDE.md#read-the-sensor-panel).

## Dashboard temperatures

On 17 December 2026 we checked the ASUS ProArt PX13 HN7306EAC with BIOS HN7306EAC.310. The firmware’s ACPI table links the THRM zone’s `_TMP` method to `RTMP`, which reads the embedded controller’s `ECPU` field. The zone also lists the processors under `_PSL`. LoadOwl identifies this board and firmware version and uses the Windows thermal-zone counter for **CPU · THRM**. It does not read the embedded controller directly or treat the hottest zone on other machines as CPU temperature.

The dashboard shows **No verified sensor** on PCs without a confirmed CPU mapping. A known CPU rating can still appear in **Rated max**.

The **Current** and **Peak** numbers for **CPU · THRM** reflect the firmware zone. AMD lists a [100°C maximum operating junction temperature for the Ryzen AI Max+ 395](https://www.amd.com/en/support/downloads/drivers.html/processors/ryzen/ryzen-ai-max-series/amd-ryzen-ai-max-plus-395.html). The two measurements may differ. Other CPU models show a dash until their ratings are verified.

The GPU row uses WDDM for the main adapter. LoadOwl reads [TemperatureMax from the adapter capabilities](https://learn.microsoft.com/en-us/windows-hardware/drivers/ddi/d3dkmthk/ns-d3dkmthk-_d3dkmt_adapter_perfdatacaps) once when the GPU reader starts. The tested Radeon 8060S returned zero, so its rated maximum stays blank (—). The CPU rating is never substituted.

## Help expand coverage

Intel systems, discrete NVIDIA cards, additional AMD designs, a second physical desktop and machines without a battery still need independent coverage. Windows on ARM and 32-bit Windows are outside this build target.

For a useful report include the LoadOwl revision, Windows build, device model, display scale, source label, provider version if relevant, privilege level, AC or battery state and the expected and observed behavior. Compare the same channel over matching intervals. Leave out serial numbers, addresses, account names and unrelated process lists.
