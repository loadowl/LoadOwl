# LoadOwl privacy

## Current development build

LoadOwl reads performance counters and hardware information locally. It holds up to 60 samples per graph in memory. Exiting the app discards those samples. It does not write a metrics database, contact an update server, or send analytics or crash reports.

The portable app saves display preferences and language under `HKEY_CURRENT_USER\Software\LoadOwl`. Enabling **Start with Windows** adds a value named `LoadOwl` under `HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Run`. That value contains the executable path. Turn the option off before moving or removing the executable.

Per-display settings live under `Software\LoadOwl\Displays` in the same user profile. The subkey name is a local hash of the Windows monitor interface or, when unavailable, its display name. The app saves visibility, metric choices, placement and appearance. It checks window geometry and visibility to avoid drawing over fullscreen apps. It does not save window titles, app identities or raw monitor paths.

To remove LoadOwl, turn off startup, select **Exit** and delete the executable. To reset preferences, remove only the `LoadOwl` preferences key above while the app is closed. The original Taskbar Monitor uses separate settings.

Downloading source and dependencies uses the network. The monitoring application has no built-in updater or network service.

## Planned features

Persistent history and local agent access will be separate, opt-in features. The [product requirements](docs/PRD.md) specify retention, deletion and access controls. Neither is implemented in this build.

An MCP client can forward its inputs to a remote model. For entirely on-device use, connect only a local client and model with external sharing disabled. LoadOwl cannot control what another application does with data it receives.

For questions, use [LoadOwl issues](https://github.com/loadowl/loadowl/issues). Public issue reports are visible to others. Remove identifying details before sharing.
