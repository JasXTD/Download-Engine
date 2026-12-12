# Native Rust YouTube extraction

Download Engine uses a native Rust port of yt-dlp's anonymous YouTube HLS
reader. It uses VISIONOS first and can fall back to IOS_PRODUCER for public
videos marked as made for kids. Both use the existing HLS engine and local
FFmpeg merger. No Python, yt-dlp process, JavaScript engine, browser cookies
or new Cargo dependencies are required.

## Research and source map

The original port follows [yt-dlp 2026.08.19](https://github.com/yt-dlp/yt-dlp/tree/2026.08.19).
The additional player follows [yt-dlp 2026.12.06](https://github.com/yt-dlp/yt-dlp/tree/2026.12.06).
The [Unlicense](https://github.com/yt-dlp/yt-dlp/blob/2026.12.06/LICENSE) is
included in `licenses/yt-dlp-LICENSE`.

| Upstream source | Behavior adapted in Rust |
| --- | --- |
| [`youtube/_video.py`](https://github.com/yt-dlp/yt-dlp/blob/2026.08.19/yt_dlp/extractor/youtube/_video.py), `_VALID_URL` | Parse one video ID from watch, short, Shorts, embed and live URL forms; the first `v` wins. This port restricts hosts to official YouTube domains. |
| [`youtube/_base.py`](https://github.com/yt-dlp/yt-dlp/blob/2026.08.19/yt_dlp/extractor/youtube/_base.py), `INNERTUBE_CLIENTS['visionos']` | VISIONOS client 101/version 1.02, device context and user agent. |
| [IOS_PRODUCER profile](https://github.com/yt-dlp/yt-dlp/blob/2026.12.06/yt_dlp/extractor/youtube/_base.py#L290-L305) and [client selection](https://github.com/yt-dlp/yt-dlp/blob/2026.12.06/yt_dlp/extractor/youtube/_video.py#L3064-L3074) | Client 92, version 0.147.945. Download Engine checks the watch player's miniplayer notice to avoid matching text in titles or comments. |
| `_base.py`, `extract_ytcfg`, `_extract_visitor_data`, `generate_api_headers`, `_call_api` | Read watch-page JSON as data, obtain visitor state, send the player request with matching context and headers. |
| `_video.py`, `_generate_player_context`, `_extract_player_response`, `_invalid_player_response` | Request playback information and reject mismatched video IDs. |
| `_video.py`, `_extract_formats_and_subtitles` | Select the returned HLS manifest and preserve quality/audio identities. Manifest parsing and transfer use Download Engine's existing engine. |

The research also traced [EJS 0.8.0's solver](https://github.com/yt-dlp/ejs/blob/0.8.0/src/yt/solver/solvers.ts)
and [n/signature extraction](https://github.com/yt-dlp/ejs/blob/0.8.0/src/yt/solver/nsig.ts).
That is a separate AST transformation and JavaScript execution path. It is **not
ported or bundled** in this implementation. Upstream itself marks extraction
without a JavaScript runtime as deprecated; the current client may change or
lose coverage. This implementation does not claim full yt-dlp compatibility.

## Runtime flow

1. A browser video review or pasted YouTube URL opens the native quality dialog.
2. Rust fetches the public watch page, parses configuration JSON without running
   scripts, and requests the anonymous player response with visitor context.
3. The response must identify the requested video and offer a finite, unencrypted
   HLS stream. Loading metadata and playlists cannot enqueue a download.
4. The user reviews video quality, audio, title-derived filename, queue and folder.
5. A version-5 media job stores the stable video ID and exact track choices.
6. Start/resume fetches fresh links and matches the original tracks. Completed
   segments are retained only when resource/encoding versions, segment identities,
   durations, sequences and byte ranges agree. Local hashes are checked again.
7. Selected tracks are downloaded, validated and remuxed into MP4. No remote URL
   reaches FFmpeg. Existing version-1 through version-4 HLS/DASH jobs are unchanged.

YouTube HLS audio formats 233/234 observed during live verification use ADTS AAC
with ID3 timestamps. `src/hls/aac.rs` validates frame lengths, encoding consistency,
metadata bounds and the continuous transport clock before merging. The initial
audio timestamp is preserved relative to video. This follows
[RFC 8216 section 3.4](https://www.rfc-editor.org/rfc/rfc8216.html#section-3.4).

## Boundaries

Metadata is capped at 8 MiB, individual requests at 25 seconds, and a complete
lookup at 60 seconds. Requests are cancellable. YouTube metadata uses a fixed
HTTPS origin, public pinned DNS, no automatic redirects and no cookies.
If a watch-page GET returns HTTP 302, 303 or 307 pointing back to the same
Short on www.youtube.com without a Retry-After header, the reader repeats
the original GET after 2, 5 and 10 seconds, stopping at the first success.
All attempts share the 25-second deadline and cancellation token. The reader
never follows the redirect or repeats a request to the same player.

If the public watch page identifies a playable video marked as made for kids
and VISIONOS returns `UNPLAYABLE` or `ERROR` for that video, the reader tries
IOS_PRODUCER once. Both requests share the same anonymous visitor context,
proxy, cancellation token and overall deadline. Sign-in or age checks, private
or live videos, protected streams, HTTP failures and mismatched IDs do not
trigger a fallback. The second response must pass the same video and media
checks. Starting and resuming a download use the same lookup and selection rules.
Media URLs must use HTTPS Googlevideo hosts. The existing HLS network
layer pins DNS and blocks cross-origin local/special-use destinations.
Lookup diagnostics contain only typed outcome/timing data.

This supports the public finished-video HLS subset, not JavaScript-challenged
URLs, direct adaptive formats, PO-token providers, signed-in/private/age-restricted
videos, live recording, DRM, playlists or subtitles. Unsupported results are
explicit errors. Video quality and availability remain dependent on the upstream
service. A selected encoding disappearing requires another review; no silent
quality or audio substitution occurs.

## Verification

Offline regression tests cover URL parsing, visitor propagation over real local
HTTP, both player profiles, fallback eligibility, malformed/oversized responses,
redirects, cancellation, restrictions,
wrong-video responses, saved-job compatibility, track matching, expiring links,
AAC framing/timestamps, native dialog states and browser routing.

```powershell
cargo test --offline --locked -- --test-threads=1
cargo clippy --offline --locked --all-targets --all-features -- -D warnings
node --test tests/*.test.cjs
```

Live verification is deliberately opt-in and uses an isolated store under artifacts:

```powershell
cargo run --offline --locked --example youtube_probe -- 'https://www.youtube.com/watch?v=YE7VzlLtp-4'
cargo run --offline --locked --example youtube_probe -- 'https://www.youtube.com/watch?v=YE7VzlLtp-4' --pause-resume
```

The second command downloads a low-resolution test copy, pauses after verified
segments, forces saved CDN links to expire, reopens the store, resumes, and checks
completion. It does not touch the installed application's queue or download folder.
