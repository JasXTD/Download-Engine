[CmdletBinding()]
param(
    [string]$Compiler,
    [switch]$SkipBuild,
    [switch]$TestBuild,
    [string]$SignTool,
    [string]$CertificateThumbprint,
    [string]$TimestampUrl,
    [switch]$AllowUnsignedDevelopment,
    [switch]$AllowUnsignedRelease
)
$ErrorActionPreference = 'Stop'
$workspaceRoot = Split-Path $PSScriptRoot -Parent
. (Join-Path $PSScriptRoot 'Signing.ps1')
. (Join-Path $PSScriptRoot 'Release-Version.ps1')
. (Join-Path $PSScriptRoot 'Release-Files.ps1')
$version = Get-ReleaseVersion -Root $workspaceRoot
$signingParameters = @{
    SignTool = $SignTool
    CertificateThumbprint = $CertificateThumbprint
    TimestampUrl = $TimestampUrl
    AllowUnsignedDevelopment = $AllowUnsignedDevelopment
    AllowUnsignedRelease = $AllowUnsignedRelease
}
$signing = Resolve-CodeSigningConfiguration @signingParameters
if ($AllowUnsignedDevelopment -and -not $TestBuild) {
    throw '-AllowUnsignedDevelopment requires -TestBuild so an unsigned installer cannot use a release filename.'
}
if ($AllowUnsignedRelease -and $TestBuild) {
    throw '-AllowUnsignedRelease cannot be combined with -TestBuild. Use -AllowUnsignedDevelopment for an isolated test installer.'
}
$commit = if (-not $TestBuild) { Get-PublicReleaseCommit $workspaceRoot $version }
$null = Get-ReleaseSourceFiles -Root $workspaceRoot
$outputDirectory = Join-Path $workspaceRoot 'dist'
if (-not $TestBuild) {
    Assert-PublicReleaseContents -Root $workspaceRoot -Version $version -Signed:([bool]$signing)
    $outputDirectory = Get-PublicReleaseDirectory -Root $workspaceRoot -Version $version
}
if (-not $Compiler) {
    $candidates = @(
        (Join-Path $workspaceRoot 'artifacts\build-tools\InnoSetup\ISCC.exe'),
        (Join-Path ${env:ProgramFiles(x86)} 'Inno Setup 6\ISCC.exe'),
        (Join-Path $env:ProgramFiles 'Inno Setup 7\ISCC.exe')
    )
    $Compiler = $candidates | Where-Object { Test-Path -LiteralPath $_ -PathType Leaf } | Select-Object -First 1
}
if (-not $Compiler -or -not (Test-Path -LiteralPath $Compiler -PathType Leaf)) {
    throw 'Install the official Inno Setup compiler, then pass -Compiler <absolute path to ISCC.exe>.'
}
Push-Location $workspaceRoot
$pluginStage = $null
try {
    & (Join-Path $PSScriptRoot 'Prepare-MediaTools.ps1')
    & node (Join-Path $PSScriptRoot 'Build-LicenseBundle.cjs') --check
    if ($LASTEXITCODE -ne 0) { throw 'Dependency license/source bundle verification failed.' }
    $bin = Get-PackagingBinaries $workspaceRoot $version $commit -SkipBuild:$SkipBuild
    $pluginStage = Join-Path $workspaceRoot ('artifacts/installer-plugins-' + [Guid]::NewGuid().ToString('N'))
    $plugins = Join-Path $pluginStage 'plugins'
    & node (Join-Path $PSScriptRoot 'prepare_bundled_plugins.cjs') $plugins (Join-Path $bin 'de-cli.exe') (Join-Path $workspaceRoot 'tools/ffmpeg/ffmpeg.exe')
    if ($LASTEXITCODE -ne 0) { throw 'Bundled extension preparation failed.' }
    $executables = @('de.exe','de-host.exe','de-cli.exe','de-torrent.exe')
    if ($signing) {
        $signedBin = New-Item -ItemType Directory -Path (Join-Path $pluginStage 'bin')
        foreach ($file in $executables) {
            Copy-Item -LiteralPath (Join-Path $bin $file) -Destination $signedBin.FullName
            Invoke-AuthenticodeSign -Path (Join-Path $signedBin.FullName $file) -Configuration $signing
        }
        $bin = $signedBin.FullName
    }
    # The compressed Inno Setup payload cannot be inspected as a ZIP later.
    if ($commit) {
        Assert-ReleasePrivacy -Assets @($executables | ForEach-Object { Join-Path $bin $_ })
    }
    New-Item -ItemType Directory -Path $outputDirectory -Force | Out-Null
    $compilerArguments = @('/Qp', "/DSourceRoot=$workspaceRoot", "/DAppVersion=$version", "/DReleaseOutputDir=$pluginStage", "/DPluginRoot=$plugins", "/DReleaseBinDir=$bin")
    if ($TestBuild) { $compilerArguments += '/DTestBuild=1' }
    if ($AllowUnsignedRelease) { $compilerArguments += '/DUnsignedRelease=1' }
    if ($signing) {
        $compilerArguments += '/DSignRelease=1'
        $compilerArguments += "/Sidmex=$(New-InnoSignToolCommand -Configuration $signing)"
    }
    $compilerArguments += (Join-Path $workspaceRoot 'installer\DownloadEngine.iss')
    & $Compiler @compilerArguments
    if ($LASTEXITCODE -ne 0) { throw 'Installer compilation failed.' }
    $suffix = if ($TestBuild) { 'TestSetup' } elseif ($AllowUnsignedRelease) { 'UnsignedSetup' } else { 'Setup' }
    $filename = "DownloadEngine-$version-$suffix.exe"
    $pending = Join-Path $pluginStage $filename
    if ($signing) {
        Assert-AuthenticodeSignature -Path $pending -Configuration $signing
    }
    if ($commit -and (Get-PublicReleaseCommit $workspaceRoot $version) -cne $commit) { throw 'Release commit changed during installer packaging.' }
    $output = Join-Path $outputDirectory $filename
    Move-Item -LiteralPath $pending -Destination $output -Force
    Get-FileHash -Algorithm SHA256 -LiteralPath $output
    Write-Output "Installer: $output"
} finally {
    if ($pluginStage -and (Test-Path -LiteralPath $pluginStage)) {
        $resolved = [IO.Path]::GetFullPath($pluginStage)
        if ((Split-Path $resolved -Parent) -ne (Join-Path $workspaceRoot 'artifacts') -or (Split-Path $resolved -Leaf) -notmatch '^installer-plugins-[0-9a-f]{32}$') {
            throw "Refusing to clean unexpected plugin staging path: $resolved"
        }
        Remove-Item -LiteralPath $resolved -Recurse -Force
    }
    Pop-Location
}
