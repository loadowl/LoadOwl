# Phase 0 verification

[Latest Windows installer](https://github.com/loadowl/LoadOwl/releases/latest/download/LoadOwl-Setup.exe) · [Current verification](VERIFICATION.md#beta-3)

16 December 2026 · Windows x64 · LoadOwl 0.1.0-dev · [Passing Windows run on d9c3502](https://github.com/loadowl/LoadOwl/actions/runs/49769139816)

[Requirements](PRD.md#phase-0--independent-foundation) · [Windows CI](https://github.com/loadowl/LoadOwl/actions/workflows/ci.yml) · [Reproduction steps](#reproduce)

This record describes the original build. The [beta 2 measurements](VERIFICATION.md#beta-2) use the current default collectors, including network speeds. See [startup and removal](GUIDE.md#choose-what-runs) before running a new copy.

## Portable build

A fresh export of `8e248a3` built offline from the lockfile with cached dependencies, stable Rust 1.99.1 and the MSVC toolchain. The executable was 241,152 bytes. A second launch returned 0 and left one running instance. That instance stayed up through a 25-second check with zero process write operations or TCP/UDP endpoints observed. The test left no LoadOwl preferences behind.

All four automated tests passed, including the real Windows sampler and an isolated Win32 session. The separate minute-long comparison test runs on demand. Clippy passed for all targets with warnings treated as errors. The [MIT notice](../LICENSE) matches [Lâm Kiều's original](https://github.com/kieusonlam/taskbar-monitor/blob/e540ca1503c6f8cf6d845a14ad8360880537eb18/LICENSE) byte for byte.

## Accounts and privacy

- [Windows CI](../.github/workflows/ci.yml) runs on pull requests, pushes to main and manual dispatch. The [fresh-profile check](../.github/scripts/Test-FreshAccount.ps1) uses a temporary standard user on a disposable runner. It launches the portable executable twice, verifies startup defaults and polls for TCP/UDP endpoints. When Explorer denies window ownership, LoadOwl can now create its overlay without that owner.
- The [session test](../src/overlay/tests.rs) runs on a private desktop with a disposable registry root. It exercises the actual menu commands, including startup opt-in, the quoted executable path and removal, both positions, display choices, languages, popup visibility and exit. It checks that sentinel Taskbar Monitor preferences and startup values survive. It verifies the quit message and reacquires the instance lock. There is no sign-out or reboot.
- A [22-second kernel trace](../.github/scripts/Test-Privacy.ps1) on the disposable runner covered portable startup and steady sampling. Both positive controls fired. [The trace step](https://github.com/loadowl/LoadOwl/actions/runs/49769139816/job/153323117811) counted 3,752 opens and zero new files, writes or network events for LoadOwl. The runner discards the trace. The count excludes the PowerShell host's control file and loopback connection.
- The offline build, runtime trace and source inspection found no network dependency for monitoring. The workstation stayed connected. Endpoint polling alone can miss short connections. Only explicit preferences and startup choices persist in the [documented registry locations](../PRIVACY.md).

## First performance baseline

The reference laptop ran Windows 11 Home build 26300 on AC with the Standard power plan, Ryzen AI Max+ 395, Radeon 8060S, 32 logical processors and about 112 GiB of visible RAM. Three screens were attached in a horizontal layout, two at 2048 × 1152 and one at 1280 × 800 in logical coordinates. One primary overlay showed CPU, GPU and RAM. The panel stayed closed and history stayed in memory. Other applications remained active.

| Measure | Observed | Proposed budget |
| --- | ---: | ---: |
| Average CPU across all logical processors | 0.0091% | Below 1% |
| Mean / peak private memory | 7.70 / 7.99 MiB | Below 40 MiB |
| TCP/UDP endpoint polls with a match | 0 of 180 | 0 |
| Median / p95 panel open through synchronous paint | 4.72 / 6.02 ms | p95 below 200 ms |
| Eight consecutive timer intervals | 993–1,015 ms | About 1 second |

The 15-minute run on `62893ff` followed two minutes of warmup. It collected 900 samples and counted 2.609375 CPU seconds. Process I/O included 43 writes totaling 716 bytes. Those counters include device and pipe operations and cannot identify a file. The separate kernel trace above checked file activity on another system. The 30 panel opens and timer measurements used the clean release test build at `8e248a3` after the startup fix. The paint measurement excludes physical display latency.

The final [Phase 0 build at `11da877`](https://github.com/loadowl/LoadOwl/actions/runs/49769825702) repeated the 30 opens with a median of 5.08 ms and p95 of 8.37 ms. Its executable was 241,152 bytes (235.5 KiB). The README pairs this repeat with the original 15-minute CPU and memory results.

## Counter comparison

The [comparison script](../scripts/Compare-Counters.ps1) paired 60 one-second LoadOwl samples with independent PowerShell `Get-Counter` readings within 500 ms. Mean values below are rounded to two decimal places. The Windows RAM reference used Available Bytes and the OS-visible memory size.

| System metric | LoadOwl sampler | Windows reference |
| --- | ---: | ---: |
| CPU utility | 11.66% | 11.63% |
| CPU busy time (diagnostic) | 7.80% | 7.78% |
| Physical RAM in use | 42.88% | 42.87% |

These are system totals. The CPU budget above measures only the LoadOwl process. Task Manager ran at higher integrity with its totals outside the visible area. A direct on-screen comparison remains open.

The Phase 0 build preferred Processor Utility, which reflects processor performance, and fell back to Processor Time, which measures busy time. Phase B makes busy time the default. A different CPU definition, rounding and refresh boundaries can change the number shown in Task Manager. RAM uses total and available physical memory. GPU shows the busiest engine on the selected adapter.

## Reproduce

Use [the development toolchain](DEVELOPMENT.md) and PowerShell 7. Fetch the locked dependencies once before working offline. With no other LoadOwl running, use the following commands from the repository root.

```powershell
cargo fetch --locked
cargo clippy --offline --locked --all-targets -- -D warnings
cargo build --offline --locked --release
$env:LOADOWL_MEASURE_UI = '1'
try { cargo test --offline --locked --release -- --nocapture }
finally { Remove-Item Env:LOADOWL_MEASURE_UI }
.\scripts\Compare-Counters.ps1
$app = Start-Process .\target\release\loadowl.exe -PassThru
.\scripts\Measure-LoadOwl.ps1 -ProcessId $app.Id
```

Select **Exit** after measuring. The comparison script uses English Windows counter names. For a direct visual comparison, open **Task Manager → Performance** at normal refresh, hold the workload steady and run `cargo test --offline --locked -- --exact metrics::tests::compare_task_manager --ignored --nocapture`. Match the on-screen values to nearby timestamps and compare interval averages. Keep raw machine data local.

## Coverage limits

The first baseline covers one laptop at ordinary background load. The release matrix still calls for controlled idle runs on a laptop and separate physical desktop, a two-display repeat and a saved-history repeat once supported. The hosted Windows VM supplies compatibility checks only. These measurements predate the [first public beta](VERIFICATION.md#public-beta-verification).
