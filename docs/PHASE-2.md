# Phase 2 verification

[Latest Windows installer](https://github.com/loadowl/LoadOwl/releases/latest/download/LoadOwl-Setup.exe) · [Current verification](VERIFICATION.md#beta-3)

**16 December 2026 · Windows 11 x64 · development build**

Open **Settings** on the dashboard. Power and temperature start enabled. App ranking starts disabled and runs only while Apps is visible. In beta 2, minimizing Settings also stops ranking and discards the totals. Restoring Apps starts a new sample while keeping search and sorting. [Follow the example](GUIDE.md#investigate-a-cpu-spike).

![Beta 2 Apps tab with grouped sample workloads and system disk rates](apps.png)

The measurements below describe the earlier Phase 2 build.

## What the readings mean

- **Apps** groups executable basenames case-insensitively. Two unrelated executables with the same name share a row. The default sort is CPU descending. Working set totals can include shared pages more than once. Select a column to sort.
- **Sampling** uses a session marker, PID and creation time. Process CPU divides kernel and user time deltas by elapsed time and logical processor count. It can differ from frequency-adjusted CPU utility. GPU shows the busiest reported engine after grouping by adapter and engine. Rates need two samples. Inaccessible counters are omitted from sums and marked partial.
- **Reads and writes** use [Windows I/O transfer counts](https://learn.microsoft.com/en-us/windows/win32/api/winnt/ns-winnt-io_counters) in KiB/s. They include disk and other transfers. Physical disk read and write rates in MiB/s cover the whole system. The build cannot isolate physical disk traffic for each app.
- **Hardware** polls every three seconds on a separate worker. Power comes from [battery state](https://learn.microsoft.com/en-us/windows/win32/api/winnt/ns-winnt-system_battery_state) and Windows Energy Meter counters. Discharge takes precedence on the bar. Meter coverage can overlap, so readings stay separate. The main [GPU sensor](https://learn.microsoft.com/en-us/windows-hardware/drivers/ddi/d3dkmthk/ns-d3dkmthk-_d3dkmt_adapter_perfdata) precedes named ACPI zones. The Phase 2 detail panel showed sample age and up to four readings of each type. The [current sensor panel](GUIDE.md#read-the-sensor-panel) pages through the available sensors and checks freshness internally. Verified CPU-linked zones are explicitly labeled. A zone reading can differ from CPU die temperature.

## Verification record

The following observations are from one development laptop. Counts fluctuate as processes start and stop.

| Check | Observed result |
| --- | --- |
| Controlled CPU load | A busy thread moved the test process from 0.09% to 3.09% and first place, then back to 0.07%. |
| Three connected displays | Three taskbars used a single timer. Both 125% overlays were visible. The 225% screen reported fullscreen and no available placement, so its bar stayed hidden. |
| Hardware on AC | Six power readings and four temperatures, including a WDDM GPU and three ACPI zones. No external provider or elevation required. |
| Automated checks | Default flags, preference persistence, visible controls, search, numeric ranking, missing counters, group totals, rapid child exit, simulated PID reuse, stale samples and partial access. |
| Privacy | The app worker runs only while Apps is open. The Settings page and closed window discard rows, samples and the worker. No measurement database or remote endpoint. |

See the [development commands](DEVELOPMENT.md#activity-and-sensors) for reproduction and [Windows CI](https://github.com/loadowl/LoadOwl/actions/workflows/ci.yml) for the hosted checks. Local tests use a private desktop and a temporary registry key. Live checks print aggregate counts. Sensor diagnostics can include hardware labels.

## Remaining hardware and release coverage

The Phase 1 physical docking matrix remains a release check. Disconnected-battery trials, watt-hour integration and app energy attribution belong to Phase 3. Resource rankings alone do not identify the largest battery drain. This test preceded the [first portable release](VERIFICATION.md#public-beta-verification).
