# Phase 2 verification

**16 December 2026 · Windows 11 x64 · development build**

Right-click any bar and open **Settings and activity**. Power and temperature start enabled. App ranking, process inspection and service inspection each start disabled. Existing per-display layouts are retained. Turning off both sensors leaves the original system metrics available.

## What the readings mean

- **Apps** groups executable basenames case-insensitively. Two unrelated executables with the same name share a row. The default sort is CPU descending. Working set totals can include shared pages more than once. Select a column to sort and double-click an app to see its instances with process inspection enabled.
- **Processes** uses a session marker, PID and creation time. Process CPU divides kernel and user time deltas by elapsed time and logical processor count. It can differ from frequency-adjusted CPU utility. GPU shows the busiest reported engine after grouping by adapter and engine. Rates need two samples. Inaccessible counters are omitted from sums and marked partial.
- **Reads and writes** use [Windows I/O transfer counts](https://learn.microsoft.com/en-us/windows/win32/api/winnt/ns-winnt-io_counters) in KiB/s. They include disk and other transfers. Physical disk read and write rates in MiB/s cover the whole system. The build cannot isolate physical disk traffic for each app.
- **Services** reads the current account’s visible Windows services, including stopped entries. Drivers are outside this list. Startup type is the base mode, so delayed automatic startup appears as automatic. Double-click a service to select its host, then double-click that process to see every service in it. Both inspection options must be on. Many-to-one links never duplicate CPU or memory. Selecting the page again clears the filter.
- **Hardware** polls every three seconds on a separate worker. Power comes from [battery state](https://learn.microsoft.com/en-us/windows/win32/api/winnt/ns-winnt-system_battery_state) and Windows Energy Meter counters. Discharge takes precedence on the bar. Meter coverage can overlap, so readings stay separate. The main [GPU sensor](https://learn.microsoft.com/en-us/windows-hardware/drivers/ddi/d3dkmthk/ns-d3dkmthk-_d3dkmt_adapter_perfdata) precedes named ACPI zones. The Phase 2 detail panel showed sample age and up to four readings of each type. Phase B adds a paged sensor inventory and independent freshness checks. Missing CPU die temperature stays unavailable.

## Verification record

The following observations are from one development laptop. Counts fluctuate as processes start and stop.

| Check | Observed result |
| --- | --- |
| Controlled CPU load | A busy thread moved the test process from 0.09% to 3.09% and first place, then back to 0.07%. |
| Same-account service comparison | All 321 names matched Windows PowerShell `Get-Service`. The snapshot included 156 stopped services, five shared hosts and one unavailable startup configuration. |
| Live worker | 516 CPU rates, 53 GPU rates, 165 service links and both physical disk counters. Service-only mode returned no processes. App-only mode returned no services. |
| Three connected displays | Three taskbars used a single timer. Both 125% overlays were visible. The 225% screen reported fullscreen and no available placement, so its bar stayed hidden. |
| Hardware on AC | Six power readings and four temperatures, including a WDDM GPU and three ACPI zones. No external provider or elevation required. |
| Automated checks | Default flags, preference persistence, visible controls, search, numeric ranking, missing counters, group totals, rapid child exit, simulated PID reuse, stale samples, stopped services, denied configuration access and shared hosts. |
| Privacy | The inspection worker runs only while an activity tab is open. The Settings page and closed window discard rows, samples and the worker. No measurement database or remote endpoint. |

See the [development commands](DEVELOPMENT.md#activity-and-sensors) for reproduction and [Windows CI](https://github.com/loadowl/loadowl/actions/workflows/ci.yml) for the hosted checks. Local tests use a private desktop and a temporary registry key. Live checks print aggregate counts. Sensor diagnostics can include hardware labels.

## Remaining hardware and release coverage

The Phase 1 physical docking matrix remains a release check. Additional hardware providers, disconnected-battery trials, watt-hour integration and app energy attribution belong to Phase 3. Resource rankings alone do not identify the largest battery drain. No installer or release was published.
