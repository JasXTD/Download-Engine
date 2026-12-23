# Download Engine guide

Open Help → Guide in Download Engine, or press F1 when no dialog is open. This guide
is included in the application and works offline. Choose a topic to get started.

Windows, macOS and Linux share the interface and download engine. For native
installation, runtime libraries, credential storage and platform-specific limits,
read the bundled [macOS/Linux guide](cross-platform.md). Tray, clipboard offers,
Windows startup and completion power actions are Windows-specific.

## Getting started

### Toolbar and details

Commands that do not fit on the toolbar appear under More. Choose More → Customize toolbar to pin the optional actions you use; pinned actions remain in More when the window is too narrow. Your choices are remembered. Extensions, Logs and guide pages use compact navigation; Download list returns to your files without changing selection or filters.

Drag the top edge of the download details panel to adjust its height. The app remembers your choice and keeps room for the file list. On short windows, the default details panel shows a compact summary. Open the download status window for larger progress, speed and time remaining.

### Preferences

Open Preferences from the toolbar, Tools → Preferences or the tray menu. The popup has seven categories and leaves your current page in place. Appearance includes the theme, language and table layout; Downloads has status-window, folder and transfer-limit choices; Connection has proxy and per-site connection settings; Browser & AI has browser setup, clipboard capture and MCP; Antivirus selects a scanner; Torrents controls torrent downloads, uploads and DHT; Startup & tray controls Windows startup and notifications.

Use Save to apply pending changes, or × or Escape to discard them. While changes are unsaved, a click outside Preferences is ignored, so a stray click cannot discard them. Themes preview while you edit. Changing the language takes effect after Save. Reset restores defaults for the current category only and also waits for Save. Table-column edits return to the parent draft. Detailed folder, connection, speed, quota, browser, MCP and antivirus editors have their own explicit saves; closing them returns to Preferences without losing your draft. Closing Preferences does not undo a change already saved in one of those editors. A notice in Preferences confirms when an advanced dialog has saved its changes.

### Custom themes

Open **Preferences → Appearance → Custom**. Choose **Aurora**, **Neon
Courier**, **Reactor Night**, or **Moonveil**. The artwork fills the whole window,
behind the toolbar, sidebar and download list. The selected theme previews
immediately; **Save** keeps it and **Cancel** restores your previous appearance.
**Reset** restores the category defaults only after you save.

Use **Background strength** to soften the artwork and **Accent** to choose a
control color. Strength works the same for included and imported pictures; bright
pictures get a darker overlay so text stays readable. Very dark accents are lifted
to a readable shade, and the color picker notes when that happens. Menus, dialogs
and code editors retain solid surfaces. System, Light and Dark work as before.

**Choose image…** imports a PNG or JPEG, up to 16 MiB and 16 megapixels (at most
8192 pixels on either side). The app resizes large images to at most 2048 pixels
per side and stores a copy under the active profile's `data/themes` folder. You
can move the original afterward. The picture appears as the **Your image** card,
so you can return to it after trying a preset. **Remove image** clears it; Save
then deletes the app-owned copy. Imports stay local; no images are uploaded.
Cancelled imports are removed, and replacing a saved image removes the old
app-owned copy. A missing or damaged image falls back to the dark surface
and shows a message to select another image.

All four included backgrounds work offline. Moonveil features a lunar sorceress
with silver hair and violet magic. The illustrations are bundled with the app.

### Your first download

1. Choose Add URL, or press Ctrl+N. Paste a direct link to a file.

2. Choose the queue and destination. Leave the filename blank to use the name from the link or server. Automatic folders sort new downloads by file type.

3. Choose Start download. An idle, unscheduled Main queue starts automatically. For a paused or scheduled queue, choose Add to queue; you can then right-click the file and choose Start immediately, or start the whole queue from Manage queues.

4. Watch progress in All downloads. When the file is Completed, use Open folder or the three-dot menu to open it.

You can also paste a public WeTransfer short link (`we.tl`) or transfer link
(`wetransfer.com/downloads/...`). Download Engine saves the whole transfer as
supplied by WeTransfer, usually a ZIP for multiple files. Protected transfers
requiring a password or identity verification are not supported. Resume and
multiple connections depend on the file server; generated archives may restart
from the beginning after a pause. The existing browser Send link action works
without a WeTransfer-specific extension update.

### Find your way around

The sidebar filters downloads by status, file type or queue. Manage queues controls groups of downloads. In the top toolbar, Extensions contains your installed extensions, scripts, rules and run history; Grabber beside it finds website files and saves offline websites. Logs contains application diagnostics and sits beside Preferences at the right end of the toolbar.

The queue line above the list also offers Start queue or Pause queue. Start queue runs that queue immediately and overrides its schedule; use the Scheduler page to restore scheduled operation. These controls affect the queue, while Resume and Pause in the toolbar affect selected files. Hover a file's status to read its full label, retry explanation or reported error without opening its details. Compact windows give filenames extra space; explicitly resized columns keep their saved widths and can scroll horizontally. Hover a shortened column heading to read its full label and the reorder/resize hint.

Tasks contains download actions. View changes the current page and list options. Tools opens settings, browser setup, **Download video** and the website grabber. Help contains this Guide, Changelog, Check for updates and About. Changelog shows release notes newest first; About shows the full installed version and a link to the official GitHub repository. Choose Help → Check for updates to compare your installed version with the latest stable public GitHub release. By default, Download Engine also checks once in the background whenever the program opens. A newer stable release shows Get update and Later; Get update opens the official GitHub release page. Dismissing the prompt keeps the current version and does not interrupt downloads. Offline or failed launch checks stay quiet. Turn off Check for updates on launch in Preferences → Startup & tray to disable automatic checks. This setting does not start the app with Windows. Checks respect your proxy settings, and manual checks can be closed while loading. Open release page takes you to GitHub to choose an installer or portable package; the app does not install updates automatically. If the check fails, use Check again. Open Legal & licenses to read or copy the application’s MIT license and bundled third-party notices offline; Back to About or Escape returns to the information card. License texts retain their original language and wording.

### Useful shortcuts

Ctrl+N opens Add URL. Ctrl+F searches downloads (or logs when the Logs page is open). Ctrl+click selects multiple downloads; Shift+click selects a range. Escape closes dialogs or clears the active search. F1 opens this guide when no dialog or menu is open.

## Downloads & recovery

### Convert local media files

When an audio or video download finishes, click **Convert** in the **Download complete** window to open the converter with the saved file selected. To choose other files or convert a batch, open **Converter** on the toolbar (under **More** on narrow windows) or from the **Tools** menu, then click **Choose files**.

Under **Output format**, choose **MP3** or **WAV**. For MP3, **Bitrate** offers 128, 192, 256 and 320 kbps. The default is 192 kbps. WAV saves uncompressed 16-bit PCM. Both formats use the first audio track and produce 44.1 kHz stereo. Supported inputs include WAV, FLAC, MP3, Ogg, M4A, MP4, MKV and WebM with a decodable audio track.

Each output is suggested beside its source. If `clip.mp3` already exists, the converter suggests `clip (2).mp3` or the next available number. For one file, **Save as…** lets you change its name and folder. For a batch, **Choose a folder** puts all outputs in one place.

To convert the same batch at a second MP3 bitrate, select the new bitrate and click **Convert** again. The converter chooses available filenames and keeps the first set of recordings.

Review the names and click **Convert**. For a file selected through **Download complete**, the app rechecks its saved location, checksum status and antivirus result before it starts encoding. The list shows the outcome for each file. If you cancel a batch, completed files are kept. Existing files are preserved. Conversion requires a self-contained local input with a decodable audio track.

### Add one file or a batch

Add URL accepts direct HTTP, HTTPS, FTP and FTPS links. Tasks → Add batch accepts one link per line. Choose a queue and destination before adding the files.

On Windows, choose a destination that supports the Internet-zone mark and hard links, such as an NTFS drive. The app checks the destination before transferring data, including when the chosen subfolder has yet to be created. Torrents use a rename to save their files and require the Internet-zone mark on Windows.

For numbered files, such as img001.jpg to img100.jpg, choose From a pattern in Add batch. Enter the link with one * where the number goes, for example https://example.com/photos/img*.jpg, then From and To. Zero padding Auto pads every number to the longer of From and To, so 1 to 100 gives 001 to 100; choose Off for no zeros, or a fixed number of digits. From and To can also be single letters, a to z or A to Z. The preview shows how many links you will get and the first and last one. The * must be in the path or query of the link, and From must not be greater than To. Generated links get the same checks, queue and folder as a pasted list, and one batch holds up to 1,000 links. Link list keeps your pasted links while you use a pattern, and dropped links always open in Link list.

To add links while Download Engine is minimized or in the tray, turn on View → Floating drop box, or Floating drop box in the tray menu. A small box with the Download Engine icon then stays on top of other windows. Drag a link from your browser or another app onto it: one link opens Add download with the link filled in, and several open Add batch. Nothing starts until you add them. Drag the box to move it; it keeps its place and stays on screen. Double-click it to open Download Engine, or right-click it to open Download Engine or hide the box. Using the box never takes focus from the app you are working in.

Expand Advanced for an expected SHA-256 checksum, login and ZIP preview. Enable Use login to enter credentials directly. Supply credentials only when that server requires them. For a company file server, select NTLM or Negotiate and enter DOMAIN\username or user@domain plus the password. Negotiate uses Kerberos when available and may fall back to NTLM. The app does not automatically send your current Windows account. You can also pause an existing file and open Authentication to change its login; changing credentials after partial data was saved requires a confirmed restart. Remote file-server logins require HTTPS.

To check several completed files, select their queue and open **Tasks → Verify checksum file…**. You can also drop one local checksum file onto the download window. It accepts `SHA256SUMS`, `SHA256SUMS.txt`, `*.sha256` and the versioned release manifests `SHA256SUMS-<version>` and `SHA256SUMS-MSIX-<version>`. The preview matches the final saved filename in that queue. Duplicate names, missing matches and entries that disagree with an existing expected checksum stay unselected. Choose **Verify selected files** to read the files. Each result is recorded separately. Cancelling keeps completed results.

The checksum file accepts UTF-8 GNU-style SHA-256 lines, with two spaces or a space and an asterisk before the filename. Relative subfolders are accepted as labels. The app reads each file from its saved download location. The limit is 1 MiB and 10,000 entries.

On Linux and macOS, the app rechecks the file’s identity, size and timestamps before saving its checksum. If any of these changed during verification, the app reports the change and keeps the previous result. Run verification again after the other program finishes.

### Pause, stop, resume and recover

Select a download and use Pause or Resume. The idle, unscheduled Main queue starts when you add or resume a file. Custom or scheduled queues retain their chosen start times. A queue with existing waiting work stays paused until you start it or choose Start immediately for a file.

Stop on the toolbar stops the selected active or waiting files and closes their status windows. Stop is also in each download's right-click and three-dot menus; selecting several files offers Stop selected. Stop all on the toolbar or in Tasks stops current and waiting downloads across every queue, including files started immediately. Both keep saved progress and leave stopped files Paused until you resume them. Queue schedules and future downloads keep their existing settings. Completed files are untouched.

Tasks → Pause all pauses queues and their active downloads, including files started immediately. Starting those queues again continues their waiting work. Stop all marks the existing files individually Paused, so starting a queue does not resume them; choose Resume or Start immediately for those files.

Right-click a queued, paused or failed download, or open its three-dot menu, and choose Start immediately to run that file without opening Manage queues. The existing file keeps its saved progress and queue position. This one-run override bypasses its queue's pause, schedule and usual file limit, but still respects the app's overall 32-download limit and data quotas. Other queued files stay unchanged. Pausing or stopping the file, Pause all, Stop all, or pausing its queue cancels the override; restarting the app also clears it. Selecting several files offers Start selected immediately.

Download Engine saves partial progress. After an interruption, resume the download; reuse of partial bytes depends on the server supporting ranges and the file still matching its saved metadata. An expired link may need Update download link in the download menu. Read the reported error before retrying.

For an expired or changed link, Update download link checks whether saved data can be reused and offers Update and restart when needed. Recovery cannot guarantee that every server or expired URL will support resume.

If a resumed file link returns a sign-in page or a different file, Download Engine keeps the partial download. On servers without range support, it reads from the beginning and compares the saved bytes before appending. Use **Update download link** for an expired link or **Restart** to accept a new version.

For a partially saved HLS or DASH video, **Resume** checks that the server still has the same saved segments before fetching the missing ones. Servers without strong version tags may need to send those segments again, which counts toward your data quota. Once every segment is saved, Download Engine can verify and assemble the video offline.

### Download status window

Double-click a download, press Enter on a selected download, or choose Download status from its right-click or three-dot menu. A separate window shows progress, downloaded size, speed, time remaining, and what the worker is doing. It stays on that file even when you switch queues or pages. Show details includes resume support, transfer ranges or saved video segments, source, and destination.

Single downloads started manually, including browser handoffs and reviewed videos, open their status automatically once running. Turn this off in Preferences → Downloads → Download status window. Batch downloads, queue starts, CLI and automation stay in the background.

Pause keeps the window open. Resume or Start immediately starts only that file, respecting the app's active-download limit and data quotas. To stop a transfer and close its window, choose Pause, then the close button. Saved progress is kept, although servers without resume support may need to start again. Hide, Escape and the close button alone leave downloads running.

For a completed file, choose **Open** to use the default application or **Open folder** to see where the file was saved. On Windows, **Open with…** lets you pick an application. If you enabled antivirus scanning, both **Open** and **Open with…** require a fresh scan and your confirmation before the file opens or the application chooser appears.

The status window's **When done → Open file when download finishes** option is off by default and is not saved between sessions. Leave it unchecked to keep downloaded files from opening automatically. The status window itself only displays transfer information.

Unknown file sizes cannot show a percentage or time estimate. Video progress counts completed segments, so its percentage may advance in steps. Receiving every byte is followed by assembly, verification or merging; Completed appears only when the file is ready.

For an ordinary file saved as one complete part on the same drive, finishing verifies and saves that file without writing another full copy. Multi-part files and files saved to another drive still need assembly or copying. SHA-256 verification remains active. Pause during finishing keeps the downloaded parts; resuming verifies or assembles them again. If the app closes after the finished file was saved but before completion was recorded, it recovers that same file without creating a duplicate.

**Waiting for disk space** shows the folder, required bytes and available bytes. Known-size direct downloads check the cache and destination, including any final copy that must coexist with the parts. A waiting job frees its queue slot. When space becomes available, an eligible download resumes according to its queue schedule. If a direct HTTP download received the whole file before the save failed, it can finish offline, even after you reopen the app or reach your data quota. For parallel downloads, the app checks each saved part against its SHA-256 before publishing the file. If a part changed, choose Restart to fetch a fresh copy. A partially received stream that requires a fresh download stays paused for manual review. You can also pause a waiting job yourself.

Show details displays a position map and per-connection progress for direct files. For YouTube, HLS and DASH, it shows the video and audio segments, completed count, active connections, and each active segment's received bytes. The video map follows playlist order; each segment has equal width because its final byte size may be unknown. Hover for details or scroll the segment list. Resume keeps every verified complete segment, including ones that finished out of order, and restarts unfinished segments.

Video downloads use up to four parallel connections after the first segment or initialization data has been verified. Preferences → Connection → Download connections also controls video downloads: a lower global or matching website limit reduces video concurrency, while values above four do not raise its safety cap. Pause and resume to apply changes to a running download. Direct HTTP/HTTPS files continue to use parallel ranges when the server supports them and provides a strong file validator. Video segments and simultaneous network connections are different counts. Server limits, disk speed, quotas and configured speed limits can still constrain throughput.

### Find a fresh link using your browser

Pause the failed or expired direct HTTP/HTTPS download, then open its menu → Update download link. Under Find a fresh link in the browser, enter the original webpage and choose Open page and wait for link. New links added through the extension remember the source page when the browser provides it; older downloads may need you to paste that page.

Use Chrome, Edge, Brave or Firefox with the updated Download Engine extension. If needed, open the extension popup and choose Allow recovery access. Automatic download capture can stay off. Click the same file's download link on the webpage. The extension looks for a new download with the same filename and known size. Browser-added suffixes such as “ (1)” are accepted. A renamed file or a server with unknown size may require pasting its fresh URL manually.

Check the offered URL. Another file can have the same name and size. If the new site differs from both the original download and the recovery page, the app waits for you to choose **Check link** before contacting it. If a redirect leads outside those sites and the one you approved, the app stops before contacting the new site, even on resume. Find a fresh link in the browser or paste the final file URL you trust.

The browser copy pauses while Download Engine checks the saved bytes. Review Update and resume, Update and start, or Update and restart in the app. Only confirming updates the existing download; its name, save folder and queue position are kept. Confirming wakes an idle, unscheduled Main queue. Other paused or scheduled queues keep their start policy; use Start immediately on the file to run it ahead of that queue. The browser copy is cancelled only after the app saves the update. Cancelling review or exiting the app releases that copy back to the browser. If the app disappears unexpectedly, recovery expires; the extension rechecks while it is running and on its recovery alarm. If browser permissions were removed, use Resume in the browser's Downloads list.

Recovery waits up to 30 minutes. It does not import fresh cookies or login details, handle video playlists or FTP, or bypass access restrictions. Sign-in-only links can still need the existing browser-login workflow. Checking saved data uses download bandwidth.

### Choose connections for each website

Open Preferences → Connection → Download connections. The default is 4 connections per HTTP/HTTPS file. Choose 1, 2, 4, 8, 16 or 32, then optionally add website overrides such as downloads.example.com. Enter a hostname only. Enable Include subdomains when the rule should also cover its child domains; the most specific matching rule wins. If both the original and redirected file hosts have rules, the lower limit applies. If only one has a rule, that rule applies; otherwise the default applies.

Use 1 for servers that reject parallel requests. More connections do not guarantee higher speed. Small files and servers without range support use one connection. The limit applies to each file, not to all downloads from the same server together; queue concurrency controls how many files run at once. Pause and resume an active file to apply changed settings. Existing partial files remain resumable with a lower limit. FTP and video streams retain their own connection behavior.

### Download torrents

For a finished torrent, open its completion window and choose **Verify saved files**. While sharing, the same action appears under **Show details**. This reads the selected files using the cached torrent metadata and works with torrents switched off. The result counts verified and damaged pieces, missing files and files with the wrong size. **Partially verifiable** means a selected file shares a piece with a skipped file whose bytes are unavailable. Verification leaves the saved files and sharing settings untouched.

**V1, v2 and hybrid torrents (3.19.0):** Use the same Add download window for all three formats. Open a .torrent file or paste a magnet, review the file list and destination, then add it. A v2 magnet uses `xt=urn:btmh:1220` followed by the full 64 hexadecimal SHA-256 characters. A hybrid magnet may include both its `btih` and `btmh` topics. Browser extensions pass these links to the same review.

V2 downloads authenticate piece hashes to each file's SHA-256 root before trusting progress. Hybrid torrent files verify both hash formats and can exchange data with v1-only peers. A magnet containing only `btih` intentionally uses the v1 representation, so older peers can supply its metadata; a magnet containing `btmh` cannot silently fall back to SHA-1 verification. Pure v2 torrents require v2-capable peers.

File selection, pause/resume, Stop all, saved-progress recovery, optional peer encryption/uTP, and web seeds work with these formats. Known hybrid identities refer to one download. If two initially unrelated magnets later resolve to the same hybrid, the engine refuses the second active copy before starting file writers. Empty files within a torrent are supported; an entirely empty torrent is rejected. Corrupt or missing v2 hash layers are reported rather than downloaded without verification.

When you resume a partial torrent, Download Engine checks the saved pieces against the torrent's hashes and downloads any damaged pieces again. If the app closes after moving a finished torrent into your download folder, **Resume** verifies the selected files before marking it **Completed**. If verification fails, the files stay in place. You can restore a missing or changed file and resume, or choose **Restart** for a fresh copy.

After adding a v2/hybrid magnet, the profile requires 3.19.0 or newer. Keep the whole portable folder when upgrading. SHA-256 integrity does not make files trustworthy or hide your IP address; the existing torrent risk notice and sharing permissions still apply.

**Peer connection indicators (3.18.0):** Open a torrent’s status window, then **Show details → Peers**. The Connection column shows TCP or uTP and Encrypted or Plaintext for the actual negotiated connection. “Prefer encryption” can therefore show Plaintext. Encryption here means legacy MSE obfuscation; it does not hide your IP address or authenticate the peer. Unknown means the helper did not report a connection type.

**VPN / interface binding (3.18.0):** Connect your VPN first, then open **Preferences → Torrents → Torrent network**. Choose its interface and local address, enter the numeric DNS server IP supplied by your VPN/network, and Save. The DNS server must use the same IP version as that address. One local address is selected at a time; an IPv4 selection does not use IPv6 peers, and vice versa. Use **Refresh interfaces** if the adapter list has changed.

Binding covers torrent peers, incoming connections, trackers, DHT, web seeds and DNS. It never falls back to the system resolver or another interface. The helper stops and saves progress if the interface/address disappears. Reconnect, select the new address if it changed, then Resume. A temporarily unavailable saved selection stays blocked rather than being reset. Router port mapping is disabled while bound. Other downloads retain their existing settings. This selects an existing network connection; it does not create a VPN or verify a VPN provider’s encryption. Choose **System routing (not bound)** to stop binding future torrent sessions. A profile that enabled binding needs version 3.18.0 or newer, including after resetting the preference.


**Optional transports (since 3.17.0):** Preferences → Torrents → Transfers has three
options, initially off. **Peer encryption** offers Off, Prefer encryption (allows plaintext
fallback), and Require encryption (refuses plaintext). MSE is a legacy compatibility protocol;
it does not hide your IP address or authenticate peers. **Allow uTP connections** tries UDP
when TCP fails; this implementation uses CUBIC congestion control. **Use web seeds** allows
HTTP/HTTPS sources supplied by a `.torrent` file. Pieces still have to pass their torrent hashes.
Saved web seeds survive a restart; raw `ws=` parameters in magnet links are not imported.
Changing these options restarts the torrent helper after active workers settle.
Incoming UDP uses the incoming port when enabled; automatic UPnP forwarding currently covers
TCP only. All torrent transports stop while a proxy is enabled. Use Pause or Stop all to stop
transfers and retain verified pieces.

**Open from Windows (3.8.0):** In Preferences → Torrents, choose **Register this copy**, then **Choose defaults in Windows**. Select Download Engine for `.torrent` and `MAGNET`. Registration only offers the app as a handler; Windows keeps your current defaults until you change them. You can also use Explorer's **Open with** for a torrent file. The installer offers the same optional registration, initially unchecked. A portable copy must stay in the folder you registered; register it again after moving it.

Opening a torrent or magnet brings up **Add download**, whether the app was closed or already running. Enable torrents if prompted, review the files, queue and destination, then confirm. Nothing is added until you confirm. If another dialog is open, finish it first; up to eight external requests can wait. Cancel dismisses that review. Reopening an existing torrent shows its existing download instead of adding a duplicate. Unfinished reviews survive restart and expire after one day. If an older running copy cannot accept a request, close it and open the item again.

**Remove registration** takes this copy out of the offered handlers without changing other apps' defaults. It does not remove registration owned by another Download Engine copy. On older Windows versions, the defaults button may open the general Default Apps page; search for Download Engine there.

For an externally opened magnet, choose **Load file list** to allow the metadata lookup to contact peers, or **Add and choose later** to save it for a later selection. Opening the review alone does not contact peers, even if torrents are already enabled. Existing downloads are checked locally first.

Magnet metadata is fetched through the link's trackers first, so a private torrent's hash
does not reach public DHT before its privacy flag is known. If the link has no usable
tracker and its metadata is not already cached, Add download explains this and asks
first. **Search the DHT** looks up that one magnet on the public DHT: computers there see
which torrent you want and your IP address, but nothing announces your computer until the
file list confirms a public torrent. If the file list says the torrent is private, the
search stops; open the site's `.torrent` file instead. A search with no file list stops
after 10 minutes, and **Search again** starts another. The yes counts only for that magnet
and is kept with it if you choose Add and choose later. Nothing searches while **Find peers
without a tracker (DHT)** is off, and links from browsers, the clipboard or Explorer never
search on their own.

Profiles containing torrents, or saving sharing or incoming-connection options, now require Download Engine 3.9.0 or newer. Keep a profile backup before upgrading if you need to return to an older build. Simply enabling torrents without adding one or enabling those options does not itself upgrade the profile.

Torrents are off until you want one. Paste a magnet link into Add download, or choose Tasks → Open torrent file…, and the app asks first. Turn on torrents says yes and turns on the switch in Preferences → Torrents. Not now changes nothing: no helper starts, and nothing connects to anyone. To turn torrents off again, use the same switch. Running torrents pause, and their progress is kept.

When a magnet link is added, its file list has to come from other people, which can take a while. Add and choose later puts it in your list, and it shows Choose files when the list arrives. Nothing downloads until you choose.

A torrent connects your computer directly to other people, so they can see your IP address and what you are downloading. Uploading is off for new profiles and after Reset defaults. Enable **Upload while downloading** in **Preferences → Torrents** only if you want to send pieces to other peers; leaving it off can reduce download speed with some peers. Upgrading preserves saved upload choices, so existing users can turn the switch off and Save. If uploading is enabled, it stops when the download finishes by default. The optional completed-torrent sharing setting allows it to continue. Torrents and sharing won't start while a proxy is on, because a proxy can't hide your address from peers. Speed limits and data quotas apply, and a quota counts uploads as well as downloads.

Files stay in a temporary folder until every piece has been checked, then appear in your download folder without replacing anything. A torrent with one file saves that file. A torrent with more keeps its own folder, holding only the files you chose.

Your security software may report blocked addresses while a torrent runs, because a torrent contacts many strangers. Leave those blocks in place. They only mean fewer peers.

#### Block torrent peers

Open **Preferences → Torrents → Peer blocking**. You can prepare rules before turning on torrents or sharing. Rules apply to incoming and outgoing TCP and uTP peers, including uploads while downloading and after completion. **Save** disconnects matching peers and keeps other transfers running.

- **IP addresses and networks** accepts individual IPv4 or IPv6 addresses, CIDR networks such as `192.0.2.0/24`, and inclusive ranges such as `2001:db8::1-2001:db8::f`. Separate entries with commas, spaces, or new lines.
- **Choose IP blocklist CSV…** imports a local file. Use one address, network, or range per row, or two columns containing the first and last IP. The optional headers are `ip`, `cidr`, or `start_ip,end_ip`.
- **Blocked countries** takes two-letter codes, such as `MY, US`. Choose an extracted **DB-IP Country Lite CSV** containing the start IP, end IP, and country code. Matching happens locally. A country rule covers only the ranges the database assigns to that country. [DB-IP country data and CSV format](https://db-ip.com/db/format/ip-to-country-lite/csv.html)

For example, this IP blocklist blocks four IPv4 addresses and sixteen IPv6 addresses:

```csv
start_ip,end_ip
192.0.2.4,192.0.2.7
2001:db8::10,2001:db8::1f
```

Manual entries, the IP CSV, and selected countries are combined. Download Engine saves a local copy of the effective ranges, so existing rules survive a restart or a moved CSV. Keep the original CSVs to edit or refresh the rules. To refresh a changed file, select it again and click **Save**. An invalid import shows an error and keeps the previous rules. Use **Remove** beside a CSV to clear it, and clear its country codes when removing a country database.

These settings filter swarm peers. Trackers, DHT infrastructure, and HTTP web seeds have separate network settings. Enabling a blocklist requires a build that supports peer rules to reopen the profile.

### Browser links, drag-and-drop and clipboard offers

With browser download capture enabled, clicking a magnet link opens the app's review. If the extension cannot reach the app, it falls back to the browser's normal magnet handler. Automatic capture excludes private browsing and subframes. A captured `.torrent` file is first saved, then offered for review. Default capture types include `torrent`; if you customized the type list, add it there. The extension and installed desktop app must both be updated.

Drop local `.torrent` files on the window or floating drop box. Copying a valid magnet link offers a card when clipboard detection is enabled; click it to review the link. These actions preserve an open dialog and queue the review behind it. They never turn torrents on or start payload downloads without your choice.

### Sharing completed torrents and incoming connections

Both options start **off** in **Preferences → Torrents**. Enable completed-torrent sharing, with uploading enabled, to share newly completed torrents. For an older completed torrent, use its menu → **Start sharing**. The app checks the saved pieces first and opens the payload read-only. Partial selections share only whole verified pieces available in the saved files; skipped files are never fetched. A selection with no complete piece cannot be shared.

Sharing uses up to four separate workers and leaves downloads marked Completed. The status window shows **Seeding**, upload speed, peers and uploaded bytes. **Stop sharing**, **Stop** and **Stop all** end sharing while keeping the files. Explicitly stopped shares remain stopped after reopening. Otherwise, sharing resumes when the app reopens and the settings still allow it. A failed helper stops sharing and reports an error; use Start sharing after addressing it.

Sharing stops on its own at a share ratio (uploaded ÷ size of the chosen files) or after a sharing time, whichever comes first. The defaults are ratio 2.0 or one week; change or turn off either limit under **Seed completed torrents**. Uploads while downloading count toward the ratio, and only time spent sharing counts toward the time limit. The counts are kept across restarts. The status window shows the ratio and when sharing stops. A torrent stopped by a limit keeps its files, and its menu offers **Share again**, which then shares it until you stop it.

Incoming connections are a separate option. Turning them on shows a warning about network exposure. Choose **Enable** to change the draft, then **Save** in Preferences to apply it. Cancel, ×, Escape or clicking outside the warning keeps the option off and returns to your draft. Closing Preferences without saving discards confirmed changes too. Choose a TCP port from 1024–65535. The helper listens only while it is needed and the option is on. Download Engine does not change Windows Firewall rules; accepting connections from the internet depends on your firewall, router and network. Private torrents stay off public DHT/PEX. Private-tracker rules still apply to your account.

**Set up my router (UPnP)** is off by default and needs incoming connections on. It has its own confirmation warning because port forwarding may make the app reachable from the internet. Confirming still requires **Save** before anything changes. Turning off incoming connections turns it off too. When on, the app asks only the router your system uses as its default gateway to forward the incoming TCP port to this computer, for one hour at a time. It renews that while torrents run and removes it when they stop; after a crash, the router drops it within the hour. It never replaces a rule another device uses, refuses routers that only keep permanent rules, and says when your provider shares one public address between customers, because a router rule can't help then. The line under the switch shows what the router answered. Router setup works on Windows and Linux; on macOS it reports itself unavailable.

Torrent metadata is retained for later sharing and removed when that history entry is cleared or deleted. Removing history stops sharing and keeps the downloaded payload.

When deleting a completed torrent, Download Engine checks the saved files against their ownership records. Replacements and personal files stay in the folder. For older torrents without those records, remove the history entry and manage the files yourself.

### Antivirus and file locations for folder torrents

Use **Tools → Antivirus Scan** for a completed torrent. Headless scanners process selected files one at a time, with file progress and individual results. Stop cancels the current scan and skips the remaining files. External antivirus apps receive one request for the whole folder, including any extra files there, and require you to review their results. Stop batch cannot close an external protected scanner that already received the request. A threat report also blocks sharing after moving or renaming the torrent.

Use a completed torrent's right-click or three-dot menu → **Rename torrent…** or **Move torrent…**. Rename changes the saved file or top-level folder name. Move lets you choose an existing destination folder. Sharing stops before either operation. The app preserves extra files, empty directories and file metadata, refuses existing destinations and reparse points, and keeps a recovery journal for interrupted copies. Choose Start sharing again after a successful move if wanted. Script moves stay inside configured download folders.

### Remove history or delete a file

Clear from history removes the record while keeping the downloaded file. Delete file removes the saved file as well; read the confirmation before accepting. Open folder shows where the file was saved.

### Export or import the download list

Tasks → Export list… saves your downloads to a file, to back them up or move them to another PC. Choose all downloads, the current queue or the selected downloads, and optionally leave out completed ones. A Download Engine list (.json) keeps each file's link, name, folder, queue, file type and expected SHA-256. Links only (.txt) writes one link per line, which Add batch and the command line batch command also read. Windows asks before replacing an existing file, and the file is written completely or not at all.

Passwords, cookies, browser logins, proxy settings, partial download data and resume information are never exported. Links are saved exactly as they are, and some sites put temporary access keys in their links, so keep exported lists private. Video streams added with Download video are left out; preview them again on the other PC.

Tasks → Import list… reads a Download Engine list or a text file of links, up to 16 MiB and 10,000 entries. Before anything is added, a review shows how many downloads are new, how many are already in your list and how many are invalid; Show details lists each skipped line or entry and why. Links already in your list are skipped, so importing never replaces or duplicates a download. Choose the queue for the new downloads; when the list names a queue that exists here, those downloads can go to that queue instead. Queues are never created. Files go to your download folders unless you choose the list's folders, which is offered only for folders that exist on this PC. Imported downloads stay paused until you resume them, or choose Queue them to let their queue start them, like Add batch.

A Download Engine list is UTF-8 JSON. format and version identify it; a newer version is refused rather than guessed at. Each download needs a url; name, folder, queue, category and sha256 are optional, and other fields are ignored. category is informational, because Download Engine sorts files by their name.

```json
{
  "format": "xdownloader.download-list",
  "version": 1,
  "application": "Download Engine 1.16.0",
  "exported_utc": "2026-10-20T09:30:00Z",
  "downloads": [
    {
      "url": "https://example.com/files/archive.zip",
      "name": "archive.zip",
      "folder": "C:\\Users\\Me\\Downloads\\Compressed",
      "queue": "Main queue",
      "category": "compressed",
      "sha256": "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08"
    }
  ]
}
```

## Offline websites

### Capture and open a website

Open Grabber in the top toolbar (or Tools → Website grabber) and choose Offline website. Enter the starting page, choose a folder (blank uses your Downloads folder), then choose Save offline copy. A new, uniquely named folder keeps each capture separate from existing files. Open offline website opens its index.html in your default browser. Keep the whole folder together when moving or sharing the copy.

Link depth 0 saves only the starting page and its assets. Depth 1 also saves pages linked from it; the maximum is 5. Page links stay on the same origin (the same scheme, host and port). The defaults are 50 pages and 100 MB; the maximum is 200 pages and 500 MB. Stylesheets, CSS imports, background images, responsive images, icons and fonts are saved and linked locally. To capture styles and images from a public CDN, enable Include styles and images from other websites and select Direct connection in Preferences → Connection → Proxy. With a system or custom proxy, the report lists off-site assets as omissions.

Capture runs immediately while this dialog is open, separately from download queues. Stop capture, closing the dialog or exiting the app cancels network work and finishes a partial copy if the starting page was saved. A failed starting page leaves no copy. Capture does not resume after restarting; start another capture to retry. Each run uses your current Preferences → Connection → Proxy settings, without browser cookies or website logins. Transfer limits for download queues do not apply to website captures; use the capture's size limit.

After saving, View capture report opens report.html with saved files and omissions. Missing or out-of-scope page links lead to this report, rather than silently opening the internet. Original-site links in the report are clearly marked online. Up to 200 detailed notes are retained, with a total count. A report.json file contains the same capture details for inspection.

The copy is static: JavaScript, forms, SVG animations, embedded players and other embedded pages are disabled, so JavaScript-only apps, login-only content, searches, shopping carts and live streams will not work offline. HTML and CSS must be UTF-8. There are also limits of 2 MB per HTML/CSS file, 16 MB per image/font, 20 MB of HTML/CSS, 2,000 assets, 10,000 inspected URLs and ten minutes per capture. Cross-origin redirects, attachment downloads and unsupported file types are reported as omissions. An offline copy is not a guarantee that every page on a website was captured.

### Find files on a website

If an ordinary download returns an HTML landing page instead of a file, Download Engine automatically checks that page with the link grabber. One explicit HTML download link on the same origin can continue automatically. Other file links, multiple candidates, and links to another site open Choose a file. Select the intended file and choose Download selected file. The existing download keeps its original URL, queue, folder, custom filename, and checksum settings. No extension update is needed for this fallback.

Public GitHub file pages can also offer the raw file for review when their download button needs JavaScript. File history, blame, edit and folder navigation links are excluded from the file candidates.

The updated browser extension makes GitHub's Download raw file button use the raw file URL so normal automatic capture can handle it. Automatic capture and GitHub site access must be enabled; your capture rules still decide which files go to Download Engine. Other downloads generated as browser-only blob URLs remain in the browser.

Closing the review leaves the download stopped; Retry or Start immediately reopens it. Your choice survives an app restart. Resume reuses the selected URL and verifies the saved file identity and ETag; Restart discards partial data and checks the original page again. Save HTML page explicitly saves the page itself. A filename you enter ending in .html, .htm or .xhtml, and server-declared attachments, keep normal file-download behavior. Landing-page URLs ending in .html still receive automatic discovery.

If a server marks an HTML page for inline display, Download Engine still checks it for a file link. This also applies when the suggested filename ends in a media extension such as `.mp4`.

Automatic discovery reads only the returned page (up to 2 MiB and 15 seconds of body reading), inspects up to 10,000 links, and lists up to 100 file candidates within a 256 KiB preview budget. It does not run JavaScript, submit forms, use browser cookies, solve challenges, or crawl the whole site. Decorative images and scripts are ignored. A same-site automatic link that redirects to another origin stops for review. MEGA, WeTransfer and video integrations keep their own download routes; authentication errors, rate limits, failed requests, browser-captured file mismatches and partially downloaded files never trigger this fallback. Webpage-derived downloads use anonymous access; add the actual file URL separately for saved logins, synchronization checks, or remote ZIP preview.

When a site exposes no file link, Open website continues in your browser. A working browser extension with Automatic download capture enabled can hand a real file download to the app when it matches your capture rules. Clicking a link that only navigates to a hosting page still opens that page in the browser; Send link to Download Engine or Add URL sends the page to this fallback. This does not provide universal support for every hosting service.

Choose Find downloadable files, enter a starting page and file types such as pdf, zip or png, then choose Scan website. Select the results you want and choose Add selected to queue. Scanning alone creates no downloads. Save a project to reuse its settings or schedule later scans for review.

Scan depth 0 reads the starting page and same-origin HTML fragments included in it. This includes GitHub's separately loaded release-asset lists. Fragments count toward the page limit. Depth 1 also follows ordinary page links; use a small depth and an appropriate page limit to keep the scan focused. The scanner does not run JavaScript or use browser logins.

### Try the GitHub example

For downloadable releases, enter https://github.com/uBlockOrigin/uBOL-home/releases, use zip, xpi, tar.gz as the file types, set depth 0 and page limit 50, then scan. Review and select only the files you need. To find README.md or images, start at https://github.com/uBlockOrigin/uBOL-home and use md, png. GitHub file-view links are converted to raw-file downloads.

For an offline copy, use the repository home URL in Offline website, set depth 0 and enable Include styles and images from other websites. Select Direct connection to capture assets hosted on a different origin. Open index.html after saving. The repository page, README, styles and images can be read offline; searches, sign-in, live commit details and JavaScript menus remain unavailable. Depth 0 does not copy linked repositories, release downloads or other pages. Uncaptured links open the capture report, which also lists missing source assets.

## Browser integration

### Connect a browser

Open **Tools → Browser setup** and choose Chrome, Edge, Brave or Firefox. For Chrome, Edge and Brave, the app looks in the browser’s standard profiles for the store extension or an unpacked copy matching the bundled extension. One match fills in the ID. If several IDs are found, choose the extension you use. After loading an extension, choose **Refresh status**. For custom profiles or modified unpacked builds, paste the ID from the browser’s extensions page. Unpacked extensions require Developer mode. Firefox uses its built-in add-on ID.

Browsers can take a short time to save a new installation. If you still see the bundled folder’s suggested ID immediately after loading another copy, give the browser a moment and choose **Refresh status** again.

If another copy is registered, choose **Switch to this copy** in the app you want to use. Check the two locations and the extension ID, then choose **Use this copy**. This changes where that browser sends new downloads.

Use Check connection in the extension. If you replace an unpacked extension build, reload the extension and refresh existing video tabs so they use its updated content scripts.

### Capture files and videos

To keep the browser's completed-file safety checks, leave **Keep programs, disk images and archives in the browser** selected under **Capture rules**. This is the default for recognized installers and archives, including EXE, MSI, APK, ISO and ZIP. An explicit handoff downloads a separate copy in Download Engine.

Automatic download capture and Detect media while browsing are on by default after installation. Capture sends supported file downloads you click to Download Engine, following Capture rules. Detection lists media without downloading it; choose which video to send. Saved off choices are preserved. If the desktop app is unavailable, file downloads remain in the browser. Video button on this site controls the button beside supported players; site settings can override its default.

Click **Download video** beside the player. Choose a quality and audio track if available. A size starting with **~** is an estimate. Expand **Advanced** to see individual encodings. Check **Save to** and **Queue**, then click **Add to queue**.

Download Engine remembers the last resolution you picked and added to the queue. If that resolution is missing, it starts with the first supported quality. You can still pick another one before adding the video.

If you checked files before choosing a stream, the stream enters the queue first. Click **Add to queue** again to add the checked files, or **Cancel** to skip them. A paused queue holds new downloads until you start it or its schedule starts it.

For browser-detected HLS/DASH streams, updated extensions and desktops preserve
the browser's User-Agent through quality preview and pause/resume. This can help
with servers that require the same browser identity. It does not copy your login
cookies or guarantee that a browser-only stream will work. Reviewed browser
streams send an origin-only Referer and can retry HTTP 403 once with an Origin
header, without the page's path or query string. The desktop diagnostic log
shows this as **Video request retried with adjusted Origin header**. If preview returns
HTTP 403, refresh the page, start the main video after any ads, and find videos
again. In the extension's **Diagnostic log**, `site=www.tiktok.com`, for example,
identifies the page where a media event occurred. Only its hostname appears.
**TikTok playing-video match** compares the files your browser saw with the
addresses published for the post you clicked. `post_data_missing` means the page
contained no post data script. `post_details_missing` means the script contained
no details for an individual post, which can happen on a creator profile.
`wrong_video` means the details belong to another post. `no_eligible_sources`
means the post listed no addresses the extension could use. The app can still
try its own post lookup in these cases. Repeated byte ranges for the same file
share one capture entry.

`tiktok=player_export` and `tab_offer=true` mean the browser verified the
selected player’s MP4 and sent it directly for review. `tiktok=post_lookup`
means the app received the post link for lookup. With `tiktok=playing_file_ready`,
the browser identified a playback file to try if lookup fails. `download_disabled`
means TikTok disabled its Download command for this clip. `menu_busy` means
the extension could not check the selected player’s menu.

**TikTok selected card checked** records whether the clicked player has a usable
download setting (`setting_allows_download`), needs its own Download command
(`needs_download_command`) or lists no download address
(`download_address_missing`). On a post page, a clip whose Download command
could not be confirmed continues with its playing file. The next **TikTok
playing-video match** entry shows whether the browser had loaded it. When the
browser loaded more than one version of that clip, for example after a hover
preview in TikTok’s **You may like** list, `primary_match` means the clip’s
main address was used and `latest_match` means the version loaded last was.
**Unavailable** on the blue button means TikTok did not offer a verified
download for that clip in that tab and no playing file could be used.
`conflicting_player` means the selected player reported different files or
authors for the same post.

Keep the original tab open while a browser video is waiting, paused or downloading.
The extension supports four simultaneous video connections. If all four are in
use, finish a download or dismiss an unused review in Download Engine. You can
also close a tab once its downloads have finished.

For a file that depends on the original tab, **Update download link** and
**Authentication** are unavailable. To use a different link or account, send
the file again from the browser. Synchronization queues skip these files when
checking for updates.

To trace one click, open the extension's **Browser options → Diagnostic log**.
**Download video button clicked** starts the sequence. A captured HTTP 206 means
the browser observed playback traffic. **Desktop accepted video review** means
the app received the choices. When the app requests the matching file, look for
**Browser requested the playing file** and the next entry with the same
`transfer` number. A failure with `phase=headers, reason=http` and `status=403`
appears as **Server refused the matched video file**. In the TikTok app, **Share
→ Save video** is available when the creator allows downloads. A failure with
`phase=body` occurred after the response began. A network failure can have no
visible HTTP status.
**Browser finished sending the playing file** means the browser sent all its
bytes. Check the download's status in the app to see whether it was saved.

In the app's **Logs**, **TikTok post lookup** identifies the separate check for
available qualities. A browser check on the post and a 403 on the file can both
occur on the same click. For an HTTP error on the file, the **Browser video
request failed** entry shows the extension's transfer number as **Request**.

In the same log, `browser_agent=true` confirms that the
handoff included the browser identity; `false` can indicate an older desktop.
In Firefox it also requires the optional **Technical and interaction data**
permission under the extension's **Permissions and Data** settings. It is used
only for browser identity in video requests, not analytics. Turning it off keeps
ordinary video discovery available. If you revoke it while a review awaits
confirmation, check the desktop before reloading the extension, or restore the
permission to recover that exact pending handoff.
Share error/status text when reporting a failure, not signed URLs or cookies.

**Download video** and **Choose quality** inspect playlists, stream metadata and,
when required, bounded media index data. They do not play the video or launch the
downloaded file. There is no built-in media player or automatic playback. ZIP
preview similarly lists archive entries rather than opening their contents.
These checks still parse untrusted input; a successful preview is not an
antivirus verdict.

With a compatible local extension, a desktop HTTP 403 can automatically retry
through the video tab. Keep that tab open on the same page until the download
finishes. Pause/resume keeps verified segments and restarts unfinished ones;
closing or refreshing the tab, reloading the extension, or waiting more than
six hours ends its browser connection. A new video review is then needed.
The desktop log shows **Video request is using the reviewed browser tab**;
the extension log shows **Browser video connection ready** or a fetch failure.
The handoff line includes `browser_relay=true` when the reviewed tab connection
was attached. If it is unavailable, a separate log entry gives the reason.
Fetch failures include a fixed reason such as `network`, `timeout`, `http` or
`too_large`, without recording the media URL or server error body. Failed or
interrupted segments remain incomplete; Retry preserves verified segments.
The browser still enforces its certificate and CORS checks, and no login cookies
are copied or sent by this path. It uses your browser's network route, so it is
available only with the default **System proxy** setting, not explicit Direct,
Custom proxy or strict public-only extension jobs. It cannot make every protected
or browser-only stream downloadable.

Enable media detection before playback if the page has no discovered streams. Public, finished YouTube videos, Bilibili videos and Bangumi episodes (up to 480p without sign-in), public TikTok videos and Twitch videos (past broadcasts, highlights and uploads) use the app's extraction workflow.

On TikTok, click the blue **Download video** button beside the clip you want, including after scrolling the feed. When the player offers a verified MP4, Download Engine opens that file for review. On a post page, including a clip opened from Explore, the button can use the file your browser is already playing when TikTok’s own **Download video** command is missing. Let the clip start playing first. On the For You feed the button needs TikTok’s own command.

**Use my browser session for this download** starts checked for these TikTok files. Choose a queue and folder, then click **Add to queue**. To choose manually each time, turn off **Use browser session for TikTok** in **Preferences → Browser & AI** and click **Save**. The checkbox stays available for each file. Clearing it prevents that file from being queued through your tab.

Keep the tab open. Once bytes start arriving, you can keep scrolling in the same feed. Resuming a paused download requires the original clip’s current offer. To request the post’s available qualities, paste its link into Download Engine. The player’s MP4 can have a different resolution.

If the browser receives a valid MP4 header but the file ends early, Download Engine retries the same approved file once. The original clip must still offer the file. Download Engine checks each previously saved byte before continuing and marks the file complete only when its expected size arrives.

If the review asks for confirmation from TikTok, right-click the playing video once to open TikTok’s own menu. Download Engine checks whether **Download video** is available. You can leave that command untouched and return to the desktop to approve the transfer. If the site withholds the download, the transfer stops.

When a post omits its download setting, the extension checks the selected player’s own **Download video** command. If the previous menu is closing, the same click waits for it. If the extension cannot verify an MP4 on a post page, the app can still try the post link. If a queued quality becomes unavailable, you can choose the site's MP4 as a separate download. A closed or expired tab requires a fresh review.

If the extension still cannot identify the file, the review offers **Open this post in your browser**. The extension’s diagnostic log shows when it retried a post without recording its address.

This option uses **System proxy** and supports complete MP4 files up to 256 MiB. Other sites can offer an MP4 through an explicit download link on the player’s own origin. When the extension can match a public playback file but cannot identify a site export, the review can still offer that file with the same browser session checkbox. **Find videos on this page** opens the ordinary media review.

On other supported sites, a failed reader can automatically show the browser results. Live, encrypted and browser-sign-in-only media are unsupported. A video page URL is not a direct file link for the CLI.

### Permission prompts

Version 3.0 uses the Firefox add-on ID download-engine@xetro and native host com.xetro.downloadengine. If you used the older developer add-on, finish any pending handoffs and remove it before installing the new add-on. Firefox treats the new ID as a separate extension, so review its fresh settings and permissions. Your desktop downloads, progress and queues are preserved. Open the updated desktop once to migrate existing browser connections, then use Check connection in the extension. Tools → Browser setup → Connect browser can repair the connection. Older extensions can still connect through the desktop's separate compatibility host; avoid running both Firefox add-ons together.

Allow download and HTTP/HTTPS website access during installation or when the browser asks after an update. Firefox requires version 142 or newer on Windows and discloses transfers to the local app in its data-consent prompt. Firefox for Android is not supported. Each browser-login download requires your approval. The extension releases browser cookie access when the handoff ends. If the feature remains off, check the message in the popup and Browser options → Diagnostic log. The desktop Logs page records the app side of the connection.

## Queues & schedules

### Organize downloads

The Main queue starts automatically when adding a file to it while idle and unscheduled. Completed history does not block a new download. Individually paused files stay paused. If you have paused a queue with waiting work, adding another file keeps that queue paused.

Open Manage queues → New queue. Give it a name and choose Create queue. Custom queues start paused, so files wait until you start or schedule them, or choose Start immediately on a particular file.

Start and Pause affect that queue. The concurrency setting controls how many files run together. View downloads shows the queue's files. Moving a download to a paused queue leaves it waiting there.

### Schedule a queue

Use Schedule on the queue card, or open Scheduler. Choose a one-time start or recurring days and times, and an optional stop time. Check the displayed next run. The app must remain open, including in the tray, and the computer must be awake.

Manually starting or pausing a queue suspends its recurring schedule. Re-enable the schedule when you want automatic timing again.

### Shut down, sleep or hibernate after downloading

Open the queue's three-dot menu → When queue finishes → Shut down computer, Sleep computer or Hibernate computer. The When done tab of a download's status window offers the same choices for its queue. Add unfinished files first. This is off by default, runs once, and is forgotten when the app exits. Every file in that queue must complete successfully. Failed, paused, retrying or checksum-mismatched files prevent completion; removing or moving a watched file cancels the action.

When the queue finishes, the app opens a 60-second countdown with Cancel shutdown, Cancel sleep or Cancel hibernation. It cancels the countdown if any other download, antivirus scan, script, command or scheduled website scan is unfinished, or a dialog is open. Choose the action again when ready. Save any open work before allowing shutdown, sleep or hibernation. Download Engine asks Windows for an ordinary shutdown, sleep or hibernation without forcing other applications to close; Windows may block it or ask about unsaved work. Sleep and hibernation keep wake timers enabled. Choosing Off or Cancel stops the action while the countdown is visible. Nothing is scheduled in Windows during that countdown.

Sleep and Hibernate appear greyed out, with the reason, when Windows doesn't let apps request them. Modern Standby PCs can't be put to sleep by an app, and hibernation can be turned off or unsupported; an administrator can turn it on with powercfg /hibernate on. After the computer wakes from sleep or hibernation, Download Engine is still open and ready.

Notify and Exit remain separate choices. Exit uses a 15-second countdown and closes only Download Engine. Shutdown, sleep and hibernation require the app to remain open until completion; keeping it in the tray is sufficient. Test them manually when you are ready for this computer to turn off or sleep.

### Synchronization queues

A synchronization queue checks its source again on later runs. Previous copies are kept when a replacement is needed. Use it for files you want to check repeatedly, rather than for a one-time download.

Download at once in a queue's three-dot menu accepts a typed number from 1 to 32. Click Set or press Enter. The scheduler runs at most 32 files across all queues, including Start immediately. Higher limits use more CPU, memory and network connections; the default queue limits are unchanged. Clear completed history removes completed entries from that queue's history and keeps their saved files. It first shows a confirmation with the queue and completed count. Choose Clear history to confirm, or Cancel, close the popup or press Escape to keep the entries. Only the reviewed entries still completed in that queue are cleared; newly completed or restarted downloads are kept.

## Extensions

### What extensions do

Extensions add site support and automation as one package. They run on the same restricted Lua workers as your scripts, and each one lists the sites it can reach. They are separate from the browser extension you load into your browser.

### Install an extension

1. Open Extensions in the top toolbar. The Installed tab lists what you have.

2. Under From plugins folder, choose Review install for a discovered package. Or choose Install from file… to pick a .de-extension.json anywhere, or Examples… to review one of five bundled starters.

3. Read the review. It shows the publisher, what the extension can do and its jobs. Nothing runs yet.

4. Tick file access only if you want to allow it, then choose Install.

5. Custom extensions and starter examples install turned off. Select one and tick Enabled when you are ready. The bundled All Debrid, Real Debrid and Premiumize.me plugins are enabled after installation, but their account and download actions run only when you choose them. Existing disabled choices are preserved.

Publishers are not verified, so install extensions only from people you trust.

From 3.12.0, discovery checks only this application's plugins folder: beside de.exe
on Windows, beside de on Linux, or Contents/Resources/plugins inside the macOS app.
Open folder shows the exact location. Add packaged .de-extension.json files there
and choose Refresh; the app also checks at launch and when opening Installed.
No profile plugin folder is scanned. Discovery never installs, enables or runs
code automatically. Subfolders are ignored; duplicate IDs and invalid files show
errors. Keep one package per ID, and increase its version when changing it.
Deleting the source file leaves the reviewed installed copy intact.

### Settings, code and updates

All Debrid, Real Debrid and Premiumize.me are optional bundled Lua plugins. Install
each one you want from **From plugins folder** and review its access. These three
start enabled after installation, with no automatic account or download action.
All Debrid and Real Debrid show **Connect account** on Overview: approve the code
on the service website. For Premiumize.me, save your service API key in the
plugin's Settings, then choose **Check account**. Paste a host file URL and choose
**Generate links → Review generated links** to select downloads. **Stop** cancels
an action; **Disconnect** clears the local account setting. Service subscriptions,
supported hosts and traffic limits still apply. See [the account-plugin guide](debrid-plugins.md).

Select an extension to see what it can do, what it cannot do and when its jobs last ran. Settings holds its options. Protected values can be replaced or cleared but not shown again. Code shows its files, read-only. Copy to my scripts makes an editable copy as a personal script. If a job asks to change files and you left that box clear, Allow… on the Overview tab grants it later, and Take back removes it.

To update, choose Review update beside a newer discovered package, or Install from file… and pick a newer file. The review shows what changed. If it asks for new access, you must approve it; closing the review leaves the installed version as it was. Settings, keys and stored values are kept, and downloads already running keep the code they started with.

Remove deletes the extension's settings, keys and stored values. Run history stays, and files you downloaded are kept.

### Scripts or an extension?

Write a script for something just for you. Make an extension for something you want to share or keep updated. See docs/extensions.md for the package format.

## Scripting

### Route new downloads

Open Extensions in the top toolbar beside Scheduler, then choose Rules. Choose New rule, enter a name and leave Enabled checked. Choose A download is added.

Site hostname is an exact host such as www.w3.org, without https:// or a path. File extension is a type such as pdf or zip. Both conditions must match when both are filled in. Blank conditions match every new download.

Choose Then send to queue. Optionally enable a per-download speed limit, in KiB/s. Save rule. Create the destination queue first if it does not exist.

Rules run before a new download starts. The first matching enabled rule wins, in creation order, even if Add URL or the CLI selected another queue. Existing downloads are not moved when a rule changes. Extension matching uses the initial filename, before the server may rename it.

### Test PDF routing

1. Create a queue named PDF test and keep it paused.

2. Create an enabled rule named Test PDF routing: A download is added; Site hostname www.w3.org; File extension pdf; Then send to queue PDF test. Temporarily disable any earlier rule that would also match this file.

3. Open PowerShell in the application folder, beside de-cli.exe, and run:

```powershell
.\de-cli.exe add "https://www.w3.org/WAI/ER/tests/xhtml/testfiles/resources/pdf/dummy.pdf" --name "automation-test.pdf"
```

4. The file should be Queued in PDF test. Run history should contain a successful routing entry. Start PDF test; the PDF should become Completed. Disable or remove the test rule when you are finished.

### Start another queue after completion

Create a rule with A queue completes. Choose Source queue and Then start this queue. The source must contain downloads, and every remaining file must complete successfully. Failed, paused or unfinished files prevent completion. Empty queues do not trigger it.

The app remembers handled completions across restarts. Editing or re-enabling a completion rule watches from that point; it does not replay an old completion. Loops between queues are rejected.

### Check what happened

Run history shows the latest 500 runs: blue for information and red for errors. A missing destination queue is an error; edit the rule to choose an existing queue. Disabling a rule stops future actions and does not undo actions already completed.

Rules run only while Download Engine is open, including in the tray. They perform built-in app actions. For programmable workflows, use Extensions → Scripts. Use Scheduler for time-based queue starts.

### Write and run a script

Open Extensions → Scripts → Loaded scripts → New script. The editor starts with a working example. Give it a name, choose Save script, then Run script. Run logs appear below the editor; scroll down in a small window. The Save and Run/Stop buttons stay in the editor header while the code and logs scroll. Information is blue, errors are red and warnings are light red. Copy log copies the output, and All scripts includes history from removed scripts.

Expand **Script settings** to edit the name, language, trigger, timeout and permissions. Collapse it to make more room for code. **Manual** means a script runs on request; **Automatic trigger off** means its saved trigger will not run automatically, but you can still run it yourself.

**Loaded scripts** lists saved scripts, including disabled ones, with their language, trigger and current status. Search by name, language or trigger. Open the **Loaded scripts** tab to manage scripts and create a **New script**. The **Editor** tab keeps the current draft. Selecting a script opens it without running it. Save or discard unsaved changes before selecting another script.

Choose **Full editor** in the Lua or PowerShell editor header to use the window for code. Save, Run/Stop, Core API and Editor actions remain in the editor header. Loaded scripts and New script are hidden in full view. Toggle **Run logs** to show output below the code. For a site reader, enter its test page in the Address field and choose Test on URL. **Exit full editor** returns to trigger/settings controls without losing your draft or cursor; opening or closing the full editor never saves or runs a script. Escape closes completion suggestions first, then leaves the full editor on the next press.

New scripts use built-in Lua 5.4. No installation is needed. The Language picker also offers Windows PowerShell 5.1. Both support your own variables, functions, loops and conditions. Changing language keeps custom code; only an unchanged starter example is replaced. Existing PowerShell scripts keep their language.

Tab indents code inside the editor. Press Escape to leave the editor, then Tab to navigate controls.

For Lua, choose Lua guide above the editor or this Guide's Lua scripting topic. It includes a first-run walkthrough, download and completion-trigger examples, the app API and troubleshooting. Copy script copies only the code, ready to paste into the editor.

In PowerShell, Invoke-DownloadEngine returns objects from the CLI and throws on failure. For example, Invoke-DownloadEngine queues lists queues, and Write-Output $Event.trigger prints the trigger. $Event is the PowerShell equivalent of Lua's event.

```powershell
foreach ($queue in (Invoke-DownloadEngine queues)) {
    Write-Output ("{0}: running={1}" -f $queue.name, $queue.running)
}
Write-Output ("Trigger: {0}" -f $Event.trigger)
```

PowerShell runs with your Windows account and can access your files and programs; only run code you trust. Runs use the app's downloads folder and have no interactive prompts.

### Automatic script triggers

Choose a trigger, turn on Automatic trigger enabled and save. New scripts have automatic triggers off. Manual Run works regardless of this switch. Startup runs on the next app launch. Every interval supports 1 to 10,080 minutes and starts counting when you save. Download completed watches all queues or one queue. Queue completed waits until every remaining file in the selected queue is complete; an empty queue or a failed file does not count.

For Download completed, event.downloads holds up to 100 newly completed downloads per run, with id, queue, name and saved_path. Removed records can have missing name/path values. For Queue completed, event.queue identifies the queue and event.downloads is empty; use xd.downloads() to inspect its files. Manual, startup and interval events also have an empty downloads list. PowerShell uses $Event with the same fields.

```powershell
# Choose Download completed as this script's trigger.
foreach ($file in $Event.downloads) {
    Write-Output ("Finished: {0}" -f $file.name)
    if ($file.saved_path) { Write-Output $file.saved_path }
}
```

Triggers need the app open or in the tray. Saving or re-enabling starts watching from that point, without replaying earlier completions. A script never overlaps itself; extra completion events wait for the current run. Missed time intervals coalesce into one run, and intervals missed while the app was closed are skipped.

### Stop, limits and recovery

Stop script terminates its script process and child programs. Downloads and other app commands already submitted continue. The timeout is 1 to 3,600 seconds. Up to four scripts run at once; others wait. Editing a running script changes the next run, not the current saved revision. Reload / discard edits restores the latest saved version. Save your edits before Run.

The app keeps 50 script definitions, up to 64 KiB of source each, and the latest 100 finished runs plus active runs. Each run retains up to 128 KiB of output; excess output is discarded with a warning while execution continues. Avoid printing passwords or tokens because logs are saved in your local app data.

After a crash or app exit, unfinished runs are marked interrupted and are not automatically replayed. A new startup trigger is a separate run on each launch. Inspect run logs and download state before retrying actions. Failed scripts are not retried automatically. Syntax errors, thrown errors and nonzero exit codes appear as failures.

## Lua scripting

### Run your first Lua script

1. Open Extensions in the top toolbar → Scripts → Loaded scripts → + New script. Keep Language set to Lua and Trigger set to Manual only. Lua is built in; nothing needs installing.

2. Name it Hello Lua. Copy this script, replace the editor's contents, then choose Save script → Run script. This example only reads your queues.

```lua
-- Example: hello
print("Hello from Lua!")
print("Trigger:", event.trigger)
for _, queue in ipairs(xd.queues()) do
    print(queue.name, "running:", queue.running)
end
```

3. Scroll to Run logs below the editor. Expect Succeeded, Hello from Lua!, Trigger: manual, and your queue names. Print separates values with tabs. Copy log copies the displayed output.

### Try the upgraded Core API without downloading anything

1. Open **Extensions → Scripts → Loaded scripts → New script**. In **Script settings**, choose **Lua** and **Manual only**. Keep file-changing permission off.
2. Paste the example below. Syntax checks run automatically; **Ctrl+Space** opens completion. **Core API** in the editor header lists the functions available for the selected trigger.
3. Choose **Save script**, then **Run script**. Use **Full editor** if you need more room, and show **Run logs** to see the result. This example only parses the text inside the script; it makes no web request or download.

```lua
-- Example: core-api
assert(xd.api_version == 1, "This example needs Lua API 1")
print("App:", xd.app_version, "Role:", xd.script_kind)
local html = '<a class="download" href="/files/demo.zip">Demo</a>'
local links = xd.html_select(html, "a.download[href]", "href")
local url = xd.url_join("https://example.com/catalog/", links[1])
print("Preview:", xd.to_json({ kind = "file", url = url }))
print("Can fetch a page:", xd.supports("xd.fetch"))
```

Expect **Succeeded**, your app version, role **automation**, a preview URL ending in **/files/demo.zip**, and **false** for page fetching. Lua API **1** is the API contract, not the app's **3.4.0** version. A supported function can still require a permission or a suitable trigger.

For a longer read-only example, choose **Editor actions → Open file…** and open **examples/core-api-automation.lua** from the app folder. Save it as a manual script before running; it reports queues and download counts. Use **Import script…** for a **.de-script.json** package, not a plain Lua file.

### Build a custom site reader in the same editor

1. Create a separate Lua script. Set **Trigger: Site reader**, add a **Pages** pattern for a public site you control or can access, and leave its automatic trigger off while testing.
2. Open **examples/custom-site-reader.lua** with **Editor actions → Open file…**. Adapt **a.download[href]** to that site's HTML. Set **Preferences → Connection → Proxy → Direct connection**; custom readers refuse system/custom proxies.
3. Save, enter the public page in the **Address** field and choose **Test on URL**. Inspect the returned links before enabling **Automatic trigger enabled** and saving again. Testing runs the reader but does not queue its returned files.

Readers use **xd.fetch**, **xd.html_select**, **xd.url_join** and JSON helpers, then return a title and file/HLS/DASH items. They cannot call the automation download/queue controls, do not execute a page's JavaScript, and cannot access localhost or private-network URLs. Built-in site readers take priority. Plain automation scripts cannot call **xd.fetch**.

### Triggers, Stop and sharing

**Run script** uses the saved definition; save edited code before running. Automatic startup, interval and completion/failure triggers require the app open or in the tray. **Stop script** cancels its queued run or stops its worker; already submitted downloads continue. Turning an automatic trigger off prevents future events and does not stop a running script. A manual run has an empty **event.downloads** list; use **Editor actions → Run with sample…** for completion/failure examples.

**Export script…** saves code/settings in **.de-script.json**. Import creates a new unsaved draft with automatic triggers and file-changing permission off; choose any queue again, review the code, then save. Source literals are shared, but logs, stored values, identity and automatic enablement are not. Lua file operations require **Can change downloaded files**; PowerShell remains optional and runs with your Windows account's access.

### Core API and shared scripts

Use **Extensions → Scripts** for both automation and custom site readers. The trigger decides which operations are available: ordinary scripts control downloads and queues; Site reader scripts resolve matching pages and return links for the normal download engine.

Choose **Core API** in the Lua editor header to search available functions and copy their signatures. Autocomplete uses the same catalog. `xd.api_version` is currently **1**, `xd.app_version` is the installed app version, and `xd.script_kind` is `automation` or `site_reader`. Check `xd.supports("xd.fetch")` for function availability; this is not a permission grant. Existing `xd.add`, queue, file and stored-value functions retain their contracts.

Both roles can use these pure core functions, which perform no networking or file access:

| Function | Result and limits |
| --- | --- |
| `xd.json(text)` / `xd.to_json(value)` | Decode/encode JSON. |
| `xd.url_encode(text)` | Encode one URL component. |
| `xd.url_join(base, relative)` | Resolve an HTTP(S) URL; reject embedded credentials and URLs over 16 KiB. Network destination checks still happen when fetched or downloaded. |
| `xd.html_select(html, selector, attribute)` | CSS selection returning a list of strings. Omit attribute for element text; use `"href"` or `"src"` for links. HTML entities are decoded and whitespace at the ends is trimmed. It does not execute JavaScript or follow the document's base element automatically. Limits: 2 MiB HTML, 512-byte selector, 1,000 results, 1 MiB total result text. Exceeding a limit raises an error. |

For example, a Site reader can call `xd.fetch(event.url)`, select `a.download[href]` with `xd.html_select`, resolve each link against the reply's final `url` with `xd.url_join`, and return `{items={{kind="file",url=...}}}`. Set matching Pages, use Test on URL, and inspect the results before enabling its automatic trigger. Built-in site precedence, public-network-only checks and Direct connection requirements still apply.

**Import script…** opens a `.de-script.json` package as a new unsaved, disabled draft. Review the code, choose a local queue for queue-specific triggers, and explicitly enable file access if appropriate. Save before running or enabling the trigger. Import never overwrites a saved script, copies stored values, or runs the code. Unknown package/API versions and invalid definitions are refused. Unsaved editor changes are protected by a replacement question.

**Export script…** writes the current code and settings, including unsaved edits, to a package. Logs, stored values, saved identities and automatic enablement are excluded. Code literals are included: remove any private URLs, tokens or passwords before sharing. Open file… and Save to file… remain available for plain .lua/.ps1 code. PowerShell retains its existing full Windows access; importing it does not make it restricted Lua.

Working examples are included as `examples/core-api-automation.lua` (read-only queue/status reporting) and `examples/custom-site-reader.lua` (adapt its CSS selector to a public site). Script API 1 is separate from the app version; compatible additions keep API 1, while a future incompatible contract needs a new API version. Sharing scripts does not install external programs or add unsupported protocols.

To edit a script in another program, use Open file… and Save to file… in the editor's header. Open file… copies a .lua or .ps1 file into the editor and asks first if it would replace unsaved code; choose Save script to keep it. Save to file… writes the editor's code to a file.

Use Extensions in the toolbar to return from this guide to the editor. Your unsaved code is kept. The Language picker replaces only an untouched starter example; custom code is kept, so paste Lua code after switching from PowerShell. Save edits before running.

### Live syntax checks and autocomplete

Lua and PowerShell syntax checks run automatically after a short typing pause, without saving or running the code. The editor shows line numbers, syntax colours and error markers. Drag its bottom resize grip for more editing space. Click an error below the editor to move to its line. No syntax errors means the code parses; runtime errors still appear in Run logs.

Type xd.que to see xd.queues(), or press Ctrl+Space for suggestions. Up/Down selects an entry; Tab, Enter or a click inserts it. Escape closes the suggestions; press it again to leave the editor. Tab indents when suggestions are closed. Ctrl+Z undoes a completion. PowerShell offers Invoke-DownloadEngine and $Event helpers; site readers offer their own web-reading API. Suggestions also include identifiers from earlier in your code, but do not perform full type or scope analysis.

### Lua basics with your downloads

local creates a variable. Text goes in quotes; -- starts a comment. A table can hold a list or named fields. Lists start at index 1: jobs[1] is the first result, and job.name reads its name. ipairs walks a list. if chooses what to do, function defines reusable code, and end closes these blocks. The .. operator joins text.

This read-only example lists downloads and counts completed ones. With no downloads, the count is zero.

```lua
-- Example: inspect
local completed = 0
local function describe(job)
    return job.name .. " - " .. job.status
end
for _, job in ipairs(xd.downloads()) do
    print(describe(job))
    if job.status == "complete" then
        completed = completed + 1
    end
end
print("Completed downloads:", completed)
```

### Add a real download

Create another manual Lua script and paste the example below. It downloads W3C's sample PDF into a queue named Lua practice. It reuses that queue on later runs. Each run adds another download, so run it once for your first test.

```lua
-- Example: download
local url = "https://www.w3.org/WAI/ER/tests/xhtml/testfiles/resources/pdf/dummy.pdf"
local queue
for _, item in ipairs(xd.queues()) do
    if item.name == "Lua practice" then queue = item end
end
queue = queue or xd.create_queue("Lua practice")
local jobs = xd.add(url, {
    queue = queue.id,
    name = "lua-example.pdf"
})
assert(jobs[1], "No download was added")
xd.start_queue(queue.id)
print("Added download:", jobs[1].id)
```

Save script → Run script, then open Lua practice in the sidebar. Wait for Completed and use Open folder. The script succeeds when its add/start commands are accepted; that is separate from the file finishing. Existing routing rules may choose a different queue. Replace url and name to download your own direct HTTP, HTTPS, FTP or FTPS file. A video watch-page URL needs the browser video workflow instead.

queue.id identifies the queue even if you later rename it. xd.add returns a list; jobs[1].id is the first download ID. A new queue starts paused, so xd.start_queue is necessary. nil means no value; queue or xd.create_queue(...) creates the queue only when it was not found.

### Run automatically when a download finishes

Create a Lua script named Completion log. Paste this example, set Trigger to Download completed, choose All queues or the queue to watch, tick Automatic trigger enabled, then Save script. Finish a new download after saving it, for example with the PDF script above.

```lua
-- Example: completion
if #event.downloads == 0 then
    print("No completed files in this run; use Download completed.")
end
for _, file in ipairs(event.downloads) do
    print("Finished:", file.name or file.id)
    if file.saved_path then print("Saved to:", file.saved_path) end
end
```

Check that script's Run logs for Finished and the saved path. Clicking Run script creates a manual event even when an automatic trigger is selected, so its downloads list is empty. The message above explains that case. #event.downloads gives the list length. Each automatic completion run can contain up to 100 files; removed files may have no name or saved_path.

App startup runs on the next launch. Every interval runs at the selected number of minutes (1 to 10,080). Queue completed waits until every remaining file in a nonempty selected queue is complete; it supplies event.queue and an empty event.downloads list. Use xd.downloads() and compare each job.queue with event.queue to inspect that queue. event.trigger is manual, startup, interval, download_completed, download_failed or queue_completed.

Keep the app open or in the tray for triggers to run. Saving or re-enabling starts watching from that point; earlier completions are not replayed. A script cannot overlap itself. Turn off Automatic trigger enabled and save to prevent future automatic runs; use Stop script to stop an already running one.

### Retry failed downloads and remember between runs

Create a Lua script named Retry failed. Paste this example, set Trigger to Download failed, choose All queues, tick Automatic trigger enabled, then Save script. It runs when a download ends up in Failed, after Download Engine's own automatic retries.

```lua
-- Example: retry
for _, file in ipairs(event.downloads) do
    if pcall(xd.retry, file.id) then
        print("Retrying:", file.name or file.id)
    else
        xd.notify("Download still failing", (file.name or file.id) .. ": " .. (file.error or "no details"))
    end
end
local handled = (xd.store.get("handled") or 0) + #event.downloads
xd.store.set("handled", handled)
print("Failed downloads handled:", handled)
```

Each entry in event.downloads has id, queue, name, error and attempts, the number of times Download Engine tried. xd.retry continues from where the download stopped; xd.restart starts it over. Scripts can retry or restart each download 5 times until it completes, so the sixth xd.retry fails and this example shows a Windows notification instead. pcall catches that failure. Clicking the notification opens the run's log.

xd.store keeps values between runs of this script, also after a restart. xd.store.get(key) returns a value or nil, xd.store.set(key, value) saves a number, text, true or false, or a table, and setting nil removes the key. xd.store.keys() lists the keys. The script settings show Stored values with Show and Clear.

To try the script without waiting for a failure, save it and choose Run with sample…. Tick the downloads that need attention and choose Run sample. The run gets the same event.downloads, event.sample is true, and Run logs label it Sample. Commands that would change something, such as xd.retry, xd.store.set and xd.notify, only write a line starting with Would; nothing changes.

### Write logs and handle errors

print and info are blue, warning is light red, and error is red. An error log is a message; it does not fail the run. error(...) or assert(false, ...) fails it. pcall returns true on success or false and the error on failure, so you can handle a problem and continue.

```lua
-- Example: logging
xd.log("info", "Started")
xd.log("warning", "This is a warning")
xd.log("error", "This is an error message")
local ok, message = pcall(function()
    error("Example failure")
end)
if not ok then xd.log("warning", "Handled: " .. tostring(message)) end
print("Still running")
```

This example should finish as Succeeded, with all three colours and Still running in its log. Remove pcall when an error should stop the script. Script output lives under Extensions → Scripts → Run logs; the toolbar's Logs page contains application diagnostics instead.

### Download Engine Lua API

xd.queues() returns queue tables with id, name, running and max_active. xd.create_queue(name) returns a new paused queue; duplicate names fail. xd.start_queue(id_or_name) and xd.pause_queue(id_or_name) control one queue.

xd.downloads() returns download summaries; xd.status(id) returns one summary. Fields include id, name, status, downloaded, total, queue, directory and error. total and error can be nil. Status strings include queued, downloading, paused, complete and failed. saved_path belongs to completed event entries, not download summaries.

xd.add(url, options) returns added download summaries. Optional queue, folder and name values must be strings. folder must be an absolute path inside your configured download folder or a category folder, including their subfolders; a Lua Windows path can use a long string such as [[C:\Downloads]]. Linked or redirected folders are refused. These limits also apply when Can change downloaded files is enabled. Omit folder to use the app's folder rules. Unknown options fail.

xd.pause(id), xd.resume(id) and xd.pause_all() submit controls. Resume wakes an idle, unscheduled Main queue. Other paused queues still need xd.start_queue. Commands can complete asynchronously; check xd.status for the resulting download state.

xd.retry(id) tries a download that needs attention again and xd.restart(id) starts a download over. xd.notify(title, text) shows a Windows notification, at most 5 per run; Preferences → Startup & tray → Show notifications from scripts turns them off, and the run log always keeps them. xd.rename(id, name), xd.move(id, folder) and xd.remove(id, {delete_file = true}) change a finished download's file. They work only when Can change downloaded files is ticked in the script's settings. Moves stay inside your download folder and category folders, and nothing is ever overwritten.

xd.sleep(milliseconds) waits from 0 to 60,000 milliseconds per call. It counts toward the script timeout. Use a delay when polling status rather than a busy loop. xd.command passes CLI arguments as separate strings; for example xd.command("queue", "limit", "main", "2") changes Main queue's concurrency. Supported command roots are list, status, add, pause, resume, pause-all, queues, queue, request, cancel, automation, retry, restart, rename, move, remove, notify and state. See the packaged docs/automation.md for CLI argument details.

### Stop, limits and troubleshooting

Timeout is 1 to 3,600 seconds. Stop script, timeout and app exit terminate the script worker, including an infinite loop. App commands and downloads already submitted continue; pause those separately if needed. Each run uses the saved revision; editing does not change a running script.

Lua includes table, string, math, UTF-8 and coroutine libraries. It has no io, os, require, package, debug, load, loadfile or dofile. Use optional PowerShell for general Windows file or program access. Each Lua VM is limited to 64 MiB; scripts to 64 KiB; retained output to 128 KiB per run. The latest 100 finished runs are retained. Variables reset for every run; use xd.store to keep values between runs.

Run disabled: save changed code first and wait for the current run to finish. No output: inspect the selected script's Run logs and scroll down. No automatic run: enable the trigger, save, keep the app running and cause a new event. A manual run has no completion files. A red message with Succeeded: logging an error does not throw it. Syntax or command failure: read the failed run's error and line number; check quotes, matching end statements, IDs and option names. After a crash, check the interrupted run and download state before running again.

### Site readers: add your own video sites

A site reader is a Lua script that teaches Download Engine a video site it does not know.

1. Open Extensions → Scripts → Loaded scripts → + New script. Keep Language set to Lua and choose Trigger → Site reader. The editor switches to a starter reader.
2. Under Pages, add the pages it reads, such as `example.com/watch/*`, and choose Add page. `*` matches anything; `*.example.com` covers every subdomain. Leave Automatic trigger enabled checked.
3. Write the reader. `event.url` is the page. Read it, or the site's own API, with `xd.fetch`, and return what you found:

```lua
local page = xd.fetch(event.url)
local stream = page.body:match('"(https://[^"]-%.m3u8[^"]*)"')
if not stream then error("No video stream found on this page") end
return {
    title = page.body:match("<title>(.-)</title>"),
    items = { { kind = "hls", url = stream, label = "All qualities" } },
}
```

4. Choose Save script, enter a page under Test on URL and choose Test. The result lists what the reader found; nothing is downloaded. Errors appear in Run logs.

After setup, the browser button, **Find videos on this page**, **Add URL** and **Tools → Download video** open matching pages with your reader. A single stream opens its quality choices directly. For several items, choose files or open a stream and use **Back** to return to the list. If your Lua reader fails on a page opened from the browser, Download Engine shows what the browser found. YouTube, Bilibili, TikTok and Twitch always use the built-in readers.

Site readers can read web pages but cannot see or change your downloads. Their requests and returned downloads reach the public internet only: home-network and local addresses are refused and browser cookies and logins are never sent by the reader. Choose Preferences → Connection → Proxy → Direct connection to use a reader or download its results; System and custom proxies are refused because they cannot guarantee the same address checks. Redirects to another origin drop script-supplied headers and cannot forward a POST body. The full reference is in docs/automation.md.

### Segmented media providers

Download Engine 3.11.0 adds `xd.media_plan(...)` to Lua download providers and
installed extensions. A media plan contains ordered segments and selected video,
audio and subtitle tracks. The core downloads and verifies segments, lets Lua
process encrypted bytes using a supplied key, then muxes the tracks into MKV or
MP4 with the bundled FFmpeg. Language, title and default-track metadata are kept.

Choose **Download provider** as the script trigger, adapt
`examples/media-provider.lua`, save it, enter **Source URL** and choose **Add
provider download**. Pause/Stop keeps completed segments; Resume refreshes links
and verifies saved bytes. An unfinished segment restarts from its beginning.
Wrong hashes or incompatible tracks fail without publishing a partial result.
The core downloads one segment at a time and copies video/audio without re-encoding.

Read `docs/lua-media-providers.md` for fields, callbacks, protected keys and the
offline test command. The first media job raises profile compatibility to version
7; older app builds cannot reopen that profile. These APIs were tested with generated
encrypted samples. The bundled implementation does not currently include Widevine
license handling or Crunchyroll authentication. These are technical capabilities
of this build, not additional software license conditions.

From 3.13.0, a provider can make binary HTTP requests with `xd.fetch_bytes` and
pass a newly received AES key through `xd.handoff_key` to its offline processor,
which uses `xd.session_key`. Keys are temporary and reacquired on resume; they
are not saved in a download plan. The media-provider guide explains the API and
its permission limits. These helpers do not themselves implement a DRM protocol.

From 3.14.0, `xd.http_session` lets a provider or site reader use cookies and headers
you supply, in a temporary session restricted to one origin. Extensions must request
this permission in their install/update review; browser logins are not imported.
Media authors can use `lua_segment`, `prepare_track` and `transform_segment` for
variable-length processing. Initialization replays after a restart and saved outputs
are checked by size and hash. See `docs/lua-media-providers.md` for the contracts,
memory limits and offline examples. Format parsing and service protocols remain
the extension author's implementation.

From 3.15.0, extension authors can use additional HTTP methods, protected binary
and RSA-key imports, digest/HMAC/RSA helpers, explicit download sessions and
stream processing for segments larger than 8 MiB. Unknown segment sizes are
measured during download. ASS subtitles preserve their styling in MKV; MP4
converts them to text subtitles. See `docs/lua-provider-core.md` for working API
examples, limits and offline verification. Imported credential files are chosen
under the extension's Settings; scripts cannot read arbitrary local files.

For a runnable extension with quality, language and container settings, see
`plugins/offline-episode/README.md` beside the installed application resources.
The source archive also includes `examples/offline-episode/README.md`, and a
companion `Offline-Episode-1.0.0.zip` can be extracted separately. Run its sample
server, choose Review install for the demo in Extensions, enable it and paste
the printed local address into Source URL. All media is generated sample content;
no service account is needed. The server exists only to provide an offline source.

### Download providers — API 1

Choose **Download provider** in **Script settings → Trigger**, keep Lua, adapt the
starter and save it. Enter **Source URL** and an optional file name, then choose
**Add provider download**. The job uses Main queue and normal download folders.
Pause, Resume and Stop live in the download list. Each job keeps the exact saved
script revision; editing the library cannot change an existing job.

Return four callbacks: `resolve(request)`, `refresh(request, previous)`,
`transform(plan, bytes, offset)` and `finish(plan, result)`. Plans contain
`url`, positive `size`, trusted `input_sha256` and `output_sha256`, and
`transform_id`. Hashes are lowercase SHA-256. Transform returns exactly as many
bytes as it receives. Offsets are absolute; chunks are at most 256 KiB.

`xd.aes_ctr(key_or_handle, counter_hex, bytes, offset)` provides native AES-CTR.
`xd.aes_blocks(key_or_handle, blocks)` lets Lua implement its own construction.
`xd.key(protected_token)` opens a provider-bound Windows-protected key as an opaque
handle in the processor. Provision tokens locally with `scripts protect-key ID`,
reading the private hex key from redirected stdin instead of command arguments.
`xd.fetch` is available only during resolve/refresh and retains the public-only site-reader network rules. Providers cannot
access files, launch programs, mutate downloads, or read saved logins. Each
callback has a timeout capped at 60 seconds and a 64 MiB Lua memory limit.

Resolvers and processors run in separate fresh workers. `xd.phase` is `resolver`
or `processor`; processor source never has `xd.fetch`, even during initialization.
Use `xd.key` in the processor and the absolute offset; globals from refresh do
not carry into processing or survive a pause. Stored plans and processor callback
plans contain size, hashes and transform identity, with no resolved URL.
The core verifies encrypted bytes first, checks saved processing checkpoints on
resume, and independently verifies the final hash before publishing. Transfer
progress can show 100% while Processing with Lua provider is still running.

Bundled examples: `examples/download-provider.lua` and
`examples/download-provider-custom-ctr.lua`. Their public test keys and hash
placeholders must be replaced with metadata for your own file. Read
`docs/lua-providers.md` for the complete contract and offline test command.
These are examples, not verified integrations with any particular service.

Frozen job source is encrypted with Windows DPAPI, bound to the current Windows
account. Existing saved jobs upgrade atomically; old backups and private literals
in library source or exported scripts are not erased. Use protected tokens for
private keys and keep shared scripts free of private credentials.

Saving a provider upgrades profile compatibility to data/writer version 3: older
builds then refuse to write the profile. Plain URL exports omit provider jobs. Share reviewed script
packages separately. The earlier standalone lab uses a different experimental API.

## Command line

### Open PowerShell in the app folder

Find the folder containing de.exe and de-cli.exe. Open PowerShell there. Run the following read-only commands to see the available commands and current queues:

```powershell
.\de-cli.exe --help
.\de-cli.exe queues
.\de-cli.exe list
```

### Download a test PDF

This example creates a paused queue, adds W3C's sample PDF, then starts the queue. Use a new queue name if CLI test already exists. Enabled automation rules can override the requested queue.

```powershell
.\de-cli.exe queue create "CLI test"
.\de-cli.exe add "https://www.w3.org/WAI/ER/tests/xhtml/testfiles/resources/pdf/dummy.pdf" --queue "CLI test"
.\de-cli.exe queue start "CLI test"
.\de-cli.exe list
```

### Read a download ID and status

Commands return JSON. Read commands use result; commands that change state use receipt.result. A successful add returns an array of added downloads. For an existing download, copy its id from list and run status followed by that ID.

```powershell
$downloads = (.\de-cli.exe list | ConvertFrom-Json).result
$downloads | Format-Table id, name, status, queue
```

### Add a batch or control a queue

Create a UTF-8 file with one direct URL per line, then pass its absolute path to batch. Add --queue followed by a queue name or ID. Blank lines are ignored. A batch accepts up to 1,000 links and rejects the whole batch if one link is invalid.

export followed by a new file name ending in .json or .txt saves the download list, or one queue with --queue. It reads the list without starting the desktop and never replaces an existing file. Import the result with Tasks → Import list…, or pass a .txt list to batch.

```powershell
.\de-cli.exe export "C:\Backup\downloads.json"
.\de-cli.exe export "C:\Backup\work-links.txt" --queue "Work"
```

queue pause followed by a queue name pauses it; queue start starts it. pause or resume followed by a download ID controls one download. Resume wakes an idle, unscheduled Main queue. Other paused queues must be started before their files can resume.

### Script behavior

Commands that change state launch the desktop if needed. Read commands do not. Both use the same local data as that copy of the app. The CLI is not a separate download service.

Exit code 0 means success, 1 means failure or rejection, and 2 means the request is still running or has an uncertain outcome. Check the exit code and command receipt before retrying. Reuse --request-id with the same UUID and command to avoid duplicate submissions. After the detailed receipt is pruned, a compact record still prevents replay and returns retired; inspect current state before choosing a new operation.

Direct HTTP, HTTPS, FTP and FTPS file URLs are supported. Use the browser or desktop video review for YouTube, Bilibili, TikTok, Twitch and HLS/DASH quality selection. Keep passwords and private tokens out of command lines and shell history. The packaged docs/automation.md contains the full command and receipt reference.

## MCP integration

### Connect a local AI client

MCP lets a compatible AI client inspect and control Download Engine through named tools. It uses localhost HTTP and keeps running when clients disconnect. Open the MCP popup on the top toolbar, Tools → MCP control, or Preferences → Browser & AI → AI connection (MCP). Close it with × or Escape to return to the same page or Preferences draft. Closing the popup keeps the server running and retains pending MCP edits for the next time you open it; use Save settings or Start server to apply them.

Keep port 17842 or choose an unused port. Select View only for inspection, or Allow changes and then choose Download controls, Queue controls, Approved Lua scripts, and Approved PowerShell scripts independently. Scripts start disabled and also require local approval of their exact saved revision. Click Start server; this also saves your settings. Wait for Running, then click Check connection to verify authenticated access. This checks the local server; your AI client still needs to connect separately.

Once running, click Copy client config and paste into your AI client's MCP settings. For manual setup, choose Streamable HTTP, use the copy button beside Server URL, add a header named Authorization, and use Copy access header for its value. The URL can be copied before starting; configuration and access-header copying and connection checks appear when running. The configuration contains a private token; keep it out of chat and public files. The AI client must run on this computer and support HTTP headers. Client formats vary; the app does not modify client settings for you. Click the suggested first prompt to copy it. Scroll inside the popup at smaller window sizes to reach the lower controls. Setup guide and Open logs stay below the scrolling area when opened from the toolbar or Tools menu.

MCP is off by default with View only selected. Start with Download Engine enables automatic startup after you save. It runs while this copy is open, including in the tray, and stops when the app exits. Stop server disconnects AI clients; accepted downloads and scripts keep running. Stop before changing port or access, then restart and reconnect the client. To disable future automatic starts, uncheck Start with Download Engine and save.

### Optional terminal setup

The terminal server is independent of the page. Open PowerShell beside de.exe and de-cli.exe:

```powershell
.\de-cli.exe mcp
```

Leave that terminal running. The address is http://127.0.0.1:17842/mcp. Open a second terminal in the same folder and print the connection settings:

```powershell
.\de-cli.exe mcp-config
```

Add the printed download-engine entry to your client's MCP settings. CLI flags do not read or overwrite the MCP popup settings. The terminal defaults to port 17842 and allows changes. Stop the desktop-owned server before starting the terminal server on that same port.

Start mcp --read-only to allow inspection only, or mcp --no-start if you want to open the desktop manually. Otherwise mutations launch the desktop when needed; reads do not. Use --port 17843 on both mcp and mcp-config if the default port is occupied. Press Ctrl+C in the server terminal to stop it. Disconnecting a client does not stop the server or accepted downloads.

### Try it and give the AI its guide

Ask your AI: Read Download Engine's get_usage_guide, then show my queues and paused downloads. The built-in tool returns the AI guide that ships with this version. A copy is in docs/mcp-ai-guide.md, ready to give to another AI. Download summaries omit stored URLs and authentication fields; names, script source and logs can still contain private or untrusted text.

With Allow changes enabled, ask: Create a paused queue named MCP practice and add this direct file URL to it. Replace the URL with one you want to download. Review the proposed tool calls in your client. Ask it to start MCP practice when ready, then check until the file is complete. A successful command receipt means the command was accepted; it does not mean the file has finished downloading.

For Lua: save a script under Extensions → Scripts first, review its source and permissions, then approve the exact revision locally with de-cli mcp-approve-script SCRIPT_ID REVISION. Enable Approved Lua scripts on the server before asking the client to run it and read its logs. Editing or resaving invalidates approval; de-cli mcp-revoke-script SCRIPT_ID revokes it. PowerShell needs its separate server permission and revision approval, and can access files and execute programs. An approved script retains its own automation capabilities; the direct download/queue tool switches do not sandbox it. MCP cannot grant approvals or upload/edit scripts. Manual runs have no completed-download event files.

### Profiles, retries and cancellation

Use the CLI beside the app whose history you want to control. It follows portable.json or the installed profile. An absolute DOWNLOAD_ENGINE_HOME selects a test profile; set it in both terminals before generating configuration and starting the server. Use a separate port for each simultaneous profile. Tokens are encrypted for your Windows account in the profile's mcp-token.dpapi file.

Changing tools accept request_id, a UUID your client can reuse for the same operation after a lost reply. The MCP JSON-RPC ID is a separate transport identifier. get_request checks a saved command receipt. Do not blindly submit a second add with a new UUID: it can create another download. Detailed receipts retain the latest 1,000 commands; compact ID records continue to prevent replay and return retired after result removal. Requests already pruned by older versions before this protection was introduced cannot be recovered.

Cancelling a call can cancel a command still waiting; work already claimed by the desktop is not undone. Use pause_download or pause_queue to stop transfers, and stop_script for a running script. Inspect the returned receipt and actual state before retrying. Modern clients cancel by closing the response stream; older clients send a cancellation notification. List tools support offset and limit, up to 100 items per page.

### Connection troubleshooting

Connection refused: start the server and check the address. 401: copy the current profile's full Authorization header. 403: use the exact local address; remote origins are rejected. 405 in a browser is expected because this is an MCP endpoint, not a webpage. 429: wait for active calls and retry with the same request ID. An expired older-client session needs to initialize again.

If the port is occupied, stop the other server or choose another port on the MCP popup. Download Engine never takes over another listener. Copy the new configuration and reconnect your AI client. If tools only allow inspection, stop the server, select Allow changes, start it again, and reconnect the client.

### Recover an unreadable token

An unreadable token may be damaged or belong to a different Windows account. Use the original Windows account if possible. To reset it, open Logs → Open log folder and go one folder up to the profile's data folder. Choose Tasks → Exit (or Exit in the tray menu) and stop every terminal MCP server for that profile. Remove only mcp-token.dpapi; keep the database and downloads. Open Download Engine, start MCP, and use Copy client config to update your AI client with the new token. Existing client tokens will no longer work. Do not copy the private token into chat or logs.

Stop the MCP server and close Download Engine before replacing executables during an update. The complete connection and protocol guide is in docs/mcp.md.

## Antivirus scanning

### Choose a scanner

Open Preferences → Antivirus → Antivirus scan. Choose Microsoft Defender, Malwarebytes, Kaspersky, Bitdefender, ClamAV, or a compatible custom command-line scanner. Only the selected scanner's help and app actions appear. Check setup validates the saved-path/configuration requirements without starting a scan or changing your protection settings. Integration found does not prove that the antivirus engine, signatures, or license are ready; a scan checks availability.

Malwarebytes, Kaspersky and Bitdefender consumer integrations use the installed English Windows Explorer scan action in the standard Program Files installation. Explorer must be running. Kaspersky uses Scan for viruses; the others use Scan with Malwarebytes or Scan with Bitdefender. The action must be exposed as an individual Explorer command. A submenu-only, localized, missing or ambiguous action is reported as unavailable; use the antivirus app to scan manually in that case. Download Engine never falls back to opening the downloaded file. These adapters do not automate Bitdefender BEST or Kaspersky Endpoint policy management.

Automatic requests are optional and off by default. Try Tools → Antivirus Scan → Single with one harmless completed text file first. Review its result in the antivirus app. For Batch, wait for each scan to finish before choosing Scan next file. A request is never shown as No threats found. To test Stop batch, stop during a review pause and confirm no next request starts. Stop any scan already running in the antivirus app itself.

### Scan one download

Open Tools → Antivirus Scan → Single. Choose one completed download and select Start scan. If a completed download is selected in the main list, it is preselected here. Cancel scan stops this request; it does not cancel unrelated scans or open the file. For Malwarebytes, Kaspersky or Bitdefender, review the result in its app and select Finish review; a request is not a verified clean result.

Single and Batch share the same dialog. You can switch modes before scanning or after the current run finishes; switching to Single keeps at most one selected file. Tabs are disabled during scanning, cancellation and external antivirus review. New scan refreshes the completed-download list after a run. Saved results remain available through each download’s Antivirus scan / result action.

### Scan several downloads

Open Tools → Antivirus Scan → Batch to scan completed downloads from any queue. Tick the files you want, or use Select all. Clear selection unchecks every file. Start scan uses the scanner configured in Preferences → Antivirus → Antivirus scan; it does not enable automatic scanning or open any files.

The progress bar shows how many selected files have been processed. Files run one at a time. Each row shows its result; hover over a shortened message for details. Missing files and scanner errors never count as a clean result. Downloads removed, restarted or changed after selection are skipped. A file already queued for another scan is also skipped.

Stop batch cancels the active scan and prevents the remaining files from starting. Closing the dialog or pressing Escape also stops the batch. Other automatic scans are unaffected. Finished reports remain with each download: right-click it and choose Antivirus scan / result. Opening the batch dialog again starts a fresh selection.

Malwarebytes, Kaspersky and Bitdefender use external scan requests: Download Engine shows Scan requested, not No threats found. The Explorer action returns before the scan finishes and does not tell Download Engine if the antivirus rejected a request because another scan was running. To avoid overlapping requests, the batch pauses after each file. Open the selected antivirus, wait for the scan to finish and review its result, then choose Scan next file. If the antivirus said another scan is in progress, wait until it finishes and choose Retry this file instead. Finish batch confirms review of the last file. A failed request also pauses for retry or review.

Stop batch cancels the remaining requests and ends the review pause; it cannot stop a scan already handed to the antivirus. Closing the dialog has the same effect. Defender, ClamAV and configured command-line scanners wait for their scanner process and continue automatically.

## Preferences & logs

### Display language

Choose Preferences → Appearance → Language to use English, Simplified Chinese,
Traditional Chinese, Malay, Japanese, Korean, Vietnamese, Thai, Polish, Russian,
Ukrainian, Arabic, German, French, Swedish, Norwegian Bokmål, Swiss standard German, Italian or Romansh. Changes apply after Save and persist across
restarts. System language follows Windows, with English fallback. The browser
extensions have their own language selector under Browser options. Setup offers
the same nineteen language choices and seeds fresh installed profiles while preserving an
existing app choice. Files, credentials, custom names, scripts and API identifiers
are unaffected. See docs/localization.md for font support and translation scope.

### Appearance and destinations

Preferences controls theme, row density, the details panel, sidebar labels and table columns. Use Save to apply these choices. Download folders sorts newly added files by type; changing these settings does not move existing files.

On every launch, an installed copy checks the current Downloads location registered with Windows, including a folder moved to another drive. New profiles use its Download Engine subfolder; older profiles keep the IDM EX name. Restart the app after changing the Windows Downloads location. Portable copies resolve their default downloads folder beside the app each time they start. Explicitly chosen folders and existing downloads retain their saved paths, so check custom paths when moving to another PC. Folder lookup errors are shown instead of silently using a different location.

Speed limits cap transfers. Data quotas limit how much data may be transferred in an hour or day. Connection configures the proxy used for HTTP and HTTPS downloads, HLS/DASH previews and segments, YouTube lookups, and manual or scheduled website scans. Browser integration connects extensions to this copy of the app.

### Tray behavior

Startup & tray controls background operation and completion messages. Closing the window can leave Download Engine running in the tray. Use Exit from its tray menu to stop the app completely. Downloads, schedules and automation require the app to be running.

Play a sound when downloads finish is off by default. When it is on, Download Engine plays one Windows sound when nothing is left downloading or waiting to start, including automatic retries, rather than one sound per file. If a file in that batch needs attention, it plays a warning sound instead, but only while Notify when a download needs attention is on. The sounds follow your Windows Sound settings, so an event set to None stays silent, and they stay quiet over full-screen apps and presentations.

### Read diagnostics

For crashes, open **Help → Crash reports** (also available from Logs). The desktop
offers unreviewed reports on the next launch. Select a report, expand **Review
report contents**, then **Copy report** or **Export report** if you want to share
it. **Report an issue** opens an empty GitHub issue form; attach the exported JSON
yourself after reviewing it. A successful export closes the dialog and shows a
confirmation; cancelling or a failed export leaves it open. Closing the dialog
acknowledges the reports without deleting them, so they remain available in Help.
Reports stay local and are never uploaded automatically.

A captured Rust panic includes version, platform, time, component and the code
location, not the panic message, download URLs, credentials, personal file paths
or process memory. A worker panic does not always close the app. An unclean-exit
report means the previous desktop session did not finish normally; power loss or
forced termination can cause this too. It is not a diagnosis of a particular
bug. Native crashes and out-of-memory failures do not yield a stack dump.

Reports are stored in the active profile's `logs/crashes` folder. Startup
maintenance keeps the newest 20 valid reports. If the profile is unwritable, a
report may not be saved; existing reports can still be reviewed.

Open Logs in the top toolbar beside Preferences. Messages are selectable text with level badges: errors are red, warnings are amber and information is blue. Use search and filters to find an event. Open the log folder or export diagnostics from this page.

Extensions → Run history records rule, script and extension runs; Logs records application and connection events. Extension popup → Browser options → Diagnostic log contains browser-side events. Include the error and approximate time when reporting a problem.

### Company logins and proxies

Open Preferences → Connection → Proxy. Choose Direct, System proxy, or Custom proxy. A custom proxy applies to all HTTP/HTTPS destinations and never falls back to a direct connection after a failure. Start a new preview or scan, or pause and resume an active download, after changing its route. FTP/FTPS remains direct.

For a company HTTP proxy, enter its http://host:port address, choose NTLM or Negotiate (Kerberos / NTLM), choose Enter login and supply DOMAIN\username or user@domain and a password. For a remote proxy without transport encryption, explicitly allow that trusted proxy connection. NTLM/Negotiate uses challenge responses; an HTTPS file stays encrypted inside the proxy tunnel. Passwords are saved separately from website logins in Windows Credential Manager.

Enterprise authentication requires Windows and Direct connection or a Custom http:// proxy. Choose one of those in Preferences → Connection → Proxy before using a company file-server login. Automatic System proxy discovery and custom HTTPS/SOCKS proxies are not supported on the same enterprise-authenticated request. Basic authentication keeps the existing System, HTTP, HTTPS and SOCKS5/5h options. Through an enterprise proxy, a destination without its own file-server login must use a hostname, not localhost or an IP address. An unauthenticated proxy used with an enterprise file-server login must also use a hostname. This prevents Windows from selecting the current account implicitly for IP-based endpoints.

Use only a trusted proxy: it can resolve destination hostnames itself. The app still rejects disallowed local video destinations and off-site scan redirects, but a proxy owns the final network route. Website scans and video streams do not inherit website passwords or browser sessions; the new login support is for direct files and the proxy connection. Kerberos needs a reachable domain and a correctly registered server name; use its hostname, not an IP address. A 401 concerns the file server and a 407 concerns the proxy. Full domain sign-in must be checked in your organization; local tests cannot prove its configuration.

## Troubleshooting

### A download is queued but does not start

An idle, unscheduled Main queue starts automatically when adding or resuming a file. Otherwise, check that its queue is running, a concurrency slot is free, and no quota or schedule is holding it. An automation rule may have routed it into a different queue. Right-click the file and choose Start immediately to run it ahead of its queue; the overall 32-download limit and data quotas still apply.

### A rule did not run

Make sure it was enabled before the download was added. Check the exact hostname and initial file extension. An earlier matching routing rule takes priority. Read Run history for a missing queue or other error. Rules do not apply retroactively.

### A browser cannot connect

Check Browser setup and the extension ID for the correct browser. Reload the extension after an update, refresh the page, and use Check connection. Look at both the extension Diagnostic log and desktop Logs for the specific error.

### A CLI command timed out

Check its receipt state. A still-pending request is cancelled when the wait ends. A running request cannot be undone by closing PowerShell. Use request followed by its request ID to inspect the outcome before retrying. --wait accepts 1 to 120 seconds; the default is 15.

### The CLI shows different downloads

Run the CLI beside the copy of Download Engine that you use. Installed and portable copies may have different data folders. A DOWNLOAD_ENGINE_HOME environment variable selects a separate profile; remove it from your shell when you are finished with an isolated test.

### Downloads fail or a link expires

Read the download error and Logs. Check your connection, proxy, free disk space and server access. Retry only after fixing the cause. Use Update download link for an expired URL when offered. Some servers do not support resuming and require a restart.
