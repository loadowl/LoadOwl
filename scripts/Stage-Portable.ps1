#requires -Version 7.0
# Build and verify local files only. No tag, upload or release.
[CmdletBinding()]
param([string] $ExpectedTag)

$ErrorActionPreference = 'Stop'
Push-Location (Split-Path $PSScriptRoot -Parent)
try {
    $metadata = cargo metadata --locked --offline --format-version 1 | ConvertFrom-Json
    if ($LASTEXITCODE) { throw 'Cannot resolve the locked dependencies. Run cargo fetch --locked first.' }
    $app = $metadata.packages | Where-Object id -eq $metadata.resolve.root
    if ($app.name -ne 'loadowl' -or $app.license -ne 'MIT') { throw 'Unexpected package identity.' }
    if ($ExpectedTag -and $ExpectedTag -cne "v$($app.version)") {
        throw "Expected v$($app.version) for this source tree, got $ExpectedTag."
    }

    # Group identical notices while retaining each package name and version.
    $notices = [ordered]@{}
    foreach ($pkg in ($metadata.packages | Sort-Object name, version)) {
        if ($pkg.id -eq $app.id) { continue }
        $files = switch -Exact ($pkg.license) {
            'MIT OR Apache-2.0' { 'LICENSE-MIT' }
            '(MIT OR Apache-2.0) AND Unicode-3.0' { 'LICENSE-MIT'; 'LICENSE-UNICODE' }
            default { throw "Review $($pkg.name) licensing before packaging." }
        }
        foreach ($file in $files) {
            $path = Join-Path (Split-Path $pkg.manifest_path) $file
            $notice = (Get-Content -LiteralPath $path -Raw -Encoding utf8).Trim()
            if (!$notice) { throw "Empty notice for $($pkg.name)" }
            if (!$notices.Contains($notice)) { $notices[$notice] = @() }
            $notices[$notice] += "$($pkg.name) $($pkg.version)"
        }
    }
    $body = foreach ($entry in $notices.GetEnumerator()) {
        ($entry.Value -join ', ') + [Environment]::NewLine + [Environment]::NewLine + $entry.Key
    }

    cargo build --release --locked --offline
    if ($LASTEXITCODE) { throw 'The portable build failed.' }
    $target = $metadata.target_directory
    $bin = Join-Path $target 'release/loadowl.exe'
    $bytes = [IO.File]::ReadAllBytes($bin)
    $pe = [BitConverter]::ToInt32($bytes, 0x3c)
    if ([BitConverter]::ToUInt32($bytes, $pe) -ne 0x4550 -or
        [BitConverter]::ToUInt16($bytes, $pe + 4) -ne 0x8664) { throw 'Expected a Windows x64 executable.' }

    $folder = Join-Path $target 'portable'
    $null = New-Item -ItemType Directory -Force -Path $folder
    $copy = Join-Path $folder 'loadowl.exe'
    Copy-Item -LiteralPath $bin -Destination $copy
    Copy-Item -LiteralPath LICENSE -Destination $folder
    $body -join "`r`n`r`n" | Set-Content -LiteralPath (Join-Path $folder 'THIRD-PARTY.txt') -Encoding utf8NoBOM
    $hash = (Get-FileHash -LiteralPath $bin -Algorithm SHA256).Hash.ToLowerInvariant()
    "$hash  loadowl.exe" | Set-Content -LiteralPath "$copy.sha256" -Encoding utf8NoBOM
    $check = (Get-FileHash -LiteralPath $copy -Algorithm SHA256).Hash.ToLowerInvariant()
    if ((Get-Content -LiteralPath "$copy.sha256" -Raw).TrimEnd() -cne "$check  loadowl.exe") {
        throw 'The staged copy does not match its detached checksum.'
    }
    if ((Get-FileHash LICENSE).Hash -ne (Get-FileHash (Join-Path $folder 'LICENSE')).Hash) {
        throw 'The packaged license differs from the original.'
    }
    $signature = (Get-AuthenticodeSignature -LiteralPath $copy).Status
    Write-Output "Verified LoadOwl $($app.version) x64, $($bytes.Length) bytes, $signature, SHA-256 $check"
    Write-Output "Staged $($metadata.packages.Count - 1) dependency notices and the project license in $folder"
} finally {
    Pop-Location
}
