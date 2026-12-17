#requires -Version 7.2
using namespace System.Security.Cryptography
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Folder,
    [Parameter(Mandatory)][string]$Tag,
    [Parameter(Mandatory)][string]$Digest
)
$ErrorActionPreference = 'Stop'
Import-Module "$PSScriptRoot\Release.psm1" -Force
$pin = $env:LOADOWL_UPDATE_PUBLIC_KEY
if (!$pin -or $pin -cnotmatch '\A[0-9a-fA-F]{128}\z' -or !$env:LOADOWL_UPDATE_PRIVATE_KEY) {
    throw 'Missing update signing configuration.'
}
$folder = (Resolve-Path -LiteralPath $Folder).Path
if ((Get-LoadOwlBundleDigest $folder $Tag $pin) -cne $Digest) {
    throw 'Package, tag or pinned key changed since the build.'
}
# Never spawn a build, installer or external tool with the private key in scope.
$key = [ECDsa]::Create()
$bytes = $null
try {
    $bytes = [Convert]::FromBase64String($env:LOADOWL_UPDATE_PRIVATE_KEY)
    $consumed = 0
    $key.ImportPkcs8PrivateKey($bytes,[ref]$consumed)
    if ($consumed -ne $bytes.Length -or (Get-LoadOwlPublicKey $key) -ne $pin) {
        throw 'Private key does not match the pinned update key.'
    }
    $manifest = New-LoadOwlManifest $key $Tag "$folder\LoadOwl-Setup.exe" "$folder\loadowl.exe"
    [IO.File]::WriteAllBytes("$folder\LoadOwl-x64.update", $manifest)
} finally {
    if ($bytes) { [Array]::Clear($bytes,0,$bytes.Length) }
    $key.Dispose()
}
Write-Output "Signed and verified the update manifest for $Tag."
