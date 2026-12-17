#requires -Version 7.0
# Use an isolated identity, fake Run key and no auto-launch. Never uninstall the real app.
[CmdletBinding()]
param([string] $Compiler, [string] $PayloadDir)
$ErrorActionPreference = 'Stop'
$name = 'LoadOwlTest' + [guid]::NewGuid().ToString('N').Substring(0, 12)
$settings = "HKCU:\Software\$name"
$registration = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$($name)_is1"
$folder = Join-Path $env:LOCALAPPDATA "Programs\$name"
$menu = Join-Path ([Environment]::GetFolderPath('Programs')) "$name.lnk"
$desktop = Join-Path ([Environment]::GetFolderPath('DesktopDirectory')) "$name.lnk"
$uninstaller = Join-Path $folder 'unins000.exe'
$exe = Join-Path $folder 'loadowl.exe'
$flags = @('/VERYSILENT','/NORESTART','/SUPPRESSMSGBOXES','/SP-')
function Invoke-SetupTest([string] $File, [string[]] $Options = @()) {
    $process = Start-Process -FilePath $File -ArgumentList ($flags + $Options) -WindowStyle Hidden -PassThru -Wait
    if ($process.ExitCode) { throw "$File exited with $($process.ExitCode)." }
}
function Assert-DailyPreference([int] $Expected) {
    if ((Get-ItemPropertyValue -LiteralPath "$settings\Updates" -Name Daily) -ne $Expected) {
        throw 'Unexpected automatic update preference.'
    }
}
function Test-StartupValue {
    (Get-ItemProperty -LiteralPath "$settings\Run" -ErrorAction SilentlyContinue).LoadOwl
}
foreach ($item in $settings, $registration, $folder, $menu, $desktop) {
    if (Test-Path -LiteralPath $item) { throw "Test path already exists ($item)." }
}
Push-Location (Split-Path $PSScriptRoot -Parent)
try {
    & "$PSScriptRoot\Stage-Installer.ps1" -Compiler $Compiler -PayloadDir $PayloadDir -TestName $name
    $meta = cargo metadata --locked --offline --format-version 1 --no-deps | ConvertFrom-Json
    $setup = Join-Path $meta.target_directory "installer\$name\LoadOwl-Setup.exe"
    if (!$PayloadDir) { $PayloadDir = Join-Path $meta.target_directory 'portable' }
    Invoke-SetupTest $setup
    Assert-DailyPreference 0
    foreach ($file in 'loadowl.exe','loadowl.exe.sha256','LICENSE','THIRD-PARTY.txt') {
        if ((Get-FileHash -LiteralPath "$folder\$file").Hash -ne (Get-FileHash -LiteralPath "$PayloadDir\$file").Hash) {
            throw "Mismatch for $file."
        }
    }
    $shell = New-Object -ComObject WScript.Shell
    if (!(Test-Path -LiteralPath $menu) -or $shell.CreateShortcut($menu).TargetPath -ne $exe -or
        (Test-Path -LiteralPath $desktop) -or (Test-StartupValue) -ne ('"' + $exe + '"') -or
        (Get-ItemPropertyValue -LiteralPath $registration -Name DisplayVersion) -ne $meta.packages[0].version) {
        throw 'Unexpected default startup, shortcut or uninstall registration.'
    }
    Write-Output 'Passed fresh install, files, version, startup and shortcut defaults.'
    Invoke-SetupTest $uninstaller
    if ((Test-StartupValue) -or (Test-Path -LiteralPath $menu) -or (Test-Path -LiteralPath $registration) -or
        (Test-Path -LiteralPath $exe)) { throw 'Uninstall left app-owned entries.' }
    Write-Output 'Passed removal of the app and its own startup value.'
    Invoke-SetupTest $setup @('/TASKS=desktop,daily')
    Assert-DailyPreference 1
    if ((Test-StartupValue) -or !(Test-Path -LiteralPath $desktop) -or $shell.CreateShortcut($desktop).TargetPath -ne $exe -or
        (Get-ItemPropertyValue -LiteralPath $settings -Name StartupInitialized) -ne 1) { throw 'Opt-out failed.' }
    Set-ItemProperty -LiteralPath $settings -Name SamplePreference -Value 'keep'
    Invoke-SetupTest $setup
    Assert-DailyPreference 1
    if ((Test-StartupValue)) { throw 'Reinstall enabled startup after opt-out.' }
    Write-Output 'Passed desktop shortcut, startup opt-out and reinstall.'
    # Update mode must only replace the payload, even with conflicting tasks.
    $before = (Get-FileHash -LiteralPath $uninstaller).Hash
    'obsolete checksum' | Set-Content -LiteralPath "$exe.sha256"
    Invoke-SetupTest $setup @('/LOADOWLUPDATE=1','/TASKS=startup')
    Assert-DailyPreference 1
    if ((Test-StartupValue) -or !(Test-Path -LiteralPath $desktop) -or
        (Get-ItemPropertyValue -LiteralPath $settings -Name SamplePreference) -ne 'keep' -or
        (Get-ItemPropertyValue -LiteralPath $registration -Name DisplayVersion) -ne $meta.packages[0].version -or
        (Get-FileHash -LiteralPath $uninstaller).Hash -ne $before -or
        (Get-FileHash -LiteralPath "$exe.sha256").Hash -ne (Get-FileHash -LiteralPath "$PayloadDir\loadowl.exe.sha256").Hash) {
        throw 'Update did not replace payload or changed the existing installation.'
    }
    Write-Output 'Passed in-place update with preserved registration, uninstaller, startup, preferences and shortcut.'
    $null = New-Item -Path "$settings\Run" -Force
    Set-ItemProperty -LiteralPath "$settings\Run" -Name LoadOwl -Value 'different-copy'
    Invoke-SetupTest $uninstaller
    if ((Test-StartupValue) -ne 'different-copy' -or (Get-ItemPropertyValue -LiteralPath $settings -Name SamplePreference) -ne 'keep' -or
        (Test-Path -LiteralPath $registration) -or (Test-Path -LiteralPath $desktop) -or (Test-Path -LiteralPath $menu) -or
        (Test-Path -LiteralPath $exe)) { throw 'Uninstall did not preserve preferences or properly remove the test installation.' }
    Write-Output 'Passed uninstall with a different startup path and saved preferences.'

    # A portable user may have switched off startup before installing.
    Remove-ItemProperty -LiteralPath "$settings\Run" -Name LoadOwl
    $widget = "$settings\Widget"
    $monitor = "$settings\MonitorSetups\office"
    $null = New-Item -Path $widget -Force
    $null = New-Item -Path $monitor -Force
    Set-ItemProperty -LiteralPath $widget -Name Opacity -Value 75 -Type DWord
    Set-ItemProperty -LiteralPath $monitor -Name Selection -Value 'second-monitor'
    Invoke-SetupTest $setup
    if (Test-StartupValue) { throw 'Migration enabled startup after portable opt-out.' }
    Invoke-SetupTest $uninstaller

    # Exercise a renamed download with spaces, a stale path and an explicit opt-out.
    $portable = Join-Path (Split-Path $setup) 'LoadOwl (12).exe'
    Copy-Item -LiteralPath "$PayloadDir\loadowl.exe" -Destination $portable
    Set-ItemProperty -LiteralPath "$settings\Run" -Name LoadOwl -Value ('"' + $portable + '"')
    Invoke-SetupTest $setup
    if ((Test-StartupValue) -ne ('"' + $exe + '"') -or
        (Get-FileHash -LiteralPath $portable).Hash -ne (Get-FileHash -LiteralPath $exe).Hash) {
        throw 'Migration failed or changed the portable file.'
    }
    $stale = 'C:\Old build folder\loadowl.exe'
    Set-ItemProperty -LiteralPath "$settings\Run" -Name LoadOwl -Value $stale
    Invoke-SetupTest $setup
    if ((Test-StartupValue) -ne ('"' + $exe + '"')) { throw 'Stale startup path not repaired.' }
    Set-ItemProperty -LiteralPath "$settings\Run" -Name LoadOwl -Value ('"' + $portable + '"')
    Invoke-SetupTest $setup @('/TASKS=')
    Assert-DailyPreference 0
    if (Test-StartupValue) { throw 'Unchecking startup left the old copy active.' }

    $custom = '"C:\Tools\custom.exe" --launch loadowl.exe'
    Set-ItemProperty -LiteralPath "$settings\Run" -Name LoadOwl -Value $custom
    Invoke-SetupTest $setup
    if ((Test-StartupValue) -ne $custom) { throw 'Replaced a custom startup command.' }
    Invoke-SetupTest $uninstaller
    if ((Test-StartupValue) -ne $custom -or
        (Get-ItemPropertyValue -LiteralPath $widget -Name Opacity) -ne 75 -or
        (Get-ItemPropertyValue -LiteralPath $monitor -Name Selection) -ne 'second-monitor') {
        throw 'Migration lost settings or changed a custom command.'
    }
    Write-Output 'Passed portable opt-out, renamed download, stale path, migration opt-out, custom startup and monitor settings.'
} finally {
    Pop-Location
    if (Test-Path -LiteralPath $uninstaller) { Invoke-SetupTest $uninstaller }
    if ($settings -match '^HKCU:\\Software\\LoadOwlTest[a-f0-9]{12}$' -and (Test-Path -LiteralPath $settings)) {
        Remove-Item -LiteralPath $settings -Recurse -Force
    }
}
