<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../assets/brand/wordmark-on-dark.svg">
  <img alt="LoadOwl" width="184" src="../assets/brand/wordmark-on-light.svg">
</picture>

**Your PC's vitals, right on the taskbar.**

# Portable beta

**Windows 11 x64 · Portable · Unsigned**

[Download LoadOwl v0.1.0-beta.1](https://github.com/loadowl/LoadOwl/releases/download/v0.1.0-beta.1/loadowl.exe) · [Release notes and all files](https://github.com/loadowl/LoadOwl/releases/tag/v0.1.0-beta.1) · [Roadmap](PLAN.md)

<img src="speeds.png" width="426" alt="LoadOwl with the optional network rates visible">

## What you can try

- Watch CPU, GPU, VRAM, memory, power and temperature across selected taskbars. Click for recent graphs and the sensor list.
- Choose [Balanced, System size, Compact or Inline](GUIDE.md#widget-layouts). On [vertical taskbars](GUIDE.md#vertical-taskbars), the readings stack automatically. Text and bars remain opaque over a translucent background. High contrast stays solid.
- Enable **General → Disk space (C:)** to see capacity below RAM. Process count and uptime move next to the hardware readings.
- Choose position, spacing, skin and readings in **Taskbar**. Expand **Advanced thresholds** to change warning colors per reading. New profiles use [Balanced](GUIDE.md#widget-layouts) on all taskbars and follow the Windows theme.
- Opt into download and upload rates for one network adapter. Follow the default route or pin a particular adapter.
- Compare current, peak and rated temperatures, then open Settings or exit LoadOwl directly from the dashboard.
- Enable app ranking to compare grouped resource totals. [Try the walkthrough](GUIDE.md#investigate-a-cpu-spike).
- Choose from Windows power and temperature sources. Older pins for unsupported sources revert to Automatic.

## Files and verification

The portable package contains `loadowl.exe`, `loadowl.exe.sha256`, `LICENSE` and `THIRD-PARTY.txt`. Keep the notices with the executable. Run these commands in PowerShell from the folder containing the files.

```powershell
$expected = (Get-Content -Raw -LiteralPath .\loadowl.exe.sha256).Trim()
$actual = (Get-FileHash -LiteralPath .\loadowl.exe -Algorithm SHA256).Hash.ToLowerInvariant()
if ($expected -cne "$actual  loadowl.exe") { throw 'Checksum mismatch' }
Get-AuthenticodeSignature -LiteralPath .\loadowl.exe | Select-Object Status
```

The [checksum](https://github.com/loadowl/LoadOwl/releases/download/v0.1.0-beta.1/loadowl.exe.sha256) for `v0.1.0-beta.1` is `63b8f9dfe6ccce165b009451039cd9509562db07bc24497056e1e1941a7ec553`. The signature check reports `NotSigned` for this beta.

## First run

Keep the executable in a permanent folder and run it as a standard user. Right-click the numbers and open **Settings**. Start with Windows is enabled by default. You can turn it off in General. Network speeds and app ranking are off by default. Preferences stay in the current Windows account. [Privacy and removal](../PRIVACY.md)

See [Settings → About](GUIDE.md#updates-and-feedback) for the installed version, manual update checks, GitHub Releases and feedback links.

## Known limits

- Sensor availability varies by device and driver. On the tested ASUS laptop, Windows exposed CPU package watts, GPU temperature and ACPI zones. The CPU-linked THRM zone on verified firmware can differ from the die temperature. [Hardware coverage](HARDWARE.md)
- The overlay needs available taskbar space. A crowded or fullscreen screen can hide it. Physical hot-plug, primary display changes, right-side docking, sleep and battery discharge still need dedicated testing. [Verification record](VERIFICATION.md)
- Some resource counters are inaccessible under a standard account. App grouping uses the executable name. Per-process transfers can include non-disk I/O.
- The build has no saved timeline, agent endpoint or per-app battery attribution.

[Upgrade, roll back or remove](GUIDE.md#upgrade-roll-back-or-remove) · [Report issues](https://github.com/loadowl/LoadOwl/issues)
