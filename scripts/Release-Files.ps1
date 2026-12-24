# Shared filesystem boundaries for source archives and public release assets.
Set-StrictMode -Version Latest

function Get-PublicReleaseCommit {
    param([string]$Root, [string]$Version)
    $result = & node (Join-Path $Root 'scripts/Check-ReleaseCheckout.cjs') $Root $Version 2>&1
    if ($LASTEXITCODE -ne 0 -or "$result" -cnotmatch '^[0-9a-f]{40}$') { throw "Release checkout check failed: $result" }
    return [string]$result
}

function Resolve-ReleasePath {
    param([Parameter(Mandatory)][string]$Root, [Parameter(Mandatory)][string]$Relative)
    if ($Relative -notmatch '^[A-Za-z0-9_.+/-]+$' -or $Relative -match '(^|/)(\.{1,2}|)(/|$)' -or
        $Relative -match '(^|/)(CON|PRN|AUX|NUL|COM[1-9]|LPT[1-9])(\.|/|$)' -or $Relative -match '\.(/|$)') {
        throw "Unsafe release path: $Relative"
    }
    $path = [IO.Path]::GetFullPath($Root)
    foreach ($part in @('') + $Relative.Split('/')) {
        if ($part) { $path = Join-Path $path $part }
        $entry = Get-Item -LiteralPath $path -Force -ErrorAction SilentlyContinue
        if ($entry -and ($entry.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
            throw "Release paths must not contain links: $Relative"
        }
    }
    return $path
}

function Test-SensitiveReleaseName {
    param([Parameter(Mandatory)][string]$Relative)
    return $Relative -match '(?i)(^|/)\.env($|\.)|\.(pfx|p12|pem|key|dpapi|db|sqlite[0-9]*)([-.]|$)|\.log($|\.)|(^|/)(id_rsa|id_dsa|id_ecdsa|id_ed25519|credentials|secrets)(\.|$)'
}

function Assert-ReleasePrivacy {
    param(
        [Parameter(Mandatory, ParameterSetName='Source')][string]$InventoryRoot,
        [Parameter(Mandatory, ParameterSetName='Assets')][string[]]$Assets,
        [Parameter(Mandatory, ParameterSetName='Draft')][string]$DraftText
    )
    # Always use the checkout's scanner, never a program from a staged archive.
    $scanner = Join-Path $PSScriptRoot 'Check-ReleasePrivacy.cjs'
    $result = switch ($PSCmdlet.ParameterSetName) {
        'Source' { & node $scanner --inventory $InventoryRoot 2>&1 }
        'Assets' { & node $scanner --assets @Assets 2>&1 }
        'Draft'  { $DraftText | & node $scanner --notes 2>&1 }
    }
    if ($LASTEXITCODE -ne 0) { throw "Release privacy check failed. $result" }
}

function Get-ReleaseSourceFiles {
    param([Parameter(Mandatory)][string]$Root)
    $inventoryPath = Resolve-ReleasePath -Root $Root -Relative 'scripts/release-source-inventory.json'
    $inventory = Get-Content -LiteralPath $inventoryPath -Raw -Encoding UTF8 | ConvertFrom-Json
    if ($inventory.schema -ne 1 -or @($inventory.files).Count -eq 0) { throw 'Invalid source release inventory.' }
    $roots = @('.github','assets','docs','examples','extension','installer','locales','scripts','src','tests','tools/ffmpeg','torrent','vendor')
    $topFiles = @('Cargo.toml','Cargo.lock','build.rs','README.md','SECURITY.md','PRIVACY.md','CHANGELOG.md','LICENSE','THIRD-PARTY-NOTICES.md','.gitattributes','.gitignore')
    $listed = [Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
    foreach ($relative in $inventory.files) {
        $null = Resolve-ReleasePath -Root $Root -Relative $relative
        if (-not $listed.Add($relative)) { throw "Duplicate source inventory entry: $relative" }
        if ($relative -notin $topFiles -and -not @($roots | Where-Object { $relative.StartsWith("$_/", [StringComparison]::Ordinal) }).Count) {
            throw "Source inventory entry outside approved roots: $relative"
        }
        if ($relative -match '(^|/)(__pycache__|\.git|node_modules|\.venv|venv)(/|$)|\.(pyc|pyo|exe|dll|pdb)$') {
            throw "Build/cache file cannot enter source inventory: $relative"
        }
    }
    $exceptions = @{}
    foreach ($exception in $inventory.exceptions) {
        if (-not $listed.Contains($exception.path) -or $exceptions.ContainsKey($exception.path) -or
            $exception.sha256 -cnotmatch '^[a-f0-9]{64}$' -or [string]::IsNullOrWhiteSpace($exception.reason) -or
            -not (Test-SensitiveReleaseName $exception.path)) {
            throw 'Invalid sensitive-file exception in source inventory.'
        }
        $exceptions[$exception.path] = $exception.sha256
    }
    # Traverse one directory at a time so a reparse point is rejected before descent.
    # Top-level private data/build folders are never candidates for a source archive.
    $pending = [Collections.Generic.Queue[string]]::new()
    foreach ($rootName in $roots) { $pending.Enqueue($rootName) }
    $actual = [Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
    foreach ($relative in $topFiles) {
        $file = Resolve-ReleasePath -Root $Root -Relative $relative
        if (-not (Test-Path -LiteralPath $file -PathType Leaf)) { throw "Missing source file: $relative" }
        $null = $actual.Add($relative)
    }
    while ($pending.Count) {
        $directory = $pending.Dequeue()
        $directoryPath = Resolve-ReleasePath -Root $Root -Relative $directory
        if (-not (Test-Path -LiteralPath $directoryPath -PathType Container)) { throw "Missing source directory: $directory" }
        foreach ($entry in Get-ChildItem -LiteralPath $directoryPath -Force) {
            $relative = "$directory/$($entry.Name)"
            $null = Resolve-ReleasePath -Root $Root -Relative $relative
            if ($entry.PSIsContainer) {
                if ($entry.Name -notin @('__pycache__','.git','node_modules','.venv','venv') -and $relative -cnotin @('torrent/target','vendor/rqbit/target','vendor/librqbit-utp/target')) { $pending.Enqueue($relative) }
            } elseif ($relative -cnotin @('tools/ffmpeg/ffmpeg.exe','tools/ffmpeg/lame.exe')) {
                $null = $actual.Add($relative)
            }
        }
    }
    foreach ($relative in $actual) {
        if (-not $listed.Contains($relative)) { throw "Unreviewed source file; update the inventory only after review: $relative" }
    }
    foreach ($relative in $inventory.files) {
        if (-not $actual.Contains($relative)) { throw "Missing source inventory file: $relative" }
        $file = Resolve-ReleasePath -Root $Root -Relative $relative
        if (Test-SensitiveReleaseName $relative) {
            if (-not $exceptions.ContainsKey($relative)) { throw "Sensitive source filename needs a reviewed hash exception: $relative" }
            if ((Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash -ine $exceptions[$relative]) {
                throw "Sensitive source exception checksum mismatch: $relative"
            }
        }
    }
    Assert-ReleasePrivacy -InventoryRoot $Root
    return $inventory.files
}

function Get-PublicReleaseDirectory {
    param([Parameter(Mandatory)][string]$Root, [Parameter(Mandatory)][string]$Version)
    if ($Version -notmatch '^[0-9]+\.[0-9]+\.[0-9]+$') { throw 'Invalid public release version.' }
    return Resolve-ReleasePath -Root $Root -Relative "dist/releases/$Version"
}

function Get-PublicReleaseFileNames {
    param([Parameter(Mandatory)][string]$Version, [switch]$Signed, [switch]$MacPreview)
    if ($Version -cnotmatch '^[0-9]+\.[0-9]+\.[0-9]+$') { throw 'Invalid public release version.' }
    $portable = if ($Signed) { "DownloadEngine-$Version-windows-x64.zip" } else { "DownloadEngine-$Version-Unsigned-windows-x64.zip" }
    $installer = if ($Signed) { "DownloadEngine-$Version-Setup.exe" } else { "DownloadEngine-$Version-UnsignedSetup.exe" }
    $macSuffix = if ($MacPreview) { '-preview' } else { '' }
    [string[]]$names = @(
        $portable, $installer,
        "DownloadEngine-$Version-macos-arm64$macSuffix.zip",
        "DownloadEngine-$Version-macos-x64$macSuffix.zip",
        "DownloadEngine-$Version-linux-x64.tar.gz",
        "download-engine-chrome-$Version.zip",
        "download-engine-edge-$Version.zip",
        "download-engine-firefox-$Version.zip",
        "DownloadEngine-$Version-Source.zip"
    )
    # Keep the checksum manifest in the same order on every build machine.
    [Array]::Sort($names, [StringComparer]::OrdinalIgnoreCase)
    return $names
}

function Assert-PublicReleaseContents {
    param([Parameter(Mandatory)][string]$Root, [Parameter(Mandatory)][string]$Version, [switch]$Signed, [switch]$RequireComplete, [switch]$MacPreview)
    $directory = Get-PublicReleaseDirectory -Root $Root -Version $Version
    $names = @(Get-PublicReleaseFileNames -Version $Version -Signed:$Signed -MacPreview:$MacPreview)
    if (Test-Path -LiteralPath $directory) {
        if (-not (Test-Path -LiteralPath $directory -PathType Container)) { throw 'Public release path is not a directory.' }
        foreach ($entry in Get-ChildItem -LiteralPath $directory -Force) {
            $null = Resolve-ReleasePath -Root $Root -Relative "dist/releases/$Version/$($entry.Name)"
            if ($entry.PSIsContainer -or $entry.Name -cnotin ($names + "SHA256SUMS-$Version")) {
                throw "Unexpected artifact in public release directory: $($entry.Name)"
            }
        }
    }
    if ($RequireComplete) {
        foreach ($name in $names) {
            if (-not (Test-Path -LiteralPath (Join-Path $directory $name) -PathType Leaf)) { throw "Missing public release artifact: $name" }
        }
    }
}
