#requires -Version 7.0
# Run in the repository root with the MSVC toolchain and English Windows counters.
# Only per-run aggregates go to stdout. No trace, process names or files are saved.
$ErrorActionPreference = 'Stop'
cargo test --offline --locked --no-run
if ($LASTEXITCODE) { throw 'Build the locked tests before sampling.' }
$capacity = (Get-CimInstance Win32_OperatingSystem).TotalVisibleMemorySize * 1024.0
$rows = 1,2 | ForEach-Object -Parallel {
    $ErrorActionPreference = 'Stop'
    if ($_ -eq 1) {
        cargo test --offline --locked --quiet -- --exact metrics::tests::compare_task_manager --ignored --nocapture 2>&1 |
            Where-Object { $_ -match '^\d{13},' } | ForEach-Object {
                $fields = $_.Split(',')
                [pscustomobject]@{ Source='LoadOwl'; Time=[long]$fields[0]; Utility=[double]$fields[1]
                    Busy=[double]$fields[2]; RAM=[double]$fields[3] }
            }
        if ($LASTEXITCODE) { throw 'Sampler failed.' }
    } else {
        Get-Counter -Counter '\Processor Information(_Total)\% Processor Utility',
            '\Processor Information(_Total)\% Processor Time','\Memory\Available Bytes' -SampleInterval 1 -MaxSamples 60 |
            ForEach-Object {
                $values = $_.CounterSamples.CookedValue
                [pscustomobject]@{ Source='Windows'; Time=([DateTimeOffset]$_.Timestamp).ToUnixTimeMilliseconds()
                    Utility=$values[0]; Busy=$values[1]; RAM=100-100*$values[2]/$using:capacity }
            }
    }
} -ThrottleLimit 2
$app = @($rows | Where-Object Source -eq 'LoadOwl')
$reference = @($rows | Where-Object Source -eq 'Windows')
if ($app.Count -ne 60 -or $reference.Count -ne 60) { throw 'Expected 60 observations per sampler.' }
$pairs = foreach ($sample in $app) {
    $closest = $reference | Sort-Object { [Math]::Abs($_.Time - $sample.Time) } | Select-Object -First 1
    if ([Math]::Abs($closest.Time - $sample.Time) -le 500) {
        [pscustomobject]@{ LoadOwl=$sample; Windows=$closest }
    }
}
if ($pairs.Count -lt 55) { throw 'Insufficient overlap. Repeat under stable load.' }
foreach ($metric in 'Utility','Busy','RAM') {
    $left = ($pairs.LoadOwl | Measure-Object -Property $metric -Average).Average
    $right = ($pairs.Windows | Measure-Object -Property $metric -Average).Average
    [pscustomobject]@{ Metric=$metric; Pairs=$pairs.Count; LoadOwlPercent=[Math]::Round($left,3)
        WindowsPercent=[Math]::Round($right,3); DeltaPoints=[Math]::Round($left - $right,3) }
}
