<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../assets/brand/wordmark-on-dark.svg">
  <img alt="LoadOwl" width="184" src="../assets/brand/wordmark-on-light.svg">
</picture>

**Your PC's vitals, right on the taskbar.**

# LoadOwl · Beszel agent review

**Reviewed 16 December 2026 · Updated 17 December 2026**

The A–G checkpoints below record the sampling and UI decisions that led to the portable preview. LoadOwl implements the selected approaches in Rust using Windows APIs. It runs independently of the Beszel agent. The later [beta 2 review](VERIFICATION.md#beta-2) covers reliability, performance and interface changes. See the [roadmap](PLAN.md) for current work.

## Findings from the Windows code

Reviewed [Beszel 530ce5c](https://github.com/henrygd/beszel/tree/530ce5c0c5817527c887d6a8d20f2a1d290c6f82/agent) against [LoadOwl fb5d18f](https://github.com/loadowl/LoadOwl/tree/fb5d18f/src). This was a source review with local Windows counter checks. No Beszel agent or third-party driver was installed.

| Area | Beszel implementation | LoadOwl decision |
| --- | --- | --- |
| CPU | [Host and per-core samples](https://github.com/henrygd/beszel/blob/530ce5c0c5817527c887d6a8d20f2a1d290c6f82/agent/cpu.go#L57-L156) use successive CPU times. [gopsutil on Windows](https://github.com/shirou/gopsutil/blob/v4.26.11/cpu/cpu_windows.go#L106-L177) accounts for idle time inside kernel time. | Offer busy time as the default on fresh installs for consistency with app CPU shares. Retain the current processor utility option. Handle missing samples and resets without inventing a 0% reading. |
| Apps and services | The agent reports [host statistics](https://github.com/henrygd/beszel/blob/530ce5c0c5817527c887d6a8d20f2a1d290c6f82/internal/entities/system/system.go) and [container CPU](https://github.com/henrygd/beszel/blob/530ce5c0c5817527c887d6a8d20f2a1d290c6f82/agent/docker.go#L609-L645). I found no comparable Windows desktop process ranking or service-to-process view in this revision. | Keep [LoadOwl’s Windows implementation](../src/apps.rs) with creation-time checks, PID reuse protection and partial access. Keep app ranking opt-in. |
| Default temperatures | [Windows sensor selection](https://github.com/henrygd/beszel/blob/530ce5c0c5817527c887d6a8d20f2a1d290c6f82/agent/sensors_windows.go#L305-L337) defaults to [gopsutil’s ACPI WMI query](https://github.com/shirou/gopsutil/blob/v4.26.11/sensors/sensors_windows.go). These are firmware zones. | Keep WDDM for GPU temperature and native performance counters for ACPI zones. Never infer CPU die temperature from zone names or the highest temperature. |
| Detailed temperatures | A [C# helper](https://github.com/henrygd/beszel/blob/530ce5c0c5817527c887d6a8d20f2a1d290c6f82/agent/lhm/beszel_lhm.cs#L49-L106) filters out limits, warnings and distance-to-limit values. It uses [LibreHardwareMonitorLib](https://github.com/henrygd/beszel/blob/530ce5c0c5817527c887d6a8d20f2a1d290c6f82/agent/lhm/beszel_lhm.csproj). [Beszel’s guide](https://www.beszel.dev/guide/environment-variables#lhm) describes the optional PawnIO dependency and possible elevation. | A Rust translation of the Go wrapper alone cannot provide CPU package temperature. LoadOwl uses native Windows readings only. |
| Slow sensors | [Filtering, primary sensor and timeouts](https://github.com/henrygd/beszel/blob/530ce5c0c5817527c887d6a8d20f2a1d290c6f82/agent/sensors.go#L144-L272) limit concurrent reads, select one dashboard source and avoid accumulating blocked calls. | Use stable provider/device/channel IDs, keep only one read in flight per provider, and make stale or absent readings explicit. Avoid blocking unrelated providers. |
| Network | [Per-interface rates](https://github.com/henrygd/beszel/blob/530ce5c0c5817527c887d6a8d20f2a1d290c6f82/agent/network.go#L151-L227) use individual counter deltas and actual elapsed time. | Use Windows interface counters. Default to the routed interface when enabled. Reset the baseline on route changes, sleep or counter rollback. Avoid counting both a VPN and its underlying adapter. |
| Battery and power | [Windows battery collection](https://github.com/henrygd/beszel/blob/530ce5c0c5817527c887d6a8d20f2a1d290c6f82/agent/battery/battery_windows.go#L250-L283) exposes charge state, percentage and full-charge capacity. | Retain Windows battery discharge and Energy Meter readings. Keep component meters separate from battery draw and whole-system power. |

[Beszel’s MIT license](https://github.com/henrygd/beszel/blob/530ce5c0c5817527c887d6a8d20f2a1d290c6f82/LICENSE) allows porting with attribution. Preserve the copyright and license notice with any translated code. Review upstream dependencies independently. Keep the LoadOwl core MIT. Keep privileged helpers out of the build.

## Local observations

Twenty one-second sample pairs on an ASUS ProArt PX13 HN7306EAC with Ryzen AI MAX+ 395 and Radeon 8060S, running under the current user account.

| Check | Result | Implication |
| --- | --- | --- |
| APU Power vs Socket Power | Raw values, time bases and converted readings agreed 20/20 times across 22.98–53.26 W. | Treat them as duplicate readings while the evidence holds. Other systems may differ. |
| CPU busy time vs processor utility | Windows counters averaged 16.01% busy and 23.47% utility over the same interval. | Label the mode. The difference alone does not establish an error. This is a Windows counter comparison, not a Beszel execution benchmark. |
| ACPI access | The standard WMI temperature query returned access denied. Native counters returned THRM at about 62–70°C, THZ0 at 51–52°C and TZ01 near 20°C. | Keep native counters available. A constant value alone does not prove that a sensor is broken. |

## Delivery checkpoints

Checkpoints A through G are complete. The [current build](GUIDE.md) also includes responsive taskbar layouts, a simplified dashboard and manual update checks. Battery energy attribution and history remain separate work.

### A · Source review and decisions

Approved. Busy time is the default and processor utility remains selectable.

### B · Native readings and the compact popup

The [sampler](../src/metrics.rs) serves all displays. The [sensor hub](../src/sensors.rs) keeps Windows power and temperature readings in memory. Automatic power prefers battery discharge. Automatic temperature prefers the GPU, then a labeled thermal zone.

The APU and socket readings must agree for five consecutive raw samples with at least one power change. Missing data, a provider change, resume or a valid difference resets consolidation. The [sensor list](GUIDE.md#read-the-sensor-panel) keeps both original names, sources and values. Freshness checks run internally. Keyboard selection, pinning and automatic selection share the same channels.

#### Local verification of checkpoint B

- LoadOwl uses the Windows processor-time counter to measure busy time. The utility option changes both the total and the per-core samples. A one-minute comparison yielded 59 Windows sample pairs. The mean differences were −0.206 percentage points for busy time, −0.357 for utility and +0.011 for RAM. Sampling boundaries differ.
- On the Ryzen AI MAX+ 395, the fifth matching energy sample combined APU and Socket Power about 14 seconds after startup. The detailed view retained both raw meter names. Automated tests cover missing counters, stalled reads, constant readings, resume resets and a 0.0001 W divergence that displays identically after rounding.
- The private desktop exercised keyboard and mouse navigation, source selection and persistence, disappearance of a pinned source, paging, and return to automatic mode. It checked light, dark and high contrast at 100%, 125%, 150%, 200% and 225%. The connected-display check measured both layouts against the actual work areas at 125%, 125% and 225% without changing display settings. Test sensor rows were used for repeatable geometry.
- [Reproduce the checks](DEVELOPMENT.md#phase-b-checks). Hardware-specific CPU package readings remain in checkpoint F. The native collector shows a dash when the source is unavailable.

### C · Pixel Owl and Midnight Navy

The [Pixel Owl artwork](../assets/brand/README.md) includes the editable grid, outlined wordmark, transparent and monochrome graphics, palette and multi-size Windows icon. The executable embeds the icon. The widget, detail panel and Settings window each load a small and large icon at their current DPI.

Phase C introduced Midnight Navy with Owl Amber labels and Warm Ivory text. Beta 1 followed Windows with a Neutral accent. Beta 2 uses Blue for a new or reset widget. Slate separates sections. Previously saved skins and accents keep their original IDs. Windows high contrast overrides every skin. See the [widget and popup](../README.md#what-works-today) and [verification steps](DEVELOPMENT.md#phase-c-checks).

### D · Settings and display controls

The [native Settings panel](../README.md#settings) combines display and metric controls in Taskbar. General and Sensors are always visible. Apps appears when ranking is enabled. The original controls used separate display profiles. Beta 2 shares the design and thresholds and [remembers visibility by monitor setup](GUIDE.md#show-loadowl-on-multiple-monitors). Sign-in startup, language, unit, source and provider choices apply across displays.

The [verification steps](DEVELOPMENT.md#phase-d-checks) cover upgrades, saved monitor selections, menu synchronization, keyboard navigation, both languages and source availability. This checkpoint covers the four existing Windows readers.

### E · Optional network speeds

[Network speeds](../README.md#show-network-speeds) were opt-in for beta 1. Beta 2 enables them on new profiles and respects saved switches. A single Windows reader supplies fixed-width taskbar rates, Settings and the popup. Automatic mode tracks one routed adapter. Manual mode retains the selected interface across disconnections. The shared widget stacks upload above download. Users can hide either direction.

[Verification](DEVELOPMENT.md#phase-e-checks) covers live Wi-Fi counters, worker restart, simulated Ethernet and VPN routing, idle traffic, disconnects, delayed samples, counter rollback and user preferences. Physical sleep and changes to Windows network configuration are outside the simulated checks.

### F · Package power

On 2026-12-16 the ASUS ProArt PX13 with Ryzen AI MAX+ 395 exposed a Windows RAPL package meter. The standard user could not obtain a usable CPU temperature from manufacturer interfaces. The subsequent [firmware check](HARDWARE.md#dashboard-temperatures) identified a CPU-linked THRM zone on this specific model and BIOS. Other zones retain their own labels. During two roughly nine-second windows the three LoadOwl readings averaged 12.62 W at baseline and 14.51 W under a two-thread workload. Windows Get-Counter readings ending in those windows averaged 12.47 W and 14.42 W respectively. Both clients used the same package meter with different sample intervals.

### G · Branded documentation and final checks

The [README](../README.md) and [illustrated guide](GUIDE.md) show the current taskbars, popup, shortcut menu, settings and app ranking using sample data. [Hardware compatibility](HARDWARE.md) separates observations from simulations. The [pre-release checks](VERIFICATION.md) cover overhead, privacy, portability and open hardware tests. [Download the latest installer](https://github.com/loadowl/LoadOwl/releases/latest/download/LoadOwl-Setup.exe) or read the [installer and portable guide](PREVIEW.md).

These address the [Taskbar Pulse feedback](https://www.reddit.com/r/vibecoding/comments/1xxvzdm/taskbar_pulse_a_300_kb_native_taskbar_widget_for/).
