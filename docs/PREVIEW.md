<picture>
  <source media="(prefers-color-scheme: dark)" srcset="../assets/brand/wordmark-on-dark.svg">
  <img alt="LoadOwl" width="184" src="../assets/brand/wordmark-on-light.svg">
</picture>

**Your PC's vitals, right on the taskbar.**

# Install LoadOwl on Windows 11 x64

**[Download the latest installer](https://github.com/loadowl/LoadOwl/releases/latest/download/LoadOwl-Setup.exe)** · [Installer SHA-256](https://github.com/loadowl/LoadOwl/releases/latest/download/LoadOwl-Setup.exe.sha256) · [All release files](https://github.com/loadowl/LoadOwl/releases/latest)

## Choose a download

| | Installer | Portable |
| --- | --- | --- |
| Download | [LoadOwl-Setup.exe](https://github.com/loadowl/LoadOwl/releases/latest/download/LoadOwl-Setup.exe) | [LoadOwl-Portable-x64.zip](https://github.com/loadowl/LoadOwl/releases/latest/download/LoadOwl-Portable-x64.zip) |
| Setup | Installs for your Windows account and adds a Start menu shortcut | Extract all four files into a permanent folder and run `loadowl.exe` |
| Startup | Choose during setup or change it later in **General** | On for a new profile, adjustable in **General** |
| Updates | Choose **Update & restart** when a compatible release is available | Exit the widget and replace the extracted files manually |
| Removal | Use **Windows Settings → Apps → Installed apps → LoadOwl** | Disable startup, exit and delete the extracted files |

Both versions run as a standard user and share your preferences. The Windows binaries are unsigned. Windows may show an unknown publisher warning. LoadOwl retrieves the signed manifest during an in-app update.

## Files and verification

Download the [installer checksum](https://github.com/loadowl/LoadOwl/releases/latest/download/LoadOwl-Setup.exe.sha256) or [ZIP checksum](https://github.com/loadowl/LoadOwl/releases/latest/download/LoadOwl-Portable-x64.zip.sha256) alongside the matching download. Open PowerShell in that folder. For the portable version, change the first line to `$file = 'LoadOwl-Portable-x64.zip'`.

```powershell
$file = 'LoadOwl-Setup.exe'
$expected = (Get-Content -Raw -LiteralPath "$file.sha256" -ErrorAction Stop).Trim()
$actual = (Get-FileHash -LiteralPath $file -Algorithm SHA256 -ErrorAction Stop).Hash.ToLowerInvariant()
if ($expected -cne "$actual  $file") { throw 'Checksum mismatch. Do not run this download.' }
'Checksum matches'
```

If a checksum differs, download both files again from the [same release](https://github.com/loadowl/LoadOwl/releases/latest). The [verification record](VERIFICATION.md#beta-5) lists the hashes for Beta 5.

## First run

1. If LoadOwl is running, choose **Exit LoadOwl** and confirm. Run `LoadOwl-Setup.exe` once. Setup installs to `%LOCALAPPDATA%\Programs\LoadOwl`.
2. Choose **Start with Windows**, a desktop shortcut and optional daily update checks. Existing startup opt-outs are respected. Setup leaves your old portable files in place and can move a recognized startup entry to the installed copy.
3. Click the readings beside the clock to open the dashboard. Check **Settings → About** for your version and **General** for startup. If offered, **Repair startup** points the sign-in entry to the installed copy.

**Coming from Beta 2?** The old app can show the release link. Run the installer once to switch to in-app updates. Keep your old files until you have confirmed the new widget and your display preferences. See [upgrade and rollback](GUIDE.md#upgrade-roll-back-or-remove).

**Already installed Beta 4?** Enable **Include beta releases** in **Settings → About**, select **Check for updates**, then choose **Update & restart** to get Beta 5. Your widget preferences carry over.

<img src="taskbar.png" width="420" alt="LoadOwl with CPU, GPU, RAM, temperatures and network speeds">

## What you can try

- Launch LoadOwl and look for the [welcome tip](GUIDE.md#find-the-widget). Right-click the readings to toggle metrics, load bars or startup. Press **S** in the menu for Settings.
- Choose where to show the widget at home and at work. Check that [monitor selections](GUIDE.md#show-loadowl-on-multiple-monitors) return when you reconnect. All selected displays share one design.
- Try [four layouts in light and dark](GUIDE.md#widget-layouts), set background opacity and check the [side taskbar preview](settings-side.png) on supported Windows systems.
- Click to compare the last minute of activity with current temperatures and peak readings. **More sensors** lets you pin the power or temperature source.
- Look for upload above download on the widget. Compare the selected adapter with Windows, then switch back to Automatic. [Network speed controls](GUIDE.md#show-network-speeds)
- Add C: capacity and CPU core bars to the dashboard. Turn on [app ranking](GUIDE.md#investigate-a-cpu-spike) to investigate a spike. Minimize Settings and restore it to start a fresh sample.

![LoadOwl dashboard with sample values and actions on the right](dashboard.png)

## Known limits

- Sensor availability varies by device and driver. On the tested ASUS laptop, Windows exposed CPU package watts, GPU temperature and ACPI zones. The CPU-linked THRM zone on verified firmware can differ from the die temperature. [Hardware coverage](HARDWARE.md)
- The overlay needs available taskbar space. A crowded or fullscreen screen can hide it. Physical hot-plug, primary display changes, right-side docking and sleep still need dedicated testing. [Verification record](VERIFICATION.md)
- A battery or power reading is an estimate based on Windows counters and this session's recent samples; per-app activity is a relative CPU/GPU activity share, not measured app watts. A physical unplugged discharge check on the tested laptop remains open.
- Some resource counters are inaccessible under a standard account. App grouping uses the executable name. Per-process transfers can include non-disk I/O.
- The build keeps optional spike snapshots rather than a continuous saved timeline, has no agent endpoint, and does not claim measured per-app battery attribution.

[Upgrade, roll back or remove](GUIDE.md#upgrade-roll-back-or-remove) · [Report issues](https://github.com/loadowl/LoadOwl/issues)
