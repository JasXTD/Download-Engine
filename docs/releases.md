# Versioning and release notes

Every delivered update gets a new version and a dated entry in `CHANGELOG.md`.
Use a patch increment for fixes, UI or documentation refinements, a minor increment
for compatible features, and a major increment for breaking changes. Work in
progress can use one pending version across its internal builds and corrections.

`Cargo.toml` is authoritative. Keep the `download-engine` package entry in `Cargo.lock`
and `extension/manifest.chromium.json` / `extension/manifest.firefox.json` aligned.
Chrome and Edge share the Chromium manifest. About and both CLI version displays
use Cargo's full major.minor.patch value. Windows executable properties and the
installer version also derive from that value.

Add a heading such as `## 1.0.1 — 2026-10-16` at the top of the release history,
followed by concise user-facing changes. Keep older entries below it, newest first.
Use paragraphs and `###` subheadings separated by blank lines; Help → Changelog
renders these offline with the same text layout as the Guide. Do not add HTML or
instructions that require network access. Preserve the distinction between new
changes and earlier development work that reused a version number.

## Build and verify

After updating sources and the release notes, run focused tests and visual checks
for the affected behavior. Then run these commands from the project root:

```powershell
node scripts/Check-ReleaseDocs.cjs
node scripts/Check-ReleasePrivacy.cjs
node --test scripts/Check-ReleaseDocs.test.cjs scripts/Check-ReleasePrivacy.test.cjs
cargo fmt --all --check
cargo clippy --offline --locked --all-targets --all-features -- -D warnings
.\scripts\Test-ReleasePackaging.ps1
node scripts/Build-LicenseBundle.cjs --check
.\scripts\Package.ps1 -AllowUnsignedRelease
.\scripts\Test-Release-Version.ps1 -CheckPublicBinaries
.\scripts\Build-Installer.ps1 -SkipBuild -AllowUnsignedRelease
.\scripts\Package-ReleaseSources.ps1
# Stage the verified macOS and Linux archives from the same release commit.
.\scripts\Write-ReleaseChecksums.ps1
# Recheck the existing manifest immediately before upload.
.\scripts\Write-ReleaseChecksums.ps1 -VerifyOnly
```

Both packaging entry points verify Cargo, the lockfile, browser manifests and
the newest dated changelog entry before building. They also reject binaries whose
Windows version metadata differs from the release, including with `-SkipBuild`.
Public builds require a clean Git checkout at the exact `v<version>` tag. Commit
the reviewed source and tag it before running the public packaging commands.
The first Windows packager compiles all four executables into a fresh Cargo
target and records their SHA-256 values under `target/public-release/<commit>/`.
Later packagers verify and reuse those files. With `-SkipBuild`, a missing or
changed build fails. Local development packages can still use `target/release`.

Windows and Unix packaging also run `Check-ReleaseDocs.cjs`, before assembling
packages. It compares the README's current Download link, marked website version
labels, SoftwareApplication metadata, and the public asset links with
`Cargo.toml`. Historical feature dates and versions stay unchanged. The same
offline check and its regression tests run at the start of macOS and Linux CI,
before dependency downloads or compilation. Keep `data-release-version` on any
website text that describes the current release; see `docs/website.md` in the source checkout.

Check Help → Changelog, Help → About, `de-cli.exe --version` and `--help`,
the packaged manifests, and the packaged `CHANGELOG.md`. Ensure the packaged
executables match the release build. The versioned ZIP is the canonical portable
artifact and is always assembled from a fresh whitelist.

Since 3.7.0, all four executables (`de.exe`, `de-cli.exe`, `de-host.exe`, and
`de-torrent.exe`) must ship together and have the same Windows version metadata.
Run `cargo test --offline --locked --test torrents` for isolated scheduler/helper
coverage, and `cargo test --manifest-path torrent/Cargo.toml --offline --locked
--features lab --target-dir artifacts/torrent-test-build` for the engine tests.
The Linux-only socket, tracker and DHT tests run in a network-disabled container.
Use generated files and isolated peers; these checks do not require public swarms.
For native dialog captures, build with `--features screenshot` and run
`node scripts/native_ui_smoke.cjs --torrents`.

Public artifacts are written to `dist/releases/<version>`. Every public packaging
entry point rejects unexpected files, subdirectories and links in that version's
folder; checksum generation additionally requires all nine payloads: Windows
installer and portable ZIP, macOS arm64 and x64 ZIPs, Linux x64 tar.gz, three
extension ZIPs and the source ZIP. The completed folder contains exactly those
nine files plus `SHA256SUMS-<version>`. Upload only these ten files after
`-VerifyOnly` succeeds. [Release procedure](github-release.md#build-the-release).

Run the [offline privacy check](github-release.md#build-the-release) before
pushing a release commit or tag. The release tools also check the tagged sources,
packaged downloads, Store MSIX and GitHub draft text for private paths and
recognizable credentials. A failed scan blocks the affected release step.

All packagers validate `scripts/release-source-inventory.json` before copying
sources or bundled directories. New source files need an explicit inventory review.
Sensitive names require a documented path/SHA-256 exception; currently only public
FTPS test identities and pinned FFmpeg build logs have one. Source packaging also
validates the staged bytes before replacing an existing archive. See the GitHub
release guide for inventory maintenance and the limits of credential scanning.

`dist/IDM-EX-UnsignedDev` is a stateful local test profile, not a distributable
folder. It can contain private queue history, diagnostics, browser registration
and downloads. To refresh it for packaged smoke tests, close the application and
any MCP server using that copy, then run:

```powershell
.\scripts\Package.ps1 -SkipBuild -AllowUnsignedDevelopment -UpdateLocalPortable
```

Disconnecting an MCP client does not stop its HTTP server. Desktop-owned MCP stops
when the app exits; a terminal server uses the existing de-cli.exe and must be
stopped separately. The packaged docs/mcp.md, docs/mcp-ai-guide.md and Help → MCP
setup describe connection and usage. Historical versioned archives can coexist.
Unsigned development archives and the test installer are local test artifacts.
Public unsigned GitHub releases use `-AllowUnsignedRelease` and explicit
`Unsigned`/`UnsignedSetup` filenames. They include the source/license materials;
see `docs/github-release.md`. Signing and browser-store publication are separate.
For a signed build, supply `-SignTool`, `-CertificateThumbprint` and `-TimestampUrl`
instead of either unsigned switch. Do not mix signing modes.
For signed public packages, also pass `-Signed` to `Package-ReleaseSources.ps1`
and `Write-ReleaseChecksums.ps1`. A version folder cannot mix signed and unsigned
Windows package names.

## Native release packages

The macOS and Linux branch validation workflows cache downloaded Rust crates and compiled debug/release
dependencies with GitHub's commit-pinned `actions/cache` action. Intel Mac, Apple
Silicon and Linux use separate keys. Compiler/SDK, container, native build inputs
and build configuration changes start a separate cache. When only manifests or
lockfiles change, Cargo can reuse compatible dependencies from the previous cache;
`--locked` fetching and the current build still determine what is used.

Only successful full builds on `main` save caches. App and test binaries are removed
before saving; credentials, test keychains, app profiles and release packages are
excluded. Cache hits never skip regression, UI or package checks. An absent or evicted
cache falls back to a cold build. The first run fills the cache; compare subsequent
full-run timings before claiming a measured speed improvement. No paid runners or
additional cache-storage allowance are enabled by these workflows.

Run the full `macOS build validation` workflow for regression and UI coverage.
Its ad-hoc packages end in `-preview.zip`. For the two public archives, dispatch
**Sign macOS release** on the protected release tag matching Cargo's version,
for example `gh workflow run macos-release.yml --ref "v$version"` from Windows.
Both Apple Silicon and Intel builds run on GitHub-hosted Macs.

Configure a GitHub environment named `macos-release` with deployment restricted
to protected version tags and a required reviewer. Give only this environment
the secrets `MAC_CERTIFICATE_P12_BASE64` (Developer ID Application certificate
and private key), `MAC_CERTIFICATE_PASSWORD` and `MAC_NOTARY_KEY_P8_BASE64`
(App Store Connect team API private key). Set its variables `MAC_TEAM_ID`,
`MAC_NOTARY_KEY_ID` and `MAC_NOTARY_ISSUER_ID`. For each architecture, a protected
runner signs FFmpeg and LAME. A separate runner without Apple credentials compiles
their final hashes into the app. A second protected runner verifies the helpers,
signs the bundle and staples the ticket after Apple accepts it. Each handoff checks
the artifact ID, producing run, commit and SHA-256 before extraction. A fresh runner
checks Gatekeeper and smoke-tests the distributed ZIP before uploading the release artifact.
Verify each artifact's commit and digest and the ZIP's companion SHA-256 before
staging it.

Dispatch `Linux build validation` on the same tag to produce the public Linux x64
archive. Branch runs produce `-preview.tar.gz` files. Tagged runs start with an
empty build cache and promote the tested archive after confirming the tag, commit
and checksum. The workflow pins the Debian 12 Rust image by digest. Before
building, CI checks that both `libbrotli1` and `libbrotli-dev` include the
[Debian fix for CVE-2026-111497](https://security-tracker.debian.org/tracker/CVE-2026-111497).
CI verifies the size and SHA-256 of each Debian and Node.js archive listed in
`scripts/linux-ci-inputs.lock`. No packages are installed on the runner host.
After fetching locked Cargo dependencies and building the pinned media helper, the workflow
disconnects the container's network before the torrent, video-review, HLS/DASH,
browser-extension and packaging checks. It uses an isolated test keyring, publishes
no ports and removes its container when the job finishes.

The workflow extracts its Linux archive and runs `Test-NativePackage.sh` against
that extracted folder. Download its artifact from the exact release commit,
verify the artifact digest and companion SHA-256 record, and copy only
`DownloadEngine-<version>-linux-x64.tar.gz` into the release folder. This CI job
does not exercise interactive Linux desktop dialogs; the separate desktop checks
and a manual Debian build are described in the
[native-platform instructions](cross-platform.md#build-and-validate).

Every desktop package must contain its matching native FFmpeg, source and license
notices. Native binaries are built from source, not renamed Windows binaries.
The existing 3.22.0 Mac bundles were ad-hoc signed. For later releases, record
the signed workflow run and the release tag. Preserve the platform guide's limits on interactive Mac testing,
Linux desktop coverage and Windows-only integrations. Generate the combined
checksums only after all nine payloads are present.

## Language release checks

Update `locales/desktop.json`, `locales/extension.json` and the additional-language
`locales/additional.json` catalog. Keep `locales/languages.json`, the desktop enum,
extension picker and Setup entries aligned when adding a language. Generate and
verify extension assets before packaging:

```powershell
node scripts/Build-Locales.cjs
node scripts/Build-Locales.cjs --check
node --test tests/*.test.cjs
node scripts/localization_ui_smoke.cjs
cargo build --offline --locked --features screenshot --bins
node scripts/native_ui_smoke.cjs --localization
```

The browser UI check requires the existing Playwright runtime and installed Chrome
and Edge. It renders production UI and CSP with simulated extension APIs, using
temporary browser contexts. It does not claim live native messaging or Firefox
runtime coverage. The native check uses isolated paused profiles and the real
egui renderer. Both checks use the language registry. Review the generated images
for all supported languages, including Arabic direction and longer labels.

After building the test installer, `node scripts/installer_languages_smoke.cjs`
installs, upgrades and uninstalls each registered language in temporary directories. It
checks first-run language inheritance, saved preference preservation, localized
extension payloads, preservation of test user files and unchanged native browser
registrations, then removes its fixture data. It requires no antivirus or system
proxy changes. See `docs/localization.md` for translation scope and provenance.

For a focused packaging check, pass `--languages en,zh-CN,ar`. Each selected
language still checks every bundled browser locale, the Extensions guide and all
hash-pinned FFmpeg files. Omit the option to test every installer language.

## Microsoft Store MSIX

Keep the Inno Setup and portable outputs. `scripts/Build-MSIX.ps1` adds a separate
Store-upload package using the public Partner Center identity, existing Windows SDK
and clean portable payload. See [MSIX packaging and validation](msix.md) for the
signing distinction, compatibility changes and installation test checklist.

## Windows memory checks

Run the UI lifecycle check alone so other tests cannot distort its process counters:

```powershell
cargo test --offline --locked --bin de desktop::memory_tests::repeated_pages_dialogs_and_history_cleanup -- --ignored --exact --nocapture --test-threads=1
node scripts/memory_packaged_soak.cjs dist/IDM-EX-UnsignedDev
```

The first command cycles pages, dialogs and history removal using egui and a fresh
database. It prints private memory and Windows handle/resource counts. It does not
create GPU windows. The second runs the packaged desktop, local downloads,
pause/resume, Lua and PowerShell runs, script cancellation, desktop-owned MCP, and
24 real download-status windows, followed by MCP reads with a fixed history size.
Add `--windows-only` to skip repeating the mixed download/script phase. Node must
provide `node:sqlite`.

The packaged run records once-per-second counters and settled checkpoints under
`artifacts/memory-packaged-*`, closes its own processes, and removes its generated
download payloads. Personal profiles, browser registrations and OS proxy settings
are untouched. Only the child counter-reader process bypasses PowerShell's script
execution policy; no persistent policy is changed.

Compare settled samples after warm-up and inspect private bytes, threads, handles,
GDI and USER resources together. Download/run history remains in the isolated
profile and its size is reported. Passing workload checks or a stable working set
alone does not prove the absence of leaks; these are bounded soak tests, not heap
allocation tracing or a multi-day stability claim.
