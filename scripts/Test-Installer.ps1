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
    Invoke-SetupTest $setup @('/TASKS=desktop')
    if ((Test-StartupValue) -or !(Test-Path -LiteralPath $desktop) -or $shell.CreateShortcut($desktop).TargetPath -ne $exe -or
        (Get-ItemPropertyValue -LiteralPath $settings -Name StartupInitialized) -ne 1) { throw 'Opt-out failed.' }
    Set-ItemProperty -LiteralPath $settings -Name SamplePreference -Value 'keep'
    Invoke-SetupTest $setup
    if ((Test-StartupValue)) { throw 'Reinstall enabled startup after opt-out.' }
    Write-Output 'Passed desktop shortcut, startup opt-out and reinstall.'
    $null = New-Item -Path "$settings\Run" -Force
    Set-ItemProperty -LiteralPath "$settings\Run" -Name LoadOwl -Value 'different-copy'
    Invoke-SetupTest $uninstaller
    if ((Test-StartupValue) -ne 'different-copy' -or (Get-ItemPropertyValue -LiteralPath $settings -Name SamplePreference) -ne 'keep' -or
        (Test-Path -LiteralPath $registration) -or (Test-Path -LiteralPath $desktop) -or (Test-Path -LiteralPath $menu) -or
        (Test-Path -LiteralPath $exe)) { throw 'Uninstall did not preserve preferences or properly remove the test installation.' }
    Write-Output 'Passed uninstall with a different startup path and saved preferences.'
} finally {
    Pop-Location
    if (Test-Path -LiteralPath $uninstaller) { Invoke-SetupTest $uninstaller }
    if ($settings -match '^HKCU:\\Software\\LoadOwlTest[a-f0-9]{12}$' -and (Test-Path -LiteralPath $settings)) {
        Remove-Item -LiteralPath $settings -Recurse -Force
    }
}
