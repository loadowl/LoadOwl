<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../assets/brand/wordmark-on-dark.svg">
  <img alt="LoadOwl" width="184" src="../assets/brand/wordmark-on-light.svg">
</picture>

**Your PC's vitals, right on the taskbar.**

# LoadOwl roadmap

**17 December 2026 · Windows 11 x64 · Portable beta `0.1.0-beta.1`**

[Requirements](PRD.md) · [Verification](VERIFICATION.md) · [Hardware coverage](HARDWARE.md) · [Beta notes](PREVIEW.md) · [User guide](GUIDE.md)

## Current beta

The first beta focuses on a lightweight taskbar monitor. The widget should fit alongside Windows controls, stay readable on each display and open a useful dashboard in one click. Monitoring works locally under a standard account. [Download the first beta](https://github.com/loadowl/LoadOwl/releases/tag/v0.1.0-beta.1).

| Area | Available in the beta |
| --- | --- |
| Taskbar | All displays, primary only or custom selection. Four layouts, per-display metrics, positioning, spacing, skins and thresholds. Side taskbars use a responsive vertical stack. |
| Dashboard | CPU, GPU, VRAM and RAM graphs, process count, uptime, battery, power and temperatures. Optional C: capacity, CPU core bars and network rates. |
| Sensors | Windows battery and energy meters, GPU temperature and identified thermal zones. Current, peak and rated limits where available. |
| Settings | English and Vietnamese, sign-in startup with opt-out, per-display previews, shared sensor sources, manual update checks and GitHub links. |
| Optional monitoring | App ranking while Apps is open, network speeds on one automatic or selected adapter and speed-adjusted CPU utility. |

New profiles use Balanced, Follow Windows, Neutral and Comfortable on all available taskbars. CPU, GPU, RAM and available temperatures appear on the widget. Power is available in the dashboard. New collectors beyond the defaults require a separate opt-in. [Privacy and storage](../PRIVACY.md)

## Milestones

The original estimates predated the compact widget and first beta review. The table tracks evidence and remaining work. A phase number describes product scope and does not assign a release version.

| Phase | Status | Next evidence or decision |
| --- | --- | --- |
| 0 · Foundation | Implemented | [Build and baseline](PHASE-0.md). Repeat controlled measurements on a separate desktop. |
| 1 · Taskbar | Implemented, hardware checks open | [Multiple displays](PHASE-1.md) and [vertical layouts](GUIDE.md#vertical-taskbars). Check physical docking and both side positions across Windows configurations. |
| 2 · App ranking | Implemented | [Grouped app totals and limitations](PHASE-2.md). Keep collection limited to the open Apps tab. |
| First portable beta | [Published](https://github.com/loadowl/LoadOwl/releases/tag/v0.1.0-beta.1) | Track feedback on the unsigned x64 build and verify the remaining hardware configurations. |
| 3 · Power and battery | Native readings available | Validate discharge across unplugged sessions before calculating watt-hours or estimating app impact. |
| 4 · Local history | Planned, opt-in | Reconstruct a known spike after restart and verify retention, pause, deletion and recovery. |
| 5 · Read-only local MCP | Planned, opt-in | Compare bounded results with the UI and test access denial and revocation. |
| 6 · Guided investigation | Planned | Test evidence-based suggestions, seven days of use, upgrades and rollback for a release candidate. |
| 7 · Stable launch | Planned | Review 1.0 acceptance tests and verify the published assets on a clean machine. |
| 8 · Follow-up | Proposed | Use reported problems to prioritize fixes and evaluate reversible controls. |

The [A–G engineering checkpoints](BESZEL-REVIEW.md#delivery-checkpoints) record how the monitor evolved. Saved history, app energy attribution and agent access remain outside the first beta.

## Release checklist

### Beta preparation

- [x] Build and test the development preview on Windows x64. Check fresh launch, duplicate launch, startup registration, opt-out, upgrade, removal and Explorer recovery on a disposable runner.
- [x] Check the default and network-enabled builds for file writes and outgoing traffic during monitoring. Record the scope of the [privacy checks](VERIFICATION.md#december-preview).
- [x] Review the MIT notice, dependency licenses, screenshots, English and Vietnamese settings and portable packaging.
- [ ] Repeat the [outstanding physical checks](VERIFICATION.md#remaining-hardware-checks) on dedicated hardware. Check visible Task Manager totals, controlled idle overhead, disconnected startup, docking, sleep, battery discharge and contrast themes.
- [x] Review the portable build and document hardware limits in the [beta notes](PREVIEW.md).
- [x] Make the repository public and label the portable x64 beta as unsigned.

### Prepare and publish

- [x] Verify Windows CI on the exact version before pushing the beta tag. The [workflow](../.github/workflows/release.yml) tests, builds and creates a draft with `loadowl.exe`, its SHA-256 file, the MIT license and third-party notices.
- [x] Write [beta notes](releases/v0.1.0-beta.1.md) covering changes, supported hardware, unsigned or signed status, known issues, upgrade, rollback and where to report bugs. Mark previews as prereleases.
- [x] Test the packaged executable under a fresh Windows account and verify the downloaded draft assets. Compare `Get-FileHash .\loadowl.exe -Algorithm SHA256` with the detached checksum. Verify signature status separately.
- [x] Add a taskbar screenshot, a short diagnosis walkthrough using synthetic data and clear privacy controls. Remove identifying details. Include credit and MIT notice with distributions.
- [x] Publish the beta, verify the public release page and assets while signed out, confirm the checksum and live update check, and add the [download links](../README.md#quick-start).

### First week and rollback

- [ ] Check issues at 24 hours, 72 hours and seven days. Track reproduced defects, affected devices, successful clean installs and opt-in feedback without telemetry.
- [ ] For a serious regression, pause promotion, mark the affected version in the README and release notes, and direct users to the last known-good build. For the first release, provide removal instructions.
- [ ] Exit LoadOwl before replacing the binary. Preserve user history. If an older version cannot read the database, leave it untouched and start in memory-only mode. Never silently downgrade a schema.
- [ ] Publish a corrected version under a new tag. Re-run the failed scenario and the clean install check.

## Deferred decisions

The initial distribution is a portable executable. Store packaging needs a separate LoadOwl identity. Decide on signing, WinGet and additional architectures after validating the portable release. A driver, cloud dashboard, remote agent endpoint and unattended system changes are outside 1.0.

## Credit

LoadOwl builds on [Taskbar Monitor by Lâm Kiều](https://github.com/kieusonlam/taskbar-monitor) under the [MIT license](../LICENSE).
