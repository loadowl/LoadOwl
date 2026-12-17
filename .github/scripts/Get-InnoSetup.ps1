#requires -Version 7.2
# Use the same portable compiler for tests and releases, without machine-wide setup.
$ErrorActionPreference = 'Stop'
$version = '6.7.3'
$expected = '9c73c3bae7ed48d44112a0f48e66742c00090bdb5bef71d9d3c056c66e97b732'
$dir = Join-Path ([IO.Path]::GetTempPath()) "LoadOwl-Inno-$([guid]::NewGuid())"
$null = New-Item -ItemType Directory -Path $dir
$exe = Join-Path $dir "innosetup-$version.exe"
$dest = Join-Path $dir 'compiler'
$url = "https://github.com/jrsoftware/issrc/releases/download/is-6_7_3/innosetup-$version.exe"
curl.exe --fail --silent --show-error --location --proto '=https' --proto-redir '=https' --max-time 120 --retry 2 -o $exe $url
if ($LASTEXITCODE -or (Get-FileHash -LiteralPath $exe).Hash -ne $expected) {
    throw 'Inno Setup download or checksum failed.'
}
$setup = Start-Process -FilePath $exe -WindowStyle Hidden -PassThru -Wait -ArgumentList @(
    '/PORTABLE=1','/CURRENTUSER','/VERYSILENT','/NORESTART','/SUPPRESSMSGBOXES','/SP-',('/DIR="{0}"' -f $dest))
$compiler = Join-Path $dest 'ISCC.exe'
if ($setup.ExitCode -or !(Test-Path -LiteralPath $compiler -PathType Leaf)) { throw 'Compiler setup failed.' }
if ($env:GITHUB_ENV) { "LOADOWL_ISCC=$compiler" | Add-Content -LiteralPath $env:GITHUB_ENV -Encoding utf8NoBOM }
$compiler
