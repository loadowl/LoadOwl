#requires -Version 7.2
# Shared by local staging, the isolated signing job and the upgrade tests.
using namespace System.Security.Cryptography
using namespace System.IO.Compression
$ErrorActionPreference = 'Stop'
$payload = 'loadowl.exe','loadowl.exe.sha256','LICENSE','THIRD-PARTY.txt'
$downloads = 'LoadOwl-Setup.exe','LoadOwl-Portable-x64.zip'

function Get-LoadOwlPublicKey([ECDsa]$Key) {
    $point = $Key.ExportParameters($false)
    if ($point.Curve.Oid.Value -ne [ECCurve+NamedCurves]::nistP256.Oid.Value) {
        throw 'A P-256 update key is required.'
    }
    [Convert]::ToHexString([byte[]]($point.Q.X + $point.Q.Y)).ToLowerInvariant()
}

function Get-LoadOwlHash([string]$File) {
    (Get-FileHash -LiteralPath $File -Algorithm SHA256).Hash.ToLowerInvariant()
}

function New-LoadOwlManifest([ECDsa]$Key, [string]$Tag, [string]$Installer, [string]$App) {
    if ($Tag.Length -gt 96 -or $Tag -cnotmatch '\Av\d+\.\d+\.\d+(?:-[a-zA-Z0-9.-]+)?\z') {
        throw 'Invalid LoadOwl release tag.'
    }
    $size = (Get-Item -LiteralPath $Installer).Length
    if ($size -lt 1 -or $size -gt 32MB) { throw 'Installer exceeds update limits.' }
    $lines = 'LoadOwl/windows-x64/1',$Tag,$size,(Get-LoadOwlHash $Installer),(Get-LoadOwlHash $App),''
    $body = [Text.Encoding]::UTF8.GetBytes(($lines -join [char]10))
    $format = [DSASignatureFormat]::IeeeP1363FixedFieldConcatenation
    $sig = $Key.SignData($body, [HashAlgorithmName]::SHA256, $format)
    if ($sig.Length -ne 64 -or !$Key.VerifyData($body, $sig, [HashAlgorithmName]::SHA256, $format)) {
        throw 'Update signature did not verify.'
    }
    return ,([byte[]]($sig + $body))
}

function New-LoadOwlPackages([string]$Target) {
    $out = Join-Path $Target 'packages'
    $null = New-Item -ItemType Directory -Force -Path $out
    foreach ($name in $payload) {
        Copy-Item -LiteralPath "$Target\portable\$name" -Destination $out -Force
    }
    foreach ($name in 'LoadOwl-Setup.exe','LoadOwl-Setup.exe.sha256') {
        Copy-Item -LiteralPath "$Target\installer\$name" -Destination $out -Force
    }
    $zip = Join-Path $out 'LoadOwl-Portable-x64.zip'
    $files = $payload | ForEach-Object { Join-Path $out $_ }
    Compress-Archive -LiteralPath $files -DestinationPath $zip -Force
    "$(Get-LoadOwlHash $zip)  LoadOwl-Portable-x64.zip" | Set-Content -LiteralPath "$zip.sha256" -Encoding ascii
}

function Get-LoadOwlBundleDigest([string]$Folder, [string]$Tag, [string]$PublicKey) {
    # Bind the tag and compiled key to the exact build handed to the signing job.
    $expected = $payload + $downloads + @($downloads | ForEach-Object { "$_.sha256" })
    $actual = @(Get-ChildItem -LiteralPath $Folder -Force)
    if ($actual.Count -ne $expected.Count -or ($actual | Where-Object {
        $_.PSIsContainer -or $_.LinkType -or !$_.Length -or $_.Name -cnotin $expected
    })) { throw 'Unexpected or missing release file.' }
    $hashes = @{}
    foreach ($file in $expected) { $hashes[$file] = Get-LoadOwlHash "$Folder\$file" }
    foreach ($file in $downloads + 'loadowl.exe') {
        if ((Get-Content -Raw -LiteralPath "$Folder\$file.sha256").TrimEnd() -cne "$($hashes[$file])  $file") {
            throw "Checksum mismatch for $file."
        }
    }
    if ($hashes['LICENSE'] -cne (Get-LoadOwlHash "$PSScriptRoot\..\LICENSE")) { throw 'Incorrect license.' }
    $zip = [ZipFile]::OpenRead("$Folder\LoadOwl-Portable-x64.zip")
    try {
        if ($zip.Entries.Count -ne $payload.Count) { throw 'Unexpected ZIP contents.' }
        foreach ($name in $payload) {
            $entry = $zip.GetEntry($name)
            if (!$entry -or $entry.Length -ne (Get-Item -LiteralPath "$Folder\$name").Length) {
                throw "Missing or invalid ZIP entry $name."
            }
            $stream = $entry.Open()
            try {
                if ([Convert]::ToHexString([SHA256]::HashData($stream)) -ne $hashes[$name]) {
                    throw "ZIP content mismatch for $name."
                }
            } finally { $stream.Dispose() }
        }
    } finally { $zip.Dispose() }
    $lines = @($Tag,$PublicKey) + @($expected | ForEach-Object { "$($hashes[$_])  $_" })
    [Convert]::ToHexString([SHA256]::HashData([Text.Encoding]::UTF8.GetBytes(($lines -join [char]10))))
}
Export-ModuleMember -Function Get-LoadOwlPublicKey,New-LoadOwlManifest,New-LoadOwlPackages,Get-LoadOwlBundleDigest
