#requires -Version 7.2
[CmdletBinding()]
param([string]$ExpectedTag, [string]$Compiler, [switch]$ForRelease)
$ErrorActionPreference = 'Stop'
Import-Module "$PSScriptRoot\Release.psm1" -Force
Push-Location (Split-Path $PSScriptRoot -Parent)
try {
    $meta = cargo metadata --no-deps --locked --offline --format-version 1 | ConvertFrom-Json
    if ($LASTEXITCODE) { throw 'Cannot read Cargo metadata.' }
    $tag = 'v' + ($meta.packages | Where-Object name -eq loadowl).version
    if ($ExpectedTag -and $ExpectedTag -cne $tag) { throw 'Release tag does not match Cargo.toml.' }
    $pin = $env:LOADOWL_UPDATE_PUBLIC_KEY
    if ($ForRelease -and (!$ExpectedTag -or !$pin)) { throw 'Release builds require the tag and public update key.' }
    if ($pin -and $pin -cnotmatch '\A[0-9a-fA-F]{128}\z') { throw 'Invalid public update key.' }
    if ($env:LOADOWL_UPDATE_PRIVATE_KEY) { throw 'Keep the private update key out of the build job.' }

    & "$PSScriptRoot\Stage-Portable.ps1" -ExpectedTag $tag
    $target = $meta.target_directory
    if ($ForRelease) {
        # The update verifier embeds the public key as an ASCII hex literal.
        $app = [IO.File]::ReadAllBytes("$target\portable\loadowl.exe")
        if (![Text.Encoding]::ASCII.GetString($app).Contains($pin)) {
            throw 'The packaged app is missing the configured update pin.'
        }
    }
    & "$PSScriptRoot\Stage-Installer.ps1" -Compiler $Compiler -PayloadDir "$target\portable"
    New-LoadOwlPackages $target
    $folder = "$target\packages"
    $digest = Get-LoadOwlBundleDigest $folder $tag $pin
    Write-Output "Verified eight release files for $tag in $folder"
    Write-Output "Bundle SHA-256 $digest"
    if ($ForRelease -and $env:GITHUB_OUTPUT) {
        "digest=$digest" | Add-Content -LiteralPath $env:GITHUB_OUTPUT -Encoding ascii
    }
} finally { Pop-Location }
