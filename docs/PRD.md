<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../assets/brand/wordmark-on-dark.svg">
  <img alt="LoadOwl" width="184" src="../assets/brand/wordmark-on-light.svg">
</picture>

**Your PC's vitals, right on the taskbar.**

# LoadOwl product requirements

**Revision 4 · 17 December 2026 · Windows 11 x64 · MIT**

[Latest Windows installer](https://github.com/loadowl/LoadOwl/releases/latest/download/LoadOwl-Setup.exe) · [Roadmap and launch checklist](PLAN.md) · [Development notes](DEVELOPMENT.md) · [Privacy](../PRIVACY.md)

## Product decision

[LoadOwl Beta 3](https://github.com/loadowl/LoadOwl/releases/latest) focuses on live taskbar readings and working across different monitor setups. A user can check CPU, GPU and memory load, inspect recent graphs, compare supported sensors and optionally rank active apps. The widget must work without saved history, a server or an account. See the [beta scope and open checks](PLAN.md#current-beta).

The following scenario guides longer-term work. A user hears the fans spin up during a call. Twenty minutes later, the machine is quiet. They should be able to select the time, see which resources changed and identify the apps most likely involved. If LoadOwl has no evidence for that period, it must say so.

The primary users are Windows laptop owners, people working across several displays and developers diagnosing intermittent slowdowns. A secondary audience uses local agents to investigate the same evidence. The taskbar remains useful without the agent or a saved history.

| Question | Required user outcome | Success measure |
| --- | --- | --- |
| Is my machine busy? | See the selected metrics without leaving the active app | At most one click to detail from each configured taskbar |
| What changed? | Pick a time range and see the spike and top contributors | Find a controlled CPU spike and the responsible app in under 30 seconds during a usability run |
| Why did the battery drain? | Compare discharge and estimated app activity during the same unplugged interval | Show evidence, units, coverage and uncertainty for every ranked entry |
| What can I do? | Review a likely cause and use an appropriate Windows control | Every suggested step identifies its target and consequence |
| Can an agent help locally? | Ask for the same time range without granting machine control | A local test client returns the same ranking and gaps as the UI |

## Release rules

- **Local processing.** No accounts, telemetry, remote inference, automatic downloads or network listener. Monitoring works offline as an ordinary Windows user. No mandatory driver or background Windows service.
- **Feature defaults.** Enable power, temperature, network speeds and sign-in startup on new profiles. Honor saved switches during upgrades. C: capacity, app ranking, CPU core bars and processor utility remain opt-in.
- **Startup and navigation.** Once per launch, point to one visible widget for ten seconds without taking focus. Respect reduced motion and contrast themes. Keep the welcome tip replayable in About. The quick menu changes multiple readings without reopening. On a narrow display, stack dashboard sections and keep the actions reachable. Settings must scroll to the focused control.
- **Opt-in persistence.** Default to a 60-sample memory buffer. Saving history, recording app identities and allowing agent queries are separate choices. Daily online checks and beta notifications are opt-in. Installed copies require user approval for a verified update and restart. Portable copies use manual replacement.
- **Evidence quality.** Each reading carries a timestamp, unit, source and status. Distinguish measured, estimated, unavailable, stale and access denied. Do not turn missing data into zero. Show coverage when ranking apps and avoid claims of proven causality.
- **Low overhead.** Proposed budgets on a documented reference laptop and desktop are average CPU below 1% of total machine capacity and private memory under 40 MiB for the default collapsed view. After a two-minute warmup, sample for 15 minutes at idle, then repeat with two displays and separately with history enabled. Record median and 95th-percentile UI latency. Aim for panel opening under 200 ms at the 95th percentile over 30 opens. Report hardware, Windows build, power mode and feature settings.
- **Usability.** Preserve English and Vietnamese. Support Windows scaling, keyboard navigation, high contrast and text labels for warnings. Do not cover shell controls or take focus during periodic refreshes.
- **Open distribution.** Keep the project MIT licensed, include upstream attribution, review dependency licenses and document build steps. Ship no third-party driver or redistributable without reviewing its license and maintenance requirements.

Budgets are acceptance targets. Compare the [first measurements](PHASE-0.md#first-performance-baseline) with [current results](VERIFICATION.md). No analytics are needed to collect them.

## Phase 0 · Independent foundation

**Original baseline.** One primary-taskbar overlay, details popup, CPU, RAM, GPU and VRAM samples, 60-sample graphs, display choices, language selection and optional sign-in startup. LoadOwl has a separate executable, mutex, window classes, settings and startup entry. The imported updater is removed.

**Verification status · 16 December 2026.** The portable exit test passed. See [Phase 0 verification](PHASE-0.md) for the tested builds, methods, measurements and coverage limits.

- [x] Add Windows pull-request checks for locked tests and builds, with Clippy warnings treated as errors.
- [x] Record the first performance baseline, compare matched Windows counters and document counter definitions.
- [ ] Compare stable-load samples directly with the visible Task Manager totals over matching intervals.
- [x] Test double launch, exit, startup registration, opt-out and removal on a clean standard-user account. Verify the original application's settings remain unchanged.
- [x] Observe network activity through startup, a sustained session and menu use. Check for monitoring data written to disk.

**Exit test.** A clean checkout produces a working portable build. Only one LoadOwl instance remains after a second launch. The installer-free app is usable offline and the original copyright is present.

## Phase 1 · Multiple displays and Windows skins

**Implemented · updated 17 December 2026.** The [Phase 1 verification record](PHASE-1.md) covers the three-monitor run, hosted Explorer restart and simulated docking, scaling and primary-display changes. Repeat the [remaining hardware checks](VERIFICATION.md#remaining-hardware-checks) during the beta.

**User story.** I want the same readings at home and at work. Use both screens at home and only the external screen in the office. Restore those choices when I reconnect.

- Enumerate active displays and taskbars. Let users choose primary, all eligible displays or specific displays. Explain when Windows has no taskbar on a secondary display.
- Create one overlay per selected taskbar. Share a single sampler and route clicks to a popup anchored to the initiating display. Keep one shared design and remember the visibility mode and custom selection for each set of display identities. Start a new setup on all available taskbars. Wait for two seconds of stable monitor identities before committing a change. A temporary fallback must preserve the saved choice.
- Handle negative coordinates, left-aligned and centered taskbar icons, auto-hide, the notification area, Widgets, docking, primary-display changes, sleep and Explorer restart. Suppress the overlay only on the display with fullscreen content.
- Offer Follow Windows, Light, Dark, High contrast and Midnight Navy. Add compact and comfortable spacing, accent and threshold colors, preview and reset. Keep the last usable layout when a selection would collide with a shell control.
- Offer Balanced by default alongside System size, Compact and Inline. Keep readings upright on left and right taskbars. Leave clear margins, adapt to button positions and taskbar resizing, and open the dashboard toward the desktop. Keep foreground text and bars opaque. The background defaults to 75% opacity and supports 25–100% outside high contrast. The [live preview](GUIDE.md#show-loadowl-on-multiple-monitors) must reflect orientation and automatic fitting.

**Exit test.** On a laptop plus external display at 100% and 150% scaling, swap primary displays, enter fullscreen on one, disconnect and reconnect it, then restart Explorer in a test session. Each chosen taskbar recovers once with correct settings and no duplicated sampling. Test 200% scaling and keyboard access separately.

## Phase 2 · App ranking

**Implemented.** See the [measurement notes](PHASE-2.md). App ranking is opt-in and runs only while the Apps tab is visible.

**User story.** I can compare active apps while investigating a spike.

- Group by executable name before sending data to the UI. Allow search and sorting by CPU, working set, transfer rates and GPU when available. Mark partial access and keep system disk throughput separate from app I/O.
- Identify a process by boot session, PID and creation time. Keep distinct instances separate when a PID is reused. Never store command lines, document titles or full paths in history.

**Exit test.** Start and stop a controlled CPU workload. Verify its rise and fall. Test missing counters, partial access, rapid process exit, simulated PID reuse and cleanup on tab exit or minimize. On restore, keep the search and sort order and collect fresh samples.

## Phase 3 · Thermals, power and battery

**Partially implemented.** Native power, battery status, supported GPU temperatures and thermal zones are on by default. See [Windows sensor coverage](HARDWARE.md). Unplugged energy integration and app impact remain planned.

**User story.** I can distinguish a hot component, a power-hungry app and ordinary charging.

| Reading | Display contract |
| --- | --- |
| GPU temperature and thermal zones | Show current and peak readings in °C or °F, plus a verified rated maximum when available. Keep freshness checks internal. Identify a CPU-linked zone only on verified hardware. |
| Power | Watts for a clearly identified component or battery discharge. Do not present a partial component sum as total wall power. |
| Battery | Charge level, plugged-in state, charge or discharge rate and interval energy in Wh when supported. Treat desktops and missing batteries explicitly. |
| App impact | Rank supported per-app energy estimates for the selected unplugged interval. Label resource-based proxies as relative activity and show unassigned energy separately. |

Test Windows sensor support on Intel, AMD and NVIDIA systems. Record supported hardware and privileges. Keep the app usable if a provider is absent or slow. Poll expensive sensors less frequently and stop queries on timeout. Conversion from watts to watt-hours uses actual sample duration. Do not integrate across sleep, missing samples or changes between charging and discharging.

**Exit test.** A synthetic 10 W discharge over 30 minutes yields 5 Wh. Compare idle and controlled workload intervals on battery, then reconnect power. Check that ranking changes have supporting data. On an unsupported machine show an explanation without inventing temperatures, energy totals or app percentages. If no reliable per-app provider is validated, keep the feature labeled activity only and disclose the gap before launch.

## Phase 4 · Saved history and diagnosis

**Planned.** The beta keeps up to 60 graph samples in memory. The following storage design is a proposal.

**User story.** I can revisit a slowdown after restarting, see what was running, then remove the record.

- Offer a local timeline for 15 minutes, 1 hour, 24 hours, 7 days and a custom range. Zoom from machine graphs to top app contributors and battery state for the same interval.
- Propose SQLite under the current user's local app-data directory. Use a single background writer, bounded queue, batched transactions, versioned migrations and a read-only query layer. Keep the live view responsive during storage failures.
- Store UTC timestamps with elapsed sampling duration. Render in local time. Preserve sleep gaps, reboot boundaries and clock changes. Retain per-bucket count, mean and maximum so a short spike remains visible.
- Proposed defaults after consent are 10-second summaries for 24 hours, one-minute summaries up to 7 days and a 250 MiB total budget including database side files. Enforce the earlier limit. Keep detailed top-app rows only with separate consent and identify incomplete coverage.
- Show recording state, disk use and oldest sample. Provide pause, resume, clear and disable. Clearing closes readers, removes database side files and invalidates caches. Never imply that logical deletion securely erases physical storage.

**Exit test.** Reproduce a known spike, restart and find its app at the right time. Simulate disk full, interrupted writes, daylight-saving changes, migration failure and retention expiry. Pausing stops persistence. Clearing leaves no old sample visible through the UI or agent. With app history off, no app names or per-process identifiers persist.

## Phase 5 · Local read-only MCP

**Planned.** The current build has no agent interface.

**User story.** I can ask a trusted agent what changed without giving it authority to modify my machine.

Provide a separate, optional `loadowl-mcp` executable over standard input and output. Use a current-user-only local channel to the running app. The app owns permissions and queries. Do not open a TCP port, expose arbitrary SQL, execute commands or permit writes. Explain before enabling that a client using a hosted model could send results off device. Document a fully offline example with a local client and model.

| Proposed tool | Input | Result |
| --- | --- | --- |
| `get_snapshot` | Metric selection | Latest values, timestamp, source and freshness |
| `get_history` | Metrics, start, end, bucket | Bounded series, units and missing intervals |
| `top_apps` | Metric, interval, limit | Ranked contributors and coverage |
| `battery_impact` | Start, end, limit | Discharge, supported estimates and confidence |
| `explain_spike` | Metric, time, window | Peak, comparison interval and correlated activity |

Default to aggregate metrics. Require separate access for identities and history. Limit a response to 1,000 time buckets or 100 ranked rows. Validate filters and time ranges. Redact paths, usernames, command lines and environment data. Return explicit errors for disabled access, missing history and unsupported metrics. Disabling access must stop existing sessions.

**Exit test.** With networking disabled, replay the phase 4 spike through a local client. UI and tool values agree after rounding. Verify denials for another user, revoked sessions, oversized queries, unsupported tool names and requests for unapproved identities. No write or shell tool is advertised.

## Phase 6 · Guided investigation and release candidate

- Show an evidence summary with time, affected metric, comparison window, probable contributors and missing evidence. Link to Task Manager or Power settings after a click.
- Offer no automatic changes. Explain trade-offs such as performance versus battery life. Suppress suggestions when data is insufficient.
- Complete a seven-day trial covering resume, multi-monitor docking, unsupported hardware, storage limits, startup and upgrade. Measure overhead with optional features off and on.
- Verify the installer, portable ZIP, signed update manifest, checksums, license, privacy notice, screenshots, release notes and removal instructions. Test upgrading and returning to the prior build without destroying data.

**Exit test.** A tester unfamiliar with the code can diagnose the sample incident using the UI alone, repeat it through the optional agent and remove all saved history. Meet the release rules and close all launch blockers.

## Phase 7 · Launch and support

Follow the [release checklist](PLAN.md#release-checklist). Publish the installer, portable ZIP, attribution, checksums and signed update manifest. Verify a signed-out download, hash and clean-machine launch. Only then mark 1.0 available in the README. Record the public URL, tag, commit, artifact hash, verification environment and known issues. Review reports on days 1, 3 and 7 without collecting telemetry.

## Phase 8 · Optional management after 1.0

Start with one reversible action, such as a temporary priority change for an ordinary process owned by the current user. Show the exact target, current value, proposed change, expiry and undo path. Recheck identity immediately before applying. Reject protected targets and stale selections. Test cancellation, failure, expiry and restoration. Keep MCP read-only. Broader service controls require their own risk review. Exclude bulk service disabling, registry cleaning and unattended optimization.
