# Run only on a disposable runner. Never capture the developer's desktop activity.
param([switch] $NetworkSpeeds, [switch] $HardwareProviders)
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:LOADOWL_RUNNER -ne 'github-hosted' -or !$IsWindows) {
    throw 'Privacy trace requires an ephemeral GitHub-hosted Windows runner.'
}
$session = "LoadOwl-$([guid]::NewGuid().ToString('N'))"
$trace = Join-Path $env:RUNNER_TEMP "$session.etl"
$control = Join-Path $env:RUNNER_TEMP "$session.control"
$bin = (Resolve-Path 'target/release/loadowl.exe').Path
$profileKey = $null
$restoreFeatures = $false

# File creates, writes and new files, plus IPv4/IPv6 events. Keep the ETL private
# to this VM. Only counts from our own processes are printed.
$providers = Join-Path $env:RUNNER_TEMP "$session.providers"
@('Microsoft-Windows-Kernel-File 0x1280 5', 'Microsoft-Windows-Kernel-Network 0x30 5') |
    Set-Content -LiteralPath $providers -Encoding ascii
logman.exe create trace $session -ets -o $trace -bs 256 -nb 16 128 -pf $providers
if ($LASTEXITCODE) { throw 'Could not start the privacy trace.' }
try {
    [IO.File]::WriteAllText($control, 'control')
    # Prove the network provider sees a known connection from the test host.
    $listener = [Net.Sockets.TcpListener]::new([Net.IPAddress]::Loopback, 0)
    $client = [Net.Sockets.TcpClient]::new()
    try {
        $listener.Start()
        $client.Connect($listener.LocalEndpoint)
        $listener.AcceptTcpClient().Dispose()
    } finally {
        $client.Dispose()
        $listener.Stop()
    }
    if ($NetworkSpeeds -or $HardwareProviders) {
        $features = 3
        if ($NetworkSpeeds) { $features = $features -bor 128 }
        if ($HardwareProviders) { $features = $features -bor 768 }
        # Only the disposable runner's profile, after the default trace.
        $profileKey = [Microsoft.Win32.Registry]::CurrentUser.CreateSubKey('Software\LoadOwl')
        $previous = $profileKey.GetValue('Features', $null)
        $profileKey.SetValue('Features', $features, [Microsoft.Win32.RegistryValueKind]::DWord)
        $restoreFeatures = $true
        if ($profileKey.GetValue('Features') -ne $features) { throw 'Feature opt-in failed' }
    }
    $app = Start-Process -FilePath $bin -WindowStyle Hidden -PassThru
    try {
        Start-Sleep -Seconds 22
        if ($app.HasExited) { throw "LoadOwl exited before sampling completed ($($app.ExitCode))." }
    } finally {
        if (!$app.HasExited) { $app.Kill(); $app.WaitForExit() }
    }
} finally {
    try {
        logman.exe stop $session -ets
        if ($LASTEXITCODE) { throw 'Could not stop the privacy trace.' }
    } finally {
        if ($restoreFeatures) {
            if ($null -eq $previous) { $profileKey.DeleteValue('Features', $false) }
            else { $profileKey.SetValue('Features', $previous, [Microsoft.Win32.RegistryValueKind]::DWord) }
        }
        if ($profileKey) { $profileKey.Dispose() }
    }
}

$checks = 0
$connections = 0
$opens = 0
$writes = 0
$network = 0
$created = 0
$knownFiles = @{}
$pipes = 0
Get-WinEvent -Path $trace -Oldest | ForEach-Object {
    $event = $_
    if ($event.ProviderName -eq 'Microsoft-Windows-Kernel-File') {
        if ($event.ProcessId -eq $PID -and $event.Id -eq 16) { $checks++ }
        if ($event.ProcessId -eq $app.Id) {
            $fields = @{}
            foreach ($data in ([xml]$event.ToXml()).Event.EventData.Data) {
                $fields[$data.Name] = $data.InnerText
            }
            switch ($event.Id) {
                12 { $opens++; $knownFiles[$fields.FileObject] = $fields.FileName }
                30 { $created++ }
                16 {
                    if ($knownFiles[$fields.FileObject] -like '\Device\NamedPipe\*') { $pipes++ }
                    else { $writes++ }
                }
            }
        }
    } elseif ($event.ProviderName -eq 'Microsoft-Windows-Kernel-Network') {
        if ($event.Properties.Count -and $event.Properties[0].Value -eq $PID) { $connections++ }
        if ($event.Properties.Count -and $event.Properties[0].Value -eq $app.Id) { $network++ }
    }
}
Write-Output "ETW LoadOwl opens=$opens new_files=$created writes=$writes named_pipe_writes=$pipes network_events=$network control_writes=$checks control_network=$connections"
if (!$checks -or !$opens -or !$connections) { throw 'Incomplete trace. Missing controls or LoadOwl file opens.' }
if ($network -or $writes -or $created) { throw 'Unexpected file or network activity. Inspect the test scenario.' }
