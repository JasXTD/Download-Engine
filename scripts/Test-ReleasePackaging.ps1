[CmdletBinding()]
param([string]$WslDistribution)
$ErrorActionPreference = 'Stop'
$workspaceRoot = Split-Path $PSScriptRoot -Parent
. (Join-Path $PSScriptRoot 'Release-Files.ps1')
$fixtureRoot = Join-Path $workspaceRoot 'artifacts'
$fixture = Join-Path $fixtureRoot ('release-packaging-test-' + [Guid]::NewGuid().ToString('N'))
$script:passed = 0
function Assert-Check([bool]$Condition, [string]$Message) {
    if (-not $Condition) { throw $Message }
    $script:passed++
}
function Expect-Rejection([scriptblock]$Action, [string]$Reason) {
    $failure = $null
    try { & $Action | Out-Null } catch { $failure = $_.Exception.Message }
    Assert-Check ($failure -and $failure.Contains($Reason)) "Expected '$Reason', got '$failure'."
}
function Put-FixtureFile([string]$Relative, [string]$Content) {
    $path = Join-Path $fixture $Relative
    New-Item -ItemType Directory -Path (Split-Path $path -Parent) -Force | Out-Null
    [IO.File]::WriteAllText($path, $Content)
}
function New-FixturePayload([string]$Version, [string]$Name, [string]$Content = 'Synthetic release artifact') {
    $folder = Join-Path $fixture "dist/releases/$Version"
    $null = [IO.Directory]::CreateDirectory($folder)
    $out = Join-Path $folder $Name
    if ($Name.EndsWith('.tar.gz')) {
        & (Join-Path $env:SystemRoot 'System32/tar.exe') -czf $out -C $fixture README.md
        if ($LASTEXITCODE) { throw 'Could not create the compressed Linux fixture.' }
    } elseif ($Name.EndsWith('.zip')) {
        $package = [IO.Compression.ZipFile]::Open($out, [IO.Compression.ZipArchiveMode]::Create)
        try {
            $writer = [IO.StreamWriter]::new($package.CreateEntry('example.js').Open())
            try { $writer.Write($Content) } finally { $writer.Dispose() }
        } finally { $package.Dispose() }
    } else {
        [IO.File]::WriteAllText($out, $Content)
    }
}
function Save-Inventory {
    $manifest | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath (Join-Path $fixture 'scripts/release-source-inventory.json') -Encoding utf8
}
function Invoke-FixtureGit {
    & git -C $fixture -c user.name=Fixture -c user.email=fixture@localhost -c commit.gpgSign=false -c tag.gpgSign=false @args
    if ($LASTEXITCODE -ne 0) { throw "Fixture Git command failed: $args" }
}
$originalActions = $env:GITHUB_ACTIONS
$originalRef = $env:GITHUB_REF
$originalSha = $env:GITHUB_SHA
try {
    $env:GITHUB_ACTIONS = $null
    foreach ($name in @('.github','assets','docs','examples','extension','installer','locales','scripts','src','tests','tools/ffmpeg','torrent','vendor')) {
        # Each root needs a real file so it also exists in the staged source tree.
        Put-FixtureFile "$name/README.md" 'Isolated public source fixture.'
    }
    foreach ($name in @('Cargo.toml','Cargo.lock','build.rs','README.md','SECURITY.md','PRIVACY.md','CHANGELOG.md','LICENSE','THIRD-PARTY-NOTICES.md','.gitattributes','.gitignore')) {
        Put-FixtureFile $name 'Isolated public source fixture.'
    }
    Put-FixtureFile '.gitignore' (@('/artifacts/','/dist/','/private-outside/','/target/','/AGENTS.md','.env','*.cache','__pycache__/') -join [char]10)
    foreach ($name in @('Check-ReleaseCheckout.cjs','Check-ReleaseDocs.cjs','Check-ReleasePrivacy.cjs','Release-Files.ps1','Package-ReleaseSources.ps1','Write-ReleaseChecksums.ps1','Verify-Release.cjs')) {
        Copy-Item -LiteralPath (Join-Path $PSScriptRoot $name) -Destination (Join-Path $fixture "scripts/$name")
    }
    Put-FixtureFile 'scripts/Release-Version.ps1' 'function Get-ReleaseVersion { param([string]$Root) return ''9.8.7'' }'
    Put-FixtureFile 'scripts/Prepare-MediaTools.ps1' '# Isolated fixture: no external tools or network.'
    Put-FixtureFile 'scripts/Build-LicenseBundle.cjs' '// Isolated fixture: no dependencies or network.'
    Put-FixtureFile 'src/main.rs' 'fn main() {}'
    $baselineFiles = @(Get-ChildItem -LiteralPath $fixture -File -Recurse -Force | ForEach-Object { $_.FullName.Substring($fixture.Length + 1).Replace('\','/') }) + 'scripts/release-source-inventory.json'
    $manifest = [pscustomobject]@{ schema = 1; files = $baselineFiles; exceptions = @() }
    Save-Inventory
    Assert-Check (@(Get-ReleaseSourceFiles -Root $fixture).Count -eq $baselineFiles.Count) 'Valid source inventory was rejected.'

    foreach ($relative in @('src/.env','docs/.env.local','tests/signing.pfx','assets/signing.p12','src/token.dpapi','examples/queue.sqlite3-wal','docs/session.log','docs/private.pem','src/credentials.json')) {
        Put-FixtureFile $relative 'Synthetic test data, never a real credential.'
        Expect-Rejection { Get-ReleaseSourceFiles -Root $fixture } 'Unreviewed source file'
        $manifest.files = @($baselineFiles + $relative); Save-Inventory
        Expect-Rejection { Get-ReleaseSourceFiles -Root $fixture } 'Sensitive source filename'
        $manifest.files = $baselineFiles; Save-Inventory
        Remove-Item -LiteralPath (Join-Path $fixture $relative)
    }
    Put-FixtureFile 'src/unreviewed.rs' 'fn unexpected() {}'
    Expect-Rejection { Get-ReleaseSourceFiles -Root $fixture } 'Unreviewed source file'
    Remove-Item -LiteralPath (Join-Path $fixture 'src/unreviewed.rs')
    foreach ($extra in @('../outside.rs','/absolute.rs','src/../outside.rs','src//main.rs','src/CON.rs','src/main.rs','SRC/MAIN.RS')) {
        $manifest.files = @($baselineFiles + $extra); Save-Inventory
        $reason = if ($extra -ieq 'src/main.rs') { 'Duplicate source inventory' } else { 'Unsafe release path' }
        Expect-Rejection { Get-ReleaseSourceFiles -Root $fixture } $reason
    }
    $manifest.files = @($baselineFiles + 'src/missing.rs'); Save-Inventory
    Expect-Rejection { Get-ReleaseSourceFiles -Root $fixture } 'Missing source inventory file'
    $manifest.files = $baselineFiles; Save-Inventory
    foreach ($content in @(
        ('-----BEGIN ' + 'PRIVATE KEY-----' + "`nsynthetic`n"),
        ('{"private_key":"' + '-----BEGIN ' + 'PRIVATE KEY-----\\nsynthetic"}'),
        ('AKIA' + ('A' * 16)),
        ('ghp_' + ('a' * 36))
    )) {
        Put-FixtureFile 'src/main.rs' $content
        Expect-Rejection { Get-ReleaseSourceFiles -Root $fixture } 'Sensitive credential content'
    }
    Put-FixtureFile 'src/main.rs' ("SQLite format 3`0" + 'synthetic database')
    Expect-Rejection { Get-ReleaseSourceFiles -Root $fixture } 'Sensitive database content'
    $localPath = 'C:\' + 'Users\private-fixture\Desktop\project'
    Put-FixtureFile 'src/main.rs' ('let folder = r"' + $localPath + '";')
    Expect-Rejection { Get-ReleaseSourceFiles -Root $fixture } 'Local folder path in source file src/main.rs'
    Put-FixtureFile 'src/main.rs' 'fn main() {}'

    Put-FixtureFile 'tests/key.cer' ('-----BEGIN ' + 'PRIVATE KEY-----' + "`nsynthetic`n")
    $manifest.files = @($baselineFiles + 'tests/key.cer'); Save-Inventory
    Expect-Rejection { Get-ReleaseSourceFiles -Root $fixture } 'Sensitive credential content'
    $manifest.files = $baselineFiles; Save-Inventory
    Remove-Item -LiteralPath (Join-Path $fixture 'tests/key.cer')

    $identity = 'tests/fixtures/ftp/server.pfx'
    New-Item -ItemType Directory -Path (Join-Path $fixture 'tests/fixtures/ftp') -Force | Out-Null
    Copy-Item -LiteralPath (Join-Path $workspaceRoot $identity) -Destination (Join-Path $fixture $identity)
    $manifest.files = @($baselineFiles + $identity)
    $manifest.exceptions = @([pscustomobject]@{ path=$identity; sha256=(Get-FileHash -LiteralPath (Join-Path $fixture $identity) -Algorithm SHA256).Hash.ToLowerInvariant(); reason='Public localhost test identity.' })
    Save-Inventory
    Assert-Check (@(Get-ReleaseSourceFiles -Root $fixture).Count -eq $manifest.files.Count) 'Hash-pinned test identity was rejected.'
    $original = [IO.File]::ReadAllBytes((Join-Path $fixture $identity))
    [IO.File]::WriteAllBytes((Join-Path $fixture $identity), ($original + [byte]0))
    Expect-Rejection { Get-ReleaseSourceFiles -Root $fixture } 'exception checksum mismatch'
    [IO.File]::WriteAllBytes((Join-Path $fixture $identity), $original)

    # A junction is possible without administrator privileges on Windows. It must
    # be rejected before traversal, including when placed in an ignored cache path.
    Put-FixtureFile 'private-outside/source.env' 'Synthetic private fixture.'
    foreach ($relative in @('src/linked','src/node_modules','dist/releases/9.8.8')) {
        $junction = Join-Path $fixture $relative
        New-Item -ItemType Directory -Path (Split-Path $junction -Parent) -Force | Out-Null
        New-Item -ItemType Junction -Path $junction -Target (Join-Path $fixture 'private-outside') | Out-Null
        try {
            if ($relative.StartsWith('src/')) {
                Expect-Rejection { Get-ReleaseSourceFiles -Root $fixture } 'must not contain links'
            } else {
                Expect-Rejection { Assert-PublicReleaseContents -Root $fixture -Version '9.8.8' } 'must not contain links'
            }
        } finally { Remove-Item -LiteralPath $junction -Force }
    }
    Put-FixtureFile '.env' 'Synthetic private top-level file; never an archive candidate.'
    Put-FixtureFile 'AGENTS.md' 'Local contributor guidance; not required or included in release archives.'
    Put-FixtureFile 'scripts/__pycache__/local.pyc' 'Disposable cache; never an archive candidate.'
    Invoke-FixtureGit init -q
    Invoke-FixtureGit config core.autocrlf false
    Invoke-FixtureGit add -f -- @($manifest.files)
    Invoke-FixtureGit commit -qm 'Fixture release'
    $commit = Invoke-FixtureGit rev-parse HEAD
    Expect-Rejection { & (Join-Path $fixture 'scripts/Package-ReleaseSources.ps1') } 'requires HEAD at refs/tags/v9.8.7'
    Invoke-FixtureGit tag -a v9.8.7 -m 'Annotated fixture tag'
    Assert-Check ((Get-PublicReleaseCommit $fixture '9.8.7') -ceq $commit) 'Clean, tagged source was rejected.'
    $env:GITHUB_ACTIONS = 'true'
    $env:GITHUB_REF = 'refs/heads/main'
    $env:GITHUB_SHA = $commit
    Expect-Rejection { Get-PublicReleaseCommit $fixture '9.8.7' } 'dispatched GitHub ref and commit'
    $env:GITHUB_REF = 'refs/tags/v9.8.7'
    $env:GITHUB_SHA = '0' * 40
    Expect-Rejection { Get-PublicReleaseCommit $fixture '9.8.7' } 'dispatched GitHub ref and commit'
    $env:GITHUB_SHA = $commit
    Assert-Check ((Get-PublicReleaseCommit $fixture '9.8.7') -ceq $commit) 'Matching workflow tag and SHA were rejected.'
    $env:GITHUB_ACTIONS = $null
    Put-FixtureFile 'docs/locales/extra.cache' 'Ignored recursive packaging input'
    Expect-Rejection { Get-PublicReleaseCommit $fixture '9.8.7' } 'Ignored files in a packaged source directory'
    Remove-Item -LiteralPath (Join-Path $fixture 'docs/locales/extra.cache')
    Invoke-FixtureGit update-index --assume-unchanged src/main.rs
    Expect-Rejection { Get-PublicReleaseCommit $fixture '9.8.7' } 'without hidden changes'
    Invoke-FixtureGit update-index --no-assume-unchanged src/main.rs
    Invoke-FixtureGit commit --allow-empty -qm 'Different commit, same version'
    Expect-Rejection { Get-PublicReleaseCommit $fixture '9.8.7' } 'requires HEAD at refs/tags/v9.8.7'
    Invoke-FixtureGit switch -q --detach $commit
    & {
        . (Join-Path $PSScriptRoot 'Release-Version.ps1')
        $ordinary = Join-Path $fixture 'target/release'
        [IO.Directory]::CreateDirectory($ordinary) | Out-Null
        $sample = Join-Path $ordinary 'de.exe'
        $sourceFile = Join-Path $ordinary 'Fixture.cs'
        [IO.File]::WriteAllText($sourceFile, @'
[assembly: System.Reflection.AssemblyFileVersion("9.8.7")]
[assembly: System.Reflection.AssemblyInformationalVersion("9.8.7")]
public class FixtureBinary {}
'@)
        # Framework csc emits a native Windows version resource for this fixture.
        $compiler = Join-Path $env:WINDIR 'Microsoft.NET/Framework64/v4.0.30319/csc.exe'
        & $compiler /nologo /target:library "/out:$sample" $sourceFile
        if ($LASTEXITCODE -ne 0) { throw 'Failed to create the versioned PE fixture.' }
        $executables = @('de.exe','de-cli.exe','de-host.exe','de-torrent.exe')
        foreach ($name in $executables[1..3]) { [IO.File]::Copy($sample, (Join-Path $ordinary $name)) }
        Assert-ReleaseBinaryVersions -Root $fixture -Version '9.8.7'
        Expect-Rejection { Get-PackagingBinaries $fixture '9.8.7' $commit -SkipBuild } 'No public build for this commit'
        function Invoke-PackagingBuild([string]$Root, [string]$Target) {
            $built = Join-Path $Target 'release'
            Assert-Check (-not (Test-Path -LiteralPath $built)) 'Public compilation used a prepopulated Cargo target.'
            [IO.Directory]::CreateDirectory($built) | Out-Null
            foreach ($name in $executables) { [IO.File]::Copy($sample, (Join-Path $built $name)) }
            if ($changeDuringBuild) { Put-FixtureFile 'src/main.rs' 'Changed during compilation' }
        }
        $changeDuringBuild = $true
        Expect-Rejection { Get-PackagingBinaries $fixture '9.8.7' $commit } 'clean release checkout'
        Expect-Rejection { Get-PackagingBinaries $fixture '9.8.7' $commit -SkipBuild } 'No public build for this commit'
        Invoke-FixtureGit restore --worktree -- src/main.rs
        $changeDuringBuild = $false
        $public = Get-PackagingBinaries $fixture '9.8.7' $commit
        Assert-Check ((Get-PackagingBinaries $fixture '9.8.7' $commit -SkipBuild) -ceq $public) 'Tagged build could not be reused.'
        Expect-Rejection { Get-PackagingBinaries $fixture '9.8.7' ('f' * 40) -SkipBuild } 'No public build for this commit'
        [IO.File]::AppendAllText((Join-Path $public 'de-host.exe'), 'changed after compilation')
        Expect-Rejection { Get-PackagingBinaries $fixture '9.8.7' $commit -SkipBuild } 'differ from the recorded tagged build'
        Expect-Rejection { Get-PackagingBinaries $fixture '9.8.7' $commit } 'differ from the recorded tagged build'
    }
    & (Join-Path $fixture 'scripts/Package-ReleaseSources.ps1') | Out-Null
    $directory = Get-PublicReleaseDirectory -Root $fixture -Version '9.8.7'
    $archive = Join-Path $directory 'DownloadEngine-9.8.7-Source.zip'
    $zip = [IO.Compression.ZipFile]::OpenRead($archive)
    try {
        $names = @($zip.Entries.FullName | ForEach-Object { $_.Replace('\','/') })
        Assert-Check (@(Compare-Object ($manifest.files | Sort-Object) ($names | Sort-Object)).Count -eq 0) 'Source ZIP differs from the exact reviewed inventory.'
        Assert-Check (($names | Select-Object -Unique).Count -eq $names.Count) 'Duplicate archive entries.'
    } finally { $zip.Dispose() }
    $archiveHash = (Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash
    Put-FixtureFile 'src/main.rs' 'Changed after tagging'
    Expect-Rejection { & (Join-Path $fixture 'scripts/Package-ReleaseSources.ps1') } 'clean release checkout'
    Invoke-FixtureGit add -- src/main.rs
    Expect-Rejection { & (Join-Path $fixture 'scripts/Package-ReleaseSources.ps1') } 'clean release checkout'
    Invoke-FixtureGit restore --staged --worktree -- src/main.rs
    Put-FixtureFile 'untracked.rs' 'Local release input'
    Expect-Rejection { & (Join-Path $fixture 'scripts/Write-ReleaseChecksums.ps1') } 'clean release checkout'
    Remove-Item -LiteralPath (Join-Path $fixture 'untracked.rs')
    Put-FixtureFile 'src/.env' 'Synthetic private fixture.'
    Expect-Rejection { & (Join-Path $fixture 'scripts/Package-ReleaseSources.ps1') } 'Unreviewed source file'
    Assert-Check ((Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash -ceq $archiveHash) 'Rejected source packaging changed the prior archive.'
    Remove-Item -LiteralPath (Join-Path $fixture 'src/.env')

    Expect-Rejection { Assert-PublicReleaseContents -Root $fixture -Version '9.8.7' -RequireComplete } 'Missing public release artifact'
    foreach ($name in Get-PublicReleaseFileNames -Version '9.8.7') {
        if (-not (Test-Path -LiteralPath (Join-Path $directory $name))) { New-FixturePayload '9.8.7' $name }
    }
    $makeChecksums = Join-Path $fixture 'scripts/Write-ReleaseChecksums.ps1'
    $checksums = Join-Path $directory 'SHA256SUMS-9.8.7'
    Expect-Rejection { & $makeChecksums -VerifyOnly } 'Missing release checksum manifest'
    & $makeChecksums | Out-Null
    & $makeChecksums -VerifyOnly | Out-Null
    Assert-Check (@(Get-ChildItem -LiteralPath $directory -Force).Count -eq 10) 'Expected nine payloads and one checksum manifest.'
    $lines = @(Get-Content -LiteralPath $checksums)
    Assert-Check ($lines.Count -eq 9) 'Expected nine Windows, macOS, Linux, extension and source checksums.'
    foreach ($line in $lines) {
        $hash, $name = $line -split '  ', 2
        Assert-Check ((Get-FileHash -LiteralPath (Join-Path $directory $name) -Algorithm SHA256).Hash -ieq $hash) 'Public artifact checksum mismatch.'
    }
    $checksumHash = (Get-FileHash -LiteralPath $checksums -Algorithm SHA256).Hash
    if ($WslDistribution) {
        & wsl.exe --distribution $WslDistribution --cd $directory --exec sha256sum --strict --check SHA256SUMS-9.8.7
        Assert-Check ($LASTEXITCODE -eq 0) 'Linux sha256sum rejected the release manifest.'
    }
    $extensionName = 'download-engine-firefox-9.8.7.zip'
    $verifier = Join-Path $fixture 'scripts/Verify-Release.cjs'
    $download = Join-Path $fixture $extensionName
    Copy-Item -LiteralPath (Join-Path $directory $extensionName) -Destination $download
    & node $verifier $checksums $download | Out-Null
    Assert-Check ($LASTEXITCODE -eq 0) 'The downloaded file should match its published SHA-256.'
    & node $verifier --complete $checksums $download | Out-Null
    Assert-Check ($LASTEXITCODE -ne 0) 'Complete release verification accepted a single download.'
    [IO.File]::AppendAllText($download, 'changed download')
    & node $verifier $checksums $download | Out-Null
    Assert-Check ($LASTEXITCODE -ne 0) 'The verifier accepted a changed download.'
    Remove-Item -LiteralPath $download
    $extensionPath = Join-Path $directory $extensionName
    $cleanZip = [IO.File]::ReadAllBytes($extensionPath)
    [IO.File]::AppendAllText($extensionPath, 'changed after hashing')
    Expect-Rejection { & $makeChecksums -VerifyOnly } 'Release checksum verification failed'
    Assert-Check ((Get-FileHash -LiteralPath $checksums).Hash -ceq $checksumHash) 'Verification rewrote the manifest after a payload changed.'
    # Even a matching checksum must not allow a private string inside a ZIP.
    Remove-Item -LiteralPath $extensionPath
    New-FixturePayload '9.8.7' $extensionName $localPath
    Expect-Rejection { & $makeChecksums } 'Local folder path in release asset'
    Assert-Check ((Get-FileHash -LiteralPath $checksums).Hash -ceq $checksumHash) 'Privacy failure replaced the manifest.'
    $cleanManifest = [IO.File]::ReadAllText($checksums)
    $dirtyHash = (Get-FileHash -LiteralPath $extensionPath).Hash.ToLowerInvariant()
    $oldLine = $lines | Where-Object { $_.EndsWith("  $extensionName") }
    [IO.File]::WriteAllText($checksums, $cleanManifest.Replace($oldLine, "$dirtyHash  $extensionName"))
    Expect-Rejection { & $makeChecksums -VerifyOnly } 'Local folder path in release asset'
    [IO.File]::WriteAllBytes($extensionPath, $cleanZip)
    [IO.File]::WriteAllText($checksums, $cleanManifest)
    [IO.File]::AppendAllText($checksums, 'changed manifest')
    Expect-Rejection { & $makeChecksums -VerifyOnly } 'Release checksum verification failed'
    & $makeChecksums | Out-Null
    Assert-Check ((Get-FileHash -LiteralPath $checksums).Hash -ceq $checksumHash) 'Regenerating checksums for the same bytes changed the manifest.'
    foreach ($name in @('DownloadEngine-9.8.7-macos-arm64.zip','DownloadEngine-9.8.7-macos-x64.zip','DownloadEngine-9.8.7-linux-x64.tar.gz')) {
        $nativeFile = Join-Path $directory $name
        Assert-Check (Test-Path -LiteralPath $nativeFile -PathType Leaf) 'Native release package is absent from the required inventory.'
        $originalPayload = [IO.File]::ReadAllBytes($nativeFile)
        Remove-Item -LiteralPath $nativeFile
        Expect-Rejection { & (Join-Path $fixture 'scripts/Write-ReleaseChecksums.ps1') } 'Missing public release artifact'
        Assert-Check ((Get-FileHash -LiteralPath $checksums -Algorithm SHA256).Hash -ceq $checksumHash) 'Missing native artifact changed the prior checksum manifest.'
        [IO.File]::WriteAllBytes($nativeFile, $originalPayload)
    }
    foreach ($name in @('DownloadEngine-9.8.7-TestSetup.exe','DownloadEngine-9.8.6-UnsignedSetup.exe','DownloadEngine-9.8.7-Setup.exe','DownloadEngine-9.8.6-macos-arm64.zip','DownloadEngine-9.8.7-macos-arm64-preview.zip','DownloadEngine-9.8.7-linux-arm64.tar.gz','SHA256SUMS-9.8.7.sig','.env')) {
        Put-FixtureFile "dist/releases/9.8.7/$name" 'Unexpected public artifact fixture.'
        Expect-Rejection { & (Join-Path $fixture 'scripts/Write-ReleaseChecksums.ps1') } 'Unexpected artifact'
        Expect-Rejection { & (Join-Path $fixture 'scripts/Package-ReleaseSources.ps1') } 'Unexpected artifact'
        Assert-Check ((Get-FileHash -LiteralPath $checksums -Algorithm SHA256).Hash -ceq $checksumHash) 'Rejected checksums changed the existing manifest.'
        Remove-Item -LiteralPath (Join-Path $directory $name)
    }
    # Both Mac architectures must use the same naming mode. Never relabel preview builds.
    Expect-Rejection { & $makeChecksums -MacPreview } 'Unexpected artifact'
    foreach ($arch in @('arm64','x64')) {
        $base = "DownloadEngine-9.8.7-macos-$arch"
        Rename-Item -LiteralPath (Join-Path $directory "$base.zip") -NewName "$base-preview.zip"
        if ($arch -eq 'arm64') {
            Expect-Rejection { & $makeChecksums -MacPreview } 'Unexpected artifact'
            Expect-Rejection { & $makeChecksums } 'Unexpected artifact'
        }
    }
    Expect-Rejection { & $makeChecksums -MacPreview -VerifyOnly } 'Release checksum verification failed'
    & $makeChecksums -MacPreview | Out-Null
    & $makeChecksums -MacPreview -VerifyOnly | Out-Null
    Assert-Check (@(Select-String -LiteralPath $checksums -Pattern '-macos-(arm64|x64)-preview\.zip$').Count -eq 2) 'Missing preview checksums.'
    Expect-Rejection { & $makeChecksums -VerifyOnly } 'Unexpected artifact'
    foreach ($arch in @('arm64','x64')) {
        $base = "DownloadEngine-9.8.7-macos-$arch"
        Rename-Item -LiteralPath (Join-Path $directory "$base-preview.zip") -NewName "$base.zip"
    }
    & $makeChecksums | Out-Null
    Assert-Check ((Get-FileHash -LiteralPath $checksums).Hash -ceq $checksumHash) 'Restored release inventory has different checksums.'
    New-Item -ItemType Directory -Path (Join-Path $directory 'data') | Out-Null
    Expect-Rejection { Assert-PublicReleaseContents -Root $fixture -Version '9.8.7' } 'Unexpected artifact'
    Remove-Item -LiteralPath (Join-Path $directory 'data')
    Expect-Rejection { Get-PublicReleaseDirectory -Root $fixture -Version '../outside' } 'Invalid public release version'
    Expect-Rejection { Assert-PublicReleaseContents -Root $fixture -Version '9.8.7' -Signed } 'Unexpected artifact'
    foreach ($name in Get-PublicReleaseFileNames -Version '9.8.9' -Signed) { New-FixturePayload '9.8.9' $name }
    Put-FixtureFile 'scripts/Release-Version.ps1' 'function Get-ReleaseVersion { param([string]$Root) return ''9.8.9'' }'
    Invoke-FixtureGit add -- scripts/Release-Version.ps1
    Invoke-FixtureGit commit -qm 'Second fixture release'
    Invoke-FixtureGit tag v9.8.9
    & $makeChecksums -Signed | Out-Null
    & $makeChecksums -Signed -VerifyOnly | Out-Null
    $signedNames = @(Get-Content -LiteralPath (Join-Path $fixture 'dist/releases/9.8.9/SHA256SUMS-9.8.9') | ForEach-Object { ($_ -split '  ', 2)[1] })
    Assert-Check ($signedNames.Count -eq 9 -and $signedNames -ccontains 'DownloadEngine-9.8.9-Setup.exe' -and $signedNames -ccontains 'DownloadEngine-9.8.9-windows-x64.zip') 'Expected a checksum manifest with both Windows certificate-mode filenames.'
    Assert-Check (-not (Test-Path -LiteralPath (Join-Path $fixture 'dist/DownloadEngine-9.8.7-Source.zip'))) 'Public source ZIP was placed beside test artifacts.'
    Put-FixtureFile 'src/main.rs' $localPath
    Invoke-FixtureGit add -- src/main.rs
    Invoke-FixtureGit commit -qm 'Synthetic privacy regression'
    Invoke-FixtureGit tag v9.9.0
    Expect-Rejection { Get-PublicReleaseCommit $fixture '9.9.0' } 'Local folder path in source file src/main.rs'
} finally {
    $env:GITHUB_ACTIONS = $originalActions
    $env:GITHUB_REF = $originalRef
    $env:GITHUB_SHA = $originalSha
    $resolved = [IO.Path]::GetFullPath($fixture)
    if ((Split-Path $resolved -Parent) -ne [IO.Path]::GetFullPath($fixtureRoot) -or (Split-Path $resolved -Leaf) -notmatch '^release-packaging-test-[a-f0-9]{32}$') { throw 'Unexpected fixture path; refusing cleanup.' }
    if (Test-Path -LiteralPath $resolved) { Remove-Item -LiteralPath $resolved -Recurse -Force }
}
[pscustomobject]@{ passed=$script:passed; fixtureRemoved=(-not (Test-Path -LiteralPath $fixture)); networkUsed=$false } | ConvertTo-Json
