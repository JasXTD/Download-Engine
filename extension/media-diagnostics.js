/* Bounded session-only discovery trace. Never accepts URLs or free-form errors. */
(function (root) {
  "use strict";
  const KEY = "mediaDiagnostics", LIMIT = 120;
  const EVENTS = {
    relay_ready: "Browser video connection ready",
    relay_closed: "Browser video connection closed",
    relay_failed: "Browser video fetch failed",
    playing_request: "Browser requested the playing file",
    playing_response: "Browser received playing-file headers",
    playing_end: "Browser finished sending the playing file",
    playing_incomplete: "Browser received an incomplete video file",
    playing_cancelled: "Playing-file request cancelled",
    relay_unavailable: "Browser video connection not available",
    ready: "Media detection ready",
    discovery_error: "Browser discovery could not update its list",
    network_saved: "Browser stream captured", network_ignored: "Browser candidate ignored",
    metadata_start: "Dailymotion metadata lookup started", metadata_result: "Dailymotion metadata resolved",
    playlist_start: "Checking Dailymotion playlist", playlist_result: "Dailymotion playlist is readable", playlist_failed: "Dailymotion playlist rejected",
    metadata_failed: "Dailymotion metadata unavailable", metadata_fallback: "Using browser detection fallback",
    desktop_alternatives: "Same-video alternatives retained for desktop preview",
    desktop_legacy: "Older desktop receives separate playlist choices; update the desktop for automatic fallback",
    tiktok_match: "TikTok playing-video match",
    tiktok_card: "TikTok selected card checked",
    tiktok_permalink: "TikTok public post lookup for matching playback",
    button_clicked: "Download video button clicked",
    scan_result: "Video scan completed", scan_cancelled: "Video scan cancelled after navigation",
    handoff: "Video review sent to desktop", acknowledged: "Desktop accepted video review", handoff_failed: "Desktop video review failed"
  };
  const REASONS = new Set([
    "success", "invalid_json", "unavailable", "wrong_video", "no_formats", "http", "playlist_http",
    "playlist_content", "content_type", "too_large", "cancelled", "timeout", "network", "disabled",
    "no_request", "stale_navigation", "unsupported", "init", "preview", "no_context", "legacy_desktop",
    "protocol", "no_player_sources", "no_match", "latest_match", "unknown_size", "primary_match",
    "player_missing", "player_not_ready", "feed_card", "player_export", "restricted", "post_data_missing", "post_data_too_large",
    "post_details_missing", "no_eligible_sources", "download_permission", "menu_busy",
    "menu_not_opened", "download_command_missing", "download_disabled", "player_changed",
    "setting_allows_download", "needs_download_command", "download_address_missing", "conflicting_player"
  ]);
  function record(event, fields = {}, time = Date.now()) {
    if (!Object.hasOwn(EVENTS, event)) return null;
    if (!fields || typeof fields !== "object") fields = {};
    const safe = {};
    if (typeof fields.site === "string" && fields.site.length <= 253 &&
        IDMCore.diagnosticSite("https://" + fields.site) === fields.site) safe.site = fields.site;
    if (Number.isInteger(fields.tab) && fields.tab >= 0 && fields.tab <= 0x7fffffff) safe.tab = fields.tab;
    for (const key of ["tabs", "count", "dom", "observed", "sources", "matches"]) if (Number.isInteger(fields[key]) && fields[key] >= 0 && fields[key] <= 1000000) safe[key] = fields[key];
    if (Number.isInteger(fields.status) && fields.status >= 100 && fields.status <= 599) safe.status = fields.status;
    if (Number.isInteger(fields.transfer) && fields.transfer >= 0 && fields.transfer <= 0xffffffff) safe.transfer = fields.transfer;
    if (event==="playing_incomplete") {
      for (const key of ["receivedBytes","expectedBytes"])
        if (Number.isSafeInteger(fields[key]) && fields[key]>=0 && fields[key]<=256*1024*1024) safe[key]=fields[key];
    }
    if (["playing_file", "stream"].includes(fields.source)) safe.source = fields.source;
    if (["headers", "body"].includes(fields.phase)) safe.phase = fields.phase;
    if (["post_lookup", "playing_file_ready", "player_export", "feed_card"].includes(fields.tiktok)) safe.tiktok = fields.tiktok;
    for (const key of ["enabled", "allowed", "cached", "metadata", "browser_agent", "browser_relay", "tab_offer", "range"]) if (typeof fields[key] === "boolean") safe[key] = fields[key];
    if (REASONS.has(fields.reason)) safe.reason = fields.reason;
    if (["hls", "dash", "video", "audio"].includes(fields.format)) safe.format = fields.format;
    return { time: Number.isFinite(time) && time >= 0 && time <= 8640000000000000 ? time : Date.now(), event, fields: safe };
  }
  class Log {
    constructor(storage) { this.storage = storage; this.tail = Promise.resolve(); this.failed = false; }
    add(event, fields) {
      const entry = record(event, fields);
      if (!entry) return Promise.resolve();
      this.tail = this.tail.then(async () => {
        const saved = (await this.storage.get(KEY))[KEY];
        const entries = Array.isArray(saved) ? saved.map(row => record(row?.event, row?.fields, row?.time)).filter(Boolean).slice(1 - LIMIT) : [];
        await this.storage.set({ [KEY]: [...entries, entry] });
        this.failed = false;
      }).catch(() => { this.failed = true; });
      return this.tail;
    }
    async read() {
      await this.tail;
      try {
        const saved = (await this.storage.get(KEY))[KEY];
        const entries = (Array.isArray(saved) ? saved : []).slice(-LIMIT).map(row => record(row?.event, row?.fields, row?.time)).filter(Boolean);
        const trace = entries.map(({ time, event, fields }) => {
          const refused = event === "relay_failed" && fields.source === "playing_file" && fields.phase === "headers" &&
            fields.reason === "http" && [401, 403].includes(fields.status);
          const label = refused ? "Server refused the matched video file" : EVENTS[event];
          return { time, message: label + "; " + Object.entries(fields).map(([key, value]) => key + "=" + value).join(", ") };
        });
        return { trace, traceError: this.failed };
      } catch { return { trace: [], traceError: true }; }
    }
    clear() {
      this.tail = this.tail.then(() => this.storage.remove(KEY)).then(() => { this.failed = false; }).catch(() => { this.failed = true; });
      return this.tail;
    }
  }
  root.IDMMediaDiagnostics = { Log };
})(globalThis);
