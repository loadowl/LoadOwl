#requires -Version 7.2
# Exercise the real draft script against a local stand-in for GitHub CLI.
[CmdletBinding()]
param([Parameter(Mandatory)][string]$SignedFolder)
$ErrorActionPreference = 'Stop'
$mock = @{
    tag = 'v1.0.0-beta.1'
    sha = 'a' * 40
    writes = 0
    releases = @()
    corrupt = $false
}

function gh {
    $global:LASTEXITCODE = 0
    switch ("$($args[0]) $($args[1])") {
        "api repos/{owner}/{repo}/commits/$($mock.tag)" { return $mock.sha }
        'api repos/{owner}/{repo}/releases?per_page=100' {
            # The matching release is on page two.
            return ConvertTo-Json -InputObject @(@(@{tag_name='v0.0.1'}),$mock.releases) -Depth 8 -Compress
        }
        'release create' {
            if ('--draft' -notin $args -or '--verify-tag' -notin $args -or '--prerelease' -notin $args) {
                throw 'Unsafe create options.'
            }
        }
        'release upload' {
            if ('--clobber' -notin $args) { throw 'Unexpected upload options.' }
        }
        default { throw 'Unexpected GitHub CLI action.' }
    }
    $mock.writes++
    $records = foreach ($file in $args[3..11]) {
        $hash = (Get-FileHash -LiteralPath $file).Hash.ToLowerInvariant()
        if ($mock.corrupt) { $hash = 'bad' }
        @{name=(Split-Path $file -Leaf);state='uploaded';digest="sha256:$hash"}
    }
    $mock.releases = @(@{tag_name=$mock.tag;draft=$true;assets=$records})
}

function Assert-DraftRejected([string]$Message) {
    try { & "$PSScriptRoot\New-ReleaseDraft.ps1" }
    catch {
        if ($_.Exception.Message -notlike "$Message*") { throw }
        return
    }
    throw "Missing rejection for $Message."
}

$old = $env:GITHUB_REF_TYPE,$env:GITHUB_REF_NAME,$env:GITHUB_SHA,$env:GH_TOKEN
$root = Join-Path (Split-Path $SignedFolder -Parent) "draft-$([guid]::NewGuid())"
$null = New-Item -ItemType Directory -Path "$root\target"
Copy-Item -LiteralPath $SignedFolder -Destination "$root\target\packages" -Recurse
Push-Location $root
try {
    $env:GH_TOKEN = 'offline-test'
    $env:GITHUB_REF_TYPE = 'tag'
    $env:GITHUB_REF_NAME = $mock.tag
    $env:GITHUB_SHA = 'moved'
    Assert-DraftRejected 'Release tag moved'
    $env:GITHUB_SHA = $mock.sha
    & "$PSScriptRoot\New-ReleaseDraft.ps1"
    & "$PSScriptRoot\New-ReleaseDraft.ps1"
    $mock.releases[0].draft = $false
    Assert-DraftRejected 'Cannot change a published'
    if ($mock.writes -ne 2) { throw 'Incorrect number of draft writes.' }
    $mock.releases[0].draft = $true
    $mock.corrupt = $true
    Assert-DraftRejected 'GitHub draft verification failed'
    Write-Output 'Passed simulated draft creation, refresh, tag move, publication and asset digest checks.'
} finally {
    $env:GITHUB_REF_TYPE,$env:GITHUB_REF_NAME,$env:GITHUB_SHA,$env:GH_TOKEN = $old
    Pop-Location
}
