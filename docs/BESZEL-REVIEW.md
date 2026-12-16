<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../assets/brand/wordmark-on-dark.svg">
  <img alt="LoadOwl" width="184" src="../assets/brand/wordmark-on-light.svg">
</picture>

**Your PC's vitals, right on the taskbar.**

# LoadOwl · Beszel agent review and proposed delivery plan

**16 December 2026 · Checkpoint E implemented · Review before checkpoint F**

**Your PC's vitals, right on the taskbar.**

LoadOwl should use Beszel’s approach to sampling, validation and sensor selection in the native Rust app. Keep the widget independent of any server, account, companion process, network connection or driver installation by default.

## Findings from the Windows code

Reviewed [Beszel 530ce5c](https://github.com/henrygd/beszel/tree/530ce5c0c5817527c887d6a8d20f2a1d290c6f82/agent) against [LoadOwl fb5d18f](https://github.com/loadowl/loadowl/tree/fb5d18f/src). This was a source review with local Windows counter checks. No Beszel agent or third-party driver was installed.

| Area | Beszel implementation | LoadOwl decision proposed for review |
| --- | --- | --- |
| CPU | [Host and per-core samples](https://github.com/henrygd/beszel/blob/530ce5c0c5817527c887d6a8d20f2a1d290c6f82/agent/cpu.go#L57-L156) use successive CPU times. [gopsutil on Windows](https://github.com/shirou/gopsutil/blob/v4.26.11/cpu/cpu_windows.go#L106-L177) accounts for idle time inside kernel time. | Offer busy time as the default on fresh installs for consistency with app CPU shares. Retain the current processor utility option. Handle missing samples and resets without inventing a 0% reading. |
| Apps and services | The agent reports [host statistics](https://github.com/henrygd/beszel/blob/530ce5c0c5817527c887d6a8d20f2a1d290c6f82/internal/entities/system/system.go) and [container CPU](https://github.com/henrygd/beszel/blob/530ce5c0c5817527c887d6a8d20f2a1d290c6f82/agent/docker.go#L609-L645). I found no comparable Windows desktop process ranking or service-to-process view in this revision. | Keep [LoadOwl’s Windows implementation](../src/inspect.rs) with creation-time checks, PID reuse protection, partial access and shared-host links. Keep inspection opt-in. |
| Default temperatures | [Windows sensor selection](https://github.com/henrygd/beszel/blob/530ce5c0c5817527c887d6a8d20f2a1d290c6f82/agent/sensors_windows.go#L305-L337) defaults to [gopsutil’s ACPI WMI query](https://github.com/shirou/gopsutil/blob/v4.26.11/sensors/sensors_windows.go). These are firmware zones. | Keep WDDM for GPU temperature and native performance counters for ACPI zones. Never infer CPU die temperature from zone names or the highest temperature. |
| Detailed temperatures | A [C# helper](https://github.com/henrygd/beszel/blob/530ce5c0c5817527c887d6a8d20f2a1d290c6f82/agent/lhm/beszel_lhm.cs#L49-L106) filters out limits, warnings and distance-to-limit values. It uses [LibreHardwareMonitorLib](https://github.com/henrygd/beszel/blob/530ce5c0c5817527c887d6a8d20f2a1d290c6f82/agent/lhm/beszel_lhm.csproj). [Beszel’s guide](https://www.beszel.dev/guide/environment-variables#lhm) describes the optional PawnIO dependency and possible elevation. | A Rust translation of the Go wrapper alone cannot provide CPU package temperature. Keep advanced providers separate, explicit and replaceable. |
| Slow sensors | [Filtering, primary sensor and timeouts](https://github.com/henrygd/beszel/blob/530ce5c0c5817527c887d6a8d20f2a1d290c6f82/agent/sensors.go#L144-L272) limit concurrent reads, select one dashboard source and avoid accumulating blocked calls. | Use stable provider/device/channel IDs, keep only one read in flight per provider, and make stale or absent readings explicit. Avoid blocking unrelated providers. |
| Network | [Per-interface rates](https://github.com/henrygd/beszel/blob/530ce5c0c5817527c887d6a8d20f2a1d290c6f82/agent/network.go#L151-L227) use individual counter deltas and actual elapsed time. | Use Windows interface counters. Default to the routed interface when enabled. Reset the baseline on route changes, sleep or counter rollback. Avoid counting both a VPN and its underlying adapter. |
| Battery and power | [Windows battery collection](https://github.com/henrygd/beszel/blob/530ce5c0c5817527c887d6a8d20f2a1d290c6f82/agent/battery/battery_windows.go#L250-L283) exposes charge state, percentage and full-charge capacity. | Retain Windows battery discharge and Energy Meter readings. Keep component meters separate from battery draw and whole-system power. |

[Beszel’s MIT license](https://github.com/henrygd/beszel/blob/530ce5c0c5817527c887d6a8d20f2a1d290c6f82/LICENSE) allows porting with attribution. Preserve the copyright and license notice with any translated code. Review upstream dependencies independently. Keep the LoadOwl core MIT. Do not bundle HWiNFO or install privileged providers by default.

## Local observations

Twenty one-second sample pairs on an ASUS ProArt PX13 HN7306EAC with Ryzen AI MAX+ 395 and Radeon 8060S, running under the current user account.

| Check | Result | Implication |
| --- | --- | --- |
| APU Power vs Socket Power | Raw values, time bases and converted readings agreed 20/20 times across 22.98–53.26 W. | Treat them as duplicate readings while the evidence holds. Other systems may differ. |
| CPU busy time vs processor utility | Windows counters averaged 16.01% busy and 23.47% utility over the same interval. | Label the mode. The difference alone does not establish an error. This is a Windows counter comparison, not a Beszel execution benchmark. |
| ACPI access | The standard WMI temperature query returned access denied. Native counters returned THRM at about 62–70°C, THZ0 at 51–52°C and TZ01 near 20°C. | Keep native counters available. A constant value alone does not prove that a sensor is broken. |

## Delivery checkpoints

Stop after each checkpoint for review. These checkpoints fit alongside the [existing roadmap](PLAN.md). Battery energy attribution and history remain separate work.

### A · Source review and decisions

Approved. Busy time is the default and processor utility remains selectable.

### B · Native readings and the compact popup

- Apply the sampling rules above to [metrics](../src/metrics.rs) and [sensors](../src/sensors.rs). Keep a single shared sampler across displays. Power and temperature stay enabled. Preserve advanced source data in memory.
- Consolidation rule for the APU/Socket pair only — require five consecutive matching raw samples with at least one change in power. Compare aligned samples before display rounding. Ignore missing or invalid data as evidence. Show both again on the first valid difference. Reset on provider change, resume or missing data. Never sum overlapping readings.
- Replace the four-row cutoff with a compact summary and **More sensors**. Keep separate original meter names, values, sources, age and availability in the expanded view. Make the expansion keyboard accessible. A pinned source stays identifiable when unavailable.
- Default temperature order is validated CPU package if a provider is enabled, then GPU, then a labeled thermal zone. Keep discharge first for automatic power on battery and show the chosen source. Keep field widths stable.
- Verify equality, near-equality, divergence, missing samples, provider stalls, stale data, toggles, mixed DPI and light/dark contrast. Compare CPU modes side by side. Recheck popup latency, memory, CPU and Windows CI.

Illustrative readings with an unavailable CPU package sensor

```text
Hardware sensors                       2 s
Battery                          80% · AC

POWER
APU Power                           47.3 W
  CPU                               29.9 W
  GPU                                4.2 W

TEMPERATURE
CPU package                              —
GPU · WDDM                           55 °C
Thermal zone · THRM                  70 °C

More sensors                             ›
```

#### Local verification of checkpoint B

- LoadOwl uses the Windows processor-time counter to measure busy time. The utility option changes both the total and the per-core samples. A one-minute comparison yielded 59 Windows sample pairs. The mean differences were −0.206 percentage points for busy time, −0.357 for utility and +0.011 for RAM. Sampling boundaries differ.
- On the Ryzen AI MAX+ 395, the fifth matching energy sample combined APU and Socket Power about 14 seconds after startup. The detailed view retained both raw meter names. Automated tests cover missing counters, stalled reads, constant readings, resume resets and a 0.0001 W divergence that displays identically after rounding.
- The private desktop exercised keyboard and mouse navigation, source selection and persistence, disappearance of a pinned source, paging, and return to automatic mode. It checked light, dark and high contrast at 100%, 125%, 150%, 200% and 225%. The connected-display check measured both layouts against the actual work areas at 125%, 125% and 225% without changing display settings. Test sensor rows were used for repeatable geometry.
- [Reproduce the checks](DEVELOPMENT.md#phase-b-checks). Hardware-specific CPU package readings remain in checkpoint F. The native collector shows a dash when the source is unavailable.

### C · Pixel Owl and Midnight Navy

The [Pixel Owl artwork](../assets/brand/README.md) includes the editable grid, outlined wordmark, transparent and monochrome graphics, palette and multi-size Windows icon. The executable embeds the icon. The widget, detail panel and Settings window each load a small and large icon at their current DPI.

New and reset displays use Midnight Navy with Owl Amber labels and Warm Ivory text. Slate separates sections. Previously saved skins and accents keep their original IDs. Windows high contrast overrides every skin. See the [widget and popup](../README.md#what-works-today) and [verification steps](DEVELOPMENT.md#phase-c-checks).

### D · Settings and display controls

The [native Settings panel](../README.md#settings-and-activity) now has General, Displays, Metrics and Sensors tabs alongside the optional activity views. The menu and Settings share display profiles and sensor selections. Taskbar visibility, placement, spacing, preview, reset, skin, accents and metric thresholds are per display. Sign-in startup, language, unit, source and provider choices apply across displays.

The [verification steps](DEVELOPMENT.md#phase-d-checks) cover upgrades, independent monitor choices, menu synchronization, keyboard navigation, both languages and source availability. This checkpoint covers the four existing Windows readers. [Phase F](#f--optional-hardware-providers) adds two opt-in inputs.

### E · Optional network speeds

[Network speeds](../README.md#show-network-speeds) are opt-in. A single Windows reader supplies fixed-width taskbar rates, Settings and the popup. Automatic mode tracks one routed adapter. Manual mode retains the selected interface across disconnections. Each display can hide either direction.

[Verification](DEVELOPMENT.md#phase-e-checks) covers live Wi-Fi counters, worker restart, simulated Ethernet and VPN routing, idle traffic, disconnects, delayed samples, counter rollback and user preferences. Physical sleep and changes to Windows network configuration are outside the simulated checks.

### F · Optional hardware providers

[Optional CPU readers](../README.md#optional-cpu-readings) support local LibreHardwareMonitor WMI and HWiNFO shared memory. Both start off. The existing Windows energy reader also identifies RAPL package power. The optional readers use their own workers and never install anything. See [verification instructions](DEVELOPMENT.md#phase-f-checks).

On 2026-12-16 the ASUS ProArt PX13 with Ryzen AI MAX+ 395 exposed a Windows RAPL package meter. The standard user could not obtain a usable CPU temperature from manufacturer interfaces. ACPI zones remain separate. During two roughly nine-second windows the three LoadOwl readings averaged 12.62 W at baseline and 14.51 W under a two-thread workload. Windows Get-Counter readings ending in those windows averaged 12.47 W and 14.42 W respectively. Both clients used the same package meter with different sample intervals.

Neither external publisher was running on this laptop. The live test verified absent-provider behavior and worker exit. Local test data covered supported CPU labels, unit conversion, a disappearing shared-memory publication and fallback. A physical temperature comparison and live third-party publisher checks remain unverified. The [Sensors example](settings-cpu.png) uses sample values.

### G · Branded documentation and final checks

The [README](../README.md) and [illustrated guide](GUIDE.md) show the current taskbars, popup, shortcut menu, settings and read-only inspection views using sample data. [Hardware compatibility](HARDWARE.md) separates observations from simulations. The [pre-release checks](VERIFICATION.md) cover overhead, privacy, portability and open hardware tests. [Preview notes](PREVIEW.md) are for review. No tag or release has been created.

These address the [Taskbar Pulse feedback](https://www.reddit.com/r/vibecoding/comments/1xxvzdm/taskbar_pulse_a_300_kb_native_taskbar_widget_for/).
