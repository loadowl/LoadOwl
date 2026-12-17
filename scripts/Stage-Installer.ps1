#requires -Version 7.0
[CmdletBinding()]
param(
    [string] $Compiler,
    # Supply an already verified staging directory to package the matching release build.
    [string] $PayloadDir,
    [ValidatePattern('^LoadOwlTest[a-f0-9]{12}$')] [string] $TestName
)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
Push-Location $root
try {
    if (!$Compiler) {
        $Compiler = @(
            "$root\target\tools\inno-6.7.3\ISCC.exe"
            "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe"
            "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe"
            (Get-Command ISCC.exe -ErrorAction SilentlyContinue).Source
        ) | Where-Object { $_ -and (Test-Path -LiteralPath $_ -PathType Leaf) } | Select-Object -First 1
    }
    if (!$Compiler) { throw 'Install Inno Setup 6.7.3 or supply -Compiler with the path to ISCC.exe.' }
    $metadata = cargo metadata --no-deps --locked --offline --format-version 1 | ConvertFrom-Json
    if ($LASTEXITCODE) { throw 'Cannot read the LoadOwl package version.' }
    $version = ($metadata.packages | Where-Object name -eq 'loadowl').version
    if ($version -cnotmatch '^(\d+\.\d+\.\d+)(?:-[a-zA-Z0-9.-]+)?$') { throw "Invalid version $version" }
    $numeric = $Matches[1] + '.0'
    if (!$PayloadDir) {
        & "$PSScriptRoot\Stage-Portable.ps1" -ExpectedTag "v$version"
        $PayloadDir = Join-Path $metadata.target_directory 'portable'
    }
    $payload = (Resolve-Path -LiteralPath $PayloadDir).Path
    $hash = (Get-FileHash -LiteralPath "$payload\loadowl.exe").Hash.ToLowerInvariant()
    if ((Get-Content -LiteralPath "$payload\loadowl.exe.sha256" -Raw).TrimEnd() -cne "$hash  loadowl.exe") {
        throw 'The executable and checksum do not match.'
    }
    if ((Get-FileHash -LiteralPath "$payload\LICENSE").Hash -ne (Get-FileHash -LiteralPath "$root\LICENSE").Hash -or
        !(Get-Item -LiteralPath "$payload\THIRD-PARTY.txt").Length) { throw 'Missing or invalid notices.' }
    $out = Join-Path $metadata.target_directory 'installer'
    $options = @("/DVersion=$version", "/DNumericVersion=$numeric", "/DPayload=$payload")
    if ($TestName) {
        $out = Join-Path $out $TestName
        $options += "/DTestName=$TestName"
    }
    $null = New-Item -ItemType Directory -Path $out -Force
    & $Compiler /Q "/O$out" @options "$root\installer\LoadOwl.iss"
    if ($LASTEXITCODE) { throw "Inno Setup failed with exit code $LASTEXITCODE." }
    $setup = Join-Path $out 'LoadOwl-Setup.exe'
    $digest = (Get-FileHash -LiteralPath $setup).Hash.ToLowerInvariant()
    "$digest  LoadOwl-Setup.exe" | Set-Content -LiteralPath "$setup.sha256" -Encoding ascii
    Write-Output "Built $setup ($version) SHA-256 $digest"
} finally {
    Pop-Location
}
