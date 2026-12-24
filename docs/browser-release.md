# Browser release preparation

The local installer and in-app host registration are implemented. Local unsigned
builds create `download-engine-{chrome,edge,firefox}-<version>-UnsignedDev.zip` in `dist`
for developer loading and testing. These are not signed or published browser
releases and must not be submitted. Version-only extension ZIPs are generated
in `dist/releases/<version>` by signed packaging or the explicit
`-AllowUnsignedRelease` workflow; they are submission candidates, not
proof of browser-store approval or Firefox signing.

## Public release steps

1. Prepare the version-only packages with the public packaging workflow, then
   upload `download-engine-chrome-<version>.zip` to the Chrome Web Store developer dashboard
   and record the assigned public extension ID. Publish only after reviewing
   the listing, privacy declarations, and requested permissions. Brave installs
   from the Chrome Web Store with the same ID, so this listing also serves Brave;
   Download Engine registers Brave's connection separately.
2. Upload `download-engine-edge-<version>.zip` to Microsoft Edge Add-ons and record its ID.
   The Edge ID may differ from Chrome. Users can already paste either ID into
   the corresponding browser's connection panel.
3. Submit `download-engine-firefox-<version>.zip` from the public release folder
   to Mozilla for signing (not a `.7z` archive), keeping the existing
   `download-engine@xetro` add-on ID. Upload updates to the existing listing;
   do not create a new add-on identity. Choose a listed release on AMO or
   a signed unlisted XPI for direct distribution. Verify the current submission
   validation before uploading. The package requires Firefox 142 or newer;
   select the supported desktop platforms (Windows, macOS and Linux), not Android. The release preflight
   checks the data declaration and minimum version.
4. Supply the publisher name, support/contact URL, privacy policy URL, store
   artwork, and final signing identity. These have not been invented or published.
5. Once listings are approved, replace developer-loading instructions with their
   actual store links and verify permanent installation, update, native messaging,
   disconnect, and uninstall in all three real browsers.
6. Run `Package.ps1` and `Build-Installer.ps1` with `-SignTool`,
   `-CertificateThumbprint`, and `-TimestampUrl`. The scripts fail closed unless
   all four desktop executables, Setup, and the generated uninstaller are signed with
   the configured publisher certificate. This repository does not contain that
   certificate. `-AllowUnsignedDevelopment` is only for local test artifacts;
   those archives use `UnsignedDev` names and require `-TestBuild` for installers.
   Alternatively, `-AllowUnsignedRelease` produces explicitly unsigned public
   Windows packages for GitHub; see `docs/github-release.md`. Desktop Authenticode
   signing does not sign a Firefox extension or publish any browser-store listing.

## Data handling for the publisher's privacy declaration

For 3.19.1, describe the Dailymotion detection, playlist fallback and diagnostic
fixes. The extension checks the desktop's capabilities before sending grouped
alternatives; older desktops receive separate playlist choices. Recommend the
3.19.1 desktop update for automatic fallback. Dailymotion metadata requests are
anonymous and user-initiated, and the diagnostic trace excludes signed URLs and
response contents. Keep the existing extension IDs and review the updated
privacy policy with the store submission.

The published [privacy policy](../PRIVACY.md) covers the extension's data handling,
local desktop integration, retention and user controls. Use
`https://github.com/JasXTD/Download-Engine/blob/main/PRIVACY.md` for the browser
store's privacy-policy URL. Keep store declarations consistent with that policy
and the released extension's behaviour.

The extension sends URLs and optional filenames to the local native host when
requested. File capture and passive media detection default on; explicit saved
off choices are preserved. Downloads, webRequest and HTTP/HTTPS website access
are requested at install time. Browser restrictions and withheld access are still
enforced. Capture rules continue to filter types, sizes and excluded sites. If
the desktop is unavailable, the download stays in the browser.

Firefox sends `capture_prepare` with `require_desktop: true` before pausing.
The native host checks the file and makes sure the desktop is running. The
paired Store connection already runs inside the desktop. Older hosts that
reject the new field leave the download in Firefox. Existing JSON clients
can omit the field. Rust callers constructing `Request::CapturePrepare` should
pass `require_desktop: false` to keep the earlier behavior.
For a fresh link Firefox waits for the desktop to acknowledge the offer before
pausing. The user still reviews the saved bytes and confirms the update.

The extension stores capture settings and handoff-recovery
records in local extension storage. Download Engine stores URLs, filenames, progress,
and queue records locally. Download URLs may contain access tokens.

Page-link scanning uses `activeTab` and `scripting`: only a user-requested scan
injects the packaged, read-only collector into the isolated top frame. It reads
HTTP/HTTPS links, suggested filenames, link text, page title and URL. The asset
picker also reads existing image/srcset and common lazy-image attributes,
audio/video sources and posters, bounded CSS background images, and open shadow
roots. It does not traverse closed shadow roots. Direct-video
scans also read top-frame video/source URLs, declared video MIME types, and HLS/DASH
manifest URLs in that document's resource-timing entries. Blob URLs and players
with attached DRM keys are excluded. Stream manifests open a desktop preview
instead of being sent as direct file batches. There is no automatic cookie access,
frame scanning, crawling, remote scripts, or browser network previews. Page data stays in
`storage.session` memory, with at most five open/pending pickers. Closing an
unsent or completed picker clears it; pending selections survive worker restarts
but expire when the browser session ends or the extension is reloaded/disabled.

**Detect media while browsing** defaults on and can be disabled independently.
It uses `webRequest` plus HTTP/HTTPS host access, including media CDN hosts. Successful
GET response URLs, MIME types and reported file sizes are read passively; request
headers, cookies and response bodies are never read by this feature. Obvious
media segments are filtered out. No preview fetch or download starts from an
observed response. Choosing an item opens the existing review, with streams
requiring desktop preview before queueing. DRM and live/encrypted stream support
is unchanged. Broad host access does not grant cookie access.

The detector stores its setting locally and a bounded media list in
`storage.session`: up to 16 tabs and 40 entries each. Entries older than 30 minutes
are pruned on subsequent detector activity. URLs can include sensitive signed
tokens. Navigation, tab closure, Clear, turning detection off and permission
revocation clear applicable lists. New playback can repopulate a cleared list.
Turning detection off does not revoke permissions shared with browser-login or
on-page buttons; users can revoke them in browser settings. Private windows are
excluded. The popup and toolbar badge show the active tab's media count;
existing handoff errors take badge priority. This access must be declared
accurately in each store listing. See [Chrome webRequest](https://developer.chrome.com/docs/extensions/reference/api/webRequest)
and [Firefox webRequest](https://developer.mozilla.org/en-US/docs/Mozilla/Add-ons/WebExtensions/API/webRequest).

**Video button on this site** remains visible in Browser options in both Firefox
and Chromium, independently of **Detect media while browsing**. It defaults on
within existing HTTP/HTTPS website access. With no grant, it stays checked and
shows **Allow this site**; a user click requests access where the browser supports it.
The shipped manifests request HTTP/HTTPS host access during installation. Grants update already-open
pages and future visits, except sites explicitly turned off. Changing media
detection does not override a saved video-button preference.

The packaged isolated-world content script observes video elements/layout locally and shows a button
outside the player: above, or below/beside it when space is limited. It hides
when no outside space is available and does not cover neighboring video players.
On YouTube it is shown only beside the main player of a watch, Shorts, embed or
live page; carousel banners and hover previews are muted page decoration. On
Bilibili it is shown only beside the main player of a `/video/` or `/bangumi/play/`
page, on Twitch only beside the player of a `/videos/…` page, and on TikTok
only beside the video a `/@user/video/…` page is about. For TikTok the desktop loads
that public page itself and keeps TikTok's anonymous visitor cookies in memory only,
sending them just to TikTok's video servers; no browser cookies are read.
An actual click sends a review to the desktop after sender, top-frame, origin
and permission checks. When available, `MessageSender.documentId` must match the
active top frame's `scripting.executeScript` result before native handoff. This
accepts same-document navigation (such as YouTube's `history.pushState`) without
accepting a replacement document. Older browsers without document IDs retain the
strict URL check. See the [Chrome scripting API](https://developer.chrome.com/docs/extensions/reference/api/scripting)
and [Firefox document identity guide](https://developer.mozilla.org/en-US/docs/Mozilla/Add-ons/WebExtensions/Work_with_documentId).
Content scripts cannot send native requests or queue
downloads. Explicit off choices are saved in local extension storage (up to 1,000).
Disabling removes the current UI and excludes that site from future registration.
Permission revocation removes access and the UI, while preserving the choice
across re-grants, reloads and restarts. Cookie permissions are independent; this feature never
reads cookies or authentication headers. It does not run in private windows.

Connection checks show progress and success/failure beside the popup's button.
Connection and video-review outcomes join setting changes in the bounded local
diagnostic log, with addresses and Windows paths redacted from messages.

For the ordinary page-file picker, only selected URLs/filenames plus a queue ID,
saved-folder ID and batch ID go to the native host. The picker reads queue names and saved folder paths from the
local app. Jobs retain their URLs in the local database; replay receipts retain
job IDs and a SHA-256 intent digest without duplicating signed URLs or names.
An uncertain batch must be resolved before a browser restart, or checked in the
desktop queue before resubmission.

Video actions instead send the page URL/title and up to 1,000 candidate
URLs, filenames, labels, file/stream kinds and reported sizes to the local desktop
for review. HLS/DASH reviews also carry the extension's browser User-Agent when
the host advertises `browser_video_user_agent_v1`. Older hosts receive the legacy
payload; pending retries retain the exact negotiated payload. No cookies,
intercepted request headers or media bodies accompany this transfer. The
native host validates and bounds the payload (850 KB), saves at most ten pending
reviews and does not create jobs or fetch media. The desktop's **Download video**
dialog requires file selection or a stream quality preview before queuing.
Saving a stream and retiring its review share a database transaction. Checked
files remain available for a separate confirmation. Closing the dialog skips the
remaining items. Pending payloads expire after 30 minutes and are
pruned on subsequent review activity; dismissed or handled reviews retain only
a SHA-256 digest and any queued job IDs for retry receipts, for up to one day.
URLs may contain signed tokens and must not be described as nonsensitive.
With `released_stream_reviews_v1` the extension can reclaim a stream connection
at the four-connection limit after the desktop releases all its receipts. Queued,
running, paused and failed transfers that rely on it keep their connection.
An uncertain browser handoff retains one request in session storage; **Recover
handoffs** resends the same `video:` ID and requires an exact `preview_id` receipt.
Native diagnostic logs record the action and outcome without these URLs or titles.
The `browser_video_review_v1` capability identifies compatible desktop versions.
With `tab_download_v1`, a blue-button review can carry one MP4 and its tab connection. The desktop requests the file only after the user clicks **Add to queue** with **Use my browser session for this download** checked. For verified TikTok exports and matched playback files, **Preferences → Browser & AI → Use browser session for TikTok** preselects the checkbox by default. Other sites still require manual selection.

When TikTok omits the download permission flag, the extension checks the selected player’s own Download command. It waits for a closing menu to disappear and checks the menu opened for this player. A missing or disabled command leaves the export out of the review. On a post page the review can then use the selected clip’s playing file, matched from that clip’s own playback addresses. When the browser loaded several of them, as after a hover preview in TikTok’s suggestion list, the published primary address is used if it was loaded, otherwise the one loaded last. The tab requests that matched file with `credentials: "include"`. TikTok’s video servers answer 403 to the same address without the site’s cookies.

The connection accepts only that exact address, and stream connections still send no cookies. It lasts for the document, so moving to another clip before or after queuing the file does not end it. A reload, a new page, another site or closing the tab does.

On other sites the link must be an explicit download on the same origin as the player page. The extension issues a single full GET, refuses redirects, and leaves browser cookies in the browser. Resuming reads the file again and checks its saved prefix.
With `tiktok_feed_offer_v1`, a verified MP4 from a post, feed card or profile modal goes directly to desktop review. The receipt identifies the tab address and the clicked post. The desktop can start the transfer without reading the post again. Older desktops can use the post lookup on supported post pages.
After scrolling, the extension checks the clicked card and its visible player before requesting a permalink. An explicit download setting must belong to that player and its file. If the setting is inconclusive, the extension checks the player’s Download command. A restriction ends the click in the tab. So does an unavailable command on the For You feed, or when the clip has not started playing. The extension rechecks the same player, post, file and current download settings when the desktop starts or resumes the transfer. A post or modal with missing player data can still try the clicked public permalink. TikTok requests the next clip’s file before its address appears, so media detection keeps a TikTok document’s own MP4 response metadata across same-document address changes. A new document, tab closure, Clear or disabling detection ends that list, and only the clicked clip’s published addresses are matched against it.
When the host advertises `tiktok_post_fallback_v1`, a TikTok player button can
include the selected post's canonical permalink in the normal media review.
The desktop checks the post against the reviewed page. It uses the link only
when the page reader cannot handle that post and the browser would otherwise
show a direct-file checklist containing `video.mp4`. If that retry fails, the
desktop offers any other named files from the same review for manual selection.

The desktop validates the optional User-Agent as at most 512 printable ASCII
bytes and preserves it through quality selection, redirects, segments and saved
download recovery. The existing origin-only Referer, public-network checks,
HTTPS downgrade protection and proxy routing still apply. This is anonymous
request context, not browser-session or challenge-cookie support. An HTTP 403
can still mean the server rejects desktop access. The extension diagnostic
handoff entry includes `browser_agent=true/false`, never the header value.
With browser identity present, HTTP 403 can retry once with CORS Origin derived
from the same sanitized source-page origin used by Referer. Working requests
keep their existing headers. A successful Origin choice is remembered in memory
per media-server origin for subsequent segments; a later 403 can retry without
it. Explicit site Origin headers and HTTP 401 responses are not retried by this
fallback. Neither page header includes paths or query strings, and neither is
sent from an HTTPS page to HTTP. Manual/legacy streams without browser identity
retain their previous headers. The desktop log records `video_headers_retried`
without URLs or header values; the final lookup result is logged separately.

`browser_video_relay_v1` enables a persistent, reviewed-tab fallback after desktop
HTTP 403. The packaged `browser-video-relay.js` injects an isolated content script
and connects it to the native host. Page-context GETs omit credentials, reject
redirects, and use normal browser TLS/CORS. Only reviewed media origins are allowed.
Framed loopback IPC is authenticated with a per-session UUID; it is not a general
HTTP proxy. Native messaging pulls at most 48 KiB per chunk with eight active
requests and a 256 MiB body limit. Closing or replacing the top document, losing its permission,
reloading the extension or reaching six hours closes the connection. A URL change
within the document closes the connection too, except that an approved TikTok MP4
whose response has started can finish in the same feed. That connection refuses new
requests. Selecting another post releases the previous idle offer. If an approved
MP4 ends early after a valid file header, the desktop can schedule one full GET
through the original grant and verify the saved prefix. An HTTP refusal, a
malformed MP4 or a changed prefix ends the attempt. Cancellation
aborts the browser request. Verified completed segments remain reusable on resume.
This path uses the browser's DNS and route, not desktop connection IP pinning, so
strict public-only jobs and explicit Direct/Custom proxy modes cannot use it.
The default System route retains desktop destination preflight and existing
playlist, range, encryption and saved-part validation. Diagnostics contain event
names, status and counts, never session capabilities, media URLs or header values.

The desktop contacts requested download servers. There is no analytics,
telemetry endpoint, advertising or account sync. A privacy statement should
explain this local transfer and storage without describing URLs as nonsensitive.
Permission behavior follows [Chrome activeTab](https://developer.chrome.com/docs/extensions/develop/concepts/activeTab)
and [Firefox scripting](https://developer.mozilla.org/en-US/docs/Mozilla/Add-ons/WebExtensions/API/scripting/executeScript);
[session storage](https://developer.mozilla.org/en-US/docs/Mozilla/Add-ons/WebExtensions/API/storage/session)
is available within the manifests' minimum supported browser versions.

### Firefox data declaration

The canonical native host is `com.xetro.downloadengine` and the Firefox add-on ID
is `download-engine@xetro`. Releases before 3.0 used `com.idmex.downloader` and
`idm-ex@local`. When upgrading an existing connection, the desktop registers
separate manifests for the current and old host identities so older extensions
can keep connecting. Fresh installations authorize only the new identity.
Automatic migration only adopts registrations owned by that installed or portable copy.
Users can transfer a browser connection by confirming **Switch to this copy** in
Browser setup. Disconnect and uninstall remove both identities only where owned by that copy.

The Firefox ID change is a fresh extension installation, not an update of the old
ID. Finish pending extension handoffs, remove the old developer add-on, install
the new add-on, and review its settings and permissions. Firefox extension settings
do not transfer automatically. Desktop downloads, saved progress and queues remain.
Start the updated desktop once to migrate its browser connections, or use
Tools → Browser setup → Firefox → Connect browser, then Check connection in the
extension. Do not run both Firefox identities together: both can capture downloads.

The package sets `gecko.strict_min_version` to `142.0`. Built-in consent arrived
in desktop Firefox 140 and Firefox for Android 142, but AMO checks the inherited
minimum against both platforms. Using 142 avoids the Android compatibility warning;
Firefox 140/141, including ESR 140, no longer meet the package minimum. Do not add
`gecko_android` just to suppress that warning: that key advertises Android support,
while this extension requires the Windows desktop app and its native host.

The Firefox manifest declares `browsingActivity` and `websiteContent` as required:
URLs, page titles, selected links and media metadata are transferred to the local
desktop app for downloading or review. Native messaging counts as transmission
under [Mozilla policy](https://extensionworkshop.com/documentation/publish/add-on-policies/#data-collection-and-transmission-disclosure-and-control), even without a vendor server.
`authenticationInfo` is optional and requested only when approving browser login.
`technicalAndInteraction` is optional and controls sending the browser's User-Agent
with a video review. Without consent, video reviews keep the desktop's default
identity. A revoked grant also prevents replaying a pending review that already
contains browser information; check the desktop for the earlier review before
reloading the extension, or restore consent to recover that same handoff.
This gate follows the Firefox package's manifest, not the presence of the
`browser` API namespace: [Chrome 148+ exposes that namespace too](https://developer.chrome.com/docs/extensions/develop/concepts/browser-namespace).
Regression coverage includes Chromium with both API namespaces and Firefox
with consent absent, granted and revoked.
Do not replace these declarations with `none`. No analytics or technical telemetry
is sent to the developer. See [Firefox built-in consent](https://extensionworkshop.com/documentation/develop/firefox-builtin-data-consent/).

The listing should explain the separate Windows desktop installation and native
host connection, default capture/detection, manual video selection, and optional
login transfer. New permissions may require users to approve an extension update.
The upload ZIP has manifest.json at its root. Localization assets are generated:
if AMO requests original source, provide the matching Source ZIP with
`locales/`, `extension/`, and `scripts/Build-Locales.cjs`; run
`node scripts/Build-Locales.cjs` to reproduce the catalogs, then copy the Firefox
manifest as `manifest.json` alongside the extension files.

## Browser requirements

- [Chrome distribution rules](https://developer.chrome.com/docs/extensions/how-to/distribute/install-extensions):
  ordinary Windows distribution requires a Web Store release; a local CRX is not
  a substitute for store publication.
- [Firefox signing and distribution](https://extensionworkshop.com/documentation/publish/signing-and-distribution-overview/):
  release Firefox requires Mozilla signing for permanent installation, including
  self-distributed add-ons.
- [Microsoft Edge publication](https://learn.microsoft.com/en-us/microsoft-edge/extensions/publish/publish-extension):
  submit through Partner Center and complete its listing and policy review.

No store listing was submitted, no account was created, and no signing or
enterprise browser policy was changed by the local installer work.

## Optional browser login

The separate browser-login review asks for optional **cookies** permission and,
on Firefox, optional `authenticationInfo` data consent. Website access alone does
not grant login access. Both are checked before reading cookies and immediately
before handoff. The extension releases both grants when the last active approval
ends, including on a failed handoff. The background also clears grants left by
an interrupted session or an earlier version. Review requests expire after ten minutes; their URL/tab
metadata stays in storage.session, bounded to 30 requests and cleared when the
browser session ends. Cookie values never enter extension storage.

Only an explicit approval reads matching first-party, unpartitioned cookies from
the original regular tab's store, including Firefox containers and HttpOnly
cookies. It sends them once through native messaging using browser_login_v1.
Automatic capture and page batches do not acquire login access. The desktop
encrypts the snapshot with Windows user-scoped DPAPI and atomically commits it
with the job. Snapshots are limited to one origin/download, usable for at most
24 hours, and deleted on completion or removal. Browser logout does not revoke
a snapshot already transferred. The review can remove browser-login access for
all sites without disabling media detection;
desktop Authentication → None removes the saved snapshot.

The privacy declaration must disclose the optional local transfer of session
cookies and protected local persistence. No cookie data is sent to a vendor
service. Sites requiring private/partitioned sessions, cross-origin login
redirects, or POST downloads are unsupported. URL metadata can still contain
sensitive signed query strings.

API references: [Chrome cookies](https://developer.chrome.com/docs/extensions/reference/api/cookies),
[Firefox cookies.getAll](https://developer.mozilla.org/en-US/docs/Mozilla/Add-ons/WebExtensions/API/cookies/getAll),
and [Windows DPAPI](https://learn.microsoft.com/en-us/windows/win32/api/dpapi/nf-dpapi-cryptprotectdata).
