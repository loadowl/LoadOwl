<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../assets/brand/wordmark-on-dark.svg">
  <img alt="LoadOwl" width="184" src="../assets/brand/wordmark-on-light.svg">
</picture>

**Your PC's vitals, right on the taskbar.**

# LoadOwl delivery plan

**Proposed on 16 December 2026** · [Phased requirements](PRD.md) · [Development notes](DEVELOPMENT.md) · [Privacy](../PRIVACY.md)

Ship a useful portable Windows 11 x64 monitor early. Launch 1.0 when a user can investigate a past slowdown, identify a likely cause and keep the evidence on their machine. The dates below are planning targets for one maintainer with access to a second display and a test laptop. Move the dates if a release check fails.

## Preview review

[Current verification](VERIFICATION.md) · [Proposed release notes](PREVIEW.md) · [Tested hardware](HARDWARE.md) · [User guide](GUIDE.md)

Checkpoint G covers the current portable development build. The numbered product phases below extend through 1.0. Dates are planning targets. The project still needs a version decision and maintainer approval before a release.

## Milestones

| Phase | Target | Deliverable | Evidence needed to advance |
| --- | --- | --- | --- |
| 0 · Foundation | Dec 16–18, 2026 | Independent source build, MIT credit, offline defaults | [Windows checks, measurements and limits](PHASE-0.md) |
| 1 · Taskbar | Dec 21, 2026–Jan 8, 2027 | Per-display bars and skins implemented for **0.1 preview** | [Phase 1 verification and remaining hardware coverage](PHASE-1.md) |
| 2 · Investigation | Jan 11–22 | Implemented for **0.2 alpha** with opt-in app ranking and native sensors | [Phase 2 checks and limitations](PHASE-2.md) |
| 3 · Sensors | Jan 25–Feb 5 | **0.3 alpha** with expanded sensors and optional battery impact | Laptop and desktop evidence, sensor source and confidence labels |
| 4 · History | Feb 8–19 | **0.4 beta** with opt-in local timeline | Reconstruct yesterday’s spike, validate retention, deletion and recovery |
| 5 · Agent access | Feb 22–Mar 5 | **0.5 beta** with optional read-only MCP | Offline client agrees with the UI, permissions and result limits tested |
| 6 · Release candidate | Mar 8–19 | **1.0 RC** with guided troubleshooting and final packaging | Seven consecutive days of dogfooding, clean install and rollback |
| 7 · Public launch | Mar 22, 2027 | **1.0** on GitHub Releases | Verify the public download and checksums on a fresh machine |
| 8 · Follow-up | Mar 23–Apr 5 | Stabilization and **1.1** proposal | Triage user reports, decide which reversible controls merit development |

Dates after January are in 2027. Each release needs a maintainer decision. No milestone implies an automatic publication.

## First work queue

| Order | Task | Finish condition |
| --- | --- | --- |
| 1 | Extend the [initial laptop baseline](PHASE-0.md#first-performance-baseline) | Complete the Task Manager visual check and repeat under controlled idle on laptop and desktop before release. Keep results local until sanitized. |
| 2 | Maintain [Windows CI](../.github/workflows/ci.yml) | Require locked tests, clean Clippy, a release build and fresh-profile and privacy checks on pull requests. |
| 3 | Shared sampling and primary or all taskbars · implemented | [Three-display check](DEVELOPMENT.md#multiple-taskbars) and automated tests confirm one sample per tick. |
| 4 | Individual selection, placement and skins · implemented | [Phase 1 results](PHASE-1.md) include placement, keyboard navigation, preview, reset and profile recovery. |
| 5 | Prepare the first preview | Repeat disruptive scenarios on dedicated hardware and complete the release checklist. |
| 6 | Expand the [native sensor checks](PHASE-2.md) | Verify additional laptop and desktop providers and test unplugged energy intervals. |

The maintainer owns code, review and release decisions. Testers supply opt-in compatibility reports. Power and temperature ship enabled alongside existing taskbar features. All other additions require opt-in from Settings. Application energy estimates depend on process identity from Phase 2. History and MCP consume the same validated samples as the UI.

## Release checklist

### Before tagging

- [ ] Clear every phase acceptance test in the [PRD](PRD.md). Attach reproducible steps, environment, expected and observed results to the milestone.
- [ ] Build from a clean checkout on Windows x64. Test fresh start, restart, startup opt-in, upgrade, exit and removal without admin rights.
- [ ] Test an offline session. Check outgoing connections, saved files and registry changes with history and MCP off, then on when available.
- [ ] Compare idle CPU, memory, disk writes and refresh timing with the baseline. Resolve regressions or document an approved budget change.
- [ ] Fix all blockers involving data exposure, data loss, misleading readings, startup crashes or inaccessible controls. List lesser limitations in release notes.
- [x] Review dependency licenses, upstream attribution, privacy text, screenshots and English and Vietnamese controls. Recheck the release build after version changes.
- [ ] Set the intended Cargo version and lockfile together. Test the exact commit and choose a matching version tag. Reserve stable tags for stable builds.

### Prepare and publish

- [ ] Push only the approved release tag. The [workflow](../.github/workflows/release.yml) tests, builds and creates a draft with `loadowl.exe`, its SHA-256 file, the MIT license and third-party notices.
- [ ] Write release notes covering changes, supported hardware, unsigned or signed status, known issues, upgrade, rollback and where to report bugs. Mark previews as prereleases.
- [ ] Check the draft assets on a clean machine. Compare `Get-FileHash .\loadowl.exe -Algorithm SHA256` with the detached checksum. Verify signature status separately.
- [x] Add a taskbar screenshot, a short diagnosis walkthrough using synthetic data and clear privacy controls. Remove identifying details. Include credit and MIT notice with distributions.
- [ ] Publish manually. Verify the public release page and asset download while signed out. Repeat the hash check, run the downloaded build, then update the README download link. Announce only after verification.

### First week and rollback

- [ ] Check issues at 24 hours, 72 hours and seven days. Track reproduced defects, affected devices, successful clean installs and opt-in feedback without telemetry.
- [ ] For a serious regression, pause promotion, mark the affected version in the README and release notes, and direct users to the last known-good build. For the first release, provide removal instructions.
- [ ] Exit LoadOwl before replacing the binary. Preserve user history. If an older version cannot read the database, leave it untouched and start in memory-only mode. Never silently downgrade a schema.
- [ ] Publish a corrected version under a new tag. Re-run the failed scenario and the clean install check.

## Deferred decisions

The initial distribution is a portable executable. Store packaging needs a separate LoadOwl identity. Decide on signing, WinGet and additional architectures after validating the portable release. A driver, cloud dashboard, remote agent endpoint and unattended system changes are outside 1.0.
