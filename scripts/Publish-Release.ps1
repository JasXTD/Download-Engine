#requires -Version 7.2
# Finalize an already uploaded draft. Only the release machine needs Git credentials.
[CmdletBinding()]
param([string]$Tag, [long]$DraftId, [switch]$HomebrewOnly, [switch]$Signed, [switch]$MacPreview)

$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
. (Join-Path $PSScriptRoot 'Release-Files.ps1')
$appApi = '/repos/JasXTD/Download-Engine'
$tapApi = '/repos/JasXTD/homebrew-tap'
$workflow = "$tapApi/actions/workflows/update.yml"
$ownerId = 268453345
$versionTag = '\Av(?:0|[1-9][0-9]{0,5})(?:\.(?:0|[1-9][0-9]{0,5})){2}\z'

function Invoke-ReleaseApi([string]$Method, [string]$Path, $Body = $null) {
    $options = @{
        Uri = "https://api.github.com$Path"
        Method = $Method
        Headers = @{ Accept = 'application/vnd.github+json'; 'X-GitHub-Api-Version' = '2026-03-10' }
        Authentication = 'Bearer'
        Token = $githubToken
        MaximumRedirection = 0
        TimeoutSec = 30
        SkipHttpErrorCheck = $true
        StatusCodeVariable = 'status'
    }
    if ($null -ne $Body) {
        $options.ContentType = 'application/json'
        $options.Body = ConvertTo-Json -InputObject $Body -Depth 4 -Compress
    }
    $response = Invoke-RestMethod @options
    if ($status -ne 200) { throw "GitHub returned HTTP $status for $Method $Path." }
    return $response
}

function Assert-ReleaseAssets($Release, [string]$ExpectedTag, [long]$Id, [bool]$Draft, $Files) {
    if ($Id -le 0 -or $Release.id -ne $Id -or $Release.tag_name -cne $ExpectedTag -or
        $Release.author.id -ne $ownerId -or $Release.draft -ne $Draft -or $Release.prerelease -ne $false -or
        (!$Draft -and !$Release.published_at) -or $Release.assets.Count -ne $Files.Count) {
        throw 'Release identity, publication state or number of assets is incorrect.'
    }
    $seen = @{}
    foreach ($asset in $Release.assets) {
        $name = $asset.name
        if ($name -cnotin $Files.Keys -or $seen.ContainsKey($name) -or
            $asset.state -cne 'uploaded' -or $asset.uploader.id -ne $ownerId -or
            $asset.size -le 0 -or $asset.size -ne $Files[$name].Size -or $asset.digest -cne "sha256:$($Files[$name].Hash)") {
            throw 'The uploaded assets do not match the verified local release.'
        }
        $seen[$name] = $true
    }
}

function Invoke-ReleasePublication([string]$ReleaseTag, [long]$Draft, [string]$Commit, $Files) {
    if ($ReleaseTag -cnotmatch $versionTag -or $Commit -cnotmatch '\A[0-9a-f]{40}\z' -or $Draft -lt 0) {
        throw 'Invalid release tag, revision or draft ID.'
    }
    $account = Invoke-ReleaseApi GET '/user'
    if ($account.id -ne $ownerId -or $account.login -cne 'JasXTD') { throw 'Expected the release owner.' }
    $repositories = @{ $appApi = 1434735919; $tapApi = 1496608747 }
    foreach ($path in $repositories.Keys) {
        $info = Invoke-ReleaseApi GET $path
        if ($info.id -ne $repositories[$path] -or $info.owner.id -ne $ownerId -or $info.default_branch -cne 'main' -or
            $info.private -or $info.archived -or !$info.permissions.push) { throw 'Unexpected repository or permissions.' }
    }
    $updater = Invoke-ReleaseApi GET $workflow
    if ($updater.state -cne 'active' -or $updater.path -cne '.github/workflows/update.yml') {
        throw 'The Homebrew updater is unavailable.'
    }
    $target = (Invoke-ReleaseApi GET "$appApi/git/ref/tags/$ReleaseTag").object
    if ($target.type -ceq 'tag' -and $target.sha -cmatch '\A[a-f0-9]{40}\z') {
        $target = (Invoke-ReleaseApi GET "$appApi/git/tags/$($target.sha)").object
    }
    if ($target.type -cne 'commit' -or $target.sha -cne $Commit) { throw 'The remote release tag differs.' }
    $comparison = Invoke-ReleaseApi GET "$appApi/compare/$Commit...main?per_page=1"
    if ($comparison.status -cnotin 'ahead','identical' -or $comparison.merge_base_commit.sha -cne $Commit) {
        throw 'The release commit must be on main.'
    }
    $latest = Invoke-ReleaseApi GET "$appApi/releases/latest"
    if ($Draft) {
        if ($latest.tag_name -cnotmatch $versionTag -or
            [version]$ReleaseTag.Substring(1) -le [version]$latest.tag_name.Substring(1)) {
            throw 'Only a newer stable release can become latest.'
        }
        $release = Invoke-ReleaseApi GET "$appApi/releases/$Draft"
        Assert-ReleaseAssets $release $ReleaseTag $Draft $true $Files
        $draftText = @($release.name, $release.body) + @($release.assets.label)
        Assert-ReleasePrivacy -DraftText ($draftText -join [Environment]::NewLine)
        Write-Host "Publishing reviewed draft $Draft for $ReleaseTag. If interrupted, check GitHub before retrying."
        $published = Invoke-ReleaseApi PATCH "$appApi/releases/$Draft" @{ draft = $false; make_latest = 'true' }
        Assert-ReleaseAssets $published $ReleaseTag $Draft $false $Files
        Write-Host 'Release published. Use -HomebrewOnly to retry the following steps independently.'
        # Allow the latest pointer to catch up. Never retry a write or accept a different release.
        $previousId = $latest.id
        foreach ($delay in 0, 1, 2, 4) {
            if ($delay) { Start-Sleep -Seconds $delay }
            $latest = Invoke-ReleaseApi GET "$appApi/releases/latest"
            if ($latest.id -ne $previousId) { break }
        }
    }
    $id = if ($Draft) { $Draft } else { $latest.id }
    Assert-ReleaseAssets $latest $ReleaseTag $id $false $Files
    $pins = @{
        release_tag = $ReleaseTag
        release_id = [string]$id
        commit_sha = $Commit
        manifest_sha256 = $Files["SHA256SUMS-$($ReleaseTag.Substring(1))"].Hash
    }
    $result = Invoke-ReleaseApi POST "$workflow/dispatches" @{ ref = 'main'; inputs = $pins }
    $runId = [long]$result.workflow_run_id
    if ($runId -le 0) { throw 'Check the tap for a run before retrying the dispatch.' }
    Write-Host "Verifying $ReleaseTag at https://github.com/JasXTD/homebrew-tap/actions/runs/$runId"
    $runPath = "$tapApi/actions/runs/$runId"
    $deadline = [DateTime]::UtcNow.AddMinutes(40)
    do {
        $run = Invoke-ReleaseApi GET $runPath
        if ($run.workflow_id -ne $updater.id -or $run.event -cne 'workflow_dispatch' -or
            $run.head_branch -cne 'main' -or $run.actor.id -ne $ownerId) { throw 'Unexpected Homebrew run.' }
        if ($run.status -ceq 'completed') { break }
        if ([DateTime]::UtcNow -ge $deadline) { throw 'The run is still pending. Check Actions for its result.' }
        Start-Sleep -Seconds 15
    } while ($true)
    if ($run.conclusion -cne 'success') { throw 'The Homebrew workflow did not succeed.' }
    $jobs = (Invoke-ReleaseApi GET "$runPath/jobs").jobs
    $passed = @($jobs | Where-Object { $_.conclusion -ceq 'success' } | ForEach-Object { $_.name })
    foreach ($job in 'check', 'install (macos-26)', 'install (macos-26-intel)') {
        if ($job -cnotin $passed) { throw "Missing successful Homebrew job $job." }
    }
    Write-Host "$ReleaseTag verified on Apple Silicon and Intel."
}

if ($MyInvocation.InvocationName -eq '.') { return }
if ($Tag -cnotmatch $versionTag -or ($HomebrewOnly -and $PSBoundParameters.ContainsKey('DraftId')) -or
    (!$HomebrewOnly -and $DraftId -le 0)) {
    throw 'Specify -Tag vX.Y.Z and either -DraftId <positive number> or -HomebrewOnly.'
}
if ($env:GITHUB_ACTIONS -or (git -C $root remote get-url origin) -cne 'https://github.com/JasXTD/Download-Engine.git') {
    throw 'Run this command from the owner release checkout with the official HTTPS origin.'
}
$version = $Tag.Substring(1)
$commit = git -C $root rev-parse --verify "refs/tags/$Tag^{commit}"
if ($LASTEXITCODE -ne 0) { throw 'Missing local release tag.' }
$channel = @{ Signed = $Signed; MacPreview = $MacPreview }
if (!$HomebrewOnly) {
    if ((Get-PublicReleaseCommit $root $version) -cne $commit) { throw 'Check out the exact release commit.' }
    & (Join-Path $PSScriptRoot 'Write-ReleaseChecksums.ps1') -VerifyOnly @channel
} else {
    Assert-PublicReleaseContents -Root $root -Version $version -RequireComplete @channel
}
$dir = Get-PublicReleaseDirectory -Root $root -Version $version
$names = @(Get-PublicReleaseFileNames -Version $version @channel)
$files = @{}
foreach ($name in ($names + "SHA256SUMS-$version")) {
    $file = Resolve-ReleasePath -Root $dir -Relative $name
    $files[$name] = @{
        Hash = (Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash.ToLowerInvariant()
        Size = (Get-Item -LiteralPath $file).Length
    }
}

# No tokens in arguments, logs, repository secrets or workflow inputs.
$credential = @('protocol=https','host=github.com','path=JasXTD/Download-Engine.git','') | git -C $root credential fill
if ($LASTEXITCODE -ne 0) { throw 'GitHub sign-in is unavailable.' }
try {
    $password = $credential | Where-Object { $_ -clike 'password=*' } | Select-Object -First 1
    if (!$password) { throw 'Missing GitHub credential.' }
    $githubToken = ConvertTo-SecureString $password.Substring(9) -AsPlainText -Force
} finally {
    $credential = $password = $null
}
try {
    Invoke-ReleasePublication $Tag $DraftId $commit $files
} finally {
    $githubToken.Dispose()
}
