/* Shared by the browser background and its contract tests. */
(function (root) {
  "use strict";
  const __xdL = globalThis.IDMI18n;
  const HOST = "com.xetro.downloadengine";
  const randomUUID = () => crypto.randomUUID();
  const isVideoStream = item => item.kind !== "file";

  class SerialQueue {
    constructor() { this.tail = Promise.resolve(); }
    run(update) {
      const result = this.tail.then(update);
      // Return failures to the caller without blocking later updates.
      this.tail = result.catch(() => {});
      return result;
    }
  }

  const TIKTOK_POST = /^\/@([\w.]*)\/video\/(\d{1,25})\/?$/;
  function diagnosticSite(value) {
    if (typeof value !== "string") return;
    let url;
    try { url = new URL(value); } catch { return; }
    if (!["http:", "https:"].includes(url.protocol) || url.username || url.password) return;
    const host = url.hostname.replace(/\.$/, "");
    if (host.length <= 253 && /^(?:[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?\.)+[a-z][a-z0-9-]*$/.test(host) &&
        !/(?:^|\.)(?:localhost|local|internal|home\.arpa)$/.test(host)) return host;
  }
  function tiktokHost(hostname) {
    return ["tiktok.com", "www.tiktok.com", "m.tiktok.com"].includes(hostname);
  }
  function tiktokFeed(page) {
    return page.origin === "https://www.tiktok.com" && !page.username && !page.password &&
      ["/", "/foryou", "/foryou/"].includes(page.pathname) && !page.searchParams.has("modal_id");
  }
  function normalizeUrl(value) {
    if (typeof value !== "string" || value.length > 16384) throw new Error(__xdL.t("Enter a complete HTTP or HTTPS file URL."));
    let url;
    try { url = new URL(value.trim()); } catch { throw new Error(__xdL.t("Enter a complete HTTP or HTTPS file URL.")); }
    if (!["http:", "https:"].includes(url.protocol) || url.username || url.password) {
      throw new Error(__xdL.t("Only HTTP/HTTPS links without embedded login details are supported."));
    }
    // MEGA public file links carry their decryption key in the fragment.
    // Keep it only for MEGA hosts; the desktop validates the complete link.
    const megaShare = ["mega.nz", "www.mega.nz", "mega.co.nz", "www.mega.co.nz", "mega.io", "www.mega.io"].includes(url.hostname)
      && /^(?:\/$|\/(?:file|folder)(?:\/|$))/.test(url.pathname);
    if (!megaShare) url.hash = "";
    return url.href;
  }
  // A profile or feed can name its open post in modal_id. Only a post permalink
  // is a download target; the modal ID is used to identify the clicked player.
  function tiktokPost(page, allowModal = false) {
    if (!tiktokHost(page.hostname) ||
        !["http:", "https:"].includes(page.protocol) || page.port || page.username || page.password) return null;
    const match = TIKTOK_POST.exec(page.pathname);
    if (allowModal && page.searchParams.has("modal_id")) {
      const ids = page.searchParams.getAll("modal_id");
      if (ids.length !== 1 || !/^\d{1,25}$/.test(ids[0])) return null;
      if (ids[0] !== match?.[2]) return { id: ids[0], url: null };
    }
    return match && match[1].length <= 64
      ? { id: match[2], url: "https://www.tiktok.com/@" + match[1] + "/video/" + match[2] } : null;
  }
  function tiktokMediaUrl(value) {
    if (typeof value !== "string" || value.length > 4096) return null;
    try {
      const url = new URL(value);
      return url.protocol === "https:" && !url.username && !url.password && !url.port && !url.hash &&
        /(^|\.)tiktok\.com$/.test(url.hostname) ? url.href : null;
    } catch { return null; }
  }
  function tiktokDownloadPage(origin, address) {
    let page;
    try { page = new URL(address); } catch { return false; }
    return page.origin === origin && page.protocol === "https:" &&
      (tiktokFeed(page) || !!tiktokPost(page, true));
  }
  function tiktokDownloadUnavailable(reason) {
    return ["restricted","download_disabled","download_command_missing","conflicting_player"].includes(reason);
  }
  function tiktokDownloadAllowed(settings, matchesPlayback) {
    if (matchesPlayback!==true || !Array.isArray(settings) || !settings.length || settings.length>16*17) return false;
    for (const value of settings) if (value!==true && value!==1) return false;
    return true;
  }
  // The selected clip's playing-file candidates: the address its player uses
  // directly, or every published address when it plays from a local blob.
  function tiktokPlaybackSources(direct, published, primary) {
    if (direct) return published.includes(direct) ? { sources: [direct] } : { reason: "no_match" };
    return { sources: published, primary };
  }
  function tiktokPlayerSources(video, id, page, downloadOffer = false, clickedPost = null) {
    if (video.mediaKeys || video.controlsList?.contains("nodownload")) return { reason: "restricted" };
    const playing = video.currentSrc && video.readyState >= 2 && (!video.paused || video.currentTime > 0);
    if (!playing) {
      // A paused player can offer its own export on the exact post page.
      if (!downloadOffer || !clickedPost) return { reason: "player_not_ready" };
      const pageUrl = new URL(page.location?.href || page.baseURI);
      const post = tiktokPost(pageUrl, true);
      if (pageUrl.origin !== "https://www.tiktok.com" || post?.id !== id || post.url !== clickedPost)
        return { reason: "player_not_ready" };
    }
    const direct = tiktokMediaUrl(video.currentSrc);
    const json = page.getElementById("__UNIVERSAL_DATA_FOR_REHYDRATION__")?.textContent;
    if (!json) return { reason: "post_data_missing" };
    if (json.length > 6 * 1024 * 1024) return { reason: "post_data_too_large" };
    let detail;
    try { detail = JSON.parse(json)?.__DEFAULT_SCOPE__?.["webapp.video-detail"]; }
    catch { return { reason: "invalid_json" }; }
    const item = detail?.itemInfo?.itemStruct;
    if (item && item.id !== id) return { reason: "wrong_video" };
    if (detail?.statusCode !== undefined && Number(detail.statusCode) !== 0) return { reason: "restricted" };
    if (!item) return { reason: "post_details_missing" };
    if (item.privateItem || item.secret || item.imagePost ||
        item.video?.isDRM || item.video?.isDrm || item.videoControl?.preventDownload ||
        [false, 0].includes(item.videoControl?.allowDownload)) return { reason: "restricted" };
    // A blob identifies a local player, not its source. Intersect this exact
    // post's published renditions with successful MP4 responses from its tab.
    if (video.currentSrc && !direct && !video.currentSrc.startsWith("blob:" + new URL(page.baseURI).origin + "/")) return { reason: "unsupported" };
    const rates = Array.isArray(item.video?.bitrateInfo) ? item.video.bitrateInfo.slice(0, 16) : [];
    const urls = [item.video?.playAddr, item.video?.downloadAddr];
    for (const rate of rates) {
      const list = rate?.PlayAddr?.UrlList;
      if (Array.isArray(list)) urls.push(...list.slice(0, 4));
    }
    const published = new Set(urls.map(tiktokMediaUrl).filter(Boolean));
    if (!published.size) return { reason: "no_eligible_sources" };
    // A different rendition disqualifies the playback match. Only the selected
    // document itself may offer its own download, subject to its Save command.
    const differentPlayback = direct && !published.has(direct);
    const player = !playing ? { reason: "player_not_ready" } :
      tiktokPlaybackSources(direct, [...published], tiktokMediaUrl(item.video?.playAddr));
    const exportUrl = tiktokMediaUrl(item.video?.downloadAddr);
    if (downloadOffer && exportUrl) {
      player.exportUrl = exportUrl;
      player.allowDownload = tiktokDownloadAllowed([item.videoControl?.allowDownload],!differentPlayback);
    }
    return player;
  }
  function tiktokPlayingFile(player, observed) {
    // Content scripts in tabs opened before the update sent just the URL list.
    const sources = Array.isArray(player) ? player : player?.sources;
    if (!Array.isArray(sources) || !sources.length || sources.length > 66) {
      return { reason: player?.reason || "no_player_sources", matches: 0 };
    }
    const credible = new Set(sources.map(tiktokMediaUrl).filter(Boolean));
    const matches = observed.filter(row => row.kind === "video" && row.mime === "video/mp4" &&
      row.source === "network" && credible.has(row.url));
    // A quality change, or a hover preview in TikTok's suggestion list, can
    // load two renditions of this same post. Its published primary is preferred
    // when the browser saw that exact MP4 too. Otherwise the rendition seen
    // last is the one the player is still loading.
    const count = matches.length;
    if (!count) return { reason: "no_match", matches: 0 };
    const primary = count > 1 ? matches.filter(row => row.url === player.primary) : [];
    const file = primary.length === 1 ? primary[0] : matches[count - 1];
    if (!Number.isSafeInteger(file.size) || file.size <= 0) return { reason: "unknown_size", matches: count };
    if (file.size > 256 * 1024 * 1024) return { reason: "too_large", matches: count };
    return { file, reason: count === 1 ? "success" : primary.length === 1 ? "primary_match" : "latest_match", matches: count };
  }
  function makeRequest(url, requestId, sourcePage, { pasted = false } = {}) {
    if (typeof requestId !== "string" || !requestId || requestId.length > 128) throw new Error(__xdL.t("Invalid request identifier."));
    if (typeof url === "string" && /^magnet:/i.test(url.trim())) {
      if (url.length > 16384 || /[\u0000-\u0020\u007f]/.test(url.trim())) throw new Error("Invalid magnet link.");
      const magnet = new URL(url.trim());
      const topics = magnet.searchParams.getAll("xt");
      if (!topics.length || topics.some(topic => !/^urn:btih:(?:[a-f0-9]{40}|[a-z2-7]{32})$/i.test(topic) && !/^urn:btmh:1220[a-f0-9]{64}$/i.test(topic))) throw new Error("Invalid magnet link.");
      for (const prefix of ["urn:btih:", "urn:btmh:"]) {
        const hashes = topics.filter(topic => topic.toLowerCase().startsWith(prefix)).map(topic => {
          const value = topic.slice(prefix.length).toLowerCase();
          if (prefix !== "urn:btih:" || value.length !== 32) return value;
          // Hex and base32 can name the same v1 identity in repeated xt fields.
          let bits = 0, buffer = 0, hex = "";
          for (const char of value) {
            buffer = (buffer << 5) | "abcdefghijklmnopqrstuvwxyz234567".indexOf(char);
            bits += 5;
            if (bits >= 8) { bits -= 8; hex += ((buffer >>> bits) & 255).toString(16).padStart(2, "0"); }
          }
          return hex;
        });
        if (new Set(hashes).size > 1) throw new Error("Invalid magnet link.");
      }
      return { action: "review_torrent", request_id: requestId, url: url.trim() };
    }
    const normalized = normalizeUrl(url);
    const parsed = new URL(normalized);
    if (["youtube.com", "www.youtube.com", "m.youtube.com", "music.youtube.com", "youtu.be", "www.youtu.be", "youtube-nocookie.com", "www.youtube-nocookie.com"].includes(parsed.hostname)) {
      return { action: "preview_video", request_id: "hls:" + requestId, url: normalized };
    }
    // Bilibili video and Bangumi episode pages open the desktop's quality choice instead of queuing the page.
    if (["bilibili.com", "www.bilibili.com", "m.bilibili.com"].includes(parsed.hostname) && /^\/(video\/(BV[0-9A-Za-z]{10}|av\d+)|bangumi\/play\/(ep|ss)\d{1,12})\/?$/.test(parsed.pathname)) {
      return { action: "preview_video", request_id: "hls:" + requestId, url: normalized };
    }
    // So do Twitch videos (past broadcasts, highlights and uploads).
    if (["twitch.tv", "www.twitch.tv", "m.twitch.tv"].includes(parsed.hostname) && /^\/videos\/[1-9]\d{0,19}\/?$/.test(parsed.pathname)) {
      return { action: "preview_video", request_id: "hls:" + requestId, url: normalized };
    }
    // So do TikTok video pages; their files need the page's cookies, which the app fetches.
    if (tiktokHost(parsed.hostname) && TIKTOK_POST.test(parsed.pathname)) {
      return { action: "preview_video", request_id: "hls:" + requestId, url: normalized };
    }
    let source_page;
    if (sourcePage) {
      try {
        const page = new URL(normalizeUrl(sourcePage));
        if (!pasted) source_page = page.href;
        else if (page.origin === parsed.origin) source_page = page.origin + "/";
      } catch { /* Source context is optional. */ }
    }
    if (/\.(mpd|m3u8)$/i.test(parsed.pathname)) {
      return { action: /\.mpd$/i.test(parsed.pathname) ? "preview_video" : "preview_hls",
        request_id: "hls:" + requestId, url: normalized, ...(source_page ? {source_page: new URL(source_page).origin} : {}) };
    }
    return { action: "add", request_id: requestId, url: normalized, ...(source_page?{source_page}:{}) };
  }
  async function handoff(sendNative, request) {
    // Store extensions update independently. Only these three legacy request
    // formats reject source_page. Keep the saved receipt intact for retries.
    if (request.source_page && ["add_batch", "preview_hls", "preview_video"].includes(request.action)) {
      const { capabilities } = await handoff(sendNative, { action: "ping" });
      if (!Array.isArray(capabilities)) throw new Error(__xdL.t("The desktop app returned an invalid response."));
      if (!capabilities.includes("browser_source_page_v1")) {
        const required = { add_batch: "page_links_batch_v1", preview_hls: "hls_preview_v1", preview_video: "video_preview_v1" };
        if (!capabilities.includes(required[request.action])) throw new Error(__xdL.t("The desktop app returned an invalid response."));
        request = { ...request };
        delete request.source_page;
      }
    }
    let reply;
    try { reply = await sendNative(HOST, request); }
    catch (error) {
      // The browser could not start the app at all, so nothing was saved and a retry is safe.
      if (/host not found|host is forbidden|no such native application/i.test(error?.message || "")) error.definitive = true;
      throw error;
    }
    if (!reply || reply.version !== 1 || typeof reply.ok !== "boolean") throw new Error(__xdL.t("The desktop app returned an invalid response."));
    if (!reply.ok) {
      const error = new Error(reply.message || __xdL.t("The desktop app could not add this download."));
      error.definitive = true;
      throw error;
    }
    if (request.action === "add_batch" && (!Array.isArray(reply.job_ids) || reply.job_ids.length !== request.links.length ||
        reply.job_ids.some(id => typeof id !== "string" || !id) || new Set(reply.job_ids).size !== reply.job_ids.length)) {
      throw new Error(__xdL.t("The desktop app did not confirm the complete saved batch. Retry this same batch."));
    }
    if (request.action === "batch_options" && (!Array.isArray(reply.batch_options?.queues) || !reply.batch_options.queues.length ||
        !Array.isArray(reply.batch_options?.destinations) || !reply.batch_options.destinations.length)) {
      throw new Error(__xdL.t("Update the desktop app to use page-link batches."));
    }
    if (["add", "add_browser_login"].includes(request.action) && (typeof reply.job_id !== "string" || !reply.job_id)) throw new Error(__xdL.t("The desktop app did not confirm a saved download."));
    if (["preview_hls", "preview_video"].includes(request.action) && reply.preview_id !== request.request_id) throw new Error(__xdL.t("The desktop app did not confirm the video preview. Update Download Engine or retry."));
    if (request.action === "review_browser_video" && reply.preview_id !== request.request_id) throw new Error(__xdL.t("The desktop app did not confirm the video review. Update Download Engine, then use Recover handoffs."));
    if (request.action === "review_torrent" && reply.preview_id !== request.request_id) throw new Error("The desktop app did not confirm the torrent review. Update Download Engine and retry.");
    if (request.action.startsWith("capture_")) {
      const allowed = request.action === "capture_prepare" ? ["prepared", "committed"]
        : request.action === "capture_commit" ? ["committed"]
        : request.action === "capture_abort" ? ["aborted", "committed"]
        : ["missing", "prepared", "committed", "aborted"];
      if (!allowed.includes(reply.capture_state) ||
          (["prepared", "committed"].includes(reply.capture_state) && !reply.job_id)) {
        throw new Error(__xdL.t("The desktop app did not confirm the browser handoff."));
      }
    }
    if (request.action.startsWith("recovery_")) {
      const session=reply.recovery;
      if ((!session && request.action==="recovery_offer") || (session &&
          (typeof session.id!=="string" || !session.id || (request.id && request.id!==session.id) ||
           typeof session.name!=="string" || typeof session.page!=="string" ||
           !Number.isSafeInteger(session.expires) || !["waiting","offered","accepted","cancelled"].includes(session.state)))) {
        throw Error(__xdL.t("The desktop app did not confirm browser recovery. Update Download Engine and retry."));
      }
    }
    return reply;
  }
  root.IDMCore = { HOST, randomUUID, SerialQueue, isVideoStream, normalizeUrl, diagnosticSite,
    tiktokHost, tiktokFeed, tiktokPost, tiktokMediaUrl, tiktokDownloadPage, tiktokDownloadAllowed,
    tiktokDownloadUnavailable, tiktokPlaybackSources, tiktokPlayerSources, tiktokPlayingFile, makeRequest, handoff };
})(globalThis);

