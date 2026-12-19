<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../assets/brand/wordmark-on-dark.svg">
  <img alt="LoadOwl" width="184" src="../assets/brand/wordmark-on-light.svg">
</picture>

**Your PC's vitals, right on the taskbar.**


# Release verification

## Beta 5

**19 December 2026 · Windows 11 x64 · [v0.1.0-beta.5](https://github.com/loadowl/LoadOwl/releases/tag/v0.1.0-beta.5)** · [Latest installer](https://github.com/loadowl/LoadOwl/releases/latest/download/LoadOwl-Setup.exe) · [Verification instructions](PREVIEW.md#files-and-verification)

GitHub published Beta 5 as a regular release from [34e16ca](https://github.com/loadowl/LoadOwl/commit/34e16ca2ec9bab765ce5f8af2888ffdcf8071a1b). The latest release endpoint returned that tag with both draft and prerelease flags off.

- [Windows CI](https://github.com/loadowl/LoadOwl/actions/runs/50479771323) passed Clippy, Windows tests, packaging, isolated installer and updater rehearsal, the hosted Explorer overlay check, fresh-account smoke test and privacy traces with network speeds off and on. The [tagged build](https://github.com/loadowl/LoadOwl/actions/runs/50480404639) passed packaging, signing rehearsal, installer and updater tests and the fresh-account smoke test before producing the signed draft.
- Offline `cargo test --locked` passed 75 tests with 13 opt-in tests excluded, including the isolated native Windows session. Clippy passed with warnings denied. New regression tests cover recorder persistence and contributor ranking, sustained-event capture, discarded sensor freshness, battery estimate formatting and model validation.
- Live app-counter check on Windows reported 111 valid CPU rates, 42 GPU-engine rates, 39 dedicated-VRAM readings and both physical-disk counters. Local Beta 5 release staging verified the portable executable (1,089,024 bytes hosted; local build 1,083,904 bytes) and embedded the production update key.
- Local package signing rehearsal passed simulated draft creation, refresh, tag, publication and digest checks, plus rejection of stale manifests, mismatched keys and tampering. [Update fixtures](../scripts/Test-Update.ps1) passed handoff commit/cancel, healthy update, restored startup exit/hang/wrong-hash/missing-setup/locked-checksum cases and backup retention on locked restore. [Installer tests](../scripts/Test-Installer.ps1) passed fresh install, removal, shortcut, startup opt-out and reinstall, in-place update, uninstall preferences and portable migration.
- All nine anonymous downloads through `releases/latest/download` matched GitHub’s published asset hashes. The three detached checksums matched, each ZIP entry matched its standalone file, and the signed manifest verified against the production key embedded in the published executable. Both Windows executables are unsigned.
- The [published update check](https://github.com/loadowl/LoadOwl/actions/runs/50481018687) reported Beta 4 up to date without beta opt-in and offered **View v0.1.0-beta.5** when **Include beta releases** was enabled. Beta 5 reported up to date with both settings. On a disposable Windows runner, setup installed Beta 4, a locked checksum file forced recovery to Beta 4 with preferences intact, and the retry upgraded in place to Beta 5, restarted and preserved app and beta preferences.

| Beta 5 file | Bytes | SHA-256 |
| --- | ---: | --- |
| `LoadOwl-Setup.exe` | 2,699,329 | `4c8fdec8efcad3bfd8dd51feec59b9344f60f3441ffa9a7186af835c07124896` |
| `LoadOwl-Portable-x64.zip` | 547,124 | `6e6a3e4223aaf386efc6c7d86bb93d2c5fe34d9a38b5427fe3fff3ed227dbda4` |
| `loadowl.exe` | 1,089,024 | `6e984ea8063c7390d92d291525fa80ab3063abe7b0aaf6d13579a8a86ea51051` |

The physical unplugged battery check remains tracked in [Hardware compatibility](HARDWARE.md#physical-hardware).

## Beta 4

**19 December 2026 · Windows 11 x64 · [v0.1.0-beta.4](https://github.com/loadowl/LoadOwl/releases/tag/v0.1.0-beta.4)** · [Installer](https://github.com/loadowl/LoadOwl/releases/download/v0.1.0-beta.4/LoadOwl-Setup.exe) · [Verification instructions](PREVIEW.md#files-and-verification)

GitHub published Beta 4 as a regular release from [4b5da3d](https://github.com/loadowl/LoadOwl/commit/4b5da3d853d3319ee2f55755d4963fb771fa1cd7). The latest release endpoint returned that tag with both draft and prerelease flags off.

- [Windows CI](https://github.com/loadowl/LoadOwl/actions/runs/50467702574) passed Clippy, Windows tests, packaging, isolated installer and updater rehearsal, the hosted Explorer overlay check, fresh-account smoke test and privacy traces with network speeds off and on. The [tagged build](https://github.com/loadowl/LoadOwl/actions/runs/50468258538) passed packaging, package signing rehearsal, installer and updater tests and the fresh-account smoke test before producing the verified signed draft.
- Offline `cargo test --locked`, Clippy with warnings denied and the isolated Windows session passed. Regression tests cover stale app snapshots and fresh baselines after an interruption, standalone ACPI heat levels, app **Sampling**, **Partial**, **Unavailable** and **Access denied** states, per-tag skips and reminders, and beta-only update offers. Live Windows app sampling also distinguished those statuses.
- [Update fixtures](../scripts/Test-Update.ps1) passed signature rejection, approval, cancellation, successful restart, rollback on startup failure and recovery after a locked checksum file. Local Beta 4 staging embedded the production update key and verified checksums, notices, ZIP contents and unsigned Windows executables.
- All nine anonymous downloads through `releases/latest/download` matched the published asset hashes. The three detached checksums matched, each ZIP entry matched its standalone file, and the signed manifest verified against the production key embedded in the published executable. Both Windows executables are unsigned.
- The [published update check](https://github.com/loadowl/LoadOwl/actions/runs/50469258986) reported Beta 3 up to date without beta opt-in and offered **View v0.1.0-beta.4** when **Include beta releases** was enabled. Beta 4 reported up to date with both settings. On a disposable Windows runner, setup installed Beta 3, a locked checksum file forced recovery to Beta 3 with preferences intact, and the retry upgraded in place to Beta 4, restarted and preserved app and beta preferences.

| Beta 4 file | Bytes | SHA-256 |
| --- | ---: | --- |
| `LoadOwl-Setup.exe` | 2,662,726 | `15341495b6ed1c85990b438376f85d1ce921204a3c9122081de8cbd0cd563f36` |
| `LoadOwl-Portable-x64.zip` | 497,194 | `f2c3a91b7ba60495c3ab8913675054714dd8322ed80b61be92dd8c29c267b8dc` |
| `loadowl.exe` | 985,088 | `5bee6ac9a013db7e9fec7ab714d9193b68669d0af557904864b1c1bb71bce6c7` |

## Beta 3

**17 December 2026 · Windows 11 x64 · [v0.1.0-beta.3](https://github.com/loadowl/LoadOwl/releases/tag/v0.1.0-beta.3)** · [Installer](https://github.com/loadowl/LoadOwl/releases/download/v0.1.0-beta.3/LoadOwl-Setup.exe) · [Verification instructions](PREVIEW.md#files-and-verification)

GitHub published Beta 3 as a regular release from [fc66e83](https://github.com/loadowl/LoadOwl/commit/fc66e83890f563af1bdfdd73bd1b693017cc292a). The latest release endpoint returned that tag with both draft and prerelease flags off.

- [Windows CI](https://github.com/loadowl/LoadOwl/actions/runs/50058029847) and the [tagged build](https://github.com/loadowl/LoadOwl/actions/runs/50059356799) passed. A standard Windows account ran the published Beta 2 binary, migrated its sign-in entry through setup, retained preferences, started the installed app and removed it.
- The [public update check](https://github.com/loadowl/LoadOwl/actions/runs/50060983464) opened **Settings → About → Check for updates** in both published executables. Beta 2 offered **View v0.1.0-beta.3**. Beta 3 reported **You’re up to date**.
- All nine anonymous downloads through `releases/latest/download` matched the release asset hashes. The three detached checksums matched, and each of the ZIP’s four files matched its standalone download. The signed manifest verified against the production key embedded in the executable. Both Windows executables are unsigned.
- [Isolated updater tests](../scripts/Test-Update.ps1) restored the previous build on a startup exit, hang, app hash mismatch and missing installer. A locked file preserved the backup. Beta 2 requires a one-time installer run. The first live in-app upgrade requires a release newer than Beta 3.

| Beta 3 file | Bytes | SHA-256 |
| --- | ---: | --- |
| `LoadOwl-Setup.exe` | 2,661,128 | `18f3a2ccb9d8e6a1f2dc3473abfba872dbcf4e9ebdc6a4785069d316db915ffc` |
| `LoadOwl-Portable-x64.zip` | 495,093 | `5f57ea7bc14c7bf9ef83fafa28019508bc668004cdb90c8f4342e918ad08064e` |
| `loadowl.exe` | 982,016 | `ceffe9dde8e02771dd5e53563c737bb82d84db7af17256c2520d223d7216da0e` |

## Beta 2

**17 December 2026 · Windows 11 x64 · [v0.1.0-beta.2](https://github.com/loadowl/LoadOwl/releases/tag/v0.1.0-beta.2)** · [Download and verify](PREVIEW.md#files-and-verification) · [Reproduction steps](DEVELOPMENT.md#performance-verification)

- Published beta 2 from [016624a](https://github.com/loadowl/LoadOwl/commit/016624a1127b25fd71fc73ee8a014ba45f23186c). [Windows CI](https://github.com/loadowl/LoadOwl/actions/runs/50026544826) and the [tagged build](https://github.com/loadowl/LoadOwl/actions/runs/50027383378) passed, including fresh-account testing. Both monitoring traces recorded zero new files, writes or network events with network speeds disabled and enabled.
- Promoted beta 2 to a regular GitHub release without changing the tag or binaries. Verified the [Beta 2 release](https://github.com/loadowl/LoadOwl/releases/tag/v0.1.0-beta.2), feed and all four latest download links without authentication. All four files matched GitHub’s digests and the approved draft. The unsigned x64 executable is 828,416 bytes (809 KiB). SHA-256 `f9608cd293b82d63fbddd0b81af76414e5c080884dffa8de79a40f992dd9dd72` matches the detached file and the release job.
- The [published update check](https://github.com/loadowl/LoadOwl/actions/runs/50029400202) launched both downloaded executables on a disposable Windows runner. In **Settings → About**, beta 1 showed **Update available on GitHub Releases** and **View v0.1.0-beta.2**. Beta 2 reported it was up to date. The check ends before opening a browser or installing files.

| Local check | Observation |
| --- | --- |
| Locked offline builds | Clippy passed with warnings denied. Debug and release each passed 62 tests with nine opt-in tests excluded. |
| Additional Windows checks | Eight opt-in tests passed in sequence, including live adapter counters, hardware readings, grouped apps, CPU workload, counter sampling and connected display layout. The visible Explorer overlay test runs separately on the disposable [Windows CI runner](../.github/workflows/ci.yml). |
| Default idle sample | The optimized test host on a private desktop averaged 0.0163% of machine CPU and reached 8.28 MiB peak private memory over 60 seconds. |
| Dashboard through synchronous paint | 30 opens, 4.13 ms median and 5.80 ms p95. Physical display latency is outside this measurement. |
| Portable staging | Local unsigned x64 executable, 823,808 bytes (804.5 KiB). The detached checksum, MIT license and notices for 16 dependencies passed the [packaging checks](../scripts/Stage-Portable.ps1). Use the matching checksum from the hosted build for downloaded files. |
| Exit confirmation | The private desktop exercises the native dialog from the menu and dashboard. Cancel, Esc, closing the dialog and pressing Enter at the default focus keep both widgets running. Sampling continues. Explicit confirmation closes both widgets. |
| Documentation | Captured the native controls and rendering paths with synthetic data on a private Windows desktop. [Layout comparison](widget-layouts.png) · [Narrow dashboard](dashboard-narrow.png) · [About version](settings-about.png) |

The idle and dashboard timings were recorded before adding the exit confirmation. This short run supplements the [15-minute baseline](PHASE-0.md#first-performance-baseline). The counter sampling test does not establish visual agreement with Task Manager. The [open hardware checks](#remaining-hardware-checks) still apply. The A–C entries immediately below describe the review after beta 1. The older entries beginning with [public beta verification](#public-beta-verification) record their original builds and feature defaults.

## Phase C interface checks

Beta 2 includes the following checks in `cargo test --locked`.

- Fit Settings inside a small work area on a secondary display with negative coordinates. On the isolated desktop, shrink the actual Settings window, check both native scrollbars, tab to Reset and scroll with the wheel.
- Rotate a simulated taskbar to a side edge and back. Check preview placement, threshold drafts across unit changes, focus after a validation error and the opacity value during a drag. Switch to high contrast and back to verify the original opacity survives.
- Check the dashboard and sensor view at 100%, 125%, 150%, 200% and 225% scale. Verify the sensor rows and navigation fit a short window and Page Down and Page Up use the visible row count.
- Distinguish an unverified CPU sensor from missing data on verified firmware. Preserve independent rated limits. Re-select the Apps tab while filtering and check that the query survives.

These tests simulate monitor rotation. The [physical checks](#remaining-hardware-checks) are tracked separately.

## Phase B performance checks

Beta 2 keeps the one-second widget refresh. These checks exercise the work done at each refresh.

- Render identical taskbars from one surface, change scale and opacity, then resize repeatedly. The cache keeps at most four surfaces and releases unused ones. Dashboard tests change the number of core bars, work area and sensor view to check when the height needs measuring again.
- Read one adapter on a stable connection. Simulate a route change, manual selection, failed counter read, offline period and missing notifications. Check that the first valid interval after a change has the correct baseline.
- Group GPU counters by adapter and physical engine, including valid zero values. Verify that a missing sensor stays pinned and unavailable.
- Minimize Settings with Apps open, confirm the worker and results are gone, then restore. The first restored sample has no CPU rate. The search filter remains active.

Use the [development checks](DEVELOPMENT.md) for live counter comparisons. For comparable idle measurements, run the optimized isolated Windows session with both `LOADOWL_MEASURE_IDLE` and `LOADOWL_MEASURE_UI` set to `1`. It samples private memory and CPU for 60 seconds and times 30 dashboard openings through paint. Keep these results separate from longer measurements and observations on an active desktop.

## Phase A reliability checks

The reliability review added the following regression checks for beta 2.

- An isolated Windows desktop and temporary registry test a partial monitor inventory at startup, returning to a saved custom selection, a missing taskbar, and restoring the previous choice after a restart.
- The same session tests startup path repair and opt-out, switching tabs with unsaved thresholds, changing temperature units and a sensor row moving between mouse down and mouse up.
- Sampler tests cover a missing counter, a true zero, a long sampling gap, resume and simulated graphics adapter replacement or reordering. A disconnected taskbar measurement worker retries with a delay. A busy worker stays in place.
- Run `cargo test --locked` for these checks. Simulations leave the physical monitor arrangement and sleep state alone. The separate connected-taskbar check requires exiting the running widget.

## Public beta verification

[LoadOwl v0.1.0-beta.1](https://github.com/loadowl/LoadOwl/releases/tag/v0.1.0-beta.1) uses commit [2fb7fb2](https://github.com/loadowl/LoadOwl/commit/2fb7fb2d61c7f0ed7a34e93217725a63258f7593). [Windows CI](https://github.com/loadowl/LoadOwl/actions/runs/49914121607) and the [release workflow](https://github.com/loadowl/LoadOwl/actions/runs/49915064914) passed. The tagged binary passed a fresh-account test. The two CI monitoring traces recorded zero new files, writes and network events with network speeds off and on.

- Checked the release page, release feed and four downloads without signing in. All four files matched GitHub’s digests. The unsigned Windows x64 executable was 704,000 bytes. Its [SHA-256](https://github.com/loadowl/LoadOwl/releases/download/v0.1.0-beta.1/loadowl.exe.sha256) matched both the detached file and the release build log.
- A running copy with the same hash displayed the taskbar widget, dashboard and About page. A second launch exited successfully. The manual update check reported “You’re up to date.”

## First beta

**17 December 2026 · Windows 11 x64 · `0.1.0-beta.1`**

- The 48 px Windows taskbar reference showed a 38 px hover surface. The light widget retains the half-opacity white tint. The dark tint and inactive tracks are lighter to distinguish them on gray taskbars. High contrast keeps a solid surface.
- In a private Windows desktop test with simulated button bounds at 96 DPI, the side widget occupied x = 5–42 on the left and x = 1877–1914 on the right. Switching to bottom, top and bottom in one process placed the 38 px widget 5 px from both edges each time.
- [Widget examples](GUIDE.md#widget-layouts) use the Windows renderer with sample data. The horizontal and vertical comparisons use simulated taskbar backgrounds. The tests cover full opacity for text and meters and rounded corners for the background.
- Clippy passed with warnings denied. All 44 standard tests passed in debug and release. Connected layout and Explorer tests passed. The local portable widget measured 209 × 38 px at y = 1037 on a bottom taskbar spanning y = 1032–1079. See the [remaining physical checks](#remaining-hardware-checks).

## Responsive taskbars

**17 December 2026 · Windows 11 x64 · Development build**

- On the physical left taskbar at 96 DPI, Explorer reported a 48 × 1080 px tray. The last app button ended at y = 715 and notifications began at y = 830. The inset widget measured 40 × 108 px at x = 4, y = 719. The dashboard opened at x = 56. The earlier window occupied the entire taskbar width.
- A private desktop with simulated button bounds exercised the left and right edges, then bottom, top and bottom again in one process. The right-side panel stopped 8 px before the taskbar. The horizontal widget returned to 40 px high. This simulation covers repositioning. Physical right-side switching and Explorer animation timing still need a live check.
- Tests cover offsets and margins at 100%, 125%, 150%, 200% and 225% scaling. The [reference renders](GUIDE.md#vertical-taskbars) compare four widths. In the 2× image of the 32 px case, eight blank pixel rows separated the CPU and GPU percentages from their bars. The light and dark foreground pixels were unchanged after rounding the surface.
- The final local build passed Clippy with warnings denied, 43 tests in each of debug and release, and the connected layout and taskbar checks. On the physical bottom taskbar the 209 × 40 widget ended at x = 1595 and the notification area began at x = 1603. The unsigned 683 KiB portable executable matched its staged checksum.
- Before the final corner and transition changes, the live vertical build averaged 0.0594% of machine CPU over 60.8 seconds. Peak sampled private memory was 10.51 MiB across 30 polls. This is a short interactive check. The longer idle and desktop comparisons below remain open.

## December preview

**17 December 2026 · [b909110](https://github.com/loadowl/LoadOwl/commit/b90911077f55031d77c7f343b266fdf877d8a509) · Before vertical taskbar support**

The [Windows CI run](https://github.com/loadowl/LoadOwl/actions/runs/49900764074) passed Clippy, 37 standard tests, portable packaging, Explorer placement, fresh-account startup and opt-out persistence, and recovery after an Explorer restart. With network speeds disabled and enabled, both hosted traces recorded zero new files, file writes and network events for LoadOwl. The trace controls fired. These observations exclude registry settings and an explicit update check.

Local debug and release suites each passed 37 tests. Eight additional checks covered live counters, workload ranking, the network reader, layout and sensors. Across 59 paired observations, mean differences from Windows were +0.13 percentage points for CPU busy time, +0.07 for processor utility and 0.00 for RAM at two-decimal precision.

On a private desktop the default collectors averaged 0.0179% machine CPU and peaked at 8.04 MiB private memory in 60.1 seconds. Thirty popup opens through synchronous paint measured 8.08 ms median and 10.54 ms p95. The local unsigned executable was 635 KiB. The running portable app measured 0.0268% machine CPU and 9.4 MiB peak sampled private memory over a separate minute.

## Four widget layouts

**17 December 2026 · Windows 11 x64 · Local development build**

- With fixed sample readings, the application renderer reproduced the [four light and dark previews](widget-layouts.png) at 96 DPI. Both comparison images had the same SHA-256 digest. The reference includes a simulated Windows language indicator.
- Switched through every layout in the running portable app. With CPU, GPU, RAM and temperature visible, A, B and D measured 209 × 40 pixels. C measured 185 × 40. Screen captures confirmed flat edges without a window frame or drop shadow. The GPU dashboard retained VRAM and shared memory with the 3D meter removed.
- The isolated desktop verified the new defaults, layout controls, per-display persistence, malformed layout fallback and reset. The actual display kept its existing accent and spacing. All 37 standard tests passed in debug and release. Clippy passed with warnings denied. Connected placement and layout checks passed on one physical taskbar. The unsigned portable build measured 650,240 bytes and matched its checksum.

## Compact taskbar and General settings

**17 December 2026 · Windows 11 x64 · Local development build**

- The live widget at 96 DPI went from 471 × 36 to 278 × 40 pixels with the same five metric selections. Both device temperatures matched the dashboard in the observed sample. The compact dark example with power hidden and network speeds visible measures 253 × 40 pixels. Network speeds remain optional.
- The live Settings window showed Start with Windows checked under Network speeds. The per-user startup entry matched the quoted path of the running portable build. On a private desktop, the startup test covered removal, repeat initialization and re-enabling. No sign-out or restart was performed.
- Reviewed the General, Taskbar, Sensors, Apps and About pages, including keyboard focus, preview sizing, sensor sources and the expanded General layout at 760 × 560 in English and Vietnamese. Checked the dashboard, source picker and menu labels against the widget. The live preview and the widget use the same renderer.
- Clippy passed with warnings denied. All 37 standard tests passed in debug and release, including text sizing at eight scale factors from 100% to 300%. The two additional connected taskbar and layout tests passed. The 648,704-byte portable build matched its checksum. The revised fresh-account check subsequently passed in the [December preview](#december-preview).

## About and GitHub links

**17 December 2026 · Windows 11 x64 · Local development build**

- All 43 local tests passed. Debug and release each passed 34 standard tests. Seven additional live checks passed in release, plus connected taskbar placement and Windows counter comparison in debug. Clippy passed with warnings denied.
- Checked the [About tab](settings-about.png) with Apps hidden and visible. Simulated releases exercised newer versions, prereleases, empty and malformed responses, and a failed worker. Verified the available-update layout at minimum window size in English and Vietnamese.
- The manual check in the running portable app received the private repository response and offered the GitHub Releases page. Checked the five browser destinations and draft prompts in source. No issues, stars or releases were created. A live newer public release remains untested.
- The 60-second default run measured 0.0179% machine CPU and 7.28 MiB peak private memory. Thirty popup opens through synchronous paint measured 7.59 ms median and 11.39 ms p95. The unsigned portable executable matched the staged checksum at 644,096 bytes.

## Dashboard temperatures

**17 December 2026 · Windows 11 x64 · Development build**

- All 41 local tests passed. Debug and release passed the 32 standard tests. Seven additional checks ran in release and two in debug. Clippy passed with warnings denied. The Windows comparison used 59 paired samples. Mean differences in percentage points were −0.002 for processor utility, +0.058 for busy time and +0.009 for RAM.
- On the [verified ASUS firmware](HARDWARE.md#dashboard-temperatures) the dashboard showed 48°C for CPU · THRM alongside a Windows thermal counter of 48.1°C. Another sample showed 47°C current and 48°C peak. The Radeon driver exposed current temperature but returned no rated limit. The live dashboard measured 664 × 443 pixels with the C: widget on. The expanded table retained source and reading values with no age column.
- The tests cover separate source peaks, expired samples, rejected limits, model matching, custom thresholds and temperature highlighting. A private desktop used synthetic hot readings to check warning and critical colors, Fahrenheit conversion and English and Vietnamese layouts.
- A 60-second private desktop run with default settings recorded 0.0171% machine CPU and peak private memory of 7.44 MiB. Under concurrent development load, 30 opens through synchronous paint measured 15.99 ms median and 39.06 ms p95. A separate 30-open repeat measured 16.76 ms median and 27.43 ms p95. The unsigned 604,672-byte executable matched the staged checksum.

## Optional C: widget

**17 December 2026 · Windows 11 x64 · Development build**

- All 38 local tests passed. Both debug and release passed 29 standard tests. Seven additional live checks ran in release, plus two in debug for Explorer placement and the counter comparison. Clippy passed with warnings denied.
- With default settings on a private desktop, a 60.1-second sample measured 0.0146% average machine CPU and 7.50 MiB peak private memory. Across 30 opens through synchronous paint, median latency was 6.57 ms and p95 was 10.80 ms. The unsigned x64 executable measured 590,336 bytes (576.5 KiB) and matched its detached SHA-256 checksum.
- The live dashboard on one 96 DPI taskbar measured 664 × 421 pixels with the widget off and 664 × 435 with it on. Capacity, used space, available space and percentage matched Windows DriveInfo at the displayed precision. The public screenshots use sample values.
- A hidden startup test reproduced a first-click Settings window that remained invisible. After the fix, the first click opened Settings on a fresh launch. The C: checkbox persisted across restart. A second launch exited with code zero and the original overlay remained responsive.
- Local tests cover zero and inconsistent capacities, full, empty and multi-terabyte volumes, failed reads, refresh timing and clearing the cached sample. The private Windows desktop exercises the widget with and without hardware sensors and verifies that the expanded sensor view skips the disk query.
- The Windows counter comparison matched 59 pairs within 500 ms. The mean differences in percentage points were +0.011 for processor utility, +0.020 for busy time and −0.008 for RAM. This compares independent counter samples. The visible Task Manager check remains open.
- The [C: preview build](https://github.com/loadowl/LoadOwl/actions/runs/49881554959) passed hosted CI. With the user's saved preferences and a two-minute warmup, the running executable averaged 0.0404% machine CPU over 900 seconds. Peak private memory was 11.75 MiB. None of 180 polls found a TCP or UDP endpoint. Windows recorded 15 write operations totaling 252 bytes across all I/O types. The counters cannot distinguish file writes from other I/O. This measurement predates the temperature table.
- The [first Windows CI run](https://github.com/loadowl/LoadOwl/actions/runs/49879824050) covered the dashboard layout. The next build added the opt-in setting and startup fix.

## Compact dashboard and taskbar settings

**17 December 2026 · Windows 11 x64 · Local preview**

- All 27 standard tests passed in debug and release. Seven additional checks passed in release, including live sensors, network counters and app ranking. Two more passed in debug on the same source, covering the connected Explorer taskbar and 60 one-second Windows counter comparisons. Clippy passed with warnings denied. Hosted CI has not run for this local preview.
- The private desktop tests covered two simulated taskbars, conditional sections, keyboard navigation, source labels, live settings changes and persisted preferences. The physical test used one taskbar at 96 DPI. On the running portable build, the dashboard measured 664 × 421 pixels with core bars and network speeds off. The previous dashboard measured 664 × 529 pixels with the same display settings.
- A 60.1-second private desktop sample measured 0.0187% average machine CPU and 7.78 MiB peak private memory. Across 30 opens through synchronous paint, median latency was 5.88 ms and p95 was 8.61 ms. Other tests ran concurrently during the sample. These short checks cover responsiveness and resource budgets. A controlled comparison would require repeating the longer idle run.
- The unsigned 587,776-byte (574 KiB) x64 executable matched the release build and its detached SHA-256 checksum. The local review build was launched without changing startup settings. The release rehearsal below applies to Phase G.

## Simplified dashboard

**16 December 2026 · Windows 11 x64 · Local preview**

- The locked release suite passed 27 standard tests and eight additional local checks. The debug suite and Clippy passed. The connected Explorer overlay test and hosted CI remain separate from this local run.
- The private Windows desktop exercised the Settings and Exit LoadOwl buttons, a cancelled click, focus navigation, disabled sensors and closing two overlays. The live ranking check verified the controlled workload rose and fell. The settings window receives grouped app totals.
- A 60.1-second private desktop sample recorded 0.0097% average machine CPU and 7.44 MiB peak private memory. Across 30 popup opens through synchronous paint, median latency was 10.74 ms and p95 was 13.80 ms. The same laptop and test method were used for Phase G.
- The unsigned 581 KiB executable passed its detached checksum. The release rehearsal and hosted traces below describe the previous build.

## Phase G verification

**16 December 2026 · Windows 11 x64 · 0.1.0-dev · Historical checkpoint**

[Hardware tested](HARDWARE.md) · [Preview notes](PREVIEW.md) · [Release checklist](PLAN.md#release-checklist) · [Windows CI](https://github.com/loadowl/LoadOwl/actions/workflows/ci.yml)

The remaining Phase G measurements describe [2a8c65b](https://github.com/loadowl/LoadOwl/commit/2a8c65b61de331d07cd4debd12b9a5d8a386f163). That build included process and service inspection and optional third-party sensor readers, which were later removed. See the [guide](GUIDE.md) for current features and the [roadmap](PLAN.md) for release status.

## What passed

| Check | Result |
| --- | --- |
| Build | Stable Rust 1.99.1 MSVC on Windows x64. Clippy with warnings denied, locked debug and release tests, offline release build with cached dependencies. |
| Test coverage | 32 standard tests in each local profile. 10 additional release tests ran locally and the remaining Explorer overlay test ran on the hosted VM. This covers 43 distinct tests. |
| Taskbars | Both network-enabled densities fit on the laptop at 96 DPI. The hosted Explorer test found one visible overlay and three shared samples across three ticks. The [earlier physical test](PHASE-1.md) covers three displays. |
| Activity | All 321 service names from Windows Service Control Manager matched `Get-Service`, including 160 stopped services. One startup configuration was inaccessible. A separate sample returned 500 CPU rates, 55 GPU rates, 161 service links and two physical disk counters. Counts vary with system activity. |
| Sensors and network | Live Wi-Fi counters, sampler restart and Windows power and temperature checks passed. APU and Socket Power merged on the fifth changing match. The detailed panel retained both. External publisher data and disconnect scenarios used test inputs. |
| Artwork and documentation | All eight embedded icon images from 16 through 256 pixels matched their source PNGs by SHA-256. The common controls manifest was present. Checked Markdown links within the repository and all 17 app screenshots. The images use native controls and sample values on a private Windows desktop. |

### Disposable Windows runner

The [Windows CI rehearsal](https://github.com/loadowl/LoadOwl/actions/runs/49862651810) built from a clean checkout. A fresh standard account passed first launch, duplicate exit, restart from a user-owned folder, preservation of simulated legacy preferences and removal. The private desktop exercise covered menu interaction, startup opt-in, exit and endpoint checks. A separate test restarted Explorer and checked overlay recovery on the disposable VM.

Three [kernel traces](../.github/scripts/Test-Privacy.ps1) covered 22 seconds each, including startup. File and network controls fired in each trace. Named pipes are counted separately from other writes.

| Configuration | New files | Other file writes | Named pipe writes | Network events |
| --- | ---: | ---: | ---: | ---: |
| Defaults | 0 | 0 | 0 | 0 |
| Network speeds on | 0 | 0 | 0 | 0 |
| Both CPU inputs on, no publishers | 0 | 0 | 0 | 0 |

These traces cover the LoadOwl process during the observed intervals. They exclude registry settings and the behavior of separate hardware applications. See [privacy](../PRIVACY.md) for stored preferences.

## Footprint

The reference machine was the [ASUS ProArt PX13](HARDWARE.md) on AC with the Standard power plan. Process CPU is a percentage of the whole machine across 32 logical processors. These are measurements on one machine with other applications running.

| Scenario | Average CPU | Peak private memory | Duration |
| --- | ---: | ---: | ---: |
| [Phase 0](PHASE-0.md#first-performance-baseline), one overlay | 0.0091% | 7.99 MiB | 900 s |
| Phase G release test host, private desktop | 0.0114% | 8.11 MiB | 60.1 s |
| Running desktop session, one taskbar | 0.0696% | 13.71 MiB | 900 s |

The private desktop used one stand-in taskbar, five warmup ticks and the default collectors. Across 30 opens, the popup took **8.72 ms median and 11.91 ms p95** through synchronous paint. Physical display latency is excluded. The first measured shared interval was 878 ms and the next eight ranged from 990 to 1,011 ms.

[Measure-LoadOwl.ps1](../scripts/Measure-LoadOwl.ps1) sampled the already running Phase F executable once a second after two minutes of warmup. It used busy time, native sensors, a manually selected power meter and enabled activity tabs. Network speeds and external hardware readers were off. This was an active desktop session during development. Across 900 samples the process used 20.03125 CPU seconds and averaged 10.77 MiB private memory. None of 180 endpoint polls found TCP or UDP activity for the process. Polls can miss short connections. The process counters recorded 14 write operations totaling 247 bytes across all I/O, including devices and pipes. Those counters cannot attribute writes to files.

The observed values fall below the proposed 1% CPU, 40 MiB private memory and 200 ms p95 limits. The runs use different features, displays and sampling periods. They cannot establish a controlled regression rate.

## Compare readings with Windows

[Compare-Counters.ps1](../scripts/Compare-Counters.ps1) captured 60 samples from each reader. It paired 59 LoadOwl observations with the closest Windows reading within 500 ms. These figures measure the whole system, including other applications.

| Metric | LoadOwl mean | Windows counter mean |
| --- | ---: | ---: |
| CPU busy time, default | 20.603% | 20.386% |
| Processor utility, optional | 16.049% | 15.905% |
| Physical RAM in use | 42.234% | 42.216% |

The two CPU modes measure different quantities. Matching averages help check sampling and conversion. They do not validate every instant or the exact values visible in Task Manager.

## Packaging rehearsal

[Stage-Portable.ps1](../scripts/Stage-Portable.ps1) produced an unsigned x64 executable of **657,408 bytes (642 KiB)**, a detached SHA-256 file, the unchanged upstream MIT license and third-party notices covering 15 locked dependencies. The version check accepted a matching test string and rejected a mismatch. No tag was pushed. [Reproduce the build](DEVELOPMENT.md#stage-a-local-preview) and [check the staged files](PREVIEW.md#files-and-verification).

The following SHA-256 identifies this local development copy only. A separately built preview must be checked against its own published checksum.

```text
d665b002f51e443f8db3032d90c984338f3e0a0cd2444434f4917701f535d0d4
```

## Remaining hardware checks

- Compare a stable workload with visible Task Manager totals. The local window was minimized and its totals were inaccessible to the standard-user test. Repeat the two-minute warmup and 15-minute controlled idle test on a laptop, a separate desktop and two active displays.
- Use a dedicated offline session for disconnected startup. This run kept the workstation connected. Repeat physical docking, primary display changes, contrast themes, sleep, resume and AC removal on a test setup. Simulations cover only part of this matrix.

The [1.0 acceptance tests](PRD.md) for saved history, agent access and extended daily use belong to later milestones.
