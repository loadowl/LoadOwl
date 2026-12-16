<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/brand/wordmark-on-dark.svg">
  <img alt="LoadOwl" width="184" src="assets/brand/wordmark-on-light.svg">
</picture>

**Your PC's vitals, right on the taskbar.**

# LoadOwl privacy

## Current development build

LoadOwl reads performance counters and hardware information locally. It holds up to 60 samples per graph in memory. Exiting the app discards those samples. It does not write a metrics database, contact an update server, or send analytics or crash reports.

Power and temperature are on by default. Windows supplies battery, energy, GPU and thermal-zone readings when supported. Disable either category in **General** or individual Windows readers in **Sensors**. Hiding a reading on one taskbar only changes its visibility.

Two CPU readers are separately opt-in. LibreHardwareMonitor uses the local WMI Sensor class. HWiNFO uses a temporary read-only view of its local shared memory. LoadOwl keeps only supported CPU channels from those publications in memory and stores an identifier if you pin a channel. It never installs, starts or configures the other applications. Their drivers, data handling and license terms are independent. Turning both Power and Temperature off stops both readers. No connection to either provider is attempted by default.

Network speeds are off by default. When enabled, one local worker reads Windows interface byte counters, adapter names, connection state and routing tables. It sends no probes, opens no network listener and reads no packet contents. Rates stay in memory. A manual choice saves the Windows interface GUID in `NetworkAdapter`. Choosing Automatic removes that preference. Turning off the feature stops the worker and clears the readings while retaining the adapter choice.

App ranking, process inspection and service inspection each require opt-in. When an activity tab is open, enabled features use executable names, process IDs, creation times, resource counters or service names, states, startup modes and host IDs. App ranking needs individual process samples even if the process tab is off. The app requests read-only access. Leaving the activity tabs or closing the window discards these samples and stops the worker. It saves no search terms, command lines or activity history.

The portable app saves feature switches (`Features`), disabled sensor readers (`DisabledProviders`), any pinned sensor identifiers (`PowerSource` and `TemperatureSource`), display preferences and language under `HKEY_CURRENT_USER\Software\LoadOwl`. Enabling **Start with Windows** adds a value named `LoadOwl` under `HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Run`. That value contains the executable path. Turn the option off before moving or removing the executable.

Per-display settings live under `Software\LoadOwl\Displays` in the same user profile. The subkey name is a local hash of the Windows monitor interface or, when unavailable, its display name. The app saves visibility, metric choices, network direction visibility, warning and critical limits, placement and appearance. It checks window geometry and visibility to avoid drawing over fullscreen apps. It does not save window titles, app identities or raw monitor paths.

To remove LoadOwl, turn off startup, select **Exit** and delete the executable. To reset preferences, remove only the `LoadOwl` preferences key above while the app is closed. The original Taskbar Monitor uses separate settings.

Downloading source and dependencies uses the network. The monitoring application has no built-in updater or network service.

## Planned features

Persistent history and local agent access will be separate, opt-in features. The [product requirements](docs/PRD.md) specify retention, deletion and access controls. Neither is implemented in this build.

An MCP client can forward its inputs to a remote model. For entirely on-device use, connect only a local client and model with external sharing disabled. LoadOwl cannot control what another application does with data it receives.

For questions, use [LoadOwl issues](https://github.com/loadowl/loadowl/issues). Public issue reports are visible to others. Remove identifying details before sharing.
