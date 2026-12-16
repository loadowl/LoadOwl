# Developing LoadOwl

Start with the [build instructions](../README.md#build-from-source). If another Rust distribution takes priority, select the installed stable MSVC toolchain for this PowerShell session. Use a fresh target directory when switching toolchains.

```powershell
$toolchain = Split-Path (rustup which --toolchain stable-x86_64-pc-windows-msvc rustc)
$env:Path = "$toolchain;$env:Path"
rustc -Vv
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo build --locked --release
```

Check that the host is `x86_64-pc-windows-msvc`. Exit your own running build before replacing it.

See the [Phase 0 verification record](PHASE-0.md) for offline tests, popup timing, counter comparison and overhead measurements. The account and event-trace scripts under `.github/scripts` run only on disposable GitHub-hosted Windows runners.

## Upstream

LoadOwl starts at [Lâm Kiều’s Taskbar Monitor](https://github.com/kieusonlam/taskbar-monitor/tree/e540ca1503c6f8cf6d845a14ad8360880537eb18). The original 12 commits, [MIT notice](../LICENSE) and screenshots are preserved. These implementation notes draw on the original contributor guide.

On a fresh clone, add the additional remote once. Skip the first command when the remote already exists.

```powershell
git remote add upstream https://github.com/kieusonlam/taskbar-monitor.git
git remote set-url --push upstream DISABLED
git fetch upstream --no-tags
git log --oneline HEAD..upstream/main
```

Review fixes on a topic branch and preserve attribution. Keep `main` tracking `origin/main`. Check changes for updater code, registry keys and publishing identity before merging. The upstream Store tools, original publisher identity, updater and assistant release presets remain in the imported history.

## Windows implementation notes

| Source | Responsibility |
| --- | --- |
| `src/main.rs` | Single instance, message loop, one-second sampling and overlay recreation |
| `src/metrics.rs` | PDH counters, DXGI adapters, memory and bounded graphs |
| `src/overlay.rs` | Taskbar position, visibility, menus and settings |
| `src/popup.rs`, `src/gdi.rs` | Detail panel, DPI scaling and double-buffered drawing |
| `src/i18n.rs` | English and Vietnamese strings via `tr!` |
| `src/autostart.rs`, `src/package.rs` | Startup preference and package detection |

Keep window calls on the UI thread. Start and Quick Settings can lift the taskbar into a higher z-order band. Keep the taskbar as the initial overlay owner and use the ordinary popup window to host menus. Preserve the recreation path when Explorer exits. The appbar subscription receives fullscreen notifications without reserving desktop space.

## Before merging

Run the tests and release build. Exercise the popup, fullscreen hiding, both positions, Start and Quick Settings and both languages. Check the single-instance behavior. Capture only the relevant app windows with private details removed. Follow the [release checklist](PLAN.md#release-checklist) before tagging.
