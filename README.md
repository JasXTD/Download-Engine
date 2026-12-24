<p align="center">
  <img src="docs/images/download-engine-logo.png" alt="Download Engine logo" width="160" height="160">
</p>

<h1 align="center">Download Engine</h1>

<p align="center">
  <a href="https://apps.microsoft.com/detail/9p3gsk866m2p?mode=full"><img src="docs/images/microsoft-store-badge.png" width="200" alt="Get Download Engine for Windows from the Microsoft Store"></a><br>
  <strong><a href="#macos-with-homebrew">Install on macOS with Homebrew</a></strong>
</p>

<p align="center">
  <strong>A free, open-source download manager for Windows, macOS and Linux.</strong><br>
  Download files, videos and torrents, organize your queues and automate the routine. Built in Rust, with browser integration.
</p>

<p align="center">
  <strong><a href="#browser-integration">Install the browser extension</a></strong><br>
  <a href="https://chromewebstore.google.com/detail/download-engine-integrati/dedbmjfdofigmfigagjnjileiepfhnio"><img src="https://developer.chrome.com/static/docs/webstore/branding/image/iNEddTyWiMfLSwFD6qGq.png" height="45" alt="Get Download Engine from the Chrome Web Store"></a>
  <a href="https://addons.mozilla.org/en-US/firefox/addon/download-engine-extension/"><img src="https://extensionworkshop.com/assets/img/documentation/publish/get-the-addon-178x60px.dad84b42.png" height="45" alt="Get Download Engine from Firefox Add-ons"></a>
  <a href="https://microsoftedge.microsoft.com/addons/detail/iajnaapofneomiabnmikpkafbikdbpil"><img src="https://learn.microsoft.com/en-us/microsoft-edge/extensions/publish/add-ons-badge-images/microsoft-edge-add-ons-badge.png" height="45" alt="Get Download Engine from Microsoft Edge Add-ons"></a>
</p>

<p align="center">
  <a href="https://jasxtd.github.io/Download-Engine/">Website</a> ·
  <a href="#install">Install the desktop app</a> ·
  <a href="#supported-video-sites-and-formats">Video support</a> ·
  <a href="#torrent-downloads">Torrents</a> ·
  <a href="#lua-extensions-and-media-providers">Lua extensions</a> ·
  <a href="#quick-start">Quick start</a> ·
  <a href="docs/user-guide.md">User guide</a> ·
  <a href="PRIVACY.md">Privacy</a> ·
  <a href="SECURITY.md">Security</a> ·
  <a href="CHANGELOG.md">Changelog</a>
</p>

<p align="center">
  <strong>Windows · macOS · Linux</strong> · Chrome, Edge, Brave &amp; Firefox · MIT licensed
</p>

![Download Engine in dark mode, showing download controls, queues and file progress](docs/images/downloads-dark.png)

<p align="center"><em>Example desktop layout in dark mode, with sample downloads.</em></p>

## What is Download Engine?

Download Engine brings file transfers, supported video downloads, torrents, schedules and
browser handoffs into one desktop app. Add a link, review where it will be saved, and follow
progress in a download list with queues. Windows, macOS and Linux share the same interface and
engine; a few integrations remain Windows-only, as the
[native-platform guide](docs/cross-platform.md) explains.

Looking for a free **IDM alternative**? The familiar layout is inspired by
**Internet Download Manager (IDM)**. Download Engine is an independent project, is
not affiliated with IDM, and does not claim complete IDM feature parity.

Get published packages from the [releases page](https://github.com/JasXTD/Download-Engine/releases)
and read the [changelog](CHANGELOG.md) for release and development notes.

<!-- current-release:start -->
**[Download 3.23.1](https://github.com/JasXTD/Download-Engine/releases/tag/v3.23.1)** —
Windows, Apple Silicon and Intel Macs, and Linux x64. Desktop packages include
native FFmpeg and the LAME MP3 encoder. Browser extensions, source code and SHA-256
checksums are available on the release page.

**New in 3.23.1** — Download Engine can resume downloads after a temporary
address expires by checking the saved data against the server. Firefox checks
that the desktop app is ready before pausing a download. The video window shows
the source site, and the app checks late file selections before marking a torrent
complete. [See what changed](CHANGELOG.md).

Please report bugs on [GitHub Issues](https://github.com/JasXTD/Download-Engine/issues)
rather than Reddit so we can track and resolve them.
<!-- current-release:end -->

## Features

- **Files:** HTTP, HTTPS, FTP and FTPS, with parallel connections where the server supports them.
  Add batches, import and export lists, and use proxies or site logins.
  [Downloads guide](docs/user-guide.md#downloads--recovery)
- **Recovery** lets you pause, resume, retry, recover unfinished downloads after a restart, and
  replace an expired link. A download waiting for disk space frees its queue slot. Restarting
  with a replacement link checks space for the new file. Once a direct HTTP download has
  received the whole file, it can verify and save it offline, even for parallel downloads
  or when the data quota is full.
  [Pause and recover](docs/user-guide.md#pause-stop-resume-and-recover)
- **Hosting links:** MEGA public files, public WeTransfer transfers, and exposed file links on
  other download pages. [MEGA](docs/mega.md) · [WeTransfer](docs/wetransfer.md) ·
  [Link discovery](docs/user-guide.md#find-files-on-a-website)
- **Account plugins:** optional All Debrid, Real Debrid and Premiumize.me plugins generate
  download links with your own account, then let you review the files before adding them.
  [Setup](#bundled-account-plugins)
- **Video:** YouTube, TikTok, Bilibili, Twitch and compatible HLS and DASH streams, with a choice of
  quality and audio. [Supported sites](#supported-video-sites-and-formats)
- **Audio conversion** extracts the first audio track from supported files such as MP4, MKV, WebM,
  M4A, Ogg and FLAC. Choose MP3 at 128, 192, 256 or 320 kbps, or uncompressed 16-bit WAV.
  [Convert local media files](docs/user-guide.md#convert-local-media-files)
- **Torrents:** v1, v2 and hybrid torrents; optional and off by default. [Torrent downloads](#torrent-downloads)
- **Queues and schedules:** named queues, one-time or recurring schedules, speed limits, data
  quotas and completion actions. [Queues guide](docs/user-guide.md#queues--schedules)
- **Browser:** send links and capture downloads from Chrome, Edge, Brave and Firefox, find media on
  a page, or pick links from it. [Browser integration](#browser-integration)
- **Web Grabber:** find files on a website, save and schedule scans, or save a static website for
  offline viewing. [Offline websites](docs/user-guide.md#offline-websites)
- **File checks** include SHA-256 verification, optional antivirus scans and ZIP contents preview.
  Select a queue and drop the release’s `SHA256SUMS-<version>` file onto the window,
  or open it with **Tasks → Verify checksum file…**.
  Review the matching completed downloads and choose **Verify selected files**.
  [Checksum guide](docs/user-guide.md#downloads--recovery) · [Antivirus guide](docs/user-guide.md#antivirus-scanning)
- **Automation:** routing rules, Lua and PowerShell scripts, Lua site readers and download
  providers, shareable extensions, a JSON CLI and a local MCP server for AI clients.
  [Automation and AI clients](#automation-and-ai-clients)
- **Your workspace:** system, light, dark or custom themes, a customizable toolbar, 19 interface
  languages and an offline guide on **F1**.
  [Custom themes](docs/user-guide.md#custom-themes) · [Languages](docs/localization.md)
- **Crash reports:** review, copy or export local reports from **Help → Crash reports**. Nothing is
  uploaded automatically. [Diagnostics](docs/user-guide.md#read-diagnostics)

![A short tour of Download Engine: the download list, adding a link, the browser extension's Download video button and media list, choosing video quality, queues, schedules, the website grabber, app extensions and custom themes](docs/images/download-engine-demo.gif)

<p align="center"><em>A short tour of the real app and browser extension, with sample data.</em></p>

## Supported video sites and formats

Paste a video link into **Add URL** or **Tools → Download video**, or click the blue
**Download video** button beside the player. To see all the media the extension found,
choose **Find videos on this page**. If the browser finds just one stream, the
quality picker opens directly.

**Video improvements in 3.23.0**

- **Redesigned preview** — Compare resolutions using the quality buttons. A checkmark
  shows your selection. Sizes appear when available, with estimates like `~96 MB`.
  Open **Advanced** to compare encodings, then choose the audio track, file name,
  folder and queue.
- **Smaller windows** — Fields stack when space is tight. **Cancel**, **Add to queue**
  and the queue status stay in view as you scroll.
- **Preview errors** — If a pasted link fails to load, use **Try again** or
  **Change link** without closing the window.
- **YouTube** — On Shorts, the blue button appears after two seconds. Download Engine
  retries temporary redirects to the same Short. If the usual player cannot play a
  public video marked *made for kids*, the app can try a second anonymous player once.
- **TikTok** — When the extension matches an MP4 to the clip you clicked,
  **Use my browser session for this download** starts checked. Keep the tab open
  until the download finishes. Cookies stay in the browser. To start with the box
  unchecked, turn off **Preferences → Browser & AI → Use browser session for TikTok**
  and click **Save**.
- **Quality and playlists** — The app remembers the resolution you choose when you
  add a video to the queue. Each [HLS playlist](docs/reference.md#hls-video-downloads)
  can contain up to 8 MiB of text. The video itself can be much larger.

| Site or format | Supported workflow | Current built-in limitations |
| --- | --- | --- |
| **[YouTube](docs/reference.md#youtube-video-downloads)** | Public, finished videos with compatible HLS streams. Choose quality and audio, then save as MP4. | No private, sign-in-only or age-restricted videos, playlists, subtitles, live recording, JavaScript challenges or proof-of-origin tokens. |
| **[TikTok](docs/reference.md#tiktok-video-downloads)** | Paste a public post link to choose an available quality, or use the [browser button](docs/user-guide.md#capture-files-and-videos) for the selected clip. | No private or sign-in-only videos, photo posts, live videos or `vm.tiktok.com` short links. Browser checks can block a lookup. Resuming a tab download requires the original clip. |
| **[Bilibili](docs/reference.md#bilibili-video-downloads)** | Public `BV`/`av` video pages and a selected part of a multi-part video; DASH video/audio selection and merging. | Anonymous access currently offers up to 480p. Sign-in qualities, paid/region-locked/DRM videos, live pages, and `b23.tv` short links are unsupported. |
| **[Bilibili Bangumi](docs/reference.md#bilibili-video-downloads)** | Accessible episode links; a season link selects its first main episode. | No built-in support for members-only previews, region-locked episodes or DRM. This does not download an entire season at once. |
| **[Twitch](docs/reference.md#twitch-video-downloads)** | Public past broadcasts, highlights, and uploads, with available HLS qualities. | No live channels, clips, subscriber-only videos, or sign-in support. |
| **[Dailymotion](docs/reference.md#video-links-in-the-browser)** | Start playback, then use the browser extension’s **Download video** button. Public metadata lookup falls back to captured playlists, with quality preview before downloading. | Public playable videos only. Ads can delay detection; let the main video start and retry. Update both the extension and desktop app. |
| **[HLS](docs/reference.md#hls-video-downloads)** | Supported finished, unencrypted `.m3u8` streams, with quality/audio selection and supported track merging. | No live recording, encrypted streams, or DRM. Container and playlist limits apply. |
| **[DASH](docs/reference.md#dash-video-downloads)** | Static, single-period, unencrypted MP4 video/audio in supported `.mpd` manifests, merged without re-encoding. | No dynamic/live or encrypted streams, multiple periods, WebM representations, or subtitles. |
| **[Custom sites](docs/automation.md#site-readers)** | Add a Lua site reader that resolves a page into supported direct files or streams. | Public-address fetching with no inherited browser-login cookies. Reader results use the engine's supported formats; custom byte processing uses [Lua providers](docs/lua-providers.md). |

Available qualities depend on each site's response. Website changes, region
restrictions, and access challenges can make an otherwise supported link fail.
Unsupported responses report an error rather than silently saving the video page
as a media file. These are capabilities of the shipped readers, not additional
[license conditions](#license). Developers can extend the app and its Lua providers.

## Torrent downloads

> **Use torrents at your own risk.** Downloaded files may contain malware, and peers
> can see your IP address. Enabling uploads or seeding shares file data with other
> peers. Antivirus scans cannot guarantee that a file is safe. Torrent support is
> optional; uploading, seeding after completion, incoming connections and UPnP are off by default for new profiles.

- **Formats:** v1, v2 and hybrid `.torrent` files, plus `btih` and full SHA-256 `btmh` magnets.
  V2 pieces use authenticated SHA-256 Merkle trees; hybrid files work with v1 peers too.
- **Open** a torrent file with **Tasks → Open torrent file…**, from your file manager or by dropping
  it on the window, or paste a magnet link into **Add download**. Connected browser extensions send
  clicked magnet links and captured torrent files for review; Windows also offers copied magnets.
- **Off until you turn it on.** The app asks first, then you choose the files to download. The usual
  queue, **Stop** and **Stop all** controls apply. Verified pieces are kept, and existing files are
  never overwritten.
- **Verify saved files** in a completed torrent's window checks your selected files against cached
  torrent metadata. It works offline and reports missing files, damaged pieces and pieces shared
  with skipped files.
- **Sharing** settings live in **Preferences → Torrents**: uploads, upload limits and DHT. Uploading,
  sharing after completion, incoming connections and UPnP start off. Saved choices are preserved
  when upgrading; data quotas count any enabled uploads. Enabling incoming connections or UPnP
  asks for confirmation, then requires Save. Optional UPnP router setup is available on Windows
  and Linux when incoming connections are on.
- **Peer encryption:** choose Off, Prefer encryption (allows plaintext fallback), or Require
  encryption (refuses plaintext). MSE/PE is a legacy compatibility protocol; it does not hide
  your IP address or authenticate peers.
- **uTP:** allow reliable UDP connections when TCP fails. Incoming connections need their
  separate opt-in. This implementation uses CUBIC, not LEDBAT; UPnP maps TCP only.
- **Web seeds:** download verified pieces from HTTP/HTTPS sources in a `.torrent` file and
  keep those sources for restart recovery. Raw magnet `ws=` parameters are not imported.
- **Limits:** torrents pause while a proxy is enabled, because the app's proxy does not carry
  torrent traffic. Adding torrents through the CLI, scripts or MCP is not supported.

New in **3.19.0**: v2 and hybrid support with file selection, verified recovery and the same
transfer controls. A `btih`-only magnet uses v1; a magnet containing `btmh` requires v2
verification. Peer hash requests have bounded memory, disk work and concurrency.
Hash checks establish file integrity, not safety or privacy.

Added in **3.18.0**: the Peers list shows actual TCP/uTP and encryption status. Optional
**VPN/interface binding** keeps torrent peers, trackers, DHT, web seeds and DNS on one
selected interface address, and stops transfers if it disappears. Configure the address
and DNS server in Preferences → Torrents. [Setup and limitations](docs/user-guide.md#download-torrents).

**Preferences → Torrents → Peer blocking** lets you block individual IPs, networks, IP ranges, or countries while downloading and seeding. Import a local IP blocklist CSV or choose a DB-IP country CSV and enter the country codes to block. Saving disconnects matching peers. [CSV formats and examples](docs/user-guide.md#block-torrent-peers).

Peer encryption, uTP and web seeds were added in **3.17.0**. Each starts off; enable them in
**Preferences → Torrents → Transfers**. See the [engine notes](torrent/README.md#optional-transports)
for transport policies and limits.

The [torrent guide](docs/user-guide.md#download-torrents) covers Windows registration, sharing,
antivirus scans and moving completed torrents; macOS and Linux file associations are in the
[native-platform guide](docs/cross-platform.md).

## Install

### Windows

[Get Download Engine from the Microsoft Store](https://apps.microsoft.com/detail/9p3gsk866m2p?mode=full).
Choose **View in Store** to open the Microsoft Store app, which also manages updates.

### macOS with Homebrew

On Apple Silicon and Intel Macs, run this command in Terminal to install Download Engine
from [our Homebrew tap](https://github.com/JasXTD/homebrew-tap).

```sh
brew install --cask jasxtd/tap/download-engine
```

Homebrew installs the same Mac preview available on GitHub. The 3.23.0 previews use
ad-hoc signatures and lack Apple notarization, so macOS may block the first launch.
[See how to open the app](docs/cross-platform.md#macos).

### Direct downloads

For the Windows installer, portable ZIP, macOS previews or Linux archive, choose a package
from [GitHub Releases](https://github.com/JasXTD/Download-Engine/releases).

| Package | How to use it |
| --- | --- |
| `DownloadEngine-<version>-UnsignedSetup.exe` | Install for your Windows account; no administrator access needed. |
| `DownloadEngine-<version>-Unsigned-windows-x64.zip` | Extract the entire archive into a writable folder and run `de.exe`. Keep its supporting files together. |
| `DownloadEngine-<version>-macos-arm64-preview.zip` | Apple Silicon preview. Extract the ZIP and move `Download Engine.app` to its permanent location. |
| `DownloadEngine-<version>-macos-x64-preview.zip` | Intel Mac preview. Extract the ZIP and move `Download Engine.app` to its permanent location. |
| `DownloadEngine-<version>-linux-x64.tar.gz` | Linux x64: extract into a permanent folder and run `./de`. Requires glibc 2.36+, OpenSSL 3, desktop libraries and a portal backend. |

- **The 3.23.0 Windows installer and portable ZIP on GitHub are unsigned.**
  Windows may warn about an unknown publisher. For a release advertised as
  Authenticode-signed, check the publisher shown by Windows.
- For Linux, see the [runtime and keyring requirements](docs/cross-platform.md#linux).
- Check each GitHub download against its entry in the release's
  `SHA256SUMS-<version>` file before opening it. [Verify a download](docs/github-release.md#verify-a-download).
- Every desktop package includes native **FFmpeg** and **LAME**, with matching source and license notices.
  There is no Android package.

### Upgrade an existing copy

If you installed with Homebrew, quit Download Engine and run
`brew update` followed by `brew upgrade --cask jasxtd/tap/download-engine`.

Before upgrading a copy from GitHub, close Download Engine through **Tasks → Exit** and
stop any CLI MCP server you started separately. Use the installer to upgrade an installed
copy, or update the same portable folder while preserving its `data` and downloads.
Keep the desktop app and browser extension updated. Store releases can arrive separately.
The matching release ZIPs include the newest extension features.
Some upgrades change the profile in a way that older versions refuse, so back up the profile before
going back to an older version. Versions 3.0 and 3.6 need extra steps; see the
[upgrade notes by version](docs/reference.md#upgrade-notes-by-version).

By default, desktop packages from GitHub check for updates at launch. Turn off launch checks in
**Preferences → Startup & tray** on Windows or **Preferences → Updates** on macOS and Linux.
To check manually, choose **Help → Check for updates**. When a newer version is available,
**Open release page** opens the official release in your browser so you can download and install it.

## Quick start

1. Open Download Engine (`de.exe` on Windows, the `.app` on macOS, or `./de` on Linux) and select **Add URL**.
2. Paste a direct file link, choose a queue and destination, then select
   **Start download**. For a supported video page, review the quality choices first.
3. Watch progress in the download list; double-click an entry for its status window.
4. Use **Tasks → Add batch** for multiple file links, or create a queue for a
   group you want to schedule together.

Open **Preferences** to change the appearance, language, folders and connections, and press **F1**
for the offline guide.

## Browser integration

Install the desktop app first. The extension sends downloads to it.

- **Chrome and Brave** (Chromium 128 or newer) use the [Chrome Web Store extension](https://chromewebstore.google.com/detail/download-engine-integrati/dedbmjfdofigmfigagjnjileiepfhnio).
- **Edge** (128 or newer) can use [Microsoft Edge Add-ons](https://microsoftedge.microsoft.com/addons/detail/iajnaapofneomiabnmikpkafbikdbpil) or the Chrome Web Store extension.
- **Firefox** (142 or newer) uses [Firefox Add-ons](https://addons.mozilla.org/en-US/firefox/addon/download-engine-extension/).

**Microsoft Store edition** — In Download Engine, choose **Tools → Browser setup → Copy pairing code**.
In the extension, open **Manage connection → Use the Microsoft Store app**, paste the code
and select **Pair browser**.

**GitHub downloads** — Open **Tools → Browser setup** in the desktop app and choose your browser.
Firefox's extension ID is prefilled. For Chromium browsers, the app fills in the ID when it
finds one match. If several copies appear, choose the one you use.

Select **Connect browser**. If another copy of Download Engine is registered,
choose **Switch to this copy** and confirm the change. The extension popup shows
your connection status at the top. To check it again, open **Manage connection**
and select **Check connection**. Your browser updates extensions installed from its add-on store.

The popup and **Page Links** now use the blue Download Engine icon. On Windows,
hovering over the tray icon shows **Download Engine**.

**Manual installation** is useful when a browser add-on listing is behind the desktop
release. Use the bundled extension or the matching ZIP from GitHub. In
[Chromium browsers](docs/reference.md#chrome-edge-and-brave), enable **Developer mode**,
choose **Load unpacked** and select the folder shown by **Open extension folder**.
Choose **Refresh status** in the app. If detection fails, paste the ID from your browser’s
extensions page. [Firefox](docs/reference.md#firefox) removes a temporarily loaded
unsigned extension when it restarts.

**Capture file downloads** and **Detect media while browsing** are on by default once the
extension's permissions are accepted, and either can be turned off. Detecting a video never starts a
download by itself. Copying your browser login for a download is a separate, optional review; see
[browser-login behavior](docs/reference.md#downloads-using-your-browser-login) and the
[security policy](SECURITY.md#browser-permissions-and-native-messaging).

## Automation and AI clients

| Interface | Use it for |
| --- | --- |
| **Routing rules** | Send new files to a queue by site or file type, set a speed limit, or start another queue after completion. |
| **Lua scripting** | Inspect queues, perform supported app actions and react to download events with the built-in Lua runtime. |
| **PowerShell scripting** | Run trusted automation under your own account, with normal file and program access. macOS/Linux require an existing PowerShell 7 installation. |
| **Lua site readers** | Add support for more file and video pages, with restricted page-fetching permissions. |
| **Lua download providers** | Resolve files or media segments, process bytes, and mux video, audio and subtitles while the core owns transfers, recovery and verification. [Provider API](docs/lua-providers.md) · [Media API](docs/lua-media-providers.md) |
| **Extensions** | Install site support and automation as one reviewed package, from a file or the app's `plugins` folder. Includes five reviewed starter examples. Publishers are not verified. [Guide](docs/extensions.md) |
| **`de-cli`** | Inspect and manage downloads from a terminal or script, with structured JSON results. [CLI reference](docs/automation.md#cli-examples) |
| **Local MCP** | Let a compatible AI client on this computer inspect or control the app. [Setup](docs/mcp.md) · [AI usage guide](docs/mcp-ai-guide.md) |

Rules, scripts and extensions live on the **Extensions** page. The desktop MCP server starts
turned off, with **View only** access. For a read-only terminal server, use
`de-cli mcp --read-only`; plain `de-cli mcp` allows changes. Keep its access token private.

### Bundled account plugins

**All Debrid**, **Real Debrid** and **Premiumize.me** are separate Lua plugins included
in every desktop package. Open **Extensions → Installed → From plugins folder**, review
and install the plugin you want. These three plugins are enabled by default after
installation; their actions run only when you start them. Existing disabled choices stay off.

In the plugin's **Overview**, connect All Debrid or Real Debrid with a browser approval
code. For Premiumize.me, save your API key in its protected **Settings**. Paste a supported
file-host URL, choose **Generate links**, then **Review generated links** to select files.
Service accounts, subscriptions, host support and traffic limits still apply.

See the [account-plugin guide](docs/debrid-plugins.md) and the
[Lua source on GitHub](https://github.com/JasXTD/Download-Engine/tree/main/assets/plugins).
Account flows have automated fixture coverage; live paid-account compatibility remains
unverified. These are app plugins, separate from the browser extensions.

### Lua extensions and media providers

Build custom site readers and download providers in Lua, package them as extensions,
and install them without recompiling the app. Packages in the app's `plugins` folder
appear for permission review; they do not install or run automatically.

The **3.15.0 [provider APIs](docs/lua-provider-core.md)** support binary HTTP requests,
authenticated sessions, protected credentials and key handoff, cryptographic helpers,
segmented downloads, streaming byte processing, multiple tracks and ASS subtitles.
Lua supplies site authentication, discovery, manifest parsing and license-message logic.
The core handles transfers, verification, pause/resume, recovery and FFmpeg muxing.

Developers can use these building blocks to create custom encrypted-media workflows
in Lua, including integrations aimed at services such as **Crunchyroll**. Each
integration still needs its own site-specific code and compatibility testing.

> **Use custom site integrations at your own risk.** Review their code and requested
> permissions before supplying credentials. Compatibility and continued operation
> are not guaranteed, especially when a service changes.

The bundled [episode demo](examples/offline-episode/README.md) uses generated media
and follows the crunchyroll-downloader workflow. The separate
[offline CENC lab](examples/offline-cenc/README.md) adds Lua processing for a defined
AVC/AAC sample-encryption subset and a synthetic license exchange. Its Windows checks
cover malformed inputs, pause/resume, crash recovery and Stop all, using the existing
core. **Neither example implements Crunchyroll authentication or the Widevine license
protocol.** Live-service compatibility and other encryption formats remain unverified.

## Data and security

| Profile | Location |
| --- | --- |
| Windows, installed | `%LOCALAPPDATA%\Download Engine` |
| Windows, portable | The copy's own `data` folder |
| macOS | `~/Library/Application Support/Download Engine` |
| Linux | `$XDG_DATA_HOME/Download Engine` or `~/.local/share/Download Engine` |

`DOWNLOAD_ENGINE_HOME` selects a separate profile. The queue database is **not encrypted** and can
contain signed URLs and local file paths. Supported credentials and browser-login snapshots use
Windows credential protection, macOS Keychain or a Linux Secret Service keyring; other programs
running as your account are outside that protection. Review scripts and extensions before running
them, keep MCP local, and treat downloaded files and offline websites as untrusted content.

See [SECURITY.md](SECURITY.md) for private vulnerability reporting and the limits of these
controls, and [PRIVACY.md](PRIVACY.md) for data handling.

## Guides

| Topic | Documentation |
| --- | --- |
| Everyday use, recovery, and troubleshooting | [User guide](docs/user-guide.md) |
| macOS/Linux installation, profiles and platform limits | [Native-platform guide](docs/cross-platform.md) |
| Supported sites, streams, and protocol limits | [Detailed reference](docs/reference.md#youtube-video-downloads) |
| CLI, rules, and custom scripts | [Automation](docs/automation.md) · [Lua walkthrough](docs/user-guide.md#lua-scripting) |
| Custom download providers and offline samples | [Provider API](docs/lua-providers.md) · [Offline lab](docs/lua-provider-lab.md) |
| Segmented media, cryptography and sample processing | [Media API](docs/lua-media-providers.md) · [Core APIs](docs/lua-provider-core.md) · [Offline CENC lab](examples/offline-cenc/README.md) |
| Install or build extensions | [Extensions](docs/extensions.md) |
| Connect an AI client | [MCP setup](docs/mcp.md) · [AI usage guide](docs/mcp-ai-guide.md) |
| Language settings | [Languages](docs/localization.md) |
| Detailed behavior, limits, and development checks | [Reference](docs/reference.md) |
| Report a vulnerability and understand security boundaries | [Security policy](SECURITY.md) |
| Data handling, retention and deletion controls | [Privacy policy](PRIVACY.md) |
| Release history | [Changelog](CHANGELOG.md) |
| Version, build, and package a release | [Release workflow](docs/releases.md) · [GitHub release guide](docs/github-release.md) |
| Prepare extensions for browser stores | [Browser release guide](docs/browser-release.md) |

## Build from source

On Windows, install Rust stable with the MSVC target, the Visual Studio C++ build tools and the
Windows SDK (including `rc.exe`), then run:

```powershell
cargo build --release --locked --bins
```

This builds `de.exe`, `de-cli.exe`, `de-host.exe` and `de-torrent.exe` in `target/release`.
Keep them together. Video merging and audio conversion use the pinned FFmpeg helper. MP3
output also uses LAME. Copy any missing `tools/ffmpeg/ffmpeg.exe` and `tools/ffmpeg/lame.exe`
from the matching portable release, or rebuild them from source.
[Media helper build instructions](tools/ffmpeg/source/README.md)

Node.js runs the JavaScript tests and packaging tools. Inno Setup builds the Windows installer.

- macOS and Linux: [native build instructions](docs/cross-platform.md#build-and-validate)
- Tests and checks: [build and verification details](docs/reference.md#build-and-verify)
- Packaging: [release workflow](docs/releases.md) · [GitHub release guide](docs/github-release.md)

## Help and contributions

For a connection problem, expired link or stalled queue, start with the
[troubleshooting guide](docs/user-guide.md#troubleshooting). When reporting an ordinary bug,
include the app and extension versions, OS and browser versions, steps to reproduce and redacted
diagnostics. Use synthetic or public examples instead of private download URLs, cookies, tokens or
your profile database.

Report suspected vulnerabilities through the [private reporting process](SECURITY.md#report-a-vulnerability),
not a public issue. For source changes, follow the [release workflow](docs/releases.md) and run the
checks relevant to the behavior you change.

## License

Download Engine's original code is [MIT licensed](LICENSE). You may use, modify, fork,
redistribute and sell it, retaining the copyright and permission notice as the license
requires. Feature limitations and runtime permission controls describe the current
implementation; they add no conditions to the MIT license.

Bundled components retain their own licenses; see [third-party notices](THIRD-PARTY-NOTICES.md),
including FFmpeg's license and corresponding source materials. The software license
does not grant rights to third-party content or override applicable law.
