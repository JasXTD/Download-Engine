# Shared preflight for portable and installer releases. Cargo.toml is authoritative.
function Get-ReleaseVersion {
    param([Parameter(Mandatory)][string]$Root)
    $cargo = Get-Content -LiteralPath (Join-Path $Root 'Cargo.toml') -Raw -Encoding UTF8
    $package = [regex]::Match($cargo, '(?ms)^\[package\]\r?\n(.*?)(?=^\[|\z)').Groups[1].Value
    $version = [regex]::Match($package, '(?m)^version\s*=\s*"([^"]+)"').Groups[1].Value
    if ($version -notmatch '^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$') {
        throw 'Cargo.toml must contain a numeric major.minor.patch release version.'
    }
    foreach ($part in $version.Split('.')) {
        [uint16]$component = 0
        if (-not [uint16]::TryParse($part, [ref]$component)) {
            throw 'Release version components must fit in 16 bits for Windows and browser packages.'
        }
    }
    $lock = Get-Content -LiteralPath (Join-Path $Root 'Cargo.lock') -Raw -Encoding UTF8
    $lockedVersion = [regex]::Match($lock, '(?m)^name = "download-engine"\r?\nversion = "([^"]+)"').Groups[1].Value
    if ($lockedVersion -cne $version) { throw 'Version mismatch in the download-engine Cargo.lock entry.' }
    foreach ($variant in @('chromium','firefox')) {
        $manifest = Get-Content -LiteralPath (Join-Path $Root "extension/manifest.$variant.json") -Raw -Encoding UTF8 | ConvertFrom-Json
        if ($manifest.version -cne $version) { throw "Version mismatch in the $variant manifest." }
        if ($variant -eq 'firefox') {
            $gecko = $manifest.browser_specific_settings.gecko
            if ($gecko.id -cne 'download-engine@xetro') {
                throw 'Firefox must use the stable Download Engine add-on ID: download-engine@xetro.'
            }
            $data = $gecko.data_collection_permissions
            if ($data.required -notcontains 'browsingActivity' -or $data.required -notcontains 'websiteContent' -or
                $data.required -contains 'none' -or $data.optional -notcontains 'authenticationInfo') {
                throw 'Firefox data_collection_permissions must disclose native URL/content transfers and optional browser login.'
            }
            # AMO also checks Android's 142 minimum for data consent, even for this desktop package.
            if (-not $gecko.strict_min_version -or [version]$gecko.strict_min_version -lt [version]'142.0') {
                throw 'Firefox 142 or newer is required to pass both data-consent compatibility checks.'
            }
            if ($manifest.browser_specific_settings.PSObject.Properties.Name -contains 'gecko_android') {
                throw 'Do not advertise Android support: the extension requires the desktop companion.'
            }
        }
    }
    $changelog = Get-Content -LiteralPath (Join-Path $Root 'CHANGELOG.md') -Raw -Encoding UTF8
    $release = [regex]::Match($changelog, '(?ms)^## ([^\r\n]+)\r?\n(.*?)(?=^## |\z)')
    $heading = $release.Groups[1].Value
    $dateText = [regex]::Match($heading, '[0-9]{4}-[0-9]{2}-[0-9]{2}$').Value
    [datetime]$date = [datetime]::MinValue
    if (-not [datetime]::TryParseExact($dateText, 'yyyy-MM-dd', [Globalization.CultureInfo]::InvariantCulture, [Globalization.DateTimeStyles]::None, [ref]$date) -or
        $heading -cne "$version $([char]0x2014) $dateText") {
        throw "The first CHANGELOG.md release heading must be version $version followed by an em dash and a YYYY-MM-DD date."
    }
    $notes = $release.Groups[2].Value -replace '(?m)^#+[^\r\n]*', ''
    if ([string]::IsNullOrWhiteSpace($notes)) { throw 'The latest changelog release must contain release notes.' }
    $docsCheck = & node (Join-Path $Root 'scripts/Check-ReleaseDocs.cjs') $Root 2>&1
    if ($LASTEXITCODE -ne 0) {
        throw "Release documentation preflight failed: $($docsCheck -join [Environment]::NewLine)"
    }
    return $version
}

function Assert-ReleaseBinaryVersions {
    param([Parameter(Mandatory)][string]$Root, [Parameter(Mandatory)][string]$Version,
          [string]$BinaryDirectory = (Join-Path $Root 'target/release'))
    foreach ($file in @('de.exe','de-host.exe','de-cli.exe','de-torrent.exe')) {
        $binary = Get-Item -LiteralPath (Join-Path $BinaryDirectory $file) -ErrorAction Stop
        if ($binary.VersionInfo.FileVersion -cne $Version -or $binary.VersionInfo.ProductVersion -cne $Version) {
            throw "Rebuild ${file}: its Windows version metadata does not match release $Version."
        }
    }
}

function Invoke-PackagingBuild([string]$Root, [string]$Target) {
    & (Join-Path $env:USERPROFILE '.cargo/bin/cargo.exe') build --manifest-path (Join-Path $Root 'Cargo.toml') --release --locked --offline --bins --target-dir $Target | Out-Host
    if ($LASTEXITCODE -ne 0) { throw 'Rust release build failed.' }
}

function Get-PublicBinaryRecord([string]$Commit, [string]$Directory, [string[]]$Names) {
    $lines = foreach ($name in $Names) {
        '{0}  {1}' -f (Get-FileHash -LiteralPath (Join-Path $Directory $name) -Algorithm SHA256).Hash,$name
    }
    return (@($Commit) + $lines) -join [char]10
}

function Get-PackagingBinaries {
    param([string]$Root, [string]$Version, [string]$Commit, [switch]$SkipBuild)
    $target = Join-Path $Root 'target'
    if (-not $Commit) {
        if (-not $SkipBuild) { Invoke-PackagingBuild $Root $target }
        $bin = Join-Path $target 'release'
        Assert-ReleaseBinaryVersions -Root $Root -Version $Version -BinaryDirectory $bin
        return $bin
    }
    if ($Commit -cnotmatch '^[0-9a-f]{40}$') { throw 'Invalid public build commit.' }
    $store = Join-Path $target 'public-release'
    $bin = Join-Path $store $Commit
    $receipt = Join-Path $bin 'public-binaries.sha256'
    $names = @('de.exe','de-host.exe','de-cli.exe','de-torrent.exe')
    if (-not [IO.File]::Exists($receipt)) {
        if ($SkipBuild) { throw 'No public build for this commit. Run the packager once without -SkipBuild.' }
        # Build once in an empty Cargo target. Publish all four binaries and the
        # receipt together. A concurrent packager can use the first complete set.
        $work = Join-Path $store ('build-' + [Guid]::NewGuid().ToString('N'))
        $bundle = Join-Path $work 'bundle'
        [IO.Directory]::CreateDirectory($bundle) | Out-Null
        try {
            Invoke-PackagingBuild $Root $work
            $built = Join-Path $work 'release'
            Assert-ReleaseBinaryVersions -Root $Root -Version $Version -BinaryDirectory $built
            if ((Get-PublicReleaseCommit $Root $Version) -cne $Commit) { throw 'Release commit changed during compilation.' }
            foreach ($name in $names) { [IO.File]::Copy((Join-Path $built $name), (Join-Path $bundle $name)) }
            [IO.File]::WriteAllText((Join-Path $bundle 'public-binaries.sha256'), (Get-PublicBinaryRecord $Commit $bundle $names))
            try { [IO.Directory]::Move($bundle, $bin) } catch [IO.IOException] {
                if (-not [IO.File]::Exists($receipt)) { throw }
            }
        } finally {
            $resolved = [IO.Path]::GetFullPath($work)
            if ((Split-Path $resolved -Parent) -ne [IO.Path]::GetFullPath($store) -or (Split-Path $resolved -Leaf) -notmatch '^build-[a-f0-9]{32}$') { throw 'Unexpected release build directory.' }
            Remove-Item -LiteralPath $resolved -Recurse -Force
        }
    }
    Assert-ReleaseBinaryVersions -Root $Root -Version $Version -BinaryDirectory $bin
    if ([IO.File]::ReadAllText($receipt) -cne (Get-PublicBinaryRecord $Commit $bin $names)) {
        throw 'Public binaries differ from the recorded tagged build.'
    }
    return $bin
}
