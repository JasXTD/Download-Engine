[CmdletBinding()]
param([switch]$Signed, [switch]$VerifyOnly, [switch]$MacPreview)
$ErrorActionPreference = 'Stop'
$workspaceRoot = Split-Path $PSScriptRoot -Parent
. (Join-Path $PSScriptRoot 'Release-Version.ps1')
. (Join-Path $PSScriptRoot 'Release-Files.ps1')
$version = Get-ReleaseVersion -Root $workspaceRoot
$commit = Get-PublicReleaseCommit $workspaceRoot $version
Assert-PublicReleaseContents -Root $workspaceRoot -Version $version -Signed:$Signed -RequireComplete -MacPreview:$MacPreview
$directory = Get-PublicReleaseDirectory -Root $workspaceRoot -Version $version
$names = @(Get-PublicReleaseFileNames -Version $version -Signed:$Signed -MacPreview:$MacPreview)
$output = Join-Path $directory "SHA256SUMS-$version"
$payloads = @($names | ForEach-Object { Resolve-ReleasePath -Root $directory -Relative $_ })
if ($VerifyOnly) {
    if (-not [IO.File]::Exists($output)) { throw "Missing release checksum manifest: $output" }
    & node (Join-Path $PSScriptRoot 'Verify-Release.cjs') --complete $output @payloads
    if ($LASTEXITCODE -ne 0) { throw 'Release checksum verification failed.' }
}
Assert-ReleasePrivacy -Assets $payloads
if ($VerifyOnly) { return }
$lines = @(foreach ($file in $payloads) {
    $name = [IO.Path]::GetFileName($file)
    '{0}  {1}' -f (Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash.ToLowerInvariant(), $name
})
$temporary = Join-Path (Split-Path $directory -Parent) ('.checksums-' + [Guid]::NewGuid().ToString('N'))
try {
    [IO.File]::WriteAllText($temporary, (($lines -join "`n") + "`n"), [Text.UTF8Encoding]::new($false))
    if ((Get-PublicReleaseCommit $workspaceRoot $version) -cne $commit) { throw 'Release commit changed during checksum generation.' }
    Move-Item -LiteralPath $temporary -Destination $output -Force
} finally {
    [IO.File]::Delete($temporary)
}
Write-Output "Wrote checksums for $($names.Count) public release assets to $output"
