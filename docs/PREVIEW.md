<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../assets/brand/wordmark-on-dark.svg">
  <img alt="LoadOwl" width="184" src="../assets/brand/wordmark-on-light.svg">
</picture>

**Your PC's vitals, right on the taskbar.**

# Portable beta

**Windows 11 x64 · Portable · Unsigned**

**[Download LoadOwl v0.1.0-beta.2 for Windows 11 x64](https://github.com/loadowl/LoadOwl/releases/download/v0.1.0-beta.2/loadowl.exe)** · [Release notes and all files](https://github.com/loadowl/LoadOwl/releases/tag/v0.1.0-beta.2)

Keep the [SHA-256 checksum](https://github.com/loadowl/LoadOwl/releases/download/v0.1.0-beta.2/loadowl.exe.sha256), [MIT license](https://github.com/loadowl/LoadOwl/releases/download/v0.1.0-beta.2/LICENSE) and [third-party notices](https://github.com/loadowl/LoadOwl/releases/download/v0.1.0-beta.2/THIRD-PARTY.txt) in the same folder. [Beta 1](https://github.com/loadowl/LoadOwl/releases/tag/v0.1.0-beta.1) remains available for rollback.

<img src="taskbar.png" width="420" alt="Beta 2 with CPU, GPU, RAM, temperatures and both network directions">

## What you can try

- Launch beta 2 and look for the [welcome tip](GUIDE.md#find-the-widget). Right-click the readings to toggle metrics, load bars or startup. Press **S** in the menu for Settings.
- Choose where to show the widget at home and at work. Check that [monitor selections](GUIDE.md#show-loadowl-on-multiple-monitors) return when you reconnect. All selected displays share one design.
- Try [four layouts in light and dark](GUIDE.md#widget-layouts), set background opacity and check the [side taskbar preview](settings-side.png) on supported Windows systems.
- Click to compare the last minute of activity with current temperatures and peak readings. **More sensors** lets you pin the power or temperature source.
- Look for upload above download on the widget. Compare the selected adapter with Windows, then switch back to Automatic. [Network speed controls](GUIDE.md#show-network-speeds)
- Add C: capacity and CPU core bars to the dashboard. Turn on [app ranking](GUIDE.md#investigate-a-cpu-spike) to investigate a spike. Minimize Settings and restore it to start a fresh sample.

![Beta 2 dashboard with sample values and actions on the right](dashboard.png)

## Files and verification

The portable package contains `loadowl.exe`, `loadowl.exe.sha256`, `LICENSE` and `THIRD-PARTY.txt`. Keep the notices with the executable. Run these commands in PowerShell from the folder containing the files.

```powershell
$expected = (Get-Content -Raw -LiteralPath .\loadowl.exe.sha256).Trim()
$actual = (Get-FileHash -LiteralPath .\loadowl.exe -Algorithm SHA256).Hash.ToLowerInvariant()
if ($expected -cne "$actual  loadowl.exe") { throw 'Checksum mismatch' }
Get-AuthenticodeSignature -LiteralPath .\loadowl.exe | Select-Object Status
```

Use the checksum supplied with your exact executable. Local and hosted builds can differ. The [published beta 2 executable](https://github.com/loadowl/LoadOwl/releases/download/v0.1.0-beta.2/loadowl.exe) is 828,416 bytes (809 KiB). Its [SHA-256](https://github.com/loadowl/LoadOwl/releases/download/v0.1.0-beta.2/loadowl.exe.sha256) is `f9608cd293b82d63fbddd0b81af76414e5c080884dffa8de79a40f992dd9dd72`. The signature check reports `NotSigned`.

## First run

Keep the executable in a permanent folder and run it as a standard user. **Start with Windows** defaults to on. Turn it off in **General**. A new beta 2 profile enables power and temperature collection and shows network speeds. App ranking stays off. In beta 1, network speeds start off.

On upgrade, saved feature switches carry over. The primary display’s existing design becomes the shared widget. LoadOwl imports the previous taskbar selection for a matching monitor setup. Existing per-display preferences stay available for rollback. If startup points to a different copy, **Use this version** in General registers the running executable. [Privacy and removal](../PRIVACY.md)

See [Settings → About](GUIDE.md#updates-and-feedback) for the installed version, manual update checks, GitHub Releases and feedback links.

## Known limits

- Sensor availability varies by device and driver. On the tested ASUS laptop, Windows exposed CPU package watts, GPU temperature and ACPI zones. The CPU-linked THRM zone on verified firmware can differ from the die temperature. [Hardware coverage](HARDWARE.md)
- The overlay needs available taskbar space. A crowded or fullscreen screen can hide it. Physical hot-plug, primary display changes, right-side docking, sleep and battery discharge still need dedicated testing. [Verification record](VERIFICATION.md)
- Some resource counters are inaccessible under a standard account. App grouping uses the executable name. Per-process transfers can include non-disk I/O.
- The build has no saved timeline, agent endpoint or per-app battery attribution.

[Upgrade, roll back or remove](GUIDE.md#upgrade-roll-back-or-remove) · [Report issues](https://github.com/loadowl/LoadOwl/issues)
