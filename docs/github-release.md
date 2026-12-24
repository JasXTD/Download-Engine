# Publishing a GitHub release

Download Engine's original code is MIT licensed. Third-party components retain their
own licenses. Read `THIRD-PARTY-NOTICES.md`. The build scripts are independent of
the publishing account. The final publication command is specific to this project.

## Set up private security reporting

Publish the root [SECURITY.md](../SECURITY.md) on the repository's default branch.
Before publishing the release, enable **Private vulnerability reporting** in
**Settings → Advanced Security**, and enable notifications for security reports.
Check that **Report a vulnerability** is available on the repository's security
advisories page. See [GitHub's setup instructions](https://docs.github.com/en/code-security/how-tos/report-and-fix-vulnerabilities/configure-vulnerability-reporting/configure-for-a-repository).

This is a repository setting: the policy file and packaging scripts do not enable
it. The policy explains how to request a private contact if reporting is unavailable.
Keep vulnerability details out of public issues. The policy also ships with the
portable app, installer and source archive.

## Build the release

Before pushing a release commit or tag, run `node scripts/Check-ReleasePrivacy.cjs`
from the checkout. It reads the working copies of Git-tracked files, including
tests and docs. Review the diff too. GitHub's automatic source downloads include
tracked files even when the separate source ZIP omits them. Public packaging
checks the tagged checkout again. A direct Git push does not run these scripts.

Install the prerequisites described in the README (Rust/MSVC build tools, Node.js
and Inno Setup). For a fresh Cargo cache, run `cargo fetch --locked` before the
offline checks below. The source ZIP omits the FFmpeg and LAME executables. A Git
checkout includes the pinned Windows LAME encoder. Copy any missing helpers from
the matching portable release into `tools/ffmpeg`, or rebuild them using
`tools/ffmpeg/source/README.md`. Run `scripts/Prepare-MediaTools.ps1` to verify
the resulting files against the release hash pins.

Keep `tools/ffmpeg/ffmpeg.exe` locally as an ignored packaging input. Publish it
inside the installer and portable release assets, not as a tracked source file.
FFmpeg's corresponding source archives, build recipe and license notices remain
tracked and are included in the release packages. The packagers copy the verified
local executable explicitly; Git ignore rules do not exclude it from those assets.
The removal from the current source tree does not rewrite earlier commits or tags.

Use the current version in Cargo.toml, Cargo.lock, both extension manifests and
the newest changelog heading. For an Authenticode-signed Windows release, set
`$signing` to your SignTool path, publisher certificate thumbprint and HTTPS
timestamp service as shown in the [build reference](reference.md#build-and-verify).
Run public packaging from a clean checkout of the matching `v<version>` tag.
The first Windows packager records a build for that commit. The installer can
then reuse it with `-SkipBuild` after checking all four executable hashes.

```powershell
node scripts/Build-Locales.cjs --check
node scripts/Build-LicenseBundle.cjs --check
cargo fmt --all --check
cargo clippy --offline --locked --all-targets --all-features -- -D warnings
.\scripts\Test-ReleasePackaging.ps1
.\scripts\Package.ps1 @signing
.\scripts\Test-Release-Version.ps1 -CheckPublicBinaries
.\scripts\Build-Installer.ps1 -SkipBuild @signing
.\scripts\Package-ReleaseSources.ps1 -Signed
# Stage the three verified native archives from the same release commit.
.\scripts\Write-ReleaseChecksums.ps1 -Signed
```

While your Windows signing certificate is pending, use `-AllowUnsignedRelease`
in place of `@signing` on both Windows packagers and omit `-Signed` from the
source and checksum commands. These packages have explicit unsigned filenames
and Windows may show an unknown-publisher warning. Microsoft signs the MSIX
distributed through its Store. Direct GitHub executables require their own
Authenticode signing credential. [Microsoft's signing options](https://learn.microsoft.com/en-us/windows/msix/package/signing-package-overview#signing-options).

Build and verify the macOS arm64, macOS x64 and Linux x64 packages using the
[native release workflow](releases.md#native-release-packages). Stage those three
archives alongside the Windows outputs before generating checksums.

For a release that explicitly offers ad-hoc Mac previews, finish packaging Windows
and the source ZIP first. Stage both tested Mac archives with their original
`-preview.zip` names. Use `-MacPreview` on both calls to `Write-ReleaseChecksums.ps1`,
including the `-VerifyOnly` check. Label both previews as unnotarized in the release
notes and on the website. Mixing a preview with a signed release archive is rejected.

Immediately before upload, run `.\scripts\Write-ReleaseChecksums.ps1 -Signed -VerifyOnly`
to rehash all nine files against the existing manifest. Omit `-Signed` for an
unsigned Windows release. Include `-MacPreview` when using preview Mac packages.
After verification, upload the nine payloads and `SHA256SUMS-<version>` from
`dist/releases/<version>` to a **draft** release for the existing, pushed tag.
The payload names for 3.22.0 illustrate the naming convention:

- `DownloadEngine-3.22.0-Unsigned-windows-x64.zip` — Windows portable application.
- `DownloadEngine-3.22.0-UnsignedSetup.exe` — Windows installer.
- `DownloadEngine-3.22.0-macos-arm64.zip` — Apple Silicon Mac.
- `DownloadEngine-3.22.0-macos-x64.zip` — Intel Mac.
- `DownloadEngine-3.22.0-linux-x64.tar.gz` — Linux x64.
- `download-engine-chrome-3.22.0.zip`, `download-engine-edge-3.22.0.zip`, and
  `download-engine-firefox-3.22.0.zip` — extension source/developer-loading packages.
- `DownloadEngine-3.22.0-Source.zip` — matching application and dependency sources.
- `SHA256SUMS-3.22.0` — SHA-256 hashes of all nine payloads.

The version folder rejects unexpected files, links, subdirectories, old versions
and test artifacts. Do not use a wildcard upload against `dist`. Older outputs
are left in place for recovery; no script moves or deletes private test profiles.
Use one Windows signing mode per version folder.

The app and installer already contain FFmpeg's exact source archives, build
recipe, GPL text and build records, plus the required MPL source archives.
Keep those files with redistributions. The additional source ZIP makes the
application build inputs easy to download without a Git checkout. The build
recipe records toolchain versions; it is not a promise of byte-identical output
from future compiler/OS versions.

Copy the newest changelog entry into the draft release notes. State the
actual Windows signing status and the result of
the protected Mac notarization job. Include the native
platform guide and its runtime requirements and validation limits.
Do not upload `dist/IDM-EX-UnsignedDev`, `artifacts`, private queues, downloaded
files, browser registrations, or old `TestSetup`/`UnsignedDev` archives.
The source packaging script uses an exact file inventory rather than recursive
directory inclusion. Private top-level data/build folders are never candidates.

Chrome and Edge developer-loading instructions are in the
[browser setup reference](reference.md#connect-a-browser). The Firefox ZIP is not
a signed XPI; permanent installation in ordinary Firefox requires
Mozilla signing. Browser-store publication and signatures are separate from
publishing this GitHub release.

## Publish and update Homebrew

Review the draft and its files. From the clean release checkout on the owner's
Windows machine, use PowerShell 7.2 or later and the existing GitHub sign-in for
the official HTTPS origin. Replace the example tag and numeric **draft ID** with
the values for the release. Use the same signing and preview flags as above.

```powershell
.\scripts\Publish-Release.ps1 -Tag v3.24.0 -DraftId 123456789 -MacPreview
```

This command publishes the draft as the latest stable release. Before publishing,
it checks the tag against `main` and compares all ten uploads with the local files.
It then sends the release ID, tag, commit and checksum file digest to the
[Homebrew updater](https://github.com/JasXTD/homebrew-tap/actions/workflows/update.yml)
and waits for verification and Homebrew install and uninstall tests on both Mac
architectures. The tap uses its own temporary job token. Keep personal access
tokens and deploy keys out of the repositories.

If the command stops, check the release and the linked Actions run first.
Once the release is public, retry just the tap with the original local files.

```powershell
.\scripts\Publish-Release.ps1 -Tag v3.24.0 -HomebrewOnly -MacPreview
```

Publishing through GitHub's website or another tool skips this command. Use
`-HomebrewOnly` afterward, or select **Run workflow** on the tap's `main`
branch with all four fields empty to verify the latest stable release.
Run `.\scripts\Test-PublishRelease.ps1` to test the publication flow offline.

## Verify a download

Download `SHA256SUMS-<version>` and the file you want from the same release.
Keep their original filenames. For completed downloads in Download Engine,
open **Tasks → Verify checksum file…**, select the manifest and choose **Verify selected files**.
With Node.js and a trusted checkout, you can also check a file from your downloads
directory. This example verifies the Firefox ZIP for 3.22.0.

```powershell
$version = '3.22.0'
node C:\path\to\Download-Engine\scripts\Verify-Release.cjs "SHA256SUMS-$version" "download-engine-firefox-$version.zip"
```

The command checks the version, filename and SHA-256 of each file you pass.
A missing entry or mismatched hash returns a nonzero exit code. You can also
use `Get-FileHash -Algorithm SHA256` on Windows, `sha256sum` on Linux or
`shasum -a 256` on macOS and compare the result to the entry for the exact filename.
Anyone who replaces both a file and its published checksum can make them match.
For a Windows release advertised as signed, also check the installer's
**Properties → Digital Signatures** for a valid signature from the expected publisher.

## Maintaining the source and license bundle

Review additions and removals in `scripts/release-source-inventory.json` when source
files change. Do not regenerate that list blindly from a working directory. Any
unexpected file below an approved source root blocks packaging. Known dependency
and Python cache directories are excluded; linked paths are rejected before traversal.

Sensitive filenames (environment files, signing keys, DPAPI data, databases and
logs) are denied even if added to the inventory. Exceptions must have an exact path,
SHA-256 and review reason. The two FTPS PFX files are deliberately public localhost
test identities with a public password; they are included only in the source ZIP
with their reviewed hashes. The four shipped FFmpeg build logs also have hash
exceptions and remain covered by the media manifest. Changed exception bytes require
another review, never an automatic pin update.

The offline scanner rejects recognizable Windows, macOS, Linux and WSL profile
paths, common workspace paths, private keys, provider tokens, long credential
assignments, authorization headers and passwords in URLs. Use synthetic folders
and build fake tokens at test time. Errors identify the file or package and the
reason without quoting the match. Inspect the file locally, remove the private
data and rebuild. A SQLite header is rejected in source files even under a
different extension. The source packager checks the staged copy again before
replacing an existing archive.

Checksum generation and `-VerifyOnly` inspect all nine release payloads.
The scanner uses the system tar utility to read ZIP, MSIX and tar.gz member
names and contents without writing them to disk. Each scan is limited to
1 GiB of expanded data per archive. Windows release builds use the system
`tar.exe`. Inno Setup inputs include the four checked application programs.
The final installer is checked for visible strings only. The Store build checks
the finished MSIX before replacing an earlier package. The publication script
checks the draft title, notes and asset labels before making the release public.

Review generated files and draft text manually. Pattern matching can
miss unknown secrets and encoded data. It does not unpack nested dependencies
or the compressed installer. Dependency archives retain their separate
Cargo and media checksum verification. Run `scripts/Test-ReleasePackaging.ps1`
to exercise the release checks with isolated fixtures.

`Build-LicenseBundle.cjs` reads only the locked local Cargo cache, checks archive
hashes against Cargo.lock, and generates the Rust license index, preserved notice
files and selected source archives. Run it without `--check` after reviewing a
dependency update. Review newly encountered licenses and missing notice files.

`vendor/epaint` is a modified copy of epaint used through `[patch.crates-io]`; it is
a source root and its files are in the inventory. The license script accepts no other
local dependency, takes epaint's notices and included source from the original crate
(checked against the crates.io checksum recorded in `patchedCrates`) and marks it as
modified. Update both when egui is upgraded; see `vendor/epaint/patch.md`.

To rebuild FFmpeg, follow `tools/ffmpeg/source/README.md`. Its source archives are
pinned by SHA-256. Review changed source, build the helper, test HLS/DASH and
cancellation, then deliberately update its manifest and the runtime hash pin.
Packaging rejects missing or altered source, notices or media binaries.

To publish later releases, increment the version and regenerate the packages and
checksums. Do not edit an existing release asset silently.
