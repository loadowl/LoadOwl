# Only for disposable GitHub-hosted Windows runners. Never change a developer's accounts.
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:LOADOWL_RUNNER -ne 'github-hosted' -or !$IsWindows) {
    throw 'This test requires an ephemeral GitHub-hosted Windows runner.'
}

# Copy the verified builds and test harness into a directory readable by Users.
$folder = Join-Path $env:PUBLIC "LoadOwl-smoke-$([guid]::NewGuid().ToString('N'))"
$null = New-Item -ItemType Directory -Path $folder
Copy-Item -LiteralPath 'target/release/loadowl.exe' -Destination $folder
Copy-Item -LiteralPath 'target/packages/LoadOwl-Setup.exe' -Destination $folder
$old = Join-Path $folder 'loadowl (2).exe'
curl.exe --fail --silent --show-error --proto '=https' --proto-redir '=https' --location --retry 2 --max-time 90 -o $old 'https://github.com/loadowl/LoadOwl/releases/download/v0.1.0-beta.2/loadowl.exe'
if ($LASTEXITCODE) { throw 'Cannot fetch the published Beta 2 executable.' }
$artifacts = cargo test --locked --offline --no-run --message-format=json
if ($LASTEXITCODE) { throw 'Could not locate compiled tests.' }
$suite = @($artifacts | ConvertFrom-Json | Where-Object {
    $_.reason -eq 'compiler-artifact' -and $_.target.name -eq 'loadowl' -and $_.profile.test -and $_.executable
})
if ($suite.Count -ne 1) { throw 'Expected one Windows test harness from cargo test.' }
Copy-Item -LiteralPath $suite[0].executable -Destination (Join-Path $folder 'session.exe')
$test = Join-Path $folder 'smoke.ps1'
@'
$ErrorActionPreference = 'Stop'
trap {
    [Console]::Error.WriteLine("Smoke script failed at line $($_.InvocationInfo.ScriptLineNumber): $($_.Exception.Message)")
    exit 90
}
$principal = [Security.Principal.WindowsPrincipal]::new([Security.Principal.WindowsIdentity]::GetCurrent())
if ($principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) { exit 10 }
if (Test-Path 'HKCU:\Software\LoadOwl') { exit 11 }
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
function Test-StartupEntry {
    (Test-Path $run) -and ((Get-Item -LiteralPath $run).GetValueNames() -contains 'LoadOwl')
}
if (Test-StartupEntry) { exit 12 }
$exe = Join-Path $PSScriptRoot 'loadowl.exe'
function Start-Portable {
    # ShellExecute can delegate to the logged-in shell instead of our new account.
    $info = [Diagnostics.ProcessStartInfo]::new($exe)
    $info.UseShellExecute = $false
    $info.RedirectStandardError = $true
    $info.CreateNoWindow = $true
    $info.WindowStyle = 'Hidden'
    $info.WorkingDirectory = $PSScriptRoot
    [Diagnostics.Process]::Start($info)
}
$first = Start-Portable
try {
    $rows = netstat.exe -ano
    if ($LASTEXITCODE -ne 0 -or $rows -match ('^\s*(TCP|UDP)\s.*\s' + $first.Id + '\s*$')) { exit 20 }
    Start-Sleep -Seconds 4
    if ($first.HasExited) {
        [Console]::Error.WriteLine("First launch exited with $($first.ExitCode). $($first.StandardError.ReadToEnd())")
        if ($first.ExitCode -ne 0) { exit $first.ExitCode }
        exit 13
    }
    $second = Start-Portable
    try {
        if (!$second.WaitForExit(5000) -or $second.ExitCode -ne 0) { exit 14 }
        # Observe past the upstream updater's original 15-second startup delay.
        foreach ($i in 1..15) {
            if ($first.HasExited) { exit 15 }
            $rows = netstat.exe -ano
            if ($LASTEXITCODE -ne 0) { exit 16 }
            if ($rows -match ('^\s*(TCP|UDP)\s.*\s' + $first.Id + '\s*$')) { exit 17 }
            Start-Sleep -Seconds 1
        }
        if ($first.HasExited -or !(Test-StartupEntry)) { exit 18 }
        if ((Get-Item -LiteralPath $run).GetValue('LoadOwl') -ne ('"' + $exe + '"')) { exit 19 }
        if ((Get-ItemPropertyValue 'HKCU:\Software\LoadOwl' -Name StartupInitialized) -ne 1) { exit 27 }
        # An external opt-out must survive a restart from a different folder.
        Remove-ItemProperty -LiteralPath $run -Name LoadOwl
    } finally {
        if (!$second.HasExited) { $second.Kill(); $second.WaitForExit() }
    }
} finally {
    if (!$first.HasExited) { $first.Kill(); $first.WaitForExit() }
}
# Reinstall in the temporary user's own folder. Simulate upgrading from
# a pre-network profile. No opt-ins should appear or be rewritten on startup.
# Start-Process -Credential can inherit TEMP from the runner. Resolve the
# loaded account by SID so this test uses only the standard user's profile.
$sid = $principal.Identity.User.Value
$homePath = Get-ItemPropertyValue -LiteralPath "HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\ProfileList\$sid" -Name ProfileImagePath
$env:USERPROFILE = $homePath
$env:HOMEDRIVE = [IO.Path]::GetPathRoot($homePath).TrimEnd('\')
$env:HOMEPATH = $homePath.Substring($env:HOMEDRIVE.Length)
$env:APPDATA = Join-Path $homePath 'AppData\Roaming'
$env:LOCALAPPDATA = Join-Path $homePath 'AppData\Local'
$env:TEMP = $env:TMP = Join-Path $env:LOCALAPPDATA 'Temp'
$null = New-Item -ItemType Directory -Path $env:TEMP -Force
# A service-created account has no Explorer session to initialize its shell folders.
foreach ($name in 'LocalApplicationData','ApplicationData','Programs','DesktopDirectory','MyDocuments') {
    $folder = [Environment]::GetFolderPath($name, [Environment+SpecialFolderOption]::Create)
    if (!$folder.StartsWith("$homePath\",[StringComparison]::OrdinalIgnoreCase)) {
        throw "Unexpected shell folder for $name in the disposable profile."
    }
}
$install = Join-Path $homePath ("LoadOwl-" + [guid]::NewGuid().ToString('N'))
$null = New-Item -ItemType Directory -Path $install
$copy = Join-Path $install 'loadowl.exe'
Copy-Item -LiteralPath $exe -Destination $copy
$exe = $copy
$key = 'HKCU:\Software\LoadOwl'
$null = New-ItemProperty -LiteralPath $key -Name Features -PropertyType DWord -Value 3
$null = New-ItemProperty -LiteralPath $key -Name PowerSource -PropertyType String -Value 'meter/CPU Power'
$again = Start-Portable
try {
    Start-Sleep -Seconds 4
    if ($again.HasExited -or (Test-StartupEntry)) { exit 24 }
    $settings = Get-Item -LiteralPath $key
    if ($settings.GetValue('Features') -ne 3 -or $settings.GetValue('PowerSource') -ne 'meter/CPU Power') { exit 25 }
    $settings.Close()
} finally {
    if (!$again.HasExited) { $again.Kill(); $again.WaitForExit() }
}
Remove-Item -LiteralPath $copy
Remove-Item -LiteralPath $install
# This disposable account started with no LoadOwl key. New profiles create
# nested Widget and MonitorSetups keys, even before the first settings edit.
if ($key -cne 'HKCU:\Software\LoadOwl' -or (Resolve-Path -LiteralPath $key).Path -cne $key) { exit 28 }
Remove-Item -LiteralPath $key -Recurse -Force
if ((Test-Path -LiteralPath $copy) -or (Test-Path -LiteralPath $key)) { exit 26 }

# Exercise menu handlers on a private desktop under this same non-admin token.
# Use the test child directly so endpoint polling follows the process owning the UI.
$env:LOADOWL_ISOLATED_CHILD = '1'
$env:LOADOWL_MEASURE_UI = '1'
$info = [Diagnostics.ProcessStartInfo]::new((Join-Path $PSScriptRoot 'session.exe'))
$info.UseShellExecute = $false
$info.CreateNoWindow = $true
$info.RedirectStandardError = $true
# Direct invocation skips the Rust test parent that normally supplies this empty profile.
$info.Environment['LOCALAPPDATA'] = Join-Path $env:TEMP ("LoadOwlProfile-" + [guid]::NewGuid().ToString('N'))
$info.Arguments = '--exact overlay::tests::isolated_windows_session --nocapture'
$ui = [Diagnostics.Process]::Start($info)
try {
    $polls = 0
    while (!$ui.WaitForExit(200)) {
        $rows = netstat.exe -ano
        if ($LASTEXITCODE -or $rows -match ('^\s*(TCP|UDP)\s.*\s' + $ui.Id + '\s*$')) { exit 21 }
        $polls++
    }
    if ($ui.ExitCode -ne 0 -or !$polls) {
        [Console]::Error.WriteLine($ui.StandardError.ReadToEnd())
        exit 22
    }
    if ((Test-StartupEntry) -or (Test-Path 'HKCU:\Software\LoadOwl')) { exit 23 }
} finally {
    if (!$ui.HasExited) { $ui.Kill(); $ui.WaitForExit() }
}
# Run inside the disposable standard user's smoke script, after its profile checks.
# Beta 2 has no installer protocol. Verify its real Run entry migrates on setup.
$env:LOADOWL_ISOLATED_CHILD = $env:LOADOWL_MEASURE_UI = $null
$old = Join-Path $PSScriptRoot 'loadowl (2).exe'
if ((Get-FileHash -LiteralPath $old).Hash -ne 'f9608cd293b82d63fbddd0b81af76414e5c080884dffa8de79a40f992dd9dd72') { exit 31 }
$exe = $old
$legacy = Start-Portable
try {
    Start-Sleep -Seconds 4
    if ($legacy.HasExited -or (Get-ItemPropertyValue $run LoadOwl) -ne ('"' + $old + '"')) { exit 32 }
} finally {
    if (!$legacy.HasExited) { $legacy.Kill(); $legacy.WaitForExit() }
}

function Invoke-LoadOwlSetup([string]$File) {
    $name = Split-Path $File -Leaf
    $log = Join-Path $env:TEMP "$name.log"
    $info = [Diagnostics.ProcessStartInfo]::new($File)
    $info.WorkingDirectory = $homePath
    foreach ($flag in '/VERYSILENT','/NORESTART','/SUPPRESSMSGBOXES','/SP-',"/LOG=$log") {
        $info.ArgumentList.Add($flag)
    }
    $info.UseShellExecute = $false
    $info.WindowStyle = 'Hidden'
    $proc = [Diagnostics.Process]::Start($info)
    if (!$proc.WaitForExit(60000)) { throw "$name timed out." }
    if ($proc.ExitCode -ne 0) {
        if (Test-Path -LiteralPath $log) {
            Get-Content -LiteralPath $log -Tail 24 | ForEach-Object { [Console]::Error.WriteLine($_) }
        }
        throw "$name failed with exit code $($proc.ExitCode)."
    }
}

$widget = 'HKCU:\Software\LoadOwl\Widget'
$null = New-Item -Path $widget -Force
$null = New-ItemProperty -LiteralPath $widget -Name Opacity -PropertyType DWord -Value 75 -Force
$setup = Join-Path $homePath 'LoadOwl-Setup.exe'
Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'LoadOwl-Setup.exe') -Destination $setup
Invoke-LoadOwlSetup $setup
$dir = Join-Path $env:LOCALAPPDATA 'Programs\LoadOwl'
$exe = Join-Path $dir 'loadowl.exe'
$expected = (Get-FileHash -LiteralPath (Join-Path $PSScriptRoot 'loadowl.exe')).Hash
if ((Get-FileHash -LiteralPath $exe).Hash -ne $expected -or
    (Get-ItemPropertyValue $run LoadOwl) -ne ('"' + $exe + '"') -or
    (Get-ItemPropertyValue $widget Opacity) -ne 75 -or
    (Get-ItemPropertyValue 'HKCU:\Software\LoadOwl\Updates' Daily) -ne 0) { exit 33 }

# Exercise the real app's post-update health signal and start it from its permanent path.
$null = New-Item -ItemType Directory -Path "$dir\.update"
$info = [Diagnostics.ProcessStartInfo]::new($exe, '--loadowl-health')
$info.WorkingDirectory = $dir
$info.UseShellExecute = $false
$info.WindowStyle = 'Hidden'
$app = [Diagnostics.Process]::Start($info)
try {
    $marker = Join-Path $dir ".update\started-$($app.Id)"
    for ($i = 0; $i -lt 100 -and !$app.HasExited -and !(Test-Path -LiteralPath $marker); $i++) {
        Start-Sleep -Milliseconds 200
    }
    if ($app.HasExited -or !(Test-Path -LiteralPath $marker)) { exit 34 }
    Remove-Item -LiteralPath $marker
} finally {
    if (!$app.HasExited) { $app.Kill(); $app.WaitForExit() }
}
Invoke-LoadOwlSetup "$dir\unins000.exe"
if ((Test-StartupEntry) -or (Test-Path -LiteralPath $exe) -or !(Test-Path -LiteralPath $old) -or
    (Get-ItemPropertyValue $widget Opacity) -ne 75) { exit 35 }
exit 0
'@ | Set-Content -LiteralPath $test -Encoding utf8

$name = 'owl' + [guid]::NewGuid().ToString('N').Substring(0, 10)
$password = ConvertTo-SecureString ([Security.Cryptography.RandomNumberGenerator]::GetHexString(40) + 'a!5') -AsPlainText -Force
$user = New-LocalUser -Name $name -Password $password
try {
    $users = Get-LocalGroup -SID 'S-1-5-32-545'
    if (-not (Get-LocalGroupMember -Group $users | Where-Object { $_.SID -eq $user.SID })) {
        Add-LocalGroupMember -Group $users -Member $user
    }
    $credential = [pscredential]::new("$env:COMPUTERNAME\$name", $password)
    $errors = Join-Path $folder 'errors.txt'
    $child = Start-Process -FilePath "$PSHOME\pwsh.exe" -Credential $credential -LoadUserProfile -WindowStyle Hidden -WorkingDirectory $folder -ArgumentList '-NoProfile','-NonInteractive','-File',('"' + $test + '"') -RedirectStandardError $errors -PassThru
    if (!$child.WaitForExit(240000)) { throw 'Standard-user smoke test timed out.' }
    if ($child.ExitCode -ne 0) {
        Get-Content -LiteralPath $errors -Tail 28
        Get-WinEvent -FilterHashtable @{LogName='Application'; Id=1000; StartTime=$child.StartTime} -ErrorAction SilentlyContinue |
            Where-Object { $_.Message -match 'loadowl\.exe' } | Select-Object -First 1 -ExpandProperty Message
        throw ("Standard-user smoke test failed at code {0} (0x{0:X8})." -f $child.ExitCode)
    }
    Write-Output 'Verified published Beta 2 migration, startup, saved preferences, installed app health and removal.'
    Write-Output 'Fresh standard profile passed launch, duplicate exit, restart, legacy preferences, removal, startup toggle, menus, exit and endpoint checks.'
} finally {
    Remove-LocalUser -SID $user.SID
}
