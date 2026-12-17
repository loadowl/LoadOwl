# Only for disposable GitHub-hosted Windows runners. Never change a developer's accounts.
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:LOADOWL_RUNNER -ne 'github-hosted' -or !$IsWindows) {
    throw 'This test requires an ephemeral GitHub-hosted Windows runner.'
}

# Copy only the portable executable and test into a directory readable by Users.
$folder = Join-Path $env:PUBLIC "LoadOwl-smoke-$([guid]::NewGuid().ToString('N'))"
$null = New-Item -ItemType Directory -Path $folder
Copy-Item -LiteralPath 'target/release/loadowl.exe' -Destination $folder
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
    if (!$child.WaitForExit(120000)) { throw 'Standard-user smoke test timed out.' }
    if ($child.ExitCode -ne 0) {
        Get-Content -LiteralPath $errors -Tail 10
        Get-WinEvent -FilterHashtable @{LogName='Application'; Id=1000; StartTime=$child.StartTime} -ErrorAction SilentlyContinue |
            Where-Object { $_.Message -match 'loadowl\.exe' } | Select-Object -First 1 -ExpandProperty Message
        throw ("Standard-user smoke test failed at code {0} (0x{0:X8})." -f $child.ExitCode)
    }
    Write-Output 'Fresh standard profile passed launch, duplicate exit, restart, legacy preferences, removal, startup toggle, menus, exit and endpoint checks.'
} finally {
    Remove-LocalUser -SID $user.SID
}
