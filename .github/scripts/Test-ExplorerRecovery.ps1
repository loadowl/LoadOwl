# Exercise Explorer replacement only on the disposable Windows VM used by CI.
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:LOADOWL_RUNNER -ne 'github-hosted' -or !$IsWindows -or
    $env:RUNNER_OS -ne 'Windows' -or !$env:RUNNER_TEMP) {
    throw 'Explorer recovery requires an ephemeral GitHub-hosted Windows runner.'
}

Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class OwlShellTest {
    [DllImport("user32.dll", CharSet=CharSet.Unicode)]
    static extern IntPtr FindWindowEx(IntPtr parent, IntPtr after, string cls, string title);
    [DllImport("user32.dll")]
    static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
    public static int TrayPid() {
        var tray = FindWindowEx(IntPtr.Zero, IntPtr.Zero, "Shell_TrayWnd", null);
        if (tray == IntPtr.Zero) return 0;
        GetWindowThreadProcessId(tray, out uint pid);
        return (int)pid;
    }
    public static int Overlays(int app) {
        int count = 0;
        var hwnd = IntPtr.Zero;
        while ((hwnd = FindWindowEx(IntPtr.Zero, hwnd, "LoadOwl.Overlay", null)) != IntPtr.Zero) {
            GetWindowThreadProcessId(hwnd, out uint pid);
            if (pid == app) count++;
        }
        return count;
    }
}
'@

$old = [OwlShellTest]::TrayPid()
if (!$old) { throw 'The hosted desktop has no active Explorer shell.' }
$shell = Get-Process -Id $old
if ($shell.SessionId -ne (Get-Process -Id $PID).SessionId -or $shell.Path -ne "$env:WINDIR\explorer.exe") {
    throw 'Expected the Explorer shell in the hosted runner session.'
}
$app = Start-Process -FilePath (Resolve-Path 'target/release/loadowl.exe').Path -WindowStyle Hidden -PassThru
try {
    function Wait-Overlay([int]$PreviousShell) {
        $deadline = [DateTime]::UtcNow.AddSeconds(30)
        do {
            Start-Sleep -Milliseconds 400
            if ($app.HasExited) { throw 'LoadOwl stopped during the shell test.' }
            $current = [OwlShellTest]::TrayPid()
            if ($current -and $current -ne $PreviousShell -and [OwlShellTest]::Overlays($app.Id) -eq 1) { return }
        } while ([DateTime]::UtcNow -lt $deadline)
        throw 'Expected exactly one primary overlay on the active shell.'
    }
    Wait-Overlay 0
    $shell.Kill()
    if (!$shell.WaitForExit(10000)) { throw 'The test shell did not exit.' }
    Start-Sleep -Seconds 3
    if (![OwlShellTest]::TrayPid()) {
        Start-Process -FilePath "$env:WINDIR\explorer.exe" -WindowStyle Hidden
    }
    Wait-Overlay $old
    Start-Sleep -Seconds 4
    if ($app.HasExited -or [OwlShellTest]::Overlays($app.Id) -ne 1) { throw 'Overlay count changed after recovery.' }
    Write-Output 'Explorer restarted on the hosted desktop. The original LoadOwl process has exactly one overlay.'
} finally {
    if (!$app.HasExited) { $app.Kill(); $app.WaitForExit() }
}
