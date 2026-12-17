#requires -Version 7.2
# Only a verified tag and a complete signed bundle may reach this step.
$ErrorActionPreference = 'Stop'
$tag = $env:GITHUB_REF_NAME
if (!$env:GH_TOKEN -or $env:GITHUB_REF_TYPE -ne 'tag' -or $tag -cnotmatch '\Av\d+\.\d+\.\d+(?:-[a-zA-Z0-9.-]+)?\z') {
    throw 'Expected a version tag on the release runner.'
}
$assets = @(Get-ChildItem -LiteralPath 'target/packages' -Force)
if ($assets.Count -ne 9 -or !($assets | Where-Object Name -ceq 'LoadOwl-x64.update')) {
    throw 'Expected the eight checked assets and the signed manifest.'
}
$paths = $assets.FullName
$notes = Join-Path 'docs/releases' "$tag.md"
$commit = gh api "repos/{owner}/{repo}/commits/$tag" --jq '.sha'
if ($LASTEXITCODE -or $commit -cne $env:GITHUB_SHA) { throw 'Release tag moved.' }

function Get-LoadOwlDraft {
    $releases = gh api 'repos/{owner}/{repo}/releases?per_page=100' --paginate --slurp
    if ($LASTEXITCODE) { throw 'Cannot check existing releases.' }
    $existing = @(foreach ($page in (ConvertFrom-Json -InputObject ($releases -join [char]10) -NoEnumerate)) {
        $page | Where-Object tag_name -ceq $tag
    })
    if (!$existing.Count) { return }
    if ($existing.Count -ne 1 -or $existing[0].draft -ne $true) { throw 'Cannot change a published or ambiguous release.' }
    $existing[0]
}

$draft = Get-LoadOwlDraft
if ($draft) {
    if ($draft.assets | Where-Object name -CNotIn $assets.Name) { throw 'Review unexpected files in the draft.' }
    gh release upload $tag @paths --clobber
    if ($LASTEXITCODE) { throw 'Draft upload failed.' }
    if (Test-Path -LiteralPath $notes -PathType Leaf) {
        gh release edit $tag --draft --notes-file $notes
        if ($LASTEXITCODE) { throw 'Draft notes update failed.' }
    }
} else {
    $options = @('--draft','--verify-tag')
    if (Test-Path -LiteralPath $notes -PathType Leaf) {
        $options += @('--notes-file',$notes)
    } else {
        $options += '--generate-notes'
    }
    if ($tag.Contains('-')) { $options += '--prerelease' }
    gh release create $tag @paths --title "LoadOwl $tag" @options
    if ($LASTEXITCODE) { throw 'Draft creation failed.' }
}
$draft = Get-LoadOwlDraft
if (!$draft -or $draft.assets.Count -ne $assets.Count) { throw 'Incomplete draft.' }
foreach ($file in $assets) {
    $remote = @($draft.assets | Where-Object name -ceq $file.Name)
    $digest = 'sha256:' + (Get-FileHash -LiteralPath $file.FullName).Hash.ToLowerInvariant()
    if ($remote.Count -ne 1 -or $remote[0].state -ne 'uploaded' -or $remote[0].digest -cne $digest) {
        throw "GitHub draft verification failed for $($file.Name)."
    }
}
Write-Output "Verified all nine assets on draft $tag. Awaiting manual publication."
