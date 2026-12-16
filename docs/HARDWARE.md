<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../assets/brand/wordmark-on-dark.svg">
  <img alt="LoadOwl" width="184" src="../assets/brand/wordmark-on-light.svg">
</picture>

**Your PC's vitals, right on the taskbar.**

# Hardware compatibility

[User guide](GUIDE.md) · [Verification](VERIFICATION.md) · [Report an issue](https://github.com/loadowl/loadowl/issues)

The portable build targets **Windows 11 x64**. LoadOwl runs as a standard user. Available counters depend on the device, Windows configuration, firmware and drivers. A dash means a reading is pending or unavailable. Coverage is limited to the configurations below.

## Physical hardware

Tested on **16 December 2026** on an **ASUS ProArt PX13 HN7306EAC**, Windows 11 Home Single Language build 26300, Standard power plan, on AC. The tests below ran without elevation. Some evidence comes from earlier checkpoints on this same laptop.

| Device or feature | Source | Observed | Limits |
| --- | --- | --- | --- |
| AMD Ryzen AI MAX+ 395, 32 logical processors | Windows PDH processor counters | Busy time, optional utility, logical processor activity and frequency | Utility and busy time use different definitions. A refresh in another app can cover a different interval. |
| System memory | Windows memory and performance APIs | Physical memory usage, available RAM and commit | Committed memory and physical RAM measure different quantities. |
| AMD Radeon 8060S, driver 32.0.32015.7029 | DXGI, Windows GPU engine counters and WDDM | Engine activity, dedicated and shared memory, GPU temperature | The taskbar uses the adapter with the most dedicated video memory. Engine percentages are not additive. |
| Ryzen package, APU, CPU and GPU power | Windows Energy Meter | Package watts under `RAPL_Package0_PKG`, component meters and per-core channels | An individual core is only part of the CPU. Some meters overlap. [Package comparison](BESZEL-REVIEW.md#f--optional-hardware-providers) |
| CPU temperature and thermal zones | Firmware interfaces and Windows thermal counters | THRM, THZ0 and TZ01 were available. No verified native CPU die reading. | The manufacturer query yielded no usable CPU value for this account. Do not treat the hottest zone as the CPU. |
| Built-in battery | Windows battery state | Battery level and AC status | A live unplugged discharge test is pending. No app-level battery estimate is available. |
| MediaTek Wi-Fi 7 MT7925 | Windows IP Helper tables and a second per-interface counter read | Automatic route and receive/transmit counters | The rate covers traffic on one adapter. It does not measure the speed of the internet connection. |
| Explorer taskbar | Windows display and taskbar APIs | Current session exposed one 1920 × 1080 work surface at 100% scaling. Both bar densities fit. [Earlier physical checks](PHASE-1.md) found three taskbars at 125%, 125% and 225%. | A crowded or fullscreen display can hide the widget. The current run did not reproduce physical docking. |

## Optional sources and simulated cases

All entries below were checked on **16 December 2026** using the same user privileges. Neither external publisher was running. The sample [sensor panel](settings-cpu.png) illustrates the interface and is not evidence of a physical temperature measurement.

| Input | Verified | Still needs a live test |
| --- | --- | --- |
| LibreHardwareMonitor, local WMI | Local WMI query, in-memory sensor object, CPU path and type filtering, unavailable provider and saved choice | A running publisher reporting real package and Tctl/Tdie readings at baseline and under load. WMI access and driver requirements depend on the publisher. |
| HWiNFO shared memory | Two synthetic SM2 layouts, units, stale or malformed data, publisher mapping closure and reopening | A compatible local HWiNFO session with sharing enabled. Sharing can expire under the [provider's license](https://www.hwinfo.com/licenses/). |
| Ethernet and VPN | Route costs, paired VPN routes, manual pin, disconnect, counter rollback and resume in tests | Physical Ethernet, VPN handover and a real sleep cycle. |
| Display changes | Simulated disconnect, reconnect, primary switch, DPI and contrast checks | Physical cable changes, primary switch and OS contrast theme changes on a dedicated test setup. |

Automatic temperature selection tries a supported CPU sensor first, then GPU temperature, then a labeled zone. Battery discharge has priority for automatic power. A pinned source stays selected when unavailable. See [the sensor guide](GUIDE.md#read-the-sensor-panel).

## Help expand coverage

Intel systems, discrete NVIDIA cards, additional AMD designs, a second physical desktop and machines without a battery still need independent coverage. Windows on ARM and 32-bit Windows are outside this build target.

For a useful report include the LoadOwl revision, Windows build, device model, display scale, source label, provider version if relevant, privilege level, AC or battery state and the expected and observed behavior. Compare the same channel over matching intervals. Leave out serial numbers, addresses, account names and unrelated process lists.
