#requires -Version 7.2
# Replace only the GitHub transport. No credentials, network requests or release writes.
. (Join-Path $PSScriptRoot 'Publish-Release.ps1')

$sha = 'a' * 40
$owner = @{ id = 268453345; login = 'JasXTD' }
$uploads = @{}
$assets = foreach ($name in (@(Get-PublicReleaseFileNames -Version '3.24.0' -MacPreview) + 'SHA256SUMS-3.24.0')) {
    $uploads[$name] = @{ Hash = 'b' * 64; Size = 123 }
    @{ name = $name; label = $null; uploader = $owner; state = 'uploaded'; size = 123; digest = 'sha256:' + 'b' * 64 }
}
$public = @{
    name = 'Example release'; body = 'Example release notes'
    id = 42; author = $owner; tag_name = 'v3.24.0'; draft = $false
    published_at = 'published'; prerelease = $false; assets = $assets
}
$draftRelease = $public.Clone()
$draftRelease.draft = $true
$draftRelease.published_at = $null

function Invoke-ReleaseApi($Method, $Path, $Body) {
    $repo = @{ owner = $owner; default_branch = 'main'; private = $false; archived = $false; permissions = @{ push = $true } }
    if ($Method -cne 'GET') { $writes.Add("$Method $Path") }
    switch -CaseSensitive ("$Method $Path") {
        'GET /user' {
            if ($case -eq 'other account') { return @{ id = 1 } }
            return $owner
        }
        'GET /repos/JasXTD/Download-Engine' { $repo.id = 1434735919; return $repo }
        'GET /repos/JasXTD/homebrew-tap' {
            $repo.id = if ($case -eq 'other tap') { 1 } else { 1496608747 }
            return $repo
        }
        "GET $workflow" {
            $state = if ($case -eq 'disabled') { 'disabled_manually' } else { 'active' }
            return @{ id = 7; state = $state; path = '.github/workflows/update.yml' }
        }
        "GET $appApi/git/ref/tags/v3.24.0" {
            $target = if ($case -eq 'moved tag') { 'f' * 40 } else { $sha }
            return @{ object = @{ type = 'commit'; sha = $target } }
        }
        "GET $appApi/compare/$sha...main?per_page=1" {
            $state = if ($case -eq 'diverged') { 'diverged' } else { 'ahead' }
            return @{ status = $state; merge_base_commit = @{ sha = $sha } }
        }
        "GET $appApi/releases/latest" {
            if ($case -eq 'downgrade') { return @{ tag_name = 'v3.25.0' } }
            if ($draftNumber -and (!$writes.Count -or ($case -eq 'delayed latest' -and !$waits.Count))) {
                return @{ id = 41; tag_name = 'v3.23.0' }
            }
            if ($case -eq 'latest changed') { $other = $public.Clone(); $other.id = 43; return $other }
            return $public
        }
        "GET $appApi/releases/42" {
            $copy = $draftRelease.Clone()
            $copy.assets = @($assets | ForEach-Object { $_.Clone() })
            switch ($case) {
                'prerelease'  { $copy.prerelease = $true }
                'published'   { $copy.draft = $false }
                'wrong owner' { $copy.author = @{ id = 1 } }
                'incomplete'  { $copy.assets = @($assets | Where-Object { $_.name -notlike '*-arm64*' }) }
                'tampered'    { $copy.assets[-1].digest = 'sha256:' + 'f' * 64 }
                'duplicate'   { $copy.assets[1] = $copy.assets[0] }
                'uploader'    { $copy.assets[0].uploader = @{ id = 1 } }
                'private title' { $copy.name = 'Folder /home' + '/private-fixture/build' }
                'private notes' { $copy.body = 'ghp_' + ('Z' * 36) }
                'private label' {
                    $copy.assets[0].label = 'Download'
                    $copy.assets[1].label = 'ghp_' + ('Z' * 36)
                }
            }
            return $copy
        }
        "PATCH $appApi/releases/42" {
            if ($Body.Count -ne 2 -or $false -ne $Body.draft -or $Body.make_latest -cne 'true') {
                throw 'Incorrect publish body'
            }
            return $public
        }
        "POST $workflow/dispatches" {
            $pins = $Body.inputs
            if ($Body.ref -cne 'main' -or $Body.Count -ne 2 -or $pins.Count -ne 4 -or
                $pins.release_id -cne '42' -or $pins.commit_sha -cne $sha -or
                $pins.release_tag -cne 'v3.24.0' -or $pins.manifest_sha256 -cne ('b' * 64)) {
                throw 'Unexpected dispatch parameters'
            }
            if ($case -eq 'dispatch failed') { throw 'Dispatch unavailable' }
            return @{ workflow_run_id = 17 }
        }
        "GET $tapApi/actions/runs/17" {
            $outcome = if ($case -eq 'failed run') { 'failure' } else { 'success' }
            return @{ workflow_id = 7; status = 'completed'; conclusion = $outcome
                head_branch = 'main'; actor = $owner; event = 'workflow_dispatch' }
        }
        "GET $tapApi/actions/runs/17/jobs" {
            $mac = if ($case -eq 'skipped install') { 'skipped' } else { 'success' }
            return @{ jobs = @(
                @{ name = 'check'; conclusion = 'success' }
                @{ name = 'install (macos-26)'; conclusion = 'success' }
                @{ name = 'install (macos-26-intel)'; conclusion = $mac }
            ) }
        }
        default { throw "Unplanned GitHub request $Method $Path" }
    }
}

function Start-Sleep([int]$Seconds) { $waits.Add($Seconds) }

$publish = "PATCH $appApi/releases/42"
$dispatch = "POST $workflow/dispatches"
$cases = [ordered]@{
    'valid' = ''
    'retry only' = ''
    'other account' = 'Expected the release owner'
    'other tap' = 'Unexpected repository'
    'disabled' = 'The Homebrew updater is unavailable'
    'moved tag' = 'The remote release tag differs'
    'diverged' = 'The release commit must be on main'
    'downgrade' = 'Only a newer stable release'
    'latest changed' = 'Release identity'
    'private title' = 'Release privacy check failed. Local folder path'
    'private notes' = 'Release privacy check failed. Sensitive credential content'
    'private label' = 'Release privacy check failed. Sensitive credential content'
    'delayed latest' = ''
    'dispatch failed' = 'Dispatch unavailable'
    'failed run' = 'The Homebrew workflow did not succeed'
    'skipped install' = 'Missing successful Homebrew job'
}
foreach ($key in 'prerelease','published','wrong owner','incomplete') { $cases[$key] = 'Release identity' }
foreach ($key in 'tampered','duplicate','uploader') { $cases[$key] = 'The uploaded assets' }
foreach ($case in $cases.Keys) {
    $draftNumber = if ($case -eq 'retry only') { 0 } else { 42 }
    $writes = [Collections.Generic.List[string]]::new()
    $waits = [Collections.Generic.List[int]]::new()
    $expected = switch ($case) {
        'retry only' { $dispatch }
        'latest changed' { $publish }
        { $_ -in 'valid','delayed latest','dispatch failed','failed run','skipped install' } { $publish; $dispatch }
    }
    $failure = ''
    try { Invoke-ReleasePublication 'v3.24.0' $draftNumber $sha $uploads 6>$null }
    catch { $failure = $_.Exception.Message }
    if (($writes -join ',') -cne ($expected -join ',') -or ($failure -and !$cases[$case]) -or
        !$failure.StartsWith($cases[$case])) {
        throw "Case '$case' failed with writes [$writes] and error '$failure'."
    }
}
Write-Host "$($cases.Count) offline publication and Homebrew checks passed."
