<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../assets/brand/wordmark-on-dark.svg">
  <img alt="LoadOwl" width="184" src="../assets/brand/wordmark-on-light.svg">
</picture>

**Your PC's vitals, right on the taskbar.**

# LoadOwl roadmap

**17 December 2026 · Windows 11 x64 · Portable beta 2**

[Requirements](PRD.md) · [Verification](VERIFICATION.md) · [Hardware coverage](HARDWARE.md) · [Beta notes](PREVIEW.md) · [User guide](GUIDE.md)

## Current beta

[Download LoadOwl for Windows 11 x64](https://github.com/loadowl/LoadOwl/releases/latest/download/loadowl.exe) · [Release notes and files](https://github.com/loadowl/LoadOwl/releases/latest) · [Verify the download](PREVIEW.md#files-and-verification)

Beta 2 remembers monitor setups, fits the dashboard to small screens and reduces repeated work at each refresh. The dashboard and quick menu ask before exiting.

<img src="taskbar.png" width="420" alt="Beta 2 widget with CPU, GPU, RAM and network readings">

| Area | Beta 2 behavior |
| --- | --- |
| Taskbar | [Four layouts](GUIDE.md#widget-layouts), shared readings, adjustable background opacity and a quick menu. A welcome tip points to the widget on each launch. |
| Displays | [Remembered monitor selections](GUIDE.md#show-loadowl-on-multiple-monitors), temporary fallback, vertical and horizontal previews and automatic fitting. |
| Dashboard | [Responsive graphs](GUIDE.md#read-the-dashboard), current, peak and rated temperatures, battery and power, network rates and optional C: capacity. |
| Settings | English and Vietnamese, keyboard access, scrolling, startup path repair, shared thresholds, pinned sensors and manual update checks. |
| Reliability | Missing counters leave gaps. History resets after long interruptions. Returning monitors and graphics adapter changes keep the correct identity. |
| Performance | Matching widgets share rendering work. Adapter information is cached. App ranking stops when Settings is minimized. [Measurements](VERIFICATION.md#beta-2) |

New profiles use Balanced, Follow Windows, Blue, Comfortable spacing, 75% background opacity and all available taskbars. CPU, GPU, RAM, available temperatures and both network directions appear by default. Power is available in the dashboard. App ranking, C: space, processor utility and CPU core bars remain opt-in. [Privacy and storage](../PRIVACY.md)

## Milestones

The original estimates predated the compact widget and first beta review. The table tracks evidence and remaining work. A phase number describes product scope and does not assign a release version.

| Phase | Status | Next evidence or decision |
| --- | --- | --- |
| 0 · Foundation | Implemented | [Build and baseline](PHASE-0.md). Repeat controlled measurements on a separate desktop. |
| 1 · Taskbar | Implemented, hardware checks open | [Multiple displays](PHASE-1.md) and [vertical layouts](GUIDE.md#vertical-taskbars). Check physical docking and both side positions across Windows configurations. |
| 2 · App ranking | Implemented | [Grouped app totals and limitations](PHASE-2.md). Keep collection limited to the open Apps tab. |
| First portable beta | [Published](https://github.com/loadowl/LoadOwl/releases/tag/v0.1.0-beta.1) | Track feedback on the unsigned x64 build and verify the remaining hardware configurations. |
| Second portable beta | [Published](https://github.com/loadowl/LoadOwl/releases/tag/v0.1.0-beta.2) | [Updates from beta 1 verified](https://github.com/loadowl/LoadOwl/actions/runs/50029400202). Track feedback on monitor selection, automatic fitting and upgrade behavior. |
| 3 · Power and battery | Native readings available | Validate discharge across unplugged sessions before calculating watt-hours or estimating app impact. |
| 4 · Local history | Planned, opt-in | Reconstruct a known spike after restart and verify retention, pause, deletion and recovery. |
| 5 · Read-only local MCP | Planned, opt-in | Compare bounded results with the UI and test access denial and revocation. |
| 6 · Guided investigation | Planned | Test evidence-based suggestions, seven days of use, upgrades and rollback for a release candidate. |
| 7 · Stable launch | Planned | Review 1.0 acceptance tests and verify the published assets on a clean machine. |
| 8 · Follow-up | Proposed | Use reported problems to prioritize fixes and evaluate reversible controls. |

The [A–G engineering checkpoints](BESZEL-REVIEW.md#delivery-checkpoints) record how the monitor evolved. Saved history, app energy attribution and agent access remain outside both portable betas.

## Release checklist

### Beta 2 preparation

- [x] Refresh the [user guide](GUIDE.md), README and [beta 2 notes](releases/v0.1.0-beta.2.md) using sample screens and fictional workloads. Verify the new defaults, upgrade path, physical test limits and unsigned status.
- [x] Run the local tests, stage the portable x64 files and check the checksum, license and dependency notices. [Local results](VERIFICATION.md#beta-2)
- [ ] Repeat the [outstanding physical checks](VERIFICATION.md#remaining-hardware-checks) on dedicated hardware. Keep untested configurations visible in the coverage record.

### Publishing future betas

1. Check [Windows CI](../.github/workflows/ci.yml) for the exact commit. Review the hosted Explorer, clean account and privacy traces with network speeds off and on.
2. Verify the [update key and release environment](RELEASING.md). Push the matching version tag from main. The [release workflow](../.github/workflows/release.yml) builds and tests the packages. The signing job automatically prepares a draft after verification.
3. Check the draft notes and all nine assets. Verify the signed manifest, the three detached checksums, the portable ZIP, the Windows signature status and both notices. Keep the draft unpublished until the maintainer approves it.
4. After approval, publish the prerelease and verify the downloads while signed out. [Test the public update check](DEVELOPMENT.md#manual-update-checks) from the preceding beta and switch the [README](../README.md#quick-start) and [portable guide](PREVIEW.md) to the verified files.

See the [published beta 2 checks](VERIFICATION.md#beta-2) and [beta 1 verification record](VERIFICATION.md#public-beta-verification).

### First week and rollback

- [ ] Check issues at 24 hours, 72 hours and seven days. Track reproduced defects, affected devices, successful clean installs and opt-in feedback without telemetry.
- [ ] For a serious regression, pause promotion, mark the affected version in the README and release notes, and direct users to the last known-good build. Provide [rollback and removal instructions](GUIDE.md#upgrade-roll-back-or-remove).
- [ ] Exit LoadOwl before replacing the binary. Keep old preferences for rollback and verify the startup path after switching versions.
- [ ] Publish a corrected version under a new tag. Re-run the failed scenario and the clean install check.

## Installation and updates

Beta 2 remains portable on GitHub. The next distribution milestone is a per-user Windows installer. Review each stage before moving to the next.

| Phase | Scope |
| --- | --- |
| A · [Installer preview](DEVELOPMENT.md#local-installer-preview) | Local preview tested for one-click installation, startup, shortcuts, launch and uninstall. |
| B · [Migration](DEVELOPMENT.md#portable-migration) | Local preview tested for portable startup migration, disabled startup, repair and retained monitor settings. |
| C · Update controls | Local preview with manual checks by default, optional daily checks and beta releases, dashboard notifications, release notes, skip and 24-hour reminders. |
| D · [In-app updates](UPDATES.md) | Local preview tested with a temporary signing key. A user action starts verification, installation, restart and recovery on failure. The tagged app embeds the production update key. |
| E · [Release packaging](RELEASING.md) | Local package and signing rehearsal passed. CI tests disposable keys. Tagged releases require the production update key. Windows binaries remain unsigned. |
| F · [Beta 3 candidate](releases/v0.1.0-beta.3.md) | Verify migration from the published portable Beta 2, signed update recovery and draft contents. Keep the public download on Beta 2 until manual approval. |
| G · Distribution | Evaluate WinGet and Microsoft Store packaging. |

## Deferred decisions

The initial distribution is a portable executable. Store packaging needs a separate LoadOwl identity. Decide on signing, WinGet and additional architectures after validating the portable release. A driver, cloud dashboard, remote agent endpoint and unattended system changes are outside 1.0.

## Credit

LoadOwl builds on [Taskbar Monitor by Lâm Kiều](https://github.com/kieusonlam/taskbar-monitor) under the [MIT license](../LICENSE).
