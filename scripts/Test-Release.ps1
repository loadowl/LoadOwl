#requires -Version 7.2
using namespace System.Security.Cryptography
# Run only with disposable keys. The directory picked up by the draft job stays untouched.
$ErrorActionPreference = 'Stop'
Import-Module "$PSScriptRoot\Release.psm1" -Force
if ($env:LOADOWL_UPDATE_PRIVATE_KEY) { throw 'Do not expose signing secrets to package tests.' }
$meta = cargo metadata --locked --offline --no-deps --format-version 1 | ConvertFrom-Json
if ($LASTEXITCODE) { throw 'Cannot read Cargo metadata.' }
$tag = 'v' + ($meta.packages | Where-Object name -eq loadowl).version
$source = Join-Path $meta.target_directory 'packages'
$test = Join-Path $meta.target_directory "release-tests\$([guid]::NewGuid())"
$null = New-Item -ItemType Directory -Path $test
$original = $env:LOADOWL_UPDATE_PUBLIC_KEY
$key = [ECDsa]::Create([ECCurve+NamedCurves]::nistP256)
$other = [ECDsa]::Create([ECCurve+NamedCurves]::nistP256)
function Assert-ReleaseRejected([string]$Reason) {
    $file = "$test\LoadOwl-x64.update"
    $before = if (Test-Path -LiteralPath $file) { (Get-FileHash -LiteralPath $file).Hash }
    try { & "$PSScriptRoot\Sign-Release.ps1" -Folder $test -Tag $tag -Digest $digest }
    catch {
        if ($_.Exception.Message -notlike "$Reason*") { throw }
        $after = if (Test-Path -LiteralPath $file) { (Get-FileHash -LiteralPath $file).Hash }
        if ($before -cne $after) { throw 'Rejection changed the manifest.' }
        return
    }
    throw "Expected rejection for $Reason."
}
try {
    $null = Get-LoadOwlBundleDigest $source $tag $original
    Get-ChildItem -LiteralPath $source | Copy-Item -Destination $test
    $env:LOADOWL_UPDATE_PUBLIC_KEY = Get-LoadOwlPublicKey $key
    $digest = Get-LoadOwlBundleDigest $test $tag $env:LOADOWL_UPDATE_PUBLIC_KEY
    Assert-ReleaseRejected 'Missing update signing configuration'
    $env:LOADOWL_UPDATE_PRIVATE_KEY = [Convert]::ToBase64String($other.ExportPkcs8PrivateKey())
    Assert-ReleaseRejected 'Private key does not match'
    $env:LOADOWL_UPDATE_PRIVATE_KEY = [Convert]::ToBase64String($key.ExportPkcs8PrivateKey())
    $setup = "$test\LoadOwl-Setup.exe"
    Add-Content -LiteralPath $setup -Value 'tampered'
    Assert-ReleaseRejected 'Checksum mismatch'
    "$((Get-FileHash -LiteralPath $setup).Hash.ToLowerInvariant())  LoadOwl-Setup.exe" | Set-Content -LiteralPath "$setup.sha256"
    Assert-ReleaseRejected 'Package, tag or pinned key changed'
    Copy-Item -LiteralPath "$source\LoadOwl-Setup.exe","$source\LoadOwl-Setup.exe.sha256" -Destination $test -Force
    & "$PSScriptRoot\Sign-Release.ps1" -Folder $test -Tag $tag -Digest $digest
    $manifest = [IO.File]::ReadAllBytes("$test\LoadOwl-x64.update")
    $signature = [byte[]]$manifest[0..63]
    $body = [byte[]]$manifest[64..($manifest.Length-1)]
    $lines = 'LoadOwl/windows-x64/1',$tag,(Get-Item $setup).Length,
        (Get-FileHash $setup).Hash.ToLowerInvariant(),(Get-FileHash "$test\loadowl.exe").Hash.ToLowerInvariant(),''
    if ([Text.Encoding]::UTF8.GetString($body) -cne ($lines -join [char]10) -or
        !$key.VerifyData($body,$signature,[HashAlgorithmName]::SHA256,[DSASignatureFormat]::IeeeP1363FixedFieldConcatenation)) {
        throw 'Manifest does not match the staged installer and application.'
    }
    Assert-ReleaseRejected 'Unexpected or missing release file'
    $env:LOADOWL_UPDATE_PRIVATE_KEY = $null
    & "$PSScriptRoot\..\.github\scripts\Test-ReleaseDraft.ps1" -SignedFolder $test
    Write-Output 'Passed package signing, missing and mismatched key, tamper and stale manifest checks.'
} finally {
    $env:LOADOWL_UPDATE_PRIVATE_KEY = $null
    $env:LOADOWL_UPDATE_PUBLIC_KEY = $original
    $other.Dispose()
    $key.Dispose()
}
