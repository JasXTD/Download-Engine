# Privacy policy

Last updated: 2026-12-07

This policy covers the official Download Engine project website, browser extensions
and their integration with Download Engine for Windows, macOS and Linux. The project
is maintained at [JasXTD/Download-Engine](https://github.com/JasXTD/Download-Engine).

Download Engine uses the information below to find, review, transfer and manage
downloads. The project does not operate an analytics, advertising, telemetry or
account-sync service that receives your download activity. Data does leave your
device when the desktop app contacts the websites and download servers needed to
fulfil your requests, or when you use integrations you configure.

## Project website

The [project website](https://jasxtd.github.io/Download-Engine/) is a static site
hosted on GitHub Pages. Its code does not set cookies, use browser storage, include
analytics or advertising scripts, or collect form submissions. Fonts and images
are served with the site. The Microsoft Store badge loads locally and opens
Microsoft’s listing when you click it. Other links take you to GitHub and browser
extension stores.

GitHub processes normal hosting requests and logs visitor IP addresses for security
purposes. See [GitHub Pages data collection](https://docs.github.com/en/pages/getting-started-with-github-pages/what-is-github-pages#data-collection)
and [GitHub's privacy statement](https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement)
for the hosting provider's practices.

## Information used and why

| Feature | Information handled | Purpose |
| --- | --- | --- |
| File capture and link recovery | Download and source-page URLs, filenames, browser download identifiers, file types, reported sizes and handoff status | Send eligible downloads to the desktop app, recover interrupted handoffs and avoid duplicate downloads |
| Page-link and video selection | Page URLs and titles, link text, filenames, image/audio/video resource addresses, media types and reported sizes; the browser's User-Agent for HLS/DASH reviews | Show downloadable items, let you choose files and prepare video reviews with the browser identity expected by some servers |
| Media detection | Media response URLs, content types, reported sizes and the associated tab | List detected media so you can decide what to download |
| Dailymotion video lookup | The video ID from the page you choose, public metadata and bounded playlist responses | Resolve a video on request, validate its playlist and fall back to browser detection when unavailable |
| Preferences and diagnostics | Language, capture filters, site choices, feature settings, timestamps, operation outcomes and diagnostic messages | Remember your choices and help diagnose connection or handoff failures |
| Desktop downloads | URLs, filenames, save paths, queue details, progress and completion/error state | Store your downloads and resume or manage them later |
| Optional browser login | Matching website authentication cookies, after permission and explicit approval | Allow the desktop app to make the approved authenticated file download |

Download URLs, filenames and page titles can contain personal information or
private access tokens. They should be treated as sensitive. The extension does
not read the browser's saved-password database.

File capture and media detection are enabled by default after installation
permissions are granted. You can turn them off independently in the extension.
Capture rules can exclude file types, sizes and sites. On-page video buttons also
have a separate site setting. Detection alone does not start a video download;
you choose an item for review first. These discovery, capture and login features
exclude private/incognito windows.

Media detection reads response metadata, not request headers, cookies or response
bodies. User-requested page scans inspect links and media resources already
present on that page. The on-page video control observes video elements and their
layout. The extension does not record general keystrokes or build advertising
profiles from browsing activity.

When you request a video review on a Dailymotion video page, the extension
contacts Dailymotion's public metadata endpoint and its HTTPS media hosts to
check playlists. These requests omit browser cookies and referrers. No media
segments are fetched by this lookup. Dailymotion and its CDN receive normal
connection information, including your IP address and the requested video or
playlist URL. The lookup runs only when requested, not during general browsing,
and is unavailable in private/incognito windows.

## Transfers to the desktop app and websites

The extension sends download requests to the companion application on the same computer. The Microsoft Store edition uses a one-time pairing code and an encrypted connection to 127.0.0.1. Pairing keys stay in the browser and the local Windows profile. Other editions use the browser's native messaging interface. The extension also reads queue
names and saved-folder information from that application to display download
destinations. A video review can include the page title and candidate media links;
an ordinary file batch sends the links you selected.

When you paste a file URL into the extension popup, the active tab contributes
only its origin (scheme, hostname and port), and only if it matches the pasted
URL's origin. The desktop may save that origin with the job and send it as the
`Referer` header. A different tab origin, a private tab, or an unavailable tab
contributes no source page. Jobs saved by earlier versions can retain their
original source-page URL.

During browser link recovery, the desktop may send the recovery page's origin
as the `Referer` when checking and downloading the replacement file. If you
accept the replacement, the queue keeps the recovery page and new file URL.
It also keeps the original file's origin (scheme, hostname and port) to check
redirects when the download resumes.

For HLS/DASH reviews, a compatible desktop can also receive the browser's
User-Agent string, which describes its browser and operating-system family.
The extension reads this value from its own browser environment, not from the
page or intercepted request headers. The desktop stores it with the selected
stream and sends it to the requested media servers for previews, downloads and
resume checks. The page's origin may be sent as Referer and, after an HTTP 403
with browser identity, as the Origin header used by CORS media requests. An
accepted Origin choice is reused in memory for that media server; a later 403
can retry without it. Page paths and query parameters are excluded. This does
not copy browser cookies or login headers.
Diagnostic logs record only whether the browser identity was included, not its value.
In Firefox, this transfer uses the optional Technical and interaction data
consent. Without that permission the browser identity is omitted. This option
is used for stream compatibility, not analytics or reporting to the developer.

If a reviewed HLS/DASH stream rejects the desktop with HTTP 403, compatible
extensions can fetch it through the open video tab. This sends ordinary browser
connection information to the reviewed media servers, with cookies and login
headers omitted. The browser enforces TLS and page CORS; redirects are refused.
Only bounded media bytes and selected response headers return to the desktop.
A temporary local connection token and reviewed server origins are saved with
the job for pause/resume; they are not included in diagnostic logs. The connection
ends when the tab closes or navigates, the extension reloads, or six hours elapse.
This fallback is unavailable for strict public-only jobs and explicit Direct or
Custom desktop proxy modes. Browser routing and DNS can differ from the desktop.

When you click the blue button on TikTok, the extension reads the selected player’s post ID, author, download settings, MP4 address and playback addresses. It checks whether TikTok explicitly allows the file for that player or offers an enabled Download command. The extension checks the player, post and file again when a transfer starts or resumes. On a post page, when that check does not confirm a download, the extension can match the selected clip’s playback addresses with the video file your browser already loaded for it. The tab then requests that one file from TikTok’s video servers the way TikTok’s player does, using the tab’s session, because those servers refuse the request without it. Cookies stay in the browser. That connection serves only that one file and lasts until the page is reloaded, left or closed, so moving to another clip first does not cancel the download you chose. If neither route applies, the button can show **Unavailable**. When a post page lacks details for the selected clip, the extension can read its public permalink once in the same tab without sending cookies. Captured files from neighboring posts are excluded from the blue-button review.

**Use my browser session for this download** starts checked for a verified TikTok MP4 or a matched TikTok playback file. It starts unchecked for other sites. You can clear it for one file or turn off the default in **Preferences → Browser & AI → Use browser session for TikTok**. Clicking **Add to queue** with the box checked authorizes the browser to request that file using the tab’s session. Opening the review alone does not start a download.

The browser applies its cookie and cross-origin policies. Cookies stay in the browser. Download Engine receives file bytes, selected response headers and a local connection token. It can retain the offer locally until the tab session expires if a queued quality later needs a browser check. It retains the address and token with an approved download for pause and resume. Scrolling to another TikTok post in the same document can finish sending the response already open for the selected file. A new request, including a retry after an incomplete file or a resume, needs the original player and its current offer.

The desktop app contacts the source websites, download servers and media services
needed for the downloads or previews you request. Those services receive the
normal connection and request information, such as your IP address, requested
URL, request headers and any authentication you explicitly configure. A proxy
you configure may also process the connection. Those services have their own
privacy policies. Plain HTTP and FTP do not encrypt network traffic; HTTPS and
FTPS should be used when available.

Built-in video-site readers may use temporary visitor cookies obtained directly
from the requested site while resolving its media. This does not copy your
browser's login cookies.

No automatic copy of your download list, detected media or login cookies is sent
to a project-operated collection server. The project does not sell this data or
use it for advertising, credit scoring or unrelated profiling. Maintainers do not
have remote access to your local profile through the extension.

## Optional account plugins

The bundled All Debrid, Real Debrid and Premiumize.me Lua plugins run only after
you review and install them. These three plugins are then enabled by default;
their account and link-generation actions run only when you choose them.
They send the source link you enter and the account
credentials required by that service to its HTTPS API. The service also receives
normal connection information, including your IP address. Its own privacy policy
and account limits apply.

Account tokens and API keys are stored locally using the operating system's
protected-data facility. The bundled plugins do not print credentials in their
logs or attach account authorization headers to generated file downloads.
Generated URLs may themselves grant access to a file and are saved in the local
download history when you add them. Keep those URLs private. Disconnect clears
the local credential; revoke access on the service website to invalidate it there.

## Torrents

Torrents are off until you turn them on, in Preferences or when you add your first torrent.
While they are off, the torrent helper doesn't run and nothing is sent.

A torrent works differently from other downloads, because your computer connects directly
to other people instead of to one server. While a torrent is active:

- Other people downloading the same torrent can see your IP address and that you are
  downloading it. Trackers and the distributed hash table (DHT) see the same.
- Your computer sends pieces of the torrent to those people, unless you turn off
  "Upload while downloading" in Preferences. Uploading stops at completion by default.
  If you enable sharing completed torrents, it continues until stopped, disabled or the app exits.
- A proxy can't hide your address from them, so torrents won't start while a proxy is on.

Incoming connections are separately disabled by default. Enabling them opens your chosen
TCP port while the helper is needed; the app does not change firewall or router settings.
Torrent metadata remains in the profile for later sharing until its history entry is removed.

The helper sends the torrent's identifying hash, your progress, and the app's name and
version. It doesn't send your name, email address or any account details. The project
doesn't run a tracker and receives none of this.

## Optional update checks

Download Engine contacts the public GitHub API once when the program opens by default.
Disable Check for updates on launch in Preferences → Startup & tray to opt out.
Help → Check for updates also lets you request a check manually.
The request includes a Download Engine version user-agent and normal connection
information such as your IP address. It uses your configured proxy and does not
send your download history, filenames, browser cookies or GitHub account token.
Opening the release page or the GitHub link in About opens GitHub in your browser.
There is no automatic update download or installation.

## Optional browser login

Browser-login access is separate from normal file capture and media detection.
It requires the optional cookies permission and your approval in a dedicated
review. The browser grants cookie access across sites. The extension releases
this access automatically when the last active approval finishes or is abandoned,
including after a failed handoff. On Firefox it also releases the optional
authentication-data consent. Only matching first-party, unpartitioned cookies for the approved site
are read, including HTTP-only cookies where applicable. The extension does not
save cookie values in extension storage.

The approved cookies are sent to the local desktop app. It stores the snapshot
encrypted with Windows user-scoped DPAPI or, on macOS/Linux, an AES-GCM envelope
whose key is held in the OS Keychain/Secret Service keyring. It restricts
it to the relevant origin/download, and uses it for at most 24 hours. The saved
snapshot is removed when the download completes, when its job is removed, or
when you set that download's authentication to None. An expired snapshot is no
longer usable; expiration alone does not imply immediate physical deletion.

Revoking the extension's cookies permission or signing out of the website does
not delete a snapshot already transferred to the desktop app. To remove that
copy, use the desktop download's authentication controls or remove its job.

## Storage and retention

- Extension preferences and pending file-handoff recovery records use local
  browser extension storage. Recovery records are removed as handoffs are
  resolved and the corresponding browser download reaches a terminal state.
  Unresolved records can persist across browser restarts.
- Detected media and page-selection state use browser session storage. The media
  list is bounded; entries older than 30 minutes are pruned during subsequent
  detector activity. Navigation, tab closure, Clear, disabling detection or
  permission revocation clear the applicable detected-media records. New
  playback can repopulate a cleared list while detection remains enabled.
  On a TikTok page, the addresses, types and sizes of TikTok’s own MP4
  responses are also kept, within the same limits, while that page stays
  loaded and its address changes from clip to clip. They are used only to
  match the clip whose blue button you click.
- Unsent or completed page pickers are cleared when closed. Pending selections
  can remain for recovery during that browser session. Browser-login review
  requests expire after ten minutes; their URL/tab metadata is temporary session
  data, separate from cookie values.
- Desktop video-review payloads expire after 30 minutes and are pruned during
  subsequent review activity. Processed reviews retain a digest and any queued
  job identifiers for retry handling with a one-day expiry. Expired records may
  remain on disk until subsequent activity runs cleanup.
- Local diagnostics keep bounded recent operation records. Extension diagnostic
  messages redact addresses and Windows paths, but you should still review any
  logs or screenshots before sharing them.
  Media-discovery traces retain at most 120 events in browser session storage.
  Events can include the page's website hostname, counts, HTTP statuses, tab
  identifiers, transfer stages and fixed reasons for accepting or skipping a video.
  A short random request number lets you match a browser transfer to an HTTP
  failure in the desktop log. Desktop entries also distinguish a TikTok post
  lookup from a request for the playing file. These entries omit
  page paths, query strings, media URLs, page titles, cookies, tokens and
  response bodies. **Clear log**, turning off media detection or revoking its
  permissions clears the discovery trace.
- Local crash reports contain app version, platform, component, timestamps and,
  for Rust panics, a relative code location when available. They exclude panic
  messages, download URLs/names, personal paths, credentials and process memory.
  A desktop session marker also detects unclean exits; it cannot distinguish a
  crash from power loss or forced termination. Startup keeps the newest 20 valid
  reports in the profile's `logs/crashes` folder. Help → Crash reports lets you
  review, copy or export them. Nothing is uploaded automatically. Opening
  **Report an issue** opens GitHub without attaching your report or its contents.
- Desktop jobs, settings, saved history and downloaded files remain in your
  configured local profile or download folders until removed. Ordinary metadata
  such as URLs, titles and paths is not generally encrypted by the application.
  The protection described for browser-login snapshots does not apply to every
  local file. Copies in your backups are under your control.

## Your controls

Use the extension's capture, media-detection and per-site video settings to control
discovery. Use Clear in the media list and Clear log in Diagnostic log to remove
those records. Browser settings let you revoke site/cookie permissions or remove
the extension. Turning a feature off does not necessarily revoke a permission
shared with another feature.

Use the desktop app to remove download records and authentication snapshots.
Removing a record or using Clear completed history does not delete the downloaded file;
delete files separately if you want them removed. Removing the browser extension
does not remove the desktop profile or downloaded files. For a complete local
reset, first stop the desktop app and any local MCP server, then remove the
appropriate profile data after preserving anything you want to keep.

The project has no central copy of this local download data to retrieve or erase
on your behalf.

## Integrations and information you choose to share

If you enable desktop scripting, install an extension, connect an MCP/AI client,
or configure an antivirus scanner or proxy, the selected tools can process
information or files within the access you give them. In particular, an AI client
may send information obtained from the local MCP server to its own provider.
Custom scripts can have their own network behaviour, and an extension can contact
the hosts it declares. Review those tools and their privacy settings; this policy
does not control third-party processing or user-modified builds.

If you choose to submit a GitHub issue, attachment or support report, the project
receives what you share. Public issues are visible to others and GitHub processes
them under its own privacy policy. Do not include passwords, cookies, private
URLs, access tokens or your profile database in a public report.

## Chrome Web Store Limited Use

Download Engine's handling of information obtained through Chrome APIs follows
the [Chrome Web Store User Data Policy](https://developer.chrome.com/docs/webstore/program-policies/user-data-faq)
and its [Limited Use requirements](https://developer.chrome.com/docs/webstore/program-policies/limited-use).
That information is used for the disclosed download features and related
operation and security. It is not sold or used for advertising or lending
decisions. Transfers are limited to delivering these features and the exceptions
permitted by that policy. The project does not give people access to your local
data; maintainers can review information you explicitly choose to share for
support, subject to the policy's permitted uses.

## Changes and contact

Changes to this policy will be published on this page with an updated date.
Relevant changes to application behaviour are documented in the
[changelog](https://github.com/JasXTD/Download-Engine/blob/main/CHANGELOG.md).

For privacy questions, use the project's
[GitHub issue tracker](https://github.com/JasXTD/Download-Engine/issues) and include
only non-sensitive information. For a suspected security vulnerability, follow
the [private reporting instructions](https://github.com/JasXTD/Download-Engine/blob/main/SECURITY.md#report-a-vulnerability).
