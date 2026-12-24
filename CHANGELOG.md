# Changelog

Release notes are available offline in Help → Changelog. Newest releases appear first.

## 3.23.1 — 2026-12-24

### Resuming downloads

When a temporary download address expires, Download Engine can follow the original link again. It checks the data already on disk against the server before resuming at a new address. Firefox now checks that the desktop app is ready before pausing a download.

### Safer files

The video window shows the source site. Files the browser identifies as videos keep an audio or video extension. On Windows, Open with… now respects your scan-before-opening setting. MCP clients can save files only in your download folder, configured category folders or their subfolders.

### Queue and torrent fixes

An unreadable download record no longer prevents the app from opening. The scheduler takes fewer database locks while idle. If you select another file just as a torrent finishes, the app checks that file before marking the torrent complete.

## 3.23.0 — 2026-12-12

### Redesigned video preview

Pasted links and videos found by the browser now open in the same Download video window. If the browser finds just one stream, you go straight to the quality picker.

The resolution buttons show file sizes when available, with estimates like ~96 MB. A checkmark highlights your choice. Open Advanced to compare encodings.

Choose the audio track, file name, folder and queue in the same window. Download Engine remembers the resolution you choose when you queue a video.

In narrow windows, the fields stack vertically. Cancel and Add to queue stay visible as you scroll. The footer tells you if the queue is paused. If a pasted link fails to load, choose Try again or Change link without closing the window.

HLS playlists can contain up to 8 MiB of text each.

On YouTube Shorts the blue button waits two seconds for the clip to load. The app retries redirects to the same Short and can try a second anonymous player for eligible public videos marked as made for kids.

### TikTok in the browser

If a public post lookup fails, the extension can match the MP4 to the clip you clicked. “Use my browser session for this download” starts checked for matched TikTok files. Keep the tab open until the transfer finishes. Cookies stay in the browser. To start with this option unchecked, turn off “Use browser session for TikTok” in Preferences → Browser & AI.

### Browser setup and queues

The extension popup and Page Links now use the blue Download Engine icon. The popup shows connection status at the top and groups setup options under Manage connection. On Windows, hovering over the tray icon now shows just the app name.

Browser setup detects installed extensions and lets you switch to another copy of Download Engine with confirmation. Paused and queued video transfers keep their browser connection while the tab stays open. Recovery checks restrict unexpected redirects and protect local network destinations.

## 3.22.1 — 2026-12-04

### Torrent peer blocking

- Block IP addresses, networks, ranges, and countries under **Preferences → Torrents → Peer blocking**. Import a local IP blocklist CSV or use an offline country CSV. Saving applies to both downloads and seeding and disconnects matching peers.

### Resuming downloads

- After a pause or crash, HTTP downloads check that saved bytes match before appending more data. HLS and DASH downloads recheck saved segments, and torrents recheck saved pieces before counting them as complete.
- HTTP and streaming downloads can finish offline when all the required data is already saved and verified.
- FTP now pauses when verifying a partial file uses the remaining data quota, even if the server sends new bytes in the same packet.

### Browser downloads and conversion

- On affected video posts, **Download video** retries the selected post link once if the app cannot read the post and the file picker would offer a generic `video.mp4`.
- On macOS and Linux, long video titles containing periods keep their opening words and the selected file extension.
- Click **Convert** in the **Download complete** window to open the MP3 or WAV converter with the saved audio or video file already selected.

## 3.22.0 — 2026-11-26

### Convert local audio and video to MP3 or WAV

- Open **Converter** on the toolbar or choose **Tools → Converter**. Select one or more local files to save the first audio track from each. Supported inputs include MP4, MKV, WebM, M4A, Ogg, FLAC and WAV.
- Choose MP3 at 128, 192, 256 or 320 kbps, or uncompressed 16-bit PCM WAV. Both formats produce 44.1 kHz stereo. FFmpeg and the LAME MP3 encoder are bundled on Windows, macOS and Linux, so conversion works offline.
- Save beside the originals or choose an output folder for the batch. Review each result, retry failed files, or cancel and keep the files already converted. Existing files are preserved.

### Downloads and browser integration

- FTP transfers with an unknown size can finish exactly at the data quota. HLS and DASH transfers keep verified segments and pause when a segment cannot fit the quota or repeated attempts make no progress.
- Browser link selection recovers pending handoffs, frees abandoned picker tabs and preserves playable streams found alongside ordinary file links. Concurrent captures and distinct magnet links keep their own requests.
- Release torrent file handles when removing a download. Verify file ownership when moving, publishing or cleaning up files, and include the Vorbis decoder fix in the bundled FFmpeg.

## 3.21.0 — 2026-11-20

### Verify saved files offline

- Check several completed downloads in a queue against a SHA-256 checksum file. Open **Tasks → Verify checksum file…** or drop the file onto the window. Versioned release manifests such as `SHA256SUMS-3.21.0` work too. Review the filename matches before verifying your selection.
- Open a completed torrent and choose **Verify saved files** to check the selected files against cached torrent metadata. The check works offline and reports missing files, damaged pieces and pieces shared with skipped files. The engine also rechecks file and folder identities before publishing or recording verified results.
- Partial torrent seed checks respect the selected files when deciding whether an existing file can supply a piece.

### Recover downloads after disk space runs low

- Downloads waiting for disk space release their queue slots. Restarting with a replacement link checks the space needed for the new file. A complete, cached single-response HTTP download can finish saving after space becomes available, even at the transfer quota.

### Desktop updates

- **Open release page** opens the default browser on classic Windows, macOS and Linux and reports launch failures.
- Add MSIX packaging with separate browser registration for packaged Windows installations. GitHub continues to offer the Windows installer and portable ZIP.

## 3.20.1 — 2026-11-14

### Browser downloads and desktop fixes

- Improve compatibility with more streaming and download sites. Reviewed HLS/DASH downloads can retry through the actual browser tab when a desktop request receives HTTP 403. Keep the reviewed page open; the fallback uses normal browser certificate/CORS checks, omits credentials, rejects redirects and limits requests to reviewed media origins. Explicit Direct/Custom proxy modes and strict public-only jobs do not use this path.
- Preserve browser identity through quality selection and download recovery. Firefox requests optional Technical and interaction data consent for this identity; ordinary discovery remains available without it. Fix detected-media popup handoffs so they retain the reviewed tab connection.
- Split large browser stream reads into bounded native-message chunks instead of failing with an unexpected end-of-file error. Pause/resume reuses verified segments. Show useful connection and fetch-failure diagnostics without recording media URLs, cookies, headers or session tokens.
- Close the crash-report dialog after a successful export. Cancellation and export errors keep it open, and a late completion cannot close another dialog.
- Keep the download list in place when opening a folder and preserve earlier messages. Folder-opening errors remain visible.
- Update the approved SQLite dependency to rusqlite 0.41.1 and libsqlite3-sys 0.39.1, including matching source/license notices. Exclude locally exported crash reports from Git.
- Update the guide and privacy/security documentation. Quality previews inspect metadata rather than playing or automatically opening downloaded files.

## 3.20.0 — 2026-11-10

### Optional account plugins

- Bundle three separate Lua application plugins: **All Debrid**, **Real Debrid** and **Premiumize.me**. Review and install each one from Extensions → Installed → From plugins folder. These plugins are enabled by default after installation; actions still require a click and existing disabled choices are preserved.
- Connect All Debrid or Real Debrid using a browser approval code. Premiumize.me uses the API key saved in its protected plugin setting. Generate host-file links, review the results and choose which files to add; service accounts, supported hosts and traffic limits still apply.
- Add explicit plugin action buttons, progress logs, Stop and local Disconnect. Keep account credentials protected, bind API sessions to their origin, and reject token writes from canceled or stale actions. Real Debrid refreshes expired tokens; All Debrid handles delayed files.
- Preserve a one-connection transfer limit for generated links through queueing and profile reload. Installing an account-action plugin upgrades the profile so older builds cannot discard its new permissions or transfer limits.
- Require HTTPS for generated links in all three account plugins, preventing private download URLs and file contents from being sent over cleartext HTTP. Bundle plugin version 1.0.1 so development installations can review the security update.
- Add the account-plugin guide and offline API fixtures, protected-store and worker cancellation checks. Live paid-account host compatibility is not claimed by the offline tests.
- Report bugs on [GitHub Issues](https://github.com/JasXTD/Download-Engine/issues), rather than Reddit. Never include API keys, tokens or private generated links.

## 3.19.1 — 2026-11-10

### Linux Wayland package refresh — 2026-11-10

- Rebuild the Linux x64 package with native Wayland parent-window support enabled in the file-dialog library. The version remains 3.19.1; Windows, macOS and browser-extension release packages are unchanged.
- Verified nine native GTK portal scenarios through Linux accessibility: file/folder selection, filtering, Unicode paths, save, cancel, accepting/rejecting overwrite and extension-collision protection. Testing used an isolated WSLg session; dialog placement above its parent still needs a compositor with `xdg-foreign` support.
- Download the refreshed Linux archive manually: an existing 3.19.1 installation will not offer another update with the same version number. The matching source archive and release checksums are refreshed alongside it.
- Please report bugs on [GitHub Issues](https://github.com/JasXTD/Download-Engine/issues), rather than Reddit, so reports and fixes can be tracked. Include your operating system, app version, steps to reproduce and any relevant error message.

### Dailymotion detection and video preview fixes

- Restore the Download video button beside Dailymotion's embedded player in Chrome, Edge and Firefox. Request public video metadata when scanning, with browser-captured streams as a fallback.
- Keep captured playlists available through the ad-to-video transition. Group only recognized entry points for the same video, exclude initialization fragments and short previews, and refresh expired captured URLs without hiding other choices.
- Try retained same-video alternatives when a desktop request receives HTTP 401/403 or a successful response that is not a playlist. Preserve cancellation, network restrictions and errors inside an actual playlist; inspection never adds a duplicate download.
- Keep automatic extension updates compatible with older desktops: unsupported grouped alternatives become separate selectable playlists until the desktop is upgraded.
- Identify HLS and DASH from playlist contents instead of assuming XML error responses are DASH manifests. Show clearer errors without guessing that login is required.
- Add bounded extension diagnostics and desktop lookup-attempt logs without recording signed URLs, cookies, headers or response bodies. Update the privacy policy and browser guide.
- Verified with isolated download, pause/resume, cancellation and UI regression tests. Dailymotion playback and downloading were also confirmed by the user in Chrome, Edge and Firefox.

## 3.19.0 — 2026-11-08

### BitTorrent v2 and hybrid support

- Open v2 and hybrid .torrent files and full SHA-256 btmh magnets through the existing Add download, browser, file association, drag-and-drop and clipboard workflows. Existing v1 torrents keep working.
- Verify v2 data using BEP 52 SHA-256 Merkle trees and authenticate magnet piece layers against file roots. Hybrid files validate both SHA-1 and SHA-256 and can transfer with v1-only peers. A btih-only magnet deliberately stays in v1 mode; including btmh requires v2 verification.
- Preserve file selection, short final blocks, virtual padding, pause/resume, crash recovery and Stop all. Optional encrypted TCP/uTP and web seeds use the same verified-piece checks. Uploading and incoming-connection defaults are unchanged.
- Keep full v2 identities in saved state, detect known v1/v2 aliases before adding duplicate downloads, and remove both identities' cached state when forgetting a hybrid torrent. Profiles storing v2/hybrid magnets require this version or newer.
- Reject malformed or conflicting metadata, unsafe/colliding paths, missing or altered piece layers and mismatched hash proofs. Bound hash messages, metadata memory and proof workers; cancel and join proof work during Stop. Keep pending peer connections bounded through hybrid handshake fallbacks.
- Limit each peer hash proof to 8 MiB of payload reads and share a 16 MiB/second work budget across the process. Reject excessive proofs before reading files, while keeping authenticated piece-layer exchange available.
- Update the uTP buffer dependency to ringbuf 0.5.2, including its source and license records.
- Verified with generated harmless files in an isolated Docker lab using Debian libtorrent 2.0.8 and the previous v1 engine. No public swarms, tracker accounts, firewall changes or new Windows software were used.

## 3.18.1 — 2026-11-08

### Torrent upload defaults and network confirmations

- New profiles and Reset defaults now leave torrent uploading off. Saved upload choices from existing profiles are preserved. Enabling torrents or incoming connections does not enable uploads.
- Enabling incoming connections or UPnP now asks for confirmation and explains the network exposure. Confirming changes only the Preferences draft; Save is still required. Cancel, the header close button, Escape and clicking outside the warning keep the option off and preserve other draft edits.
- UPnP still requires incoming connections, stays unavailable with interface binding, and turns off when incoming connections are disabled. No Windows Firewall rules are changed.
- Updated the torrent consent message, guide, website source and translations for all 19 interface languages. Existing users who want uploads off can disable Upload while downloading in Preferences → Torrents and Save.

## 3.18.0 — 2026-11-08

### Torrent connection visibility and interface binding

- The Peers list now reports each connection's actual TCP/uTP transport and whether MSE encryption was negotiated. Plaintext fallback is shown as plaintext; older helpers report unknown instead of guessing from preferences.
- Added optional VPN/network interface binding in Preferences → Torrents. Choose an existing interface address and a numeric DNS server of the same IP version. Peer TCP/uTP, incoming sockets, trackers, DHT, web seeds and DNS all use that address and interface.
- A missing interface/address blocks startup. Losing it stops the torrent helper after joining transfers and saving verified progress. Retrying after reconnecting resumes those files; traffic never falls back to system routing while bound.
- Router port mapping is disabled while bound. Ordinary file/video downloads retain their existing network settings. Interface binding selects an existing connection; it does not install a VPN or provide encryption itself.
- Protect profiles that have enabled binding against older app versions that would ignore the setting. Such profiles require 3.18.0 or newer, even after resetting the preference.

## 3.17.0 — 2026-11-08

### Peer encryption, uTP and web seeds

- Added three optional transports in Preferences → Torrents → Transfers. All start off, including for existing profiles; proxy and private-address restrictions apply to every transport.
- Peer encryption offers Off, Prefer encryption (allows a fresh plaintext fallback) and Require encryption (refuses plaintext), using the MSE/PE compatibility protocol. Encryption does not hide your IP address or authenticate peers.
- Allow uTP connections tries reliable UDP when TCP fails. Incoming uTP requires incoming connections to be enabled separately. uTP uses CUBIC congestion control rather than LEDBAT; automatic UPnP forwarding remains TCP-only.
- Use web seeds downloads from HTTP/HTTPS sources embedded in torrent files, verifies every piece and retains sources for restart recovery. Redirects, incorrect ranges and private addresses are rejected. Raw magnet `ws=` parameters are not imported.

### Reliability and transport hardening

- Reviewed and patched the vendored uTP source: bounded packet queues, validated connection IDs, corrected extension serialization, capped connections and joined socket tasks on shutdown.
- Fixed uTP Pause/Stop teardown to notify peers with a current sequence/ACK reset without flushing pending uploads, allowing encrypted peers to reconnect and resume reliably.
- Discard corrupt web seeds for the current run and back off transient failures; progress counts verified pieces only.
- Wait for pending peer disk writes when pausing or stopping, preventing writes from outliving a cancelled connection.
- Prevent duplicate peer blocks from writing over a piece while its completed data is being verified.

## 3.16.1 — 2026-11-08

### Settings and control fixes

- Extension settings now save empty text correctly and commit a form as one transaction, so invalid fields or storage errors cannot leave only part of a save applied. Unsaved settings and validation errors survive switching between extensions.
- Kept the extension settings Save button visible in small windows, with the fields scrolling separately and an unsaved-changes indicator.
- Made Stop selected available for active seeding torrents in Tasks and multiple-selection menus, matching the toolbar. Saved speed limits no longer revert on screen when an older background refresh finishes.
- Avoided repeated unchanged progress saves and catch-up writes after slow disk commits in parallel file and video downloads, reducing database contention with Pause, Resume and Stop all.
- Renamed the crash-report action to “Export report”, corrected protected-setting descriptions for every operating system, and fixed the README path to update preferences.

## 3.16.0 — 2026-11-07

### Lua starter extensions and permission controls

- Added five bundled Lua starter extensions: Internet Archive public item files, Wikimedia Commons originals, GitHub release assets, sorting completed files by type, and queue completion notifications with an optional next queue. Find them in Extensions → Examples, review their permissions and install the ones you want. Nothing runs merely because it is bundled.
- Added goal cards to the empty Extensions page, clearer installation reviews, per-job permission details and controls to grant or revoke file access after installation. A new author guide walks through creating a first extension using the current Lua APIs.
- Installation refuses stale reviews when a package or installed copy has changed. Reserved example IDs require the exact bundled files during both discovery and installation, and metadata rejects control characters that could disguise what is being reviewed. Packages continue to be discovered from the application's plugins folder.
- Filled missing crash-report and other UI translations, improved translation source discovery and made Romansh wording consistent. Restored missing historical release notes, and included linked guides and images in macOS and Linux packages so their offline documentation works.

## 3.15.0 — 2026-11-06

### Lua provider core and ASS subtitles

- Added HEAD, PUT, PATCH, DELETE and OPTIONS to Lua HTTP requests, with bounded binary bodies and the existing network permissions. Providers can explicitly hand exact-origin sessions to media segment downloads; credentials remain encrypted outside the resolver and are never saved in plans or sent to offline processors.
- Media plans accept unknown segment sizes and up to 16,384 segments / 4 MiB. New `lua_stream` processing reads and writes bounded chunks through temporary handles, supporting inputs up to 256 MiB and outputs up to 512 MiB per segment. Verified checkpoints retain measured sizes and support Pause, Resume, Stop and recovery.
- Added OS-protected binary/RSA credential imports, random bytes, SHA-1/SHA-256 digests, HMAC, RSA-PSS/PKCS1 signing, RSA-OAEP decryption and AES block decryption. Site authentication, license-message formats and container parsers stay in Lua.
- Added ASS subtitle tracks. MKV preserves styles and inline overrides; MP4 converts them to text subtitles. Updated the author guide and offline fixtures; no live service or account is used for validation.
- Profiles using new credential types or media features require writer version 9. Existing fixed-size and whole-segment checkpoint formats remain compatible.
- Added an offline CENC author lab using the existing core: Lua parses a defined AVC/AAC sample-encryption subset, opens a synthetic signed license exchange, hands off keys, and muxes clear tracks with ASS subtitles. Its isolated checks cover malformed inputs and interrupted processing; it is not a live-service integration or a complete CENC implementation.

### Torrent sharing and discovery

- Sharing a finished torrent now stops on its own at share ratio 2.0 (uploaded twice the size of the chosen files) or after one week of sharing, whichever comes first. Both limits are on by default, also for existing profiles; torrents shared before this version start counting from zero. Change or turn off either limit in Preferences → Torrents under Seed completed torrents. Uploads while downloading count toward the ratio, and the totals are kept across restarts.
- The status window shows the ratio and the time shared. A torrent stopped by a limit keeps its files; its menu says which limit stopped it and offers Share again, which shares it until you stop it.
- A magnet link with no usable tracker and no saved file list is no longer simply refused. Add download explains that a DHT search shows other computers which torrent you want and your IP address, and searches only after you click Search the DHT. The app doesn't announce your computer as a peer until the file list, checked against the magnet link, shows a public torrent. A private torrent found this way stops the search, and a search with no file list gives up after 10 minutes. Nothing searches while Find peers without a tracker (DHT) is off, and links from browsers, the clipboard or Explorer never search on their own.
- Added Set up my router (UPnP) under Allow incoming connections. Both are off by default; router setup works only while incoming connections are on and turns off with them. It talks only to the private default gateway and asks for one port-forwarding rule to this computer with a one-hour lease, renewed while torrents run. It removes only its own rule, never replaces another device's rule and changes nothing on routers that only accept permanent rules. Router setup works on Windows and Linux; macOS reports it as unavailable.
- Peers and DHT nodes reported by trackers, the DHT or other peers are no longer contacted on service ports: every port below 1024 and well-known non-torrent ports such as SIP 5060. A poisoned peer list can't turn the app against someone else's server. Tracker addresses and incoming connections are unaffected.
- A download that stops for a DHT reason (no tracker and no search, DHT turned off, a private torrent, or no file list after 10 minutes) now shows that reason in the chosen language in the download list and status window. Load file list and its description in Add download, and the Updates page in Preferences, are now translated too.

## 3.14.0 — 2026-11-06

### Lua sessions and container processing

- Added `xd.http_session(origin, options)` for site readers and provider resolvers. Explicitly supplied cookies and headers stay in an opaque, run-local handle bound to one origin. Requests retain declared-host checks and the shared request budget; cross-origin authenticated redirects are refused. Browser logins are not imported.
- Extensions must request `permissions.http_sessions`; adding this permission requires update review. Processors and automation jobs cannot receive it. Cookie storage now respects paths, expiry, deletion and Secure attributes while retaining exact-origin isolation.
- Added `processing: "lua_segment"` for bounded, variable-length media transforms, plus `init_segment` / `prepare_track` to replay verified initialization bytes after pause or restart. The core transfers bounded chunks, verifies processed sizes and hashes, and keeps cancellation and muxing under its control. Existing same-length providers remain compatible.
- Added offline checks for session isolation, permission changes, segment limits, initialization replay, changed outputs and Stop all. The media fixture uses generated encrypted MP4/audio and verifies preserved media packets. These APIs enable container-processing code in Lua; they do not implement a CENC parser, Widevine protocol or Crunchyroll integration automatically.
- Updated the author guides. Using the new extension permission or segment callbacks raises profile compatibility to 8 so an older app cannot discard the new metadata.

## 3.13.0 — 2026-11-06

### Lua binary HTTP and session keys

- Added `xd.fetch_bytes` for Lua site readers and provider resolvers. Binary request and response bodies preserve every byte; the text API keeps its existing behavior. Both share the same request budget, declared-host checks, public-address restrictions, redirect rules and size limits.
- Added resolver-only `xd.handoff_key` and processor-only `xd.session_key`. The core seals named AES keys for one resolver run and passes opaque handles to its offline processor. Keys are absent from saved plans, checkpoints and exports; Resume reacquires them. Existing protected key settings remain supported.
- Added generated offline checks for binary request bodies, protected key handoff, invalid/cross-run keys, cancellation and recovery. These are general extension APIs; Crunchyroll authentication, Widevine license processing and MP4 sample-encryption support remain unimplemented.
- Clarified software freedoms and implementation limits in the guides, retaining the standard MIT license and third-party notices. Incorporated the shorter README and moved upgrade details into the reference guide.

## 3.12.0 — 2026-11-05

### Discoverable Lua extensions

- The Extensions page discovers `.de-extension.json` packages in the application's `plugins` folder at launch, when opening Installed, and on Refresh. Installed and portable copies use their own application resources; no profile or working-directory plugin folder is scanned.
- Found packages appear for permission review. New installs start disabled, updates require review, and replacing a source file never silently changes installed code. Duplicate IDs, changed packages with an unchanged version, invalid files and scan limits are reported.
- Bundled a Lua episode downloader extension based on the workflow of CuteTenshii/crunchyroll-downloader, with adapted language and segment-template helpers under MIT. The package includes quality/language selection, encrypted segment processing, multiple tracks and MKV/MP4 muxing, plus generated media, a launcher and an author guide. It has been tested with offline samples only; the bundled extension handles the local sample URL and does not implement Crunchyroll login or license requests. The sample server starts only when the user runs its launcher.
- Discovery reads bounded regular files on a background worker. It ignores nested folders, rejects linked packages and retains the exact reviewed bytes through installation. Removing a source file leaves the reviewed installed copy intact.

### Unix media merger security

- HLS and Lua media providers execute a private, checksum-verified FFmpeg copy through an open directory handle on macOS/Linux. Replacing the original helper or renaming a parent directory after verification cannot redirect the launch. Cancellation and failed launches release the private copy; temporary storage that forbids execution fails without falling back to the original path.

## 3.11.0 — 2026-11-05

### Lua media providers

- Added Media API 1 for Lua scripts and installed extensions: ordered HTTP segments and byte ranges, video/audio/subtitle tracks, optional per-segment verification, and MKV or MP4 output through the bundled FFmpeg.
- Providers can process encrypted segments with existing AES helpers and protected key settings. Rust owns downloads, checkpoints, track assembly and muxing; scripts cannot pass commands, executable paths or remote inputs to FFmpeg.
- Pause, Stop and crash recovery preserve verified completed segments. Resuming refreshes links and rejects changed content or corrupt saved bytes. An interrupted segment restarts from its beginning; video/audio are muxed without re-encoding and MP4 subtitles use mov_text.
- Added a media-provider template, author guide and isolated tests using generated encrypted video, two audio tracks and subtitles. No commercial service, DRM license or real account is involved.
- Added a buildable offline episode extension example with quality/language settings, generated encrypted fragments, MKV/MP4 output and protected-key demonstrations. Selected language/timeline helpers are adapted from CuteTenshii/crunchyroll-downloader with the original MIT notice; this is not a live-service integration.
- Single-file provider API 1 remains compatible. Saving a media job raises profile data/writer compatibility to 7 so older versions cannot discard its metadata.

### Interface

- Torrent status now shows pieces, files, peers and trackers.
- Removed duplicate footer Close actions from four dialogs. Preferences keeps unsaved edits when a click lands outside the popup.

## 3.10.2 — 2026-11-04

### Local crash reports

- Added Help → Crash reports and a shortcut in Logs. Review, copy or export a local report, then open the GitHub issue form yourself. Reports are never uploaded automatically.
- Desktop and browser-connector Rust panics save app version, platform, time and a code location independently of the normal log writer. Panic messages, URLs, credentials, personal paths and memory dumps are excluded.
- A marker owned by the running desktop detects an unclean shutdown on the next launch. Reports distinguish this from a captured Rust panic: power loss and forced termination can also leave a marker. Normal exit and a second launch do not create an incident.
- The next launch offers unreviewed reports without interrupting another dialog. Dismissed reports remain available from Help without prompting again. The newest 20 valid reports are retained during startup maintenance.
- Native access violations/signals, out-of-memory failures and machine failures do not provide a stack dump; the next-launch marker can indicate an unclean exit but cannot identify its cause.

## 3.10.1 — 2026-11-04

### Security and reliability

- Bounded recursive torrent DHT discovery, queued peer results and concurrent requests. Completion, cancellation and failures release pending work so oversized discovery responses cannot grow these queues without limit.
- Blocked the local-use IPv6 translation range in public-reader, torrent peer, tracker and DHT address checks, while preserving normal public IPv6 access.
- Fixed torrent folder publication on macOS and Linux so a destination created during the move is preserved. Existing folders and symlinks are never replaced; publication can select another numbered name.
- Updated macOS Keychain and Linux Secret Service adapters while preserving existing saved logins and protected-data keys. Failed credential-store connections can be retried without restarting the app.

## 3.10.0 — 2026-11-03

### macOS and Linux

- Added native macOS packages for Apple Silicon and Intel, plus a Linux x64 archive. The existing interface, download engine, torrents, queues, Web Grabber, Lua extensions and localhost MCP are shared across Windows, macOS and Linux.
- Added native file dialogs, platform download/profile folders, browser registration and torrent-opening integration. Linux dialogs are parented to the application window. Saved secrets use macOS Keychain or a Linux Secret Service keyring; Windows keeps its existing credential protection.
- Bundled a native FFmpeg build, matching source and license notices in every desktop package. macOS bundles are ad-hoc signed and are not Apple-notarized; Windows packages remain unsigned. Linux requires a compatible desktop, portal backend and runtime libraries documented in the platform guide.
- Fixed a macOS torrent race that could report a missing file when several peers started writing at once. Added a concurrent-write regression while retaining symlink and hard-link protections.
- Torrent shutdown now waits for the incoming connection listener to close, including repeated or interrupted shutdown requests.
- Native tests, package smoke checks and UI rendering checks run on both Mac architectures. Linux X11 dialogs, keyring and Firefox handoff were checked in an isolated Debian desktop. Interactive Mac permission prompts, Wayland and other Linux desktop/browser combinations still need separate hands-on validation.
- Documented platform limits: Windows tray/startup/clipboard integrations, enterprise SSPI login and completion power actions remain Windows-specific. PowerShell automation on macOS/Linux requires an existing PowerShell 7 installation; Lua is bundled.

## 3.9.0 — 2026-11-01

### Torrent workflow

- Browser extensions can send clicked magnet links to the app for review. Captured torrent files open a review after saving. Dropped torrent files and clipboard magnet offers use the same first-use consent and file-selection flow; repeated pending items are deduplicated.
- Added separate, disabled-by-default options for sharing completed torrents and accepting incoming connections. Sharing checks saved pieces, opens files read-only and never fetches skipped files. Up to four completed torrents can share without taking download queue slots. Stop, Stop all, exit and file operations close sharing workers; explicitly stopped shares stay stopped after restart.
- Completed folder torrents support antivirus scans with sequential file progress and individual results. External antivirus apps receive one folder request and retain their manual-review workflow. A threat report continues to block sharing after a move or rename.
- Added Rename torrent and Move torrent actions to completed-torrent menus. Folder moves preserve extra files, empty directories, metadata and alternate data streams; existing destinations are never overwritten. Journaled copies recover after interruption. Script moves remain restricted to configured download folders.
- Status windows show seeding, upload speed and Stop sharing. Clearing history or deleting a torrent also removes its retained metadata. Torrent profiles and saved sharing options require version 3.9.0 or newer.
- Pending controls and completed workers take priority over overdue scheduler maintenance, keeping Pause, Resume and Stop all responsive when database work runs slowly.

## 3.8.0 — 2026-11-01

### Open torrents from Windows

- Open `.torrent` files from Explorer or magnet links from a browser. A new or running Download Engine brings up Add download for consent, file selection, queue and destination; opening an item never starts a download by itself.
- Preferences → Torrents now includes optional Windows registration and a shortcut to Windows Default Apps. The installer can register this copy when selected. Existing default applications are preserved, and uninstall removes only registrations still owned by that copy.
- External requests wait while another dialog is open. Repeated pending magnet links share one review, and existing torrents use the existing duplicate-download check. Pending reviews survive restart; unaccepted requests expire after one day.
- Added regression coverage confirming that both torrent files and magnet metadata reject filename collisions after Windows sanitization and case folding. The existing safeguard was already present; its behavior is unchanged.
- Strengthened torrent metadata, tracker and peer handling with resource limits and private-network filtering. Unknown-private magnets stay off public DHT; magnets without cached metadata require a tracker, otherwise use a `.torrent` file.

## 3.7.0 — 2026-11-01

### Torrent downloads

- Open a `.torrent` file from Tasks or paste a magnet link into Add download. Torrents start turned off; the first-use prompt and Preferences → Torrents let you enable them. Review the file list, select individual files or folders, or save a magnet link and choose its files later.
- Torrents use the regular download queue, progress display, pause/resume, Stop and Stop all controls. Verified pieces are retained for recovery. Completed downloads publish only the selected files without overwriting existing files.
- Set upload limits or disable uploading while downloading. Uploading stops when a download finishes. Global/per-download speed limits and data quotas apply; quotas include uploads. Turning torrents off or enabling a proxy pauses active torrents because peer traffic cannot use the app's proxy.
- Bundled `de-torrent.exe` runs only when needed. The engine uses maintained copies of rqbit's protocol crates, with source, license notices and modification notes included. Browser capture, CLI, scripts and MCP do not add torrents in this release; peer encryption, uTP, web seeds and router port mapping are not supported.

### Release integration

- Includes the 3.6.1 standard-library file locks and extension approval fixes. Updated the guide, README and website for torrents, and added the torrent helper to installer verification.
- Saving the first torrent now upgrades the profile compatibility guard atomically. Older builds are blocked from rewriting torrent jobs; opening profiles from the development torrent branch applies the same protection. Enabling torrents without adding one does not upgrade the profile.

## 3.6.1 — 2026-10-31

### Dependency cleanup and extension approvals

- Replaced `fs2` with Rust's built-in file locking, removing `fs2` and its legacy `winapi` dependency from Windows builds. Desktop startup, browser setup, profile migrations, diagnostics and MCP keep their existing exclusive locks and bounded contention waits.
- Extension updates now require approval for every added job, including a replacement job ID with the same name or kind. This also applies when the extension is turned off.

## 3.6.0 — 2026-10-31

### Extensions

- The new Extensions page replaces Scripting in the top toolbar, with Installed, Scripts, Rules and Run history tabs. Tools → Scripting opens the Scripts tab. Existing rules, scripts and site readers keep working as before.
- An extension is one `.de-extension.json` file that packages site readers, download providers and automation jobs with shared settings. This release installs from a local file only: there is no online catalogue, and publishers are not verified.
- Installing shows a review of what the extension can do, and it starts turned off. File access stays off unless you tick it. An update shows what changed. New access, a new publisher or a job that runs differently needs your approval, and your settings, keys and stored values are kept. Not now leaves the installed version as it was.
- Each job runs in its own restricted Lua worker with the limits of its kind. The app holds `xd.fetch`, including every redirect, and `xd.add` to the hosts the extension declares. Jobs share read-only settings, and each `secret` and `aes_key` setting is encrypted with Windows user-scoped DPAPI.
- The new `de-cli extensions` commands list, review, install, configure, enable, disable, remove and pack extensions. `list_extensions` shows them to MCP clients. See `docs/extensions.md`.
- Installing the first extension upgrades the profile compatibility guard. Older builds refuse that profile instead of running its jobs without these limits.

## 3.5.2 — 2026-10-30

### Update notifications on app launch

- Check for updates on launch is enabled by default. Download Engine checks the latest stable GitHub release once in the background when the program opens. A newer version offers Get update or Later; Get update opens the official release page for a manual download and installation.
- Disable the check in Preferences → Startup & tray. Offline or failed checks stay quiet. A prompt waits for other dialogs to close, and manual checks reuse a pending launch request. Windows startup settings are unchanged.

## 3.5.1 — 2026-10-29

### Lua provider security

- Resolve/refresh and transform/finish now run in workers with separate capabilities. Processors never receive `xd.fetch`, even while loading source, and cannot call resolver operations. Use `xd.phase` for phase-specific initialization; resolver locals do not carry into processing.
- Saved provider plans retain only size, hashes and transform identity. Resolved URLs are refreshed when needed, and frozen job source is protected by Windows user-scoped DPAPI. Existing provider jobs upgrade atomically without changing their checkpoint bindings; older writers are blocked.
- Added opaque, provider-bound AES key handles through `xd.key` and the local `scripts protect-key` CLI command, which reads keys from redirected stdin. Private keys need not appear in script source or exports. Historical backups and source literals in existing library scripts are not erased; see `docs/lua-providers.md`.

### Confirm before clearing history

- Clear completed history now asks for confirmation from both the toolbar and queue menu. The compact popup shows the queue and completed count in a summary card, with Clear history and Cancel actions. Closing it or pressing Escape leaves history unchanged. Downloaded files stay in their folders.
- Only the reviewed completed entries in that queue are cleared. Downloads completed later, restarted or moved to another queue while confirming are preserved, including their saved progress.

## 3.5.0 — 2026-10-29

### Lua download providers

- Scripting now includes a Download provider role. Saved Lua scripts resolve a direct file and transform its bytes through Core Provider API 1, with native AES-CTR and AES block helpers. The desktop and `scripts download` CLI command add jobs to the regular download queue.
- The engine owns range transfers, proxy/quota settings, source and output verification, saved checkpoints, pause/resume/Stop and final file publication. Each job pins its reviewed script revision. Provider workers have memory and callback limits and are terminated promptly on cancellation.
- Added native and custom Lua AES-CTR examples, provider-aware autocomplete/API reference and an offline guide. Validation uses generated encrypted files and loopback servers; no service-specific or DRM compatibility is claimed.
- Saving a provider upgrades the profile compatibility guard. Older builds refuse that profile instead of downloading provider jobs as ordinary encrypted files. Plain download-list exports omit these jobs; export the reviewed script package separately.

## 3.4.1 — 2026-10-29

### Download list responsiveness and controls

- Large queues avoid copying every download record during redraws. Search counts share filename matching, selection controls borrow records, and filtering a large selection uses direct ID lookups.
- Compact windows give filenames more room while retaining custom column widths. Search and translated Clear controls adapt to the available space. Long column headings use an ellipsis with the complete label available on hover.
- Start or pause the current queue beside its status. Start queue runs it now and overrides its schedule, just like the Queues page. Hover a download's status for the full label, retry explanation and reported error.
- Download transport, connection limits, integrity verification, quota accounting and resume formats are unchanged. Performance notes distinguish UI measurements from network speed.

## 3.4.0 — 2026-10-29

### Custom themes

- Preferences → Appearance → Custom opens a theme collection with Aurora, Neon Courier, Reactor Night and Moonveil, generated for Download Engine. The artwork fills the whole window behind translucent toolbar, sidebar and details panels. Adjust the background strength and accent, or choose your own PNG/JPEG.
- Theme changes preview immediately. Save keeps the selection; Cancel restores the previous appearance. System, Light and Dark remain available. Artwork is bundled and works offline.
- Image imports run in the background, enforce file and pixel limits, and copy the image into the local profile. Cancelled imports are cleaned up. Menus, dialogs and editor surfaces remain readable.
- Your image has its own card next to the presets, and Remove image deletes the profile copy on Save. Background strength works the same for every picture; bright images get a darker overlay instead of fading out. The color picker notes when a dark accent is lightened. The bundled artwork adds about 1 MB to the installer.

- The offline Lua guide now walks through Core API 1, the current editor, custom site readers, script packages, triggers and Stop, with a no-download example.

### Profile and control improvements

- Includes the completed profile version guards, transactional upgrades and durable request-ID history. Older builds refuse to write to an upgraded profile.
- MCP capability controls and exact-revision script approvals make access explicit; download lists use database pagination to reduce work on large histories.

## 3.3.3 — 2026-10-28

### A focused scripting workspace

- Editor and Loaded scripts now have separate tabs. Search saved scripts and create a New script in Loaded scripts; selecting a script opens it without running it.
- Full editor lives in the Lua or PowerShell editor header. The expanded view keeps code, Save, Run/Stop and optional logs together, with Exit full editor to return. Loaded scripts and New script stay out of the expanded view.
- File commands, sample runs, reload/discard and removal are grouped under Editor actions. Switching views preserves unsaved code, settings and cursor position; Escape dismisses completion before leaving full editor.

### More responsive download actions

- Queue and download-status refreshes, browser video intake and download submissions run in the background so slow storage does not hold up clicks. Add dialogs show progress, prevent duplicate submissions, and keep the draft if saving fails. Folder launches also run in the background, and stale queue refreshes cannot replace a newer selection.

## 3.3.2 — 2026-10-28

### Simpler download status

Removed the oversized Downloading heading from the status summary. The percentage now sits beside the progress bar. Paused, failed, starting and processing messages remain visible as compact status text.

## 3.3.1 — 2026-10-28

### Clearer controls and more room for content

- Toolbar labels stay readable at smaller window sizes. Commands that do not fit appear in More, with persistent pin choices under Customize toolbar.
- Scripting and Logs use compact navigation without the download sidebar. Script settings collapse to leave room for code, and the script list distinguishes manual runs from automatic triggers being on or off.
- Drag the top edge of the download details panel to resize it; the height is remembered. Short windows start with a compact summary. The status window emphasizes progress, speed and time remaining.
- Preferences explains which edits Save and Cancel affect and reports when a separate advanced dialog has saved changes.
- MCP keeps its server status and Start/Stop action visible, places the server URL and Copy near the top, and groups port/access/startup options under Advanced settings.
- Both Grabber modes use the same dialog frame so switching modes keeps its position and size stable.
- Clear finished is now Clear completed history. It removes completed queue entries while keeping saved files.

## 3.3.0 — 2026-10-28

### One scripting system and a versioned core API

Lua automation and custom site readers now share a documented core API, contextual autocomplete and a searchable Core API reference in the existing Scripting editor. API version, application version, script role and function availability are exposed to scripts without changing existing xd.* calls.

Added bounded HTML/CSS selection and relative URL resolution. JSON and URL encoding helpers are available to both script roles. Readers can combine these helpers with xd.fetch to return custom file and video links without rebuilding the app. Network, file-permission, timeout and Stop boundaries remain enforced; external downloader programs and DRM integrations are not included.

### Share scripts with their settings

Import and export .de-script.json packages in the same Scripting page. Packages include code, language, trigger, timeout and requested file access, with format/API compatibility checks. Imports create new disabled drafts with file access off, preserve existing saved scripts, and protect unsaved edits. Queue-specific triggers require a local queue selection. Logs, stored values and saved script IDs are excluded; review source code before sharing because literals in code are included.

The guide and examples cover custom site readers, core API calls and package sharing. Existing Lua/PowerShell code-file import and export remain available.

A searchable Loaded scripts list shows each saved script's language, trigger and enabled/running status. Wide windows dock the list beside the editor; compact windows and the full editor open it from a button. Unsaved edits must be saved or discarded before switching scripts. Full editor gives code the window space while retaining Save, Run, Stop, the core API reference and optional run logs. Back to scripts preserves the current draft and cursor.

## 3.2.0 — 2026-10-28

### Public hosting links

Download individual MEGA public files and public WeTransfer transfers through Add URL, batch imports, browser handoff, CLI and automation. MEGA retains encrypted partial files for pause/resume, decrypts locally and verifies the file MAC before publishing. WeTransfer refreshes temporary download addresses and reuses partial files only when the server and file identity support safe resumption. Existing queues, connection limits, speed limits, quotas and optional SHA-256 checks apply.

MEGA folder/account/password-protected links and multi-server RAID responses are unsupported. WeTransfer password-protected, expired, deleted and account-only transfers are unsupported. Provider quotas and access challenges are reported without bypassing them.

### Hosting-page file discovery and browser capture

When a download resolves to an HTML hosting page, Download Engine can discover exposed file links. It follows one explicit same-site download link automatically; ambiguous choices and links to another site require review. The selection resumes the existing download entry, retaining the original page for recovery. Pages and error responses are not silently saved as file bytes.

Browser extensions now preserve MEGA link keys and capture supported GitHub raw-file download actions. The download status window and shared review dialog expose discovered files, selection and recovery controls. Reload the extensions after upgrading.

### Website and documentation

Added Help → Check for updates to compare the installed version with the latest stable GitHub release, with cancellation, retry and a release-page link. Checks run only on request and respect proxy settings; installation remains manual. About now links to the official GitHub repository.

Updated the public website with video-site support, Web Grabber previews, hosting details and a screenshot slideshow. Hosting guides explain supported links, resumption, privacy and service limitations. Installer and portable packages continue to include FFmpeg with its corresponding sources and license notices.

## 3.1.1 — 2026-10-27

### Faster large-file completion

Single-part HTTP/HTTPS and FTP downloads on the same drive now verify and publish the saved file without writing a second complete copy. Multi-part downloads retain their asynchronous assembly path and playlist/range order. Copies between drives retain the safe assembly path.

Checksum verification, cancellation, filename collision protection and Mark of the Web remain enforced. Interrupted publication is recovered from the saved part or assembly file without downloading again or creating a duplicate.

## 3.1.0 — 2026-10-27

### Faster video downloads and lower transfer overhead

Video downloads now fetch up to four segments in parallel, respecting lower global and per-site connection limits. Each track's first segment or initialization data is verified before its remaining segments start. Pause, retry and app restart retain verified segments even when they finished out of order; unfinished segments restart safely. Download status shows every active segment and the active connection count.

HTTP/HTTPS transfers buffer small disk writes and throttle live progress updates. Frequent progress and quota writes reuse a database connection, and periodic progress checkpoints run off the network workers. Pause and cancellation still wait for buffered writes to flush; quota accounting remains durable for every received payload chunk.

### Clearer failure status

Failed downloads now display “Failed” instead of “Needs attention”. Error details and automatic retry behaviour are unchanged.

## 3.0.2 — 2026-10-27

### Privacy policy

Added a public privacy policy covering browser integration, local storage, optional browser-login cookies, retention and deletion controls, third-party integrations, and Chrome Web Store Limited Use. The README and browser release guide link to it, and source, browser, portable and installer packages include a copy. Download behaviour and permissions are unchanged.

### Source repository and release packages

The FFmpeg executable is no longer tracked in the source repository. Installers and portable releases continue to bundle it with its corresponding sources and license notices. FFmpeg sources remain in Git; source-build instructions explain how to obtain the matching executable.

## 3.0.1 — 2026-10-27

### Browser extension icons

Browser extensions now include the Download Engine logo at toolbar and store sizes. Chrome, Edge, Brave and Firefox packages, the Windows installer and portable builds all include the same icon files.

### Browser extension setup guidance

The README now makes it clear that browser-store approval is pending. Chrome, Edge and Brave currently require Developer mode and Load unpacked; Firefox uses Load Temporary Add-on and must be loaded again after each browser restart. Browser-specific loading and connection steps are linked directly from the setup section.

## 3.0.0 — 2026-10-27

### Download Engine browser identities

Browser integration now uses native host com.xetro.downloadengine and Firefox add-on ID download-engine@xetro. Firefox treats the new ID as a separate extension: finish pending handoffs, remove the old developer add-on, then install the new one and review its fresh settings and permissions. Desktop downloads, saved progress and queues are preserved.

The desktop migrates its own existing browser connections and keeps separate compatibility hosts for older extensions. Registration changes roll back on failure; disconnect and uninstall remove only this copy’s mappings. Other installed or portable copies are left alone.

### Legal and licenses in About

About now includes a Legal & licenses reader for the application’s MIT license and bundled third-party notices. Read and copy the original texts offline, switch between documents, and return to About without changing your downloads. Controls follow the selected interface language and fit both themes.

### Documentation

Expanded the README with a larger logo, feature overview, supported video sources and setup/automation guidance. Security documentation now explains browser permissions, local data, MCP access and vulnerability reporting. Automatic capture defaults and Firefox installation guidance match the shipped extension.

Source packages omit obsolete mockups. Git checkout rules preserve generated catalogs and bundled license/source bytes on Windows.

## 2.1.2 — 2026-10-27

### Firefox submission compatibility

Firefox extension packages now require Firefox 142 or newer, resolving Mozilla's data-consent compatibility warning. Firefox 140/141, including ESR 140, no longer meet the minimum. The extension still requires the Windows desktop app and does not advertise Android support. Release checks guard the minimum version and desktop-only manifest.

## 2.1.1 — 2026-10-26

Updated third-party components with upstream safety fixes for asynchronous I/O and HTML clipboard handling.

### Browser integration

Firefox submission packages now include the required data-transmission declaration. Firefox 140 or newer shows consent for URLs and website content sent to the local desktop app; browser-login authentication remains optional and requires approval. Release checks reject missing or misleading declarations.

File-download capture and passive video detection now default on across Firefox, Chrome, Edge and Brave after installation permissions are accepted. Saved off choices and capture rules are preserved. Video downloads still require selection; a missing desktop connection leaves file downloads in the browser. Website and download access are requested during installation, so an update may require browser approval. Removing browser-login access revokes cookie access on all sites while keeping video detection available.

## 2.1.0 — 2026-10-26

### Live scripting editor

Lua and PowerShell now check syntax automatically after a short typing pause, without saving or executing the draft. Errors mark their line and can be clicked to move the cursor. The resizable editor adds line numbers and syntax colours.

Autocomplete suggests app helpers, event fields, common language functions and identifiers from your buffer. Site-reader suggestions follow their separate API. Type a prefix or press Ctrl+Space, use Up/Down to choose and Tab, Enter or a click to insert; Escape dismisses suggestions. Completions support Undo/Redo and preserve surrounding code. Syntax checks are cancellable and discard stale results; runtime errors remain in Run logs.

## 2.0.3 — 2026-10-26

### Refresh the default download folder

Installed copies now ask Windows for the current Downloads folder on every launch, including folders redirected to another drive. New downloads follow that location; existing downloads, saved progress and explicitly chosen folders keep their locations. Portable defaults are resolved relative to the app each time it starts. Older profiles retain the IDM EX subfolder name. If Windows cannot provide the folder, the app reports the error instead of guessing a different destination.

## 2.0.2 — 2026-10-26

### MCP control popup

MCP now opens in the shared popup from the toolbar, Tools menu or Preferences, keeping the current page in place. Close it with × or Escape; a running server stays available and pending settings remain in the editor until you reopen it. Use Stop server to disconnect AI clients. Smaller windows scroll the controls. When opened from the toolbar or Tools menu, Setup guide and Open logs remain accessible at the bottom. Opening MCP from Preferences returns to the same Preferences draft when closed.

## 2.0.1 — 2026-10-26

### Preferences popup

Settings is now Preferences. Open it from the toolbar, the first item in Tools, or the tray menu. The compact popup keeps your current page behind it and groups controls into Appearance, Downloads, Connection, Browser & AI, Antivirus, and Startup & tray.

Appearance, language, table columns, download-status and clipboard choices, startup, and notifications now wait for Save. Preview a theme, move between categories, and use Cancel, × or Escape to discard pending edits. Reset restores only the current category's draft. Detailed connection, folder, speed, quota, browser, MCP and antivirus editors retain their own saves and return to Preferences when closed.

## 2.0.0 — 2026-10-22

### XDownloader is now Download Engine

The app has a new name in its windows, menus, Setup, browser extension and guides. The programs are now de.exe, de-cli.exe and de-host.exe, and release files start with DownloadEngine. The icon is unchanged.

### Upgrading keeps your setup

Setup upgrades your installation in its current folder and keeps queues, history, unfinished downloads, saved site sign-ins and settings. It replaces the old shortcuts and moves Start with Windows and connected browsers to the new programs, so the browser extension does not need to be reinstalled. A portable copy updated in place moves its browser connections the next time it opens. New installations use Download Engine folders for data and downloads; existing profiles keep their folders.

### Update scripts and AI clients

Replace idm-ex-cli.exe with de-cli.exe in scripts and MCP client settings. MCP setup now names the server download-engine. Use DOWNLOAD_ENGINE_HOME to select a separate profile; IDM_EX_HOME still works. Downloads identify themselves to websites as DownloadEngine/2.0.0.

## 1.22.4 — 2026-10-22

Updated the bundled media helper to fix a memory disclosure in HDR10+ metadata handling. Normal HLS/DASH merging remains unchanged.

## 1.22.3 — 2026-10-22

The Scripting page now shows the messages that confirm Open file… and Save to file… in the script editor. Previously they stayed hidden and appeared later on another page.

## 1.22.2 — 2026-10-22

Fixed security issues in scripting. Scripts can now add downloads only to your configured download folder, category folders, or their subfolders, even when Can change downloaded files is enabled. Paths that escape these folders or use linked destinations are refused. Script add and move commands also distinguish different Windows folder names that Unicode lowercasing can confuse. Running a script with a sample event can no longer cancel real pending app commands. Normal command-line downloads and cancellation by live scripts keep their existing behavior.

Hardened the bundled media helper against an MP4 parsing denial of service. Unsupported DRM protection metadata is rejected before allocation, and encryption metadata cleanup no longer uses recursion. Clear HLS, DASH and MP4 media remain supported.

## 1.22.1 — 2026-10-22

The script editor can now open and save script files, so you can write scripts in another editor. Open file… in the editor's header copies a .lua or .ps1 file into the editor and sets the language from the file, and a new script also takes the file's name. Nothing is saved until you choose Save script, and if the editor holds unsaved code, XDownloader asks before replacing it. Save to file… saves the editor's code as a .lua or .ps1 file. Files up to 64 KiB in UTF-8 or UTF-16 work.

## 1.22.0 — 2026-10-22

### Scripts that react to failed downloads

A new trigger, Download failed, runs a Lua or PowerShell script when a download ends up in Needs attention after XDownloader's own automatic retries. The script receives each download's name, queue, error and number of attempts, and can try it again with xd.retry or start it over with xd.restart. Scripts can retry each download five times until it completes, so a script cannot keep retrying forever.

### Try a script on a sample event

Run with sample… runs a Download completed, Download failed or Queue completed script on downloads you choose, with the same event it would receive for real. Sample runs change nothing: commands that would retry, rename, notify or store something are written to the log as lines starting with Would. Run logs label these runs Sample. PowerShell's own commands still run, and the picker says so.

### Notifications, stored values and file actions

Scripts can show a Windows notification with xd.notify, up to five per run. Clicking it opens the run's log, and Settings → Tray & notifications → Show notifications from scripts turns them off. xd.store keeps values between runs, also after a restart; the script settings show Stored values with Show and Clear. With the new Can change downloaded files switch on, a script can rename, move and remove its downloads with xd.rename, xd.move and xd.remove. Moves stay inside your download folder and category folders, and an existing file is never replaced. The switch is off for every script until you turn it on.

The command line adds retry, restart, rename, move, remove and scripts sample, which PowerShell scripts can also use through Invoke-XDownloader. The Trigger and Queue lists in the script settings are now wide enough for their names in every language.

## 1.21.2 — 2026-10-22

Fixed three security issues in custom Lua site readers. Videos and files returned by a reader now stay on the public internet during preview and download, including after a restart; a reader cannot make XDownloader contact this computer or the home network through a returned video address. Redirecting a reader request to another site no longer forwards its authorization or custom API-key headers, and redirects that would forward a POST body to another site are refused. Readers and their downloads now require Direct connection in Settings → Connection, because proxy routes cannot guarantee the same address checks. Ordinary downloads and built-in video sites keep their existing proxy support.

Re-add downloads queued by a custom reader before 1.21.2 to apply the saved restriction; older records did not retain their reader origin.

## 1.21.1 — 2026-10-22

Buttons, text boxes, drop-down lists and number boxes now share one height across XDownloader, so controls in a row line up and forms take a little less room. The main action at the bottom of each window and buttons such as + New queue stay larger. Checkboxes are now small squares, so they no longer look like the round options beside them. In a small window, the toolbar uses one text size for every label, and labels that wrap onto two lines start level with the others. The strip kept beside the download list for its scroll bar now matches the list header instead of looking like a gap, and the connection rows in a download's status window end evenly.

## 1.21.0 — 2026-10-21

### Add your own video sites

You can now teach XDownloader a video site it does not know with a site reader: a short Lua script that reads the page and returns its videos. In Scripting → Scripts, create a Lua script, choose Trigger → Site reader and add the pages it reads, such as example.com/watch/*. Pages it covers then open with your script from Download video, Find videos on this page, Add URL and Preview video. One stream goes straight to the quality choice; files or several streams open the Video downloads list. Test on URL tries a reader on a page without downloading anything, and its output appears in Run logs. If a reader fails on a page opened from the browser, XDownloader shows what the browser found instead. YouTube, Bilibili, TikTok and Twitch keep using the built-in readers.

### Site readers stay away from your downloads

A site reader can read web pages, but it cannot see or change your downloads, and other scripts cannot read the web. A reader reaches the public internet only: addresses on your home network or this computer are refused, your browser cookies and logins are never sent, and every run has limits on the number of requests, their size and their time. Site readers never run on a schedule or from Run script.

### Automation is now Scripting

The Automation page in the toolbar and the Tools menu is now called Scripting, and so is its guide topic. Rules, scripts and run history work as before, and the command line keeps its automation commands. The How rules work button now opens the right guide topic in every language.

### Tidier layouts

Buttons, boxes and switches now line up with each other and with the edges of their panels, also in longer languages such as German and Japanese. In Settings, every switch, arrow, language list and theme choice ends at the same edge. Queues and Scheduler keep each queue's buttons inside its card, so the page no longer runs past a small window. Add download lines up Paste, the queue list and Browse…, and every folder box leaves room for Browse… in any language. Speed limits and Data quotas put their boxes in one column, Table columns lines up its Auto buttons and puts Save on the right, and Video downloads lines up its file names. In the browser extension, found media keep their names in one column and Find videos on this page now looks like the button below it. In Arabic, page and link addresses sit under their titles and long file names show their beginning. Reload the XDownloader extension in your browser after updating.

## 1.20.0 — 2026-10-21

### Twitch videos

XDownloader can now download Twitch videos: past broadcasts, highlights and uploads. Click Download video on a twitch.tv/videos/… page, or paste such a link into Add URL, then choose a quality. Newer broadcasts are saved as MP4 and some older uploads as MPEG-TS (.ts) files, exactly as Twitch streams them. Pausing and resuming works without visiting Twitch again. Subscriber-only videos, live channels and clips are not supported yet.

### Bilibili anime and series (Bangumi)

Bilibili anime, series and documentary episodes now download like other Bilibili videos. Click Download video on an episode page, or paste a link such as bilibili.com/bangumi/play/ep… into Add URL, then choose the quality and audio track; a season link (ss…) opens its first episode, and a series' trailers and extras work too. The filename is the series title with the episode's name. Without a Bilibili sign-in, Bilibili offers up to 480p. Episodes for members only, where Bilibili shows visitors just a short preview, and region-locked or DRM-protected episodes are not supported; XDownloader tells you instead of saving the preview.

### When a video page cannot be read

When Download video or Find videos on this page opens a YouTube, Bilibili, TikTok or Twitch page that XDownloader cannot read itself, for example a region-locked video, it now shows the media your browser found on that page instead of only an error, with the reason at the top. Turning on Detect media while browsing in the extension and starting the video first gives it the most to show.

### Downloads from browser pages

Files and streams you add from a browser page now tell the server which site they came from, as your browser does: only the site's address, such as https://example.com/, never the full page address or any cookies. Some video servers refuse downloads without it. This covers files and streams chosen in the Video downloads window and downloads the extension hands over to XDownloader. Bilibili downloads now send Bilibili's address too, which fixes "This video stream requires login or its link expired" on some of Bilibili's servers, also for downloads saved by earlier versions. Reload the XDownloader extension in your browser after updating.

## 1.19.0 — 2026-10-21

XDownloader can now download TikTok videos. Click Download video on a TikTok video page, or paste a link such as tiktok.com/@user/video/… into Add URL, then choose a quality. Each quality is a single MP4 file with sound, saved exactly as TikTok serves it. TikTok's video servers need a fresh visit to the video page, so XDownloader loads the page itself before every start or resume; nothing from your browser is used, and pausing and resuming works even after TikTok's links expire. The Download video button on TikTok appears only beside the video the page is about. If TikTok asks for a browser check, XDownloader tells you instead of trying to get past it; opening TikTok in your browser and trying again a few minutes later usually helps. Private, sign-in-only and photo posts, short vm.tiktok.com links and live videos are not supported yet. Reload the XDownloader extension in your browser after updating.

## 1.18.1 — 2026-10-21

Browser setup now fills in the extension ID for Chrome, Edge and Brave by itself, so connecting a browser is one click: load the extension from the folder that Open extension folder shows, then click Connect browser. The ID is worked out from the app's own extension folder, the same way the browser does. If you load the extension from another folder, paste the ID your browser shows instead. A warning now appears when a browser is connected to a different extension ID than this copy's folder, for example after switching Brave to its own extension folder.

## 1.18.0 — 2026-10-21

XDownloader can now download Bilibili videos. Click Download video on a Bilibili video page, or paste a link such as bilibili.com/video/BV… into Add URL, then choose the quality and audio track as you do for YouTube. One part of a multi-part video can be chosen with ?p= in the link, and older av links work too. Bilibili sends video and audio separately; XDownloader downloads both and joins them into one MP4 file. Without a Bilibili sign-in, Bilibili offers up to 480p. Paid, region-locked and DRM videos, anime (bangumi) and live pages are not supported yet. Pausing and resuming later works even after Bilibili's download links expire. Reload the XDownloader extension in your browser after updating.

## 1.17.2 — 2026-10-21

The Download video button next to videos on web pages has a cleaner look: one flat blue button that is smaller and covers less of the page. It is as wide as its text, so the label is no longer cut off in languages such as German, French, Japanese and Ukrainian, and the icon sits right beside it. While XDownloader opens the video, the button shows a spinner. It then turns green with a check mark when the video is open in the app, or red with a retry arrow when you need to try again, without changing its size or place. The text is easier to read in every state. Reload the XDownloader extension in your browser after updating.

## 1.17.1 — 2026-10-21

Fixed the Download video button appearing on YouTube's channel and home page banners, such as the large preview at the top of the Music page. On YouTube the button now appears only beside the main player on video pages: watch, Shorts, embedded and live videos. Reload the XDownloader extension in your browser after updating.

## 1.17.0 — 2026-10-21

Browser integration has a new Brave tab with the brave://extensions page and its own extension folder. Load the extension in Brave from the folder that Open extension folder shows, paste its ID and choose Connect browser. Brave connects separately from Chrome, so both browsers can be used at the same time. The Chrome, Edge and Brave tabs now say that the extension can only be used in Developer mode. Settings, the guides and Register-Browsers.ps1 (with -BraveId) include Brave, in every supported language.

## 1.16.1 — 2026-10-21

Drop target is now called Floating drop box, a name that says what it is. The new name appears in the View menu, the tray menu, the box's own right-click menu and its messages, and the translations now use matching names. Your on/off choice and the box's position are kept.

## 1.16.0 — 2026-10-21

### Drop target

Turn on View → Drop target, or Drop target in the tray menu, to keep a small box with the XDownloader icon on top of your other windows. Drag a link from a browser or another app onto it, also while XDownloader is minimized or in the tray: one link opens Add download with the link filled in, several links open Add batch, and the XDownloader window comes forward. Nothing starts until you add the files. Drag the box to move it; it remembers its place and stays on screen when monitors change. Double-click it to open XDownloader, or right-click it to open XDownloader or hide it. The box never takes focus from the app you are using and has no taskbar button. Drop target is off by default.

### Numbered batch downloads

Tasks → Add batch can now create numbered links from one pattern. Choose From a pattern, enter a link with one * where the number goes, such as https://example.com/photos/img*.jpg, and set From and To. Zero padding Auto turns 1 to 100 into img001…img100; choose Off or a fixed number of digits instead. From and To can also be single letters, a to z. A live preview shows how many links you will get and the first and last one, and explains problems such as a missing or repeated *, a * in the site name, a reversed range or more than 1,000 links. Generated links get the same checks, queue and folder as a pasted list. Link list works as before and keeps your pasted links while you use a pattern.

### Export and import the download list

Tasks → Export list… saves your downloads to a file, so you can back them up or move them to another PC. Export all downloads, the current queue or the selected downloads, optionally without completed ones. An XDownloader list keeps each file's link, name, folder, queue, file type and expected SHA-256; Links only writes a plain text file that Add batch also reads. Passwords, cookies, browser logins, proxy settings and partial download data are never exported, and Windows asks before an existing file is replaced.

Tasks → Import list… reads an XDownloader list or a text file of links and shows what is new, already in your list or invalid before anything is added, with the reason for each skipped entry. Links already in your list are skipped and nothing is replaced. Imported downloads stay paused until you resume them, or you can choose to queue them. Queue names and folders from the list are used only when they exist on this PC. The command line can export too, with idm-ex-cli export FILE.

### Sleep or hibernate when downloads finish

When queue finishes, in a queue's ⋯ menu, and the When done tab of the download status window now offer Sleep computer and Hibernate computer next to Shut down computer. They work like Shut down: you choose them once for the current session, a 60-second countdown with Cancel sleep or Cancel hibernation appears when the queue finishes, and the countdown stops by itself if a download, scan, script or command is still unfinished or a dialog is open. XDownloader asks Windows without forcing other apps to close, keeps wake timers enabled and stays open, so it's ready when the computer wakes. If Windows doesn't let apps sleep or hibernate the computer, for example on Modern Standby PCs or when hibernation is turned off, the choice is greyed out and the reason is shown.

### Completion sound

Settings → Tray & notifications can now play a Windows sound when downloads finish. It is off by default. The sound plays once when nothing is left downloading or waiting to start, rather than once per file. If a file needs attention, the warning sound plays instead while Notify when a download needs attention is on. The sounds follow your Windows Sound settings and stay quiet over full-screen apps and presentations.

### Arabic text with English words and numbers

In Arabic, English words, commands, queue names and numbers inside a sentence now keep their reading order, for example "Windows", "powercfg /hibernate on" and "60" instead of reversed letters and digits. Labels that contain Arabic read right to left, Arabic text that starts with an English word or a number is no longer drawn letter by letter, and long Arabic text that wraps reads from the top line down. Other languages look exactly as before.

### Faster helper launches

Antivirus scans, audio and video merging and automation scripts now start faster, especially on a busy PC. XDownloader still starts each helper inside its own protected process group, so the helper and anything it opens end when the task stops or XDownloader closes, but it no longer inspects every thread on the computer to do so. This saves from a few hundred milliseconds up to about two seconds per launch.

All new options are translated into every supported language.

## 1.15.1 — 2026-10-20

Fixed the window title bar keeping its old color after changing the theme. On Windows 10, switching between Light and Dark (or following a Windows theme change) now repaints the title bar right away instead of after the window was minimized or lost focus. Window focus and typing are not affected.

The GitHub release guide again lists the current version's files.

## 1.15.0 — 2026-10-20

### Capture rules for automatic capture

Automatic download capture can now be limited. In the browser extension, open Capture rules under the Automatic download capture switch to choose which file types XDownloader takes over, set an optional minimum file size, and list sites it should never capture from. Use * as a wildcard, for example r0* for split archives or *.example.com for every subdomain. A plain site name also covers its subdomains. Downloads outside the rules stay in the browser untouched.

The default list covers common archives, installers, disk images, audio, video and PDF files; images, Office documents and text files stay in the browser. If automatic capture was already on before this update, it keeps capturing every file type until you change the rules. Right-click → Download with XDownloader and Add a file URL always send the link, whatever the rules say. The new options are translated into every supported language.

### Start with Windows

Settings → Startup can now open XDownloader when you sign in to Windows, so queue schedules, browser downloads and automation keep working without opening the app yourself. Start in the tray, on by default, keeps it hidden in the notification area until you open it; starting XDownloader yourself always shows the window. Only one copy starts with Windows: turning the option on in another portable or installed copy switches to that copy, and a copy that was moved updates its own entry the next time it starts. If Task Manager has turned XDownloader off, Settings says so, and turning the option on allows it again. Uninstalling removes the entry when it belongs to that installation. The new options are translated into every supported language.

### Clipboard links

When you copy a link to a file in another app, such as a ZIP, an installer, a video or a PDF, XDownloader now offers to download it. A Windows notification and a small card in the main window show the file name and site. Choose Download… or click the notification to open Add download with the link filled in; nothing starts until you add it. While another dialog is open, the card waits for it to close.

Clipboard links is on by default; turn it off in Settings → Integration & security. XDownloader reads only copied text, never logs or saves it, and skips copies that password managers mark as private. Links you copy from XDownloader itself and repeated copies of the same text are ignored. New wording is translated into every supported language.

## 1.14.7 — 2026-10-20

Long translated labels in the main window now fit cleanly, for example in German and Russian. Sidebar entries that are too long end with … before their counts, which always stay fully visible, and show the full name on hover. Toolbar labels wrap only between words: a button with a long word gets a little room from buttons that have space to spare, and a word that still cannot fit ends with … and shows in full on hover. Icons, order and wording are unchanged, and English labels look the same as before.

## 1.14.6 — 2026-10-20

Help → Guide now lists its topics in one column beside the article instead of wrapping rows of buttons above it. Topics stay in one aligned list at every window size and in every language; long translated titles end with … and show in full on hover. The article keeps the full height of the page, and the guide text is unchanged.

## 1.14.5 — 2026-10-20

### Clearer download windows

The download status window now uses plain wording. Its tabs are Status, Speed limit and When done. Show details and Hide details have an arrow instead of << and >>. The connections list is titled Connections and shows states such as Connecting and Downloading. Size, Speed and Resume replace File size, Transfer rate and Resume capability. The window shows the full file name, shortened with … only when space runs out.

The Download complete window no longer repeats "Download complete". It shows the file name and size, labels the fields Source and Saved to, and makes Open the main button.

Main green buttons use a slightly darker green so their white text is easier to read. About and the details panel now use the same outlined X as other dialogs, and About reads "Created by Xetro". New wording is translated into every supported language.

## 1.14.4 — 2026-10-20

Dialogs no longer repeat their top-right X with a Cancel or Close button at the bottom. Use the X or Esc to dismiss a dialog; unsaved changes are discarded as before. Footers keep only each dialog's own actions, such as Save, Add to queue or Delete file. ZIP contents opened from Add download keeps Back to download.

The download status window no longer has a Cancel button. Select Pause to stop a transfer, then the X to close the window; the X alone hides the window while the download continues. The Download complete window closes with its X.

## 1.14.3 — 2026-10-19

Added a security policy covering private vulnerability reports, supported releases and security boundaries for downloads, automation and local MCP access. The README links to it, and the policy ships with the portable app, installer and source archive. The GitHub release guide now includes private reporting setup.

## 1.14.2 — 2026-10-19

Enlarged the X in shared dialog close buttons and centered the visible symbol inside its square outline. Hover, keyboard focus, and disabled controls keep their existing behavior.

## 1.14.1 — 2026-10-19

Settings now appears first in the Tools menu for quicker access. Other menu items keep their existing order.

Browser integration now shows the extensions-page address in a larger, high-contrast field. Select and copy the address directly, or use Copy extensions page, for Chrome, Edge, and Firefox.

Shared dialog headers now use a clearly outlined square X button with hover feedback. Browser integration no longer has a duplicate Close button at the bottom; use the X or Esc to dismiss it.

## 1.14.0 — 2026-10-19

### Antivirus settings and additional scanners

Antivirus settings now follow the selected scanner, with provider-specific help, an explicit setup check, and app shortcuts only for the relevant external scanner. Microsoft Defender, ClamAV, and custom command-line scanners retain their existing result handling.

Added Kaspersky and Bitdefender consumer scan requests through their English Windows Explorer scan actions. These integrations require a standard installation and an individual scan command exposed by Explorer; missing, ambiguous, localized, or unsupported menu actions fail without opening the downloaded file. Live scan results must be reviewed in the antivirus app. A successful handoff never means No threats found.

Single and Batch share the same review controls. External batches pause after every request, including failures, for retry or confirmation before continuing. Stop batch cancels remaining requests; scans already handed to the antivirus must be stopped in that app. Opening after review still rechecks the file and scanner settings.

## 1.13.4 — 2026-10-19

### Single and batch antivirus scanning

Tools → Antivirus Scan now opens one dialog with Single and Batch tabs. Choose one completed download in Single, or select several files in Batch. Both modes use the configured scanner, show results and support cancellation. Scan results remain attached to each download, and Malwarebytes requests still wait for manual review. Switching tabs keeps the dialog and backdrop steady.

## 1.13.3 — 2026-10-19

### Smooth website grabber tabs

Switching between Find downloadable files and Offline website now keeps the same dialog open. The backdrop no longer disappears or fades again, preventing the whole application from flashing when changing tabs. Each tab keeps its existing settings and results.

## 1.13.2 — 2026-10-19

### Safer release packaging

Source packages now use an exact reviewed file inventory and reject unexpected files, sensitive filenames, recognizable credential content and linked paths. The public localhost test certificates and required FFmpeg build logs are included only when their reviewed checksums match.

Public downloads and their checksum manifest now go into a dedicated version folder, separate from development installers and private portable profiles. Packaging and checksum generation reject unexpected files in that folder. Existing downloads, settings and browser registrations are preserved.

Corrected a download test that could check its destination before temporary recovery-file cleanup finished.

Shortened the README into a quick start. The detailed reference remains available in the documentation and is included with the application packages.

## 1.13.1 — 2026-10-19

### Open-source release licensing

XDownloader's original application, browser extension and documentation code is now available under the MIT license. Included third-party software and fonts retain their original licenses and attribution.

The Windows packages now include dependency notices and source archives for MPL-covered components. The bundled FFmpeg helper is built from pinned FFmpeg and x264 sources; its complete source archives, build recipe, license texts and build records are included with both the portable app and installer.

Added an explicit unsigned GitHub release packaging option, separate from local test builds. Public artifacts identify their unsigned status and include SHA-256 checksums. Video downloads continue to merge local tracks without re-encoding.

Corrected malformed filename placeholders in the Ukrainian signature warning and Swedish uninstall confirmation.

## 1.13.0 — 2026-10-19

### Italian and Romansh

Added Italiano and Rumantsch Grischun to the desktop app, offline Help guide, Windows installer and Chrome, Edge and Firefox extensions. Together with the existing German, Swiss standard German and French choices, this covers the four Swiss languages requested.

Automatic Windows and browser language selection now recognizes Italian (including it-CH) and Romansh (rm-CH). The language picker offers nineteen choices plus System language; unsupported languages continue to use English. Existing language preferences, downloads and browser registrations are preserved.

## 1.12.0 — 2026-10-18

### German, French, Swedish, Norwegian and Swiss German

Added Deutsch, Français, Svenska, Norsk bokmål and Deutsch (Schweiz) to the desktop app, offline quick guide, Windows installer and Chrome, Edge and Firefox extensions. The Swiss German option uses written Swiss standard German (ss instead of ß). Swiss French locales use French.

Windows and browser language detection recognizes German, French, Swedish and Norwegian Bokmål, including de-CH, fr-CH, nb-NO and no-NO. Unsupported languages continue to fall back to English. Select a language in Settings → Appearance → Language or the extension's Browser options.

## 1.11.0 — 2026-10-18

### Eight additional languages

Added Japanese, Korean, Vietnamese, Thai, Polish, Russian, Ukrainian and Arabic to the desktop app, offline quick guide, Windows Setup and browser extensions. Choose a language in Settings → Appearance → Language or the extension's Browser options. System/browser language detection recognizes the new languages and continues to use English for unsupported languages.

Added installed Windows font fallbacks for Japanese, Korean, Thai and Arabic. The browser extension and Setup use right-to-left layout for Arabic; the native desktop retains its existing layout. Filenames, URLs, commands, saved data, script output and raw technical errors keep their original text. Missing translations fall back to English.

## 1.10.0 — 2026-10-18

### Four interface languages

Choose English, Simplified Chinese, Traditional Chinese or Malay in Settings → Appearance → Language. The desktop interface and offline quick guide follow your selection immediately and remember it across restarts. Windows language detection and English fallback are included; existing downloads and preferences are preserved.

The Chrome, Edge and Firefox extensions include the same languages, with a separate selector under Browser options. Popups, link and login reviews, context menus and video buttons are translated. Windows Setup and its uninstaller also offer all four languages; a fresh installed profile inherits the setup language while upgrades preserve your saved choice.

Chinese text uses available Windows fonts. CLI/API identifiers, user content, script output, raw technical errors and historical release notes retain their original text. See docs/localization.md for language selection and translation maintenance.

## 1.9.1 — 2026-10-18

### Prevent overlapping Malwarebytes scan requests

Malwarebytes batches now pause after each request so you can check its result before choosing Scan next file. If Malwarebytes reports that another scan is in progress, wait until it finishes and use Retry this file. The last file waits for Finish batch, and Stop batch still cancels the remaining requests. This prevents sending the entire selection while Malwarebytes is busy; its Explorer action acknowledges requests without reporting when scans finish. Defender and command-line scanners continue automatically.

## 1.9.0 — 2026-10-18

### Batch antivirus scanning

Tools → Batch antivirus scan lets you choose completed downloads, select all, follow progress and review each result. Stop batch or close the dialog to cancel its remaining work. Scans run one at a time, and saved results remain available with each download.

### Queue controls and menus

Download at once now accepts a typed value from 1 to 32. The app enforces a total limit of 32 active downloads across queues and preserves existing queue settings during the upgrade. Automation has moved from View to Tools, and the extra explanatory text has been removed from the queue completion menu. The Guide explains batch scanning and Clear finished.

About now has a centered close icon with subtle hover feedback and a clear keyboard-focus outline.

## 1.8.6 — 2026-10-18

### Release unused scan results from memory

The download details panel now keeps only the selected file's antivirus report in memory. Browsing scan results and clearing download history no longer retain old reports until the app closes. Saved scan history remains available when a download is selected again.

## 1.8.5 — 2026-10-18

### More reliable website file discovery

Grabber now uses GitHub's raw-file links for repository files and reads same-origin HTML fragments, including the ZIP assets on GitHub release pages. Fragments count toward the existing page and size limits, and duplicate file links appear once. The Guide includes a GitHub example for both file discovery and static offline capture.

Downloads now fall back to a full transfer when a server's range probe reports an unknown file size, instead of failing with “invalid digit found in string.” Such responses do not enable unsafe partial-file resuming.

## 1.8.4 — 2026-10-18

### Wider download status window

The Download status window now opens 30% wider, giving filenames, transfer details and segment rows more horizontal space.

## 1.8.3 — 2026-10-18

### Clearer download segments and toolbar navigation

Download status and Download complete now use neutral action buttons. YouTube, HLS and DASH status details show their actual video and audio segments, completed count and live bytes for the current segment, instead of a single generic file range. The segment map follows playlist order and the scrollable list shows completed, active and waiting parts. These video downloads still fetch one segment at a time; the status window and Guide explain that direct-file connection settings do not enable parallel video transfers.

Added Grabber beside Automation in the main toolbar and moved Logs beside Settings. All toolbar actions remain available in compact windows.

## 1.8.2 — 2026-10-17

### Complete Download Status window, unified Guide menu, toolbar & sidebar refinements, and updated Logs page

Upgraded the Download Status window with instant tab switching across `Download status`, `Speed limiter`, and `Options on completion`, an IDM-style summary card (`Status`, `File size`, `Downloaded`, `Transfer rate`, `Time left`, `Resume capability`), an action row directly beneath the overall progress bar (`<< Hide details` on the left, `Pause`/`Resume` and `Cancel` on the right), and an expandable connection details section with a visual multi-segment start-position bar and live per-connection table (`N.`, `Downloaded`, `Info`). When a download completes, the window switches to a dedicated `Download complete` dialog showing the exact byte count, source `Address`, `The file saved as`, `Open`, `Open with…`, `Open folder`, `Close`, and `Don't show this dialog again`.

Consolidated the Help menu so all documentation topics—including Lua scripting and MCP integration—open from Help → Guide, while keeping quick-access guide buttons on the Scripts and MCP pages. Renamed Exit XDownloader to Exit across the Tasks menu, tray menu, and queue completion options.

Added a Queues button to the main toolbar, matched the MCP toolbar button width to adjacent navigation controls, and moved Queued and Failed directly into the sidebar Downloads filter list while removing duplicate status filter and appearance items from the View menu. Redesigned the Logs page with a structured header, severity summary badges, recessed log console, and color-coded level badges (blue Info, amber Warn, and red Error).

## 1.8.1 — 2026-10-17

### Stop downloads from the main window

Added Stop for selected downloads and Stop all to the toolbar, with matching Tasks and download-menu actions. Stop keeps saved progress and closes the stopped files' status windows. Stop all covers every queue, including files started immediately, without deleting completed files or changing queue schedules. Resume stopped files when ready.

Pause all is now in Tasks so the toolbar stays compact. The Guide explains the difference between pausing queues and stopping individual downloads.

## 1.8.0 — 2026-10-17

### Download status windows

Follow a download in its own compact window with progress, downloaded size, speed, estimated time remaining, and current activity. The window uses the same cards, colors, and controls as the rest of XDownloader. Connecting, checking saved progress, merging video, verifying, and saving are reported by the running download worker.

Double-click a download or choose Download status from its menu. Single downloads started manually open their status automatically; turn this off in Settings → Downloads. Batch downloads, queue starts, CLI commands, and automation stay in the background. Windows continue to track their own files when you change the main queue or view.

Pause and resume from the window, or use Stop to pause and hide it while keeping saved progress. Hide, Escape, and the close button leave the download running. Completed downloads offer Open file and Open folder. Expand details for resume support, transfer ranges or media segments, source, and destination. Unknown sizes and unavailable estimates are shown honestly.

## 1.7.1 — 2026-10-17

### More reliable offline copies

Fixed images and stylesheets being skipped when the same URL also appears as a clickable page link. Successfully captured resources no longer produce false omission notices for another use of the same URL.

Offline SVG styles now handle text split across XML sections and character references before removing online dependencies. CSS namespace names are preserved so matching styles still apply. SVG marker references are rewritten, and inline SVG animations are disabled so they cannot restore online links after capture.

## 1.7.0 — 2026-10-17

### Browse saved websites offline

Website grabber now offers an Offline website mode. Save linked HTML pages, stylesheets, images, icons and fonts into a separate folder, then open index.html to browse without the source website. Page links, CSS imports, background images and responsive images are rewritten to local files. Shared resources are saved once, and distinct query URLs remain separate.

Choose the link depth, page and size limits, and whether to include assets from other websites. Stop capture keeps the pages already received as a partial copy. The capture report explains skipped links, missing resources and limits; uncaptured page links lead to that report. Existing files, download history and saved discovery projects are preserved. The configured HTTP/HTTPS proxy is used throughout.

This captures static UTF-8 pages. Scripts, forms, embedded pages, sign-in and live services are disabled in the offline copy. JavaScript-only sites are not reproduced as working applications. Help → Guide explains the workflow and limits.

## 1.6.1 — 2026-10-16

### Safer portable packaging

Portable releases now come only from a fresh, versioned archive. Updating the stable local test copy requires an explicit packaging option and keeps its queue history, diagnostics, browser registration and downloads clearly separate from distributable files.

## 1.6.0 — 2026-10-16

### Enterprise logins and consistent proxy routing

Added NTLM and Negotiate (Kerberos / NTLM) choices for direct-file logins and HTTP proxy logins. Enter a domain username and password; Windows performs the handshake using only those credentials. Website logins stay tied to their server, proxy logins stay separate, and passwords remain in Windows Credential Manager. Negotiate selects Kerberos when the domain and server support it, with NTLM fallback.

Connection settings now also apply to HLS/DASH previews, media segments, YouTube lookups and refreshes, and manual or scheduled website scans. New operations take a fixed route snapshot. Failed custom proxies never switch to direct connections. FTP/FTPS remains direct. Enterprise authentication requires Direct or a custom HTTP proxy; automatic System proxy discovery is not supported for enterprise logins. Existing Basic-auth HTTPS and SOCKS proxy support is unchanged.

This build also includes the idle Main queue auto-start, Start immediately download actions and the redesigned MCP controls from 1.5.0 and 1.5.1. Help → Guide explains the new login and proxy choices.

## 1.5.1 — 2026-10-16

### Clearer MCP controls

Refined the AI connection page with a clear server status and start/stop action, aligned settings, explanations beside both access choices, and a dedicated connection card. Copy the server URL directly from its field, even before starting, or copy the suggested first prompt for your AI. Authenticated client configuration, access-header copying and connection checks remain available while the server is running. Compact windows scroll to keep the controls readable.

## 1.5.0 — 2026-10-16

### Start downloads without managing the queue

Adding a file or reviewed video now starts an idle Main queue automatically when it has no schedule. Completed history no longer leaves the next download stuck behind an old queue pause. Existing waiting work, custom queues, schedules and individually paused files retain their controls.

Download right-click and three-dot menus now include Start immediately, including for selected files. It starts the existing file ahead of its queue, even when the queue is paused, scheduled or at its usual file limit. Saved progress, file identity and queue order are preserved; other files and schedules are unchanged. The overall eight-download limit and data quotas still apply. Pause, Pause all or pausing its queue cancels the override, and it is not restored after restarting the app.

Waiting downloads now show Queue paused when that is what is blocking them. Help → Guide describes automatic and immediate starts.

## 1.4.0 — 2026-10-16

### Recover expired links using the browser

Update download link can open the original webpage and wait for the same file to be downloaded again in Chrome, Edge or Firefox. The extension pauses the matching browser copy, sends the fresh URL to the existing download and brings the saved-data check into the app. Confirm before resuming or restarting. Cancellation releases the browser copy; successful updates preserve the download's identity, filename, folder and queue position. Automatic capture can remain off. Reload the updated extension to use recovery.

### Connection settings for each website

Settings → Download connections now provides a default per-file limit and website overrides, including optional subdomains. Choose up to 32 connections, or 1 for sites that reject parallel requests. Redirects respect the stricter matching rule. Pause and resume active files to apply changes, including to downloads with existing partial files. FTP and video streams keep their existing transfer behavior.

### Shut down after queue completion

Added Shut down computer to the queue menu's When queue finishes choices. This optional, one-time action waits for successful completion and shows a cancellable 60-second countdown. Other unfinished downloads, scans, scripts, commands or open dialogs cancel it. Windows is asked to shut down without forcing other programs to close. The option starts off and is not restored after exiting the app.

Help → Guide includes instructions and limits for all three features.

## 1.3.1 — 2026-10-16

### Cleaner Logs workspace

Grouped search, severity and source filters, auto-refresh and the log console into one bordered card. The event count now sits beside the Logs heading and shows matching versus total events when filtered. Removed repeated descriptions and update timestamps, while keeping read errors and notices about older or skipped entries visible. Refresh and reading indicators stay in a fixed slot so the console does not shift while viewing logs.

## 1.3.0 — 2026-10-16

### MCP controls in the app

Added an MCP page on the toolbar, in Tools → MCP control and in Settings. Start or stop the localhost server, choose its port, limit AI access to viewing or allow changes, and optionally start it with XDownloader. Settings are saved for this copy of the app. MCP is off by default and new desktop settings start with view-only access.

Copy the client configuration, server URL or private access header directly into your AI client. Check connection verifies authenticated access over HTTP. The page shows startup, shutdown and port errors, links to the setup guide and logs, and keeps connection secrets out of the visible page and diagnostic logs. The app owns this server: it keeps running in the tray and stops when XDownloader exits. Stopping MCP does not pause downloads already started. The existing terminal server remains available.

## 1.2.0 — 2026-10-16

### Local MCP integration

Added a localhost HTTP MCP server through idm-ex-cli mcp. Compatible AI clients can inspect downloads, manage queues, add and pause/resume files, inspect automation rules, and run or stop saved Lua/PowerShell scripts with retained logs. Commands use the app's existing scheduler and durable receipts. A read-only mode is available. The server stays running when clients disconnect; pending commands support cancellation, and claimed commands can be checked through their receipts.

Help → MCP setup explains connection and usage. The mcp-config command generates the localhost URL and private connection token for the current profile. Current MCP discovery and older initialization-based clients are supported over Streamable HTTP, with loopback-only binding, host/origin checks and Windows-protected token storage. The bundled AI guide is also available through get_usage_guide, with examples for downloads, scripts, retries and completion checks.

Refined Create new queue, Rename queue, Schedule queue and Add batch dialogs with unified bordered card layouts, dedicated modal sizing and compact footer spacing across all dialogs.

## 1.1.4 — 2026-10-16

### Automation alignment, selection fixes and streamlined dialogs

Aligned script setting labels, text fields and dropdowns, with matching Name and Language columns. Labels stay with their controls when the window is narrow, and long script and queue names stay within their pickers. Script names now use the same 64-character limit as saved scripts.

Choosing the current trigger again preserves its interval and queue. A removed trigger queue is identified correctly instead of appearing as All queues. Long rule names no longer overlap timestamps in Run history; hover shows the full name.

Streamlined Browser integration, Download folders, Speed limits, Data quotas, Preview video and Website grabber dialogs with bordered card layouts, concise non-redundant descriptions, inline status badges and compact destination controls.

## 1.1.3 — 2026-10-16

### Automation workspace and desktop UI polish

Redesigned the Automation page with a segmented sub-navigation bar for Rules, Scripts and Run history, an active-rules status badge and a right-aligned contextual guide button.

Rule cards now display evaluation priority numbers (`#1`, `#2`), workflow type badges (`ROUTING` and `QUEUE CHAIN`) and structured `WHEN → THEN` condition and action pills. Run history entries now render as structured status cards with severity badges, rule names and timestamps. The Automation rule dialog groups trigger and action settings into numbered cards and uses XDownloader's emerald accent palette across modal headers and primary actions.

Refined Automation → Scripts into a structured workbench card with a unified action and script-selector header, compact two-row trigger and queue scope controls, a language-badged code editor and a docked Run logs console card with run status badges. Enhanced the Downloads header with a live queue status indicator and concurrency summary.

## 1.1.2 — 2026-10-16

### Dedicated Lua guide

Added Help → Lua guide and a Lua scripting topic in the offline Guide. The Lua editor's guide button opens it directly. The walkthrough covers creating, saving and running scripts, Lua basics, a sample PDF download, automatic completion triggers, coloured logs, errors and the XDownloader Lua API. Each example has Copy script. Opening the guide keeps unsaved editor text, and the packaged documentation includes the same instructions.

## 1.1.1 — 2026-10-16

### Toolbar navigation

Moved Automation and Logs beside Scheduler in the top toolbar. The sidebar now contains download filters, file types and queues. The toolbar stays visible on every page, with matching hover effects and a highlight for the open Automation, Logs or Settings page. Buttons fit the minimum window size. Help → Guide and the packaged documentation describe the new locations.

## 1.1.0 — 2026-10-16

### Script automation

Automation → Scripts now has an editor with Lua selected by default and optional PowerShell, Save, Run and Stop controls, configurable timeouts and saved, colour-coded text logs. Lua is built in; no separate installation is needed. The editor includes working examples and keeps unsaved changes during live updates. Existing PowerShell scripts retain their language.

Scripts can run manually, at app startup, on a recurring interval, when downloads finish or when a queue completes. Automatic triggers are off for new scripts. The app must be open or running in the tray.

Lua's `xd` API can add downloads, inspect status and control queues; `event` provides trigger details. PowerShell uses `Invoke-XDownloader` and `$Event`. Lua has a 64 MiB VM memory limit and no shell/file/module loaders; PowerShell remains available for general Windows automation. The CLI also supports saving scripts, enabling triggers, starting and stopping runs, and reading run history and output.

Runs use a saved revision, never overlap another run of the same script, and are limited to four concurrent scripts. Stop, timeouts and app exit terminate script child processes. Interrupted runs are recorded without replaying them after a crash. Logs retain the latest 100 finished runs and up to 128 KiB output per run.

Help → Guide and the packaged automation reference include script examples, trigger behaviour, cancellation limits and troubleshooting. The app, CLI, installer and all browser extension packages now share version 1.1.0.

## 1.0.1 — 2026-10-16

### Release history and version visibility

Added Help → Changelog alongside Guide and About. The same release notes ship with the portable app and installer.

About, CLI help, CLI --version and Windows executable properties now show the full build version. Chrome, Edge and Firefox extension packages use the same release number.

Packaging checks the application version, lockfile, browser manifests, latest changelog entry and executable version metadata before producing a release. The project now documents a version bump and release note for each delivered update.

### Recent improvements included

The CLI can add and inspect downloads, manage queues, pause or resume jobs and configure automation rules. Commands return JSON for scripts and can start the desktop when needed.

The Automation page can route new downloads by site or file type, apply speed limits and start another queue after completion. Rules have enable switches and a persistent run history.

Help → Guide provides offline instructions, topic navigation and copyable PowerShell examples. It covers downloads and recovery, browser integration, queues, schedules, automation, CLI usage, settings and diagnostics.

### Release history note

This is the first release with a maintained changelog. Earlier development updates reused 1.0.0, including the recent CLI, Automation and Guide work described above. Those earlier builds do not have separately recorded release numbers.
