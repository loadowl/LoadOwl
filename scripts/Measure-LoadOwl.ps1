# Sample an already-running portable build without changing its settings.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][int]$ProcessId,
    [ValidateRange(1, 3600)][int]$DurationSeconds = 900,
    [ValidateRange(0, 300)][int]$WarmupSeconds = 120
)

$ErrorActionPreference = 'Stop'
$process = Get-Process -Id $ProcessId
if ($process.ProcessName -ne 'loadowl') { throw 'Select the LoadOwl process.' }
$null = $process.Handle
if (-not ('LoadOwlIO' -as [type])) {
    Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class LoadOwlIO {
    [StructLayout(LayoutKind.Sequential)]
    public struct Counters {
        public ulong Reads, Writes, Other, ReadBytes, WriteBytes, OtherBytes;
    }
    [DllImport("kernel32.dll", SetLastError = true)]
    private static extern bool GetProcessIoCounters(IntPtr process, out Counters data);
    public static Counters Read(IntPtr process) {
        Counters value;
        if (!GetProcessIoCounters(process, out value))
            throw new System.ComponentModel.Win32Exception(Marshal.GetLastWin32Error());
        return value;
    }
}
'@
}
$wait = $WarmupSeconds - ((Get-Date) - $process.StartTime).TotalSeconds
if ($wait -gt 0) { Start-Sleep -Seconds $wait }
$process.Refresh()
if ($process.HasExited) { throw 'LoadOwl exited during warmup.' }
$before = [LoadOwlIO]::Read($process.Handle)
$start = $process.TotalProcessorTime.TotalSeconds
$timer = [Diagnostics.Stopwatch]::StartNew()
$private = [Collections.Generic.List[long]]::new()
$observations = 0
$hits = 0
for ($i = 0; $i -lt $DurationSeconds; $i++) {
    $process.Refresh()
    if ($process.HasExited) { throw 'LoadOwl exited during sampling.' }
    $private.Add($process.PrivateMemorySize64)
    if ($i % 5 -eq 0) {
        $rows = netstat.exe -ano
        if ($LASTEXITCODE -ne 0 -or -not ($rows -match '^\s*(TCP|UDP)\s')) {
            throw 'Could not read endpoint tables.'
        }
        $observations++
        if ($rows -match "^\s*(TCP|UDP)\s.*\s$ProcessId\s*$") { $hits++ }
    }
    $remaining = $i + 1 - $timer.Elapsed.TotalSeconds
    if ($remaining -gt 0) { Start-Sleep -Seconds $remaining }
}
$process.Refresh()
if ($process.HasExited) { throw 'LoadOwl exited before final measurement.' }
$cpu = $process.TotalProcessorTime.TotalSeconds - $start
$seconds = $timer.Elapsed.TotalSeconds
$after = [LoadOwlIO]::Read($process.Handle)
$memory = $private | Measure-Object -Average -Maximum
[pscustomobject]@{
    ObservedSeconds = [math]::Round($seconds, 2)
    ProcessorCount = [Environment]::ProcessorCount
    CpuSeconds = $cpu
    MachineCpuPercent = [math]::Round(100 * $cpu / $seconds / [Environment]::ProcessorCount, 4)
    Samples = $memory.Count
    MeanPrivateMiB = [math]::Round($memory.Average / 1MB, 2)
    PeakPrivateMiB = [math]::Round($memory.Maximum / 1MB, 2)
    WriteOperations = $after.Writes - $before.Writes
    WriteBytes = $after.WriteBytes - $before.WriteBytes
    EndpointPolls = $observations
    PollsWithTcpOrUdp = $hits
}
