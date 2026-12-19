<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../assets/brand/wordmark-on-dark.svg">
  <img alt="LoadOwl" width="184" src="../assets/brand/wordmark-on-light.svg">
</picture>

**Your PC's vitals, right on the taskbar.**

# LoadOwl roadmap

**19 December 2026 · Windows 11 x64 · Beta 5 · Installer and portable ZIP**

[Requirements](PRD.md) · [Verification](VERIFICATION.md) · [Hardware coverage](HARDWARE.md) · [Installation guide](PREVIEW.md) · [User guide](GUIDE.md)

## Current beta

[Download the latest Windows installer](https://github.com/loadowl/LoadOwl/releases/latest/download/LoadOwl-Setup.exe) · [Release notes and files](https://github.com/loadowl/LoadOwl/releases/latest) · [Verify the download](PREVIEW.md#files-and-verification)

Beta 5 adds local spike recording with background culprit attribution and optional threshold alerts, battery discharge estimates and relative app activity, clickable graphs that open sorted app rankings with GPU/VRAM detail, commit and disk-pressure readings, and CPU performance/throttling context. It also fixes the multi-monitor fullscreen, timed-out sensor, network-discovery and updater-timeout edge cases.

<img src="taskbar.png" width="420" alt="LoadOwl widget with CPU, GPU, RAM and network readings">

| Area | Beta 5 behavior |
| --- | --- |
| Taskbar | [Four layouts](GUIDE.md#widget-layouts), shared readings, adjustable background opacity and a quick menu. A welcome tip points to the widget on each launch. |
| Displays | [Remembered monitor selections](GUIDE.md#show-loadowl-on-multiple-monitors), temporary fallback, vertical and horizontal previews and automatic fitting. |
| Dashboard | [Responsive graphs](GUIDE.md#read-the-dashboard), current/peak/rated temperatures, battery estimates and relative app activity, CPU performance, commit charge, disk latency, network rates and optional C: capacity. |
| Diagnosis | Opt-in spike recorder with 30 seconds before/after, top app contributors, persistent local event history, optional threshold alerts, clickable CPU/GPU/RAM graphs into sorted app rankings, per-app GPU/VRAM and commit pressure. |
| Settings | English and Vietnamese, keyboard access, scrolling, startup path repair, shared thresholds, pinned sensors and manual or optional daily update checks. |
| Reliability | Missing counters leave gaps. Expired app readings and timed-out sensor reads are discarded. Fullscreen coverage works across spanned monitors and hidden widgets anchor correctly. |
| Performance | Matching widgets share rendering work. Adapter information is cached. App ranking stops when Settings is minimized. Background app sampling runs only while Spike recorder is enabled. [Measurements](VERIFICATION.md#beta-2) |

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
| Installer and updates | [Beta 3 published](https://github.com/loadowl/LoadOwl/releases/tag/v0.1.0-beta.3) | [Verified migration and release files](VERIFICATION.md#beta-3). |
| Beta 4 fixes | [Published](https://github.com/loadowl/LoadOwl/releases/tag/v0.1.0-beta.4) | [Verified release files and update path](VERIFICATION.md#beta-4). |
| Beta 5 utility | [Published](https://github.com/loadowl/LoadOwl/releases/tag/v0.1.0-beta.5) | [Verified release files and update path](VERIFICATION.md#beta-5). Spike recorder, alerts, battery estimates, app attribution links and CPU performance context. |
| 3 · Power and battery | Native readings available | Validate discharge across unplugged sessions before calculating watt-hours or estimating app impact. |
| 4 · Local history | Planned, opt-in | Reconstruct a known spike after restart and verify retention, pause, deletion and recovery. |
| 5 · Read-only local MCP | Planned, opt-in | Compare bounded results with the UI and test access denial and revocation. |
| 6 · Guided investigation | Planned | Test evidence-based suggestions, seven days of use, upgrades and rollback for a release candidate. |
| 7 · Stable launch | Planned | Review 1.0 acceptance tests and verify the published assets on a clean machine. |
| 8 · Follow-up | Proposed | Use reported problems to prioritize fixes and evaluate reversible controls. |

The [A–G engineering checkpoints](BESZEL-REVIEW.md#delivery-checkpoints) record how the monitor evolved. Continuous saved history, measured per-app battery attribution and agent access remain outside Beta 5.

## Release checklist

### Beta 5 release

- [x] Add opt-in spike recorder with 30 seconds before/after context, local persistence, top app contributors and optional threshold alerts.
- [x] Add battery discharge estimates and relative app activity, clickable dashboard graphs into sorted Apps rankings, per-app VRAM, commit and disk-pressure readings and CPU performance context.
- [x] Fix multi-monitor fullscreen coverage, sensor timeout status, hidden-anchor dashboard placement, network discovery timestamps, updater timeout cleanup and settings/layout edge cases.
- [x] Verify Windows CI on the release commit, publish the tagged release packages, verify anonymous downloads and run the published Beta 4 → Beta 5 update check including rollback and preference preservation.

### Beta 4 release

- [x] Make app samples discard stale timestamps, restart collection after interruptions and distinguish pending, partial, unavailable and denied counters.
- [x] Use one temperature classifier on the taskbar and dashboard and preserve skips and reminders by release tag.
- [x] Verify Windows CI on the release commit and the tagged release packages. Publish the approved release and verify anonymous downloads.
- [x] Run the [published update check](DEVELOPMENT.md#verify-the-published-update-path) for beta opt-in and the installed Beta 3 → Beta 4 upgrade and recovery.

### Beta 3 release

- [x] Publish the regular release and verify the installer, ZIP, checksums, notices and signed update manifest. [Release record](VERIFICATION.md#beta-3)
- [x] Verify the [Beta 2 update notification](https://github.com/loadowl/LoadOwl/actions/runs/50060983464) and the one-time installation path on a standard account.
- [ ] Repeat the [outstanding physical checks](VERIFICATION.md#remaining-hardware-checks) on dedicated hardware. Keep untested configurations visible in the coverage record.

### Publishing future betas

1. Check [Windows CI](../.github/workflows/ci.yml) for the exact commit. Review the hosted Explorer, clean account and privacy traces with network speeds off and on.
2. Verify the [update key and release environment](RELEASING.md). Push the matching version tag from main. The [release workflow](../.github/workflows/release.yml) builds and tests the packages. The signing job automatically prepares a draft after verification.
3. Check the draft notes and all nine assets. Verify the signed manifest, the three detached checksums, the portable ZIP, the Windows signature status and both notices. Keep the draft unpublished until the maintainer approves it.
4. After approval, publish with the approved release status and verify the downloads while signed out. [Test the public update check](DEVELOPMENT.md#manual-update-checks) from the preceding beta and switch the [README](../README.md#quick-start) and [installation guide](PREVIEW.md) to the verified files.

See the [published Beta 3 checks](VERIFICATION.md#beta-3), [Beta 2 checks](VERIFICATION.md#beta-2) and [beta 1 verification record](VERIFICATION.md#public-beta-verification).

### First week and rollback

- [ ] Check issues at 24 hours, 72 hours and seven days. Track reproduced defects, affected devices, successful clean installs and opt-in feedback without telemetry.
- [ ] For a serious regression, pause promotion, mark the affected version in the README and release notes, and direct users to the last known-good build. Provide [rollback and removal instructions](GUIDE.md#upgrade-roll-back-or-remove).
- [ ] Exit LoadOwl before replacing the binary. Keep old preferences for rollback and verify the startup path after switching versions.
- [ ] Publish a corrected version under a new tag. Re-run the failed scenario and the clean install check.

## Installation and updates

Beta 5 ships as a per-user Windows installer and a portable ZIP. The installed app can update in place. Portable users replace the files manually.

| Phase | Scope |
| --- | --- |
| A · [Installer preview](DEVELOPMENT.md#local-installer-preview) | Verified one-click installation, startup, shortcuts, launch and uninstall. |
| B · [Migration](DEVELOPMENT.md#portable-migration) | Verified portable startup migration, disabled startup, repair and retained monitor settings. |
| C · Update controls | Manual checks by default, optional daily checks and beta releases, dashboard notifications, release notes, skip and 24-hour reminders. |
| D · [In-app updates](UPDATES.md) | Recovery tested with a temporary signing key. A user action starts verification, installation, restart and recovery on failure. The tagged app embeds the production update key. |
| E · [Release packaging](RELEASING.md) | Tagged packaging and signing passed. CI tests disposable keys. Tagged releases require the production update key. Windows binaries remain unsigned. |
| F · [Beta 3](releases/v0.1.0-beta.3.md) | Published and verified. The main download now uses the latest installer. |
| F2 · [Beta 4](releases/v0.1.0-beta.4.md) | Published and verified. Correctness fixes for ranking, thermal warnings and update preferences. |
| F3 · [Beta 5](releases/v0.1.0-beta.5.md) | Published and verified. Utility bundle: spike recorder and alerts, battery estimates, attribution drill-down, resource pressure and CPU performance context. |
| G · Distribution | Evaluate WinGet and Microsoft Store packaging. |

## Deferred decisions

Windows code signing, WinGet and additional architectures remain open. Store packaging needs a separate LoadOwl identity. A driver, cloud dashboard, remote agent endpoint and unattended system changes are outside 1.0.

## Credit

LoadOwl builds on [Taskbar Monitor by Lâm Kiều](https://github.com/kieusonlam/taskbar-monitor) under the [MIT license](../LICENSE).
