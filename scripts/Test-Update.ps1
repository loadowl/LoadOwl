#requires -Version 7.0
# Sign disposable Windows test payloads in memory. Never uses the release key.
[CmdletBinding()]
param([string]$Compiler)
$ErrorActionPreference = 'Stop'
Import-Module "$PSScriptRoot\Release.psm1" -Force
Push-Location (Split-Path $PSScriptRoot -Parent)
$previous = $env:LOADOWL_TEST_FIXTURES
$key = [Security.Cryptography.ECDsa]::Create([Security.Cryptography.ECCurve+NamedCurves]::nistP256)
try {
    $meta = cargo metadata --no-deps --locked --offline --format-version 1 | ConvertFrom-Json
    if ($LASTEXITCODE) { throw 'Cannot locate target folder.' }
    $name = 'LoadOwlTest' + [guid]::NewGuid().ToString('N').Substring(0, 12)
    $root = Join-Path $meta.target_directory "installer\$name"
    $payload = Join-Path $root 'test payload'
    $null = New-Item -ItemType Directory -Path $payload
    $env:LOADOWL_TEST_FIXTURES = $root
    @'
#![windows_subsystem="windows"]
fn main() {
    #[cfg(previous)]
    {
        std::fs::write("restored.ok", b"restored").unwrap();
        std::fs::write(format!(".update/started-{}",std::process::id()), b"").unwrap();
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
    #[cfg(not(previous))]
    {
        use std::{env,fs,process,thread,time::Duration};
        assert_eq!(env::args().nth(1).as_deref(),Some("--loadowl-health"));
        fs::write("candidate.ok",b"started").unwrap();
        let root=env::current_dir().unwrap();
        if root.ends_with("exit") {process::exit(1);}
        if root.ends_with("hang") {thread::sleep(Duration::from_secs(60));return;}
        fs::write(format!(".update/started-{}",process::id()),b"").unwrap();
        thread::sleep(Duration::from_secs(2));
    }
}
'@ | Set-Content -LiteralPath "$root\fixture.rs" -Encoding utf8NoBOM
    rustc --cfg previous "$root\fixture.rs" -o "$root\previous.exe"
    if ($LASTEXITCODE) { throw 'Could not build previous app fixture.' }
    rustc "$root\fixture.rs" -o "$payload\loadowl.exe"
    if ($LASTEXITCODE) { throw 'Could not build candidate app fixture.' }
    Copy-Item -LiteralPath LICENSE -Destination $payload
    'Test notice' | Set-Content -LiteralPath "$payload\THIRD-PARTY.txt"
    $app = (Get-FileHash "$payload\loadowl.exe").Hash.ToLowerInvariant()
    "$app  loadowl.exe" | Set-Content -LiteralPath "$payload\loadowl.exe.sha256" -Encoding ascii
    & "$PSScriptRoot\Stage-Installer.ps1" -Compiler $Compiler -PayloadDir $payload -TestName $name
    $setup = Get-Item -LiteralPath "$root\LoadOwl-Setup.exe"
    $pub = $key.ExportParameters($false).Q
    [IO.File]::WriteAllBytes("$root\test.pub", [byte[]]($pub.X + $pub.Y))
    foreach ($tag in 'v99.0.0','v0.0.1') {
        $file = if ($tag -eq 'v99.0.0') { 'LoadOwl-x64.update' } else { 'older.update' }
        $manifest = New-LoadOwlManifest $key $tag $setup.FullName "$payload\loadowl.exe"
        [IO.File]::WriteAllBytes("$root\$file", $manifest)
    }
    cargo test --offline --locked -- --ignored --exact settings::about::install::tests::signed_installer --nocapture
    if ($LASTEXITCODE) { throw 'Update integration test failed.' }
    if ((Test-Path -LiteralPath "HKCU:\Software\$name") -or
        (Test-Path -LiteralPath "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$($name)_is1") -or
        (Test-Path -LiteralPath (Join-Path ([Environment]::GetFolderPath('Programs')) "$name.lnk"))) {
        throw 'The update touched shortcuts or the test profile.'
    }
} finally {
    $key.Dispose()
    $env:LOADOWL_TEST_FIXTURES = $previous
    Pop-Location
}
