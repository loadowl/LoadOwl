<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/brand/wordmark-on-dark.svg">
  <img alt="LoadOwl" width="184" src="assets/brand/wordmark-on-light.svg">
</picture>

**Your PC's vitals, right on the taskbar.**

# LoadOwl privacy

## Beta 5

The [Windows installer](https://github.com/loadowl/LoadOwl/releases/latest/download/LoadOwl-Setup.exe) and portable ZIP share the same monitoring and privacy defaults. See the [Beta 2 privacy notes](https://github.com/loadowl/LoadOwl/blob/v0.1.0-beta.2/PRIVACY.md) for the earlier portable version.

LoadOwl reads performance counters and hardware information locally. It holds up to 60 samples per graph in memory. Exiting the app discards those samples. It does not write a metrics database or send analytics or crash reports. Monitoring and opening Settings work offline.

Disk space is off by default. When enabled and the dashboard is open, the C: widget asks Windows for capacity and available space on the fixed C: volume only. It does not scan folders, enumerate other drives or save disk space history.

CPU core bars are off by default. Enabling them in **General → Advanced** adds a Windows counter for individual logical processors.

Power and temperature are on by default. Windows supplies battery, energy, GPU and thermal-zone readings when supported. Disable either category in **General** or individual Windows readers in **Sensors**. Clearing a power or temperature reading in **Taskbar** only hides it across the selected taskbars. The dashboard can still use it.

The temperature table keeps peaks in memory until exit. LoadOwl checks the local board model and BIOS version to identify verified CPU thermal zones. It does not save or transmit those identifiers.

Network speeds are on by default for new profiles. LoadOwl keeps existing saved feature switches during an upgrade. Right-click the widget and clear **Network speeds** to stop sampling. When enabled, one local worker reads Windows interface byte counters, adapter names and connection state. Automatic selection also reads the Windows routing tables. The worker subscribes to local interface and route changes while running. It sends no probes, opens no network listener and reads no packet contents. Rates stay in memory. A manual choice saves the Windows interface GUID in `NetworkAdapter`. Choosing Automatic removes that preference. Turning off the feature stops the worker and clears the readings while retaining the adapter choice.

App ranking is off by default. While the Apps tab is open, a local worker reads executable names and resource counters, including dedicated GPU memory. It uses process IDs and start times internally to calculate rates and avoid combining unrelated samples when Windows reuses an ID. Only totals grouped by executable name reach the table. Leaving Apps or minimizing Settings discards those totals and stops the worker. Restoring Settings starts a new sample if Apps is still selected. LoadOwl saves no search terms, command lines or activity history.

**Spike recorder** is off by default. When enabled in **General**, LoadOwl keeps a rolling 30-second summary in memory and records up to 20 local events when a configured critical threshold stays exceeded for three samples; each event keeps 30 seconds of context before and after. Event records contain timestamps, metric summaries, battery state and aggregated top executable names and activity readings. They are written to `%LOCALAPPDATA%\\LoadOwl\\events.bin` on this PC. No command lines, full executable paths, usernames or network history are recorded. Turning **Spike recorder** off deletes that file; uninstalling LoadOwl does not remove the user data folder, so turn it off or delete `events.bin` if you want the file removed. **Threshold alerts** is also off by default and requires the recorder; while enabled LoadOwl shows a notification-area icon and a Windows balloon when a recorded event starts. Clicking the balloon opens the dashboard; no notification content leaves the PC.

**Battery estimates** are computed locally from Windows battery capacity, discharge rate and this session's recent samples. Per-app battery activity is a relative activity share derived from observed CPU and GPU activity, not a measured per-app watt figure. Estimates stop or clear while charging or when readings are missing.

LoadOwl saves feature switches (`Features`), disabled sensor readers (`DisabledProviders`), any pinned sensor identifiers (`PowerSource` and `TemperatureSource`), display preferences and language under `HKEY_CURRENT_USER\Software\LoadOwl`. **Start with Windows** is on by default. Setup or the first portable launch with this default sets `StartupInitialized` and, if missing, adds a value named `LoadOwl` under `HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Run`. That value contains the quoted executable path. Uncheck **Settings → General → Start with Windows** to remove the entry. LoadOwl remembers that registration was attempted and leaves the entry alone on later launches. When using portable files alone, choose **Use this version** to replace an old sign-in path.

The installer checks the current user's LoadOwl startup entry, profile and Windows uninstall record. It can move a recognized portable startup path to the installed copy. It leaves other files and saved settings in place. LoadOwl uses the installed copy for new startup registrations when the Windows record and the expected executable match. **Repair startup** is available if the entry points elsewhere. These checks run locally.

The welcome tip runs locally each time the app starts. It appears once per launch, can be replayed from **About** and keeps no record of whether you have seen it. Older versions may have left a `WelcomePending` value, which this version ignores.

The shared layout, readings, opacity, position and thresholds live under `Software\LoadOwl\Widget`. The app uses the primary display's prior settings to initialize this shared profile. LoadOwl saves the taskbar mode and the last custom selection for each monitor setup under `Software\LoadOwl\MonitorSetups`. The key for each setup combines local hashes of the Windows monitor interfaces or fallback display names. It imports the previous visibility settings once for a matching setup and leaves `Software\LoadOwl\Displays` intact for rollback. It checks window geometry and visibility to avoid drawing over fullscreen apps. It does not save window titles, app identities or raw monitor paths.

On vertical taskbars, LoadOwl uses Windows UI Automation to find free space. It requests control types, visibility and bounding rectangles from the taskbar. It keeps button positions in memory and does not request button names or inspect window contents.

To uninstall, choose **Exit LoadOwl** and remove LoadOwl in **Windows Settings → Apps → Installed apps**. The uninstaller removes only a sign-in entry pointing to the installation. For a portable-only copy, disable startup before exiting and deleting its files. To reset preferences, remove only the `LoadOwl` preferences key above while the app is closed. Resetting preferences also resets the startup default. The original Taskbar Monitor uses separate settings.

## Optional updates and external links

**Settings → About → Check for updates** makes a single HTTPS request for public LoadOwl releases at `api.github.com`. GitHub receives the request IP address and a generic LoadOwl user agent. LoadOwl compares versions on your PC. It sends no installed version, account token, settings, hardware details or readings.

Update checks default to manual. You can allow one automatic GitHub check every 24 hours while LoadOwl runs. A manual check restarts that interval. Beta releases require separate opt-in. LoadOwl saves the two preferences, the last attempt time and an available release tag under `HKEY_CURRENT_USER\Software\LoadOwl\Updates`. The `MutedVersions` subkey keeps skips and reminders by release tag so changing channels preserves them. Disabling daily checks prevents future automatic requests. Updates download and install only on request.

On an eligible installed build, selecting **Update & restart** requests the selected release's signed manifest and installer from `github.com` and GitHub's release asset servers. GitHub receives the requested tag and filenames, IP address and generic user agent. These requests include no readings or preferences. [Update files and rollback copies](docs/UPDATES.md) stay under the installation folder in `.update`. The previous files are kept if recovery fails.

The other About buttons open GitHub or the author’s website, `azadshaikh.com`, in your default browser. Your usual browser sign-in and privacy settings apply. Opening About alone makes no requests. Feedback and bug reports begin as editable drafts with generic prompts. You decide what to share and when to submit. Opening the repository does not star it for you.

## Planned features

Persistent history and local agent access will be separate, opt-in features. The [product requirements](docs/PRD.md) specify retention, deletion and access controls. Neither is implemented in this build.

An MCP client can forward its inputs to a remote model. For entirely on-device use, connect only a local client and model with external sharing disabled. LoadOwl cannot control what another application does with data it receives.

For questions, use [LoadOwl issues](https://github.com/loadowl/LoadOwl/issues). Public issue reports are visible to others. Remove identifying details before sharing.
