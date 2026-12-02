/* Shared by the browser background and its contract tests. */
(function (root) {
  "use strict";
  const __xdL = globalThis.IDMI18n || {t: text => text, f: (text, ...values) => text.replace(/\{(\d+)\}/g, (_, n) => String(values[n]))};
  const HOST = "com.xetro.downloadengine";
  const TIKTOK_POST = /^\/@([\w.]*)\/video\/(\d{1,25})\/?$/;
  function tiktokHost(hostname) {
    return ["tiktok.com", "www.tiktok.com", "m.tiktok.com"].includes(hostname);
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
  function makeRequest(url, requestId, sourcePage) {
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
    if (/\.mpd$/i.test(new URL(normalized).pathname)) return { action: "preview_video", request_id: "hls:" + requestId, url: normalized };
    if (/\.m3u8$/i.test(new URL(normalized).pathname)) return { action: "preview_hls", request_id: "hls:" + requestId, url: normalized };
    let source_page; try {if(sourcePage)source_page=normalizeUrl(sourcePage);}catch{}
    return { action: "add", request_id: requestId, url: normalized, ...(source_page?{source_page}:{}) };
  }
  async function handoff(sendNative, request) {
    const reply = await sendNative(HOST, request);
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
  root.IDMCore = { HOST, normalizeUrl, tiktokHost, tiktokPost, makeRequest, handoff };
})(globalThis);

