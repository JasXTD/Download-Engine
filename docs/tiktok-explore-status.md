# TikTok Explore download status

On TikTok Explore, opening or scrolling to a clip can load video files for several posts in the same tab. The extension checks the file TikTok offers for the selected post. If the site’s download command is unavailable, the extension can match a playback URL from the selected post’s player record to a file observed in that document. [Player matching](../extension/page-links.js) · [Download button](../extension/video-button.js)

The desktop records an offered download as `tab_file` and a matched playback file as `tiktok_player`. Both routes can log `video_stage=playing_file`. Use the queue record to identify which route completed. A playback transfer uses the browser’s credentials for that specific file. Its connection can survive a scroll to another clip within the same document. Reloading the page or closing the tab ends it. [Browser relay](../extension/browser-video-relay.js)

## Local checks on 12 December 2026

When the post lookup fails and the browser has a verified playing file, the desktop offers that file without showing the failed quality lookup as a download error. The extension asks the desktop which reviews are finished before freeing a connection for a fifth video. A paused or queued transfer still needs its connection.

The Chrome test ran 14 scenarios with generated clips. All seven expected saves matched the clicked MP4 by size and SHA-256. The other checks covered missing or conflicting video details, unavailable files and interrupted transfers. Live Explore behavior still needs a separate check.

## Verification as of 11 December 2026

Chrome fixture tests matched the downloaded MP4 to the selected clip by size and SHA-256. A field test also confirmed a completed playback-file download. Automated tests cover scrolling while the desktop review is open. That sequence still needs a live Chrome check. The last field report also recorded a browser-check message above an available file in the desktop preview. [Chrome test harness](../tests/tiktok_feed_live.cjs) · [Relay regression tests](../tests/browser_video_relay.test.cjs)
