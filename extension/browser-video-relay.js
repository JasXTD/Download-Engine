/* Reviewed-tab transport only. No page messages, general proxy, or cookie API. */
(function (root) {
  "use strict";
  const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/i;
  const MAX_SESSIONS = 4;
  const MAX_REVIEWS_PER_SESSION = 16; // The desktop accepts up to 64 receipt IDs per check.

  // Serialized by scripting.executeScript into the isolated top-frame world.
  // It must not close over extension/background state.
  function installPage(name, page, origins, exactFile = null, offered = false, offeredPost = null) {
    const api = typeof browser !== "undefined" ? browser : chrome;
    const normalize = value => { const url = new URL(value); url.hash = ""; return url.href; };
    if (window !== window.top || normalize(location.href) !== page) return false;
    const uuid = /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/i;
    const limit = 256 * 1024 * 1024, chunkSize = 48 * 1024, active = new Map();
    // Firefox MV2's extension fetch bypasses page CORS; content.fetch preserves
    // the page's ordinary network boundary. Chromium isolated fetch does too.
    const pageFetch = typeof content !== "undefined" && typeof content.fetch === "function"
      ? content.fetch.bind(content) : fetch.bind(globalThis);
    const fileOrigin = offeredPost && offered && exactFile ? new URL(page).origin : null;
    const tiktokPage = ["tiktok.com","www.tiktok.com","m.tiktok.com"].includes(new URL(page).hostname);
    // A matched TikTok playing file is one pinned address. Its connection lasts
    // for this document: moving to another clip changes the address without
    // loading a page, and a real navigation unloads this script.
    const playing = !!exactFile && !offered && tiktokPage;
    const onPage = () => playing || normalize(location.href) === page;
    let port = null, closed = false, finishOnly = false;
    let lifetime = setTimeout(close, 15000);
    class RelayError extends Error {
      constructor(reason, status) { super(reason); this.reason = reason; this.status = status; }
    }
    function sendFailure(id, error) {
      const reason = error instanceof RelayError ? error.reason : "network";
      const reply = { kind: "failed", id, reason };
      if (reason === "http") reply.status = error.status;
      send(reply);
    }
    function cancel(id) {
      const state = active.get(id);
      if (state) { clearTimeout(state.timer); state.controller.abort(); void state.reader?.cancel().catch(() => {}); active.delete(id); }
    }
    function close() {
      if (closed) return;
      closed = true; clearTimeout(lifetime);
      api.runtime.onConnect.removeListener(connect);
      removeEventListener("pagehide", close);
      for (const id of [...active.keys()]) cancel(id);
      try { port?.disconnect(); } catch { /* Already disconnected. */ }
    }
    function send(message) { if (!closed) port.postMessage(message); }
    function deadline(state) {
      clearTimeout(state.timer);
      state.timer = setTimeout(() => { cancel(state.id); send({ kind: "failed", id: state.id, reason: "timeout" }); }, 30000);
    }
    async function fetchVideo(message) {
      if (active.size >= 8 || active.has(message.id) || !onPage()) throw new RelayError("unsupported");
      const url = new URL(message.url);
      if ((message.approved_file === true) !== offered || (offered && (!exactFile || message.range != null)) ||
          message.url.length > 8192 || url.username || url.password || url.hash || !origins.includes(url.origin) ||
          (exactFile && message.url !== exactFile)) throw new RelayError("unsupported");
      const headers = {};
      if (message.range !== null) {
        const range = message.range;
        if (!range || !Number.isSafeInteger(range.start) || !Number.isSafeInteger(range.length) || range.start < 0 || range.length <= 0 || range.length > limit || !Number.isSafeInteger(range.start + range.length)) throw new RelayError("protocol");
        headers.Range = `bytes=${range.start}-${range.start + range.length - 1}`;
      }
      const state = { id: message.id, controller: new AbortController(), total: 0, maximum: message.range?.length || limit, reader: null, pending: null, busy: true, timer: null };
      active.set(message.id, state); deadline(state);
      try {
        if (offered && tiktokPage &&
            !await globalThis.__idmVideoButton?.confirmPostDownload?.(offeredPost,url.href,state.controller.signal)) throw new RelayError("download_permission");
        if (active.get(message.id) !== state || !onPage()) throw new RelayError("cancelled");
        // TikTok's video servers answer 403 without the site's cookies, also for
        // the file its own player is playing. That one matched file is requested
        // the way the player requests it. Stream connections never send cookies.
        const credentials = offered || playing ? "include" : "omit";
        const response = await pageFetch(url.href, { method: "GET", mode: "cors", credentials, redirect: "error", cache: exactFile && !offered ? "default" : "no-store", referrerPolicy: "strict-origin-when-cross-origin", headers, signal: state.controller.signal });
        if (active.get(message.id) !== state || !onPage()) throw new RelayError("cancelled");
        if (response.redirected || response.url !== url.href) throw new RelayError("unsupported");
        if (![200, 206].includes(response.status) || !response.body) throw new RelayError("http", response.status);
        const size = response.headers.get("content-length");
        if (size !== null && (!/^\d+$/.test(size) || Number(size) > state.maximum)) throw new RelayError("too_large");
        const safe = [];
        if (offered) {
          const encoding = response.headers.get("content-encoding");
          if (response.status !== 200 || !size || Number(size) < 12 || response.headers.has("content-range") ||
              (encoding && encoding !== "identity") || !/^video\/mp4(?:\s*;|$)/i.test(response.headers.get("content-type") || "")) throw new RelayError("unsupported");
          state.maximum = Number(size);
          safe.push(["content-length", size]);
        }
        for (const key of ["content-type", "content-range", "etag", "last-modified"]) {
          const value = response.headers.get(key);
          if (value !== null) { if (value.length > 2048) throw new RelayError("protocol"); safe.push([key, value]); }
        }
        // Stream responses may be transparently decoded. Only an approved
        // whole file carries a length, verified against its decoded byte count.
        state.reader = response.body.getReader(); state.busy = false; clearTimeout(state.timer);
        send({ kind: "head", id: message.id, status: response.status, headers: safe });
      } catch (error) {
        if (active.get(message.id) === state) { cancel(message.id); sendFailure(message.id, error); }
      }
    }
    async function read(message) {
      const state = active.get(message.id);
      if (!state || state.busy || !state.reader) throw new RelayError("protocol");
      state.busy = true; deadline(state);
      try {
        while (!state.pending?.length) {
          const next = await state.reader.read();
          if (active.get(message.id) !== state) return;
          if (next.done) {
            cancel(message.id);
            const end = { kind: "end", id: message.id };
            if (offered && state.total !== state.maximum) {
              end.receivedBytes = state.total;
              end.expectedBytes = state.maximum;
            }
            send(end);
            return;
          }
          // Firefox content.fetch returns a view from the page realm. An
          // instanceof check against the extension realm rejects valid bytes.
          if (!ArrayBuffer.isView(next.value) || next.value.BYTES_PER_ELEMENT !== 1) throw new RelayError("protocol");
          state.total += next.value.byteLength;
          if (state.total > state.maximum) throw new RelayError("too_large");
          // A browser read has no fixed chunk size, particularly after
          // backpressure. Retain one bounded segment view and split it into
          // IPC frames; do not reject a valid read just because it exceeds 1 MB.
          state.pending = new Uint8Array(next.value.buffer, next.value.byteOffset, next.value.byteLength);
        }
        // Do not use subarray/slice here: Firefox's cross-context views deny
        // the constructor lookup performed by typed-array species creation.
        const length = Math.min(state.pending.byteLength, chunkSize);
        const part = new Uint8Array(state.pending.buffer, state.pending.byteOffset, length);
        state.pending = new Uint8Array(state.pending.buffer, state.pending.byteOffset + length, state.pending.byteLength - length);
        const data = btoa(String.fromCharCode(...part));
        state.busy = false; clearTimeout(state.timer);
        send({ kind: "chunk", id: message.id, data });
      } catch (error) {
        if (active.get(message.id) === state) { cancel(message.id); sendFailure(message.id, error); }
      }
    }
    function connect(candidate) {
      if (candidate.name !== name || candidate.sender?.id !== api.runtime.id || port || closed) return;
      port = candidate; clearTimeout(lifetime); lifetime = setTimeout(close, 6 * 60 * 60 * 1000);
      port.onDisconnect.addListener(close);
      port.onMessage.addListener(message => {
        if (!message || !uuid.test(message.id || "") || !["fetch", "read", "cancel"].includes(message.kind)) { close(); return; }
        if (!onPage()) {
          if (!fileOrigin || !globalThis.IDMCore?.tiktokDownloadPage(fileOrigin, location.href)) { close(); return; }
          finishOnly = true;
        }
        if (finishOnly && message.kind === "fetch") { send({kind:"failed",id:message.id,reason:"cancelled"}); return; }
        if (finishOnly && message.kind === "read" && !active.get(message.id)?.reader) { close(); return; }
        if (message.kind === "cancel") { cancel(message.id); return; }
        const task = message.kind === "fetch" ? fetchVideo(message) : read(message);
        void task.catch(error => { cancel(message.id); sendFailure(message.id, error); });
      });
      port.postMessage({ kind: "page_ready" });
    }
    api.runtime.onConnect.addListener(connect);
    addEventListener("pagehide", close, { once: true });
    return true;
  }

  class Manager {
    constructor({ api, trace = () => {}, connect }) { this.api = api; this.trace = trace; this.sessions = new Map(); this.connect = connect || (api.runtime.connectNative && (() => api.runtime.connectNative(IDMCore.HOST))); }
    closeTab(tabId, stillCurrent, changedUrl) {
      for (const state of this.sessions.values()) {
        if (state.tabId !== tabId) continue;
        if (!stillCurrent || !state.documentId || (changedUrl && !state.finishAt?.(changedUrl))) state.close();
        else void stillCurrent(state).then(matches => { if (!matches) state.close(); });
      }
    }
    closeAll() { for (const state of [...this.sessions.values()]) state.close(); }
    bindReview(session, id) {
      for (const state of this.sessions.values()) {
        if (state.session !== session) continue;
        // An older desktop may still be using this port after it retires its
        // review. Keep that guarantee even if the user switches app copies.
        if (id === null) state.legacyStream = true;
        else state.reviews.add(id);
      }
    }
    async releaseFinished(native, needed = 1, streamReceipts = false) {
      if (this.sessions.size + needed <= MAX_SESSIONS) return;
      // Paused transfers and queued reviews also look idle. Ask about receipt
      // IDs only, and keep the connection if any review still needs it.
      const candidates = [];
      for (const state of this.sessions.values()) {
        if (!state.session || state.legacyStream || state.busy() || state.finishOnly) continue;
        if (!state.exactFile && !streamReceipts) continue;
        // Review creation is serialized. A previous scan cancelled before
        // saving its request has no desktop receipt and owns no queued jobs.
        if (!state.reviews.size) state.close();
        else candidates.push(state);
      }
      if (this.sessions.size + needed <= MAX_SESSIONS) return;
      const request_ids = [...new Set(candidates.flatMap(s => [...s.reviews]))];
      if (!request_ids.length) return;
      const reply = await native({ action: "released_video_reviews", request_ids });
      if (reply?.ok !== true || !Array.isArray(reply.released_reviews)) return;
      const released = new Set(reply.released_reviews);
      for (const state of candidates) {
        if (state.busy()) continue;
        for (const id of state.reviews) if (released.has(id)) state.reviews.delete(id);
        if (!state.reviews.size) state.close();
      }
    }
    async open(tabId, documentId, page, items, exactFile = null, offered = false, offeredPost = null) {
      const site = IDMCore.diagnosticSite(page);
      if (!Number.isInteger(tabId) || !this.connect || !this.api.tabs.connect) { this.trace("relay_unavailable", { site, reason: "unavailable" }); return null; }
      if (offered && (!documentId || !exactFile)) return null;
      if (exactFile) {
        const source = new URL(page), media = new URL(exactFile);
        if (items.length !== 1 || items[0].kind !== "file" || items[0].url !== exactFile ||
            IDMCore.normalizeUrl(exactFile) !== exactFile || media.hash) return null;
        if (IDMCore.tiktokHost(source.hostname)) {
          const active = IDMCore.tiktokPost(source, true);
          if (!(active || offered && IDMCore.tiktokFeed(source)) || IDMCore.tiktokMediaUrl(exactFile) !== exactFile) return null;
          if (offered) {
            let clicked;
            try { clicked = IDMCore.tiktokPost(new URL(offeredPost)); } catch { return null; }
            if (!clicked?.url || clicked.url !== offeredPost) return null;
            if (active && (active.id !== clicked.id || (active.url && active.url !== clicked.url))) return null;
          }
        } else if (!offered || media.origin !== source.origin) return null;
      }
      const origins = exactFile ? [new URL(exactFile).origin] :
        [...new Set(items.filter(IDMCore.isVideoStream).flatMap(item => [item.url, ...(item.fallback_urls || [])]).map(value => new URL(value).origin))].sort();
      if (!origins.length || origins.length > 16) { this.trace("relay_unavailable", { site, reason: origins.length ? "too_large" : "no_formats" }); return null; }
      const pageUrl = new URL(page);
      const local = /^http:\/\/(127\.0\.0\.1|\[::1\])(?::\d+)?$/.test(pageUrl.origin) && origins.every(origin => origin === pageUrl.origin);
      if (!local && (pageUrl.protocol !== "https:" || origins.some(origin => new URL(origin).protocol !== "https:"))) { this.trace("relay_unavailable", { site, reason: "unsupported" }); return null; }
      const current = await this.api.tabs.get(tabId);
      if (current.incognito || IDMCore.normalizeUrl(current.url) !== page) throw Error("The video page changed. Find videos again.");
      for (const state of this.sessions.values()) {
        if (!state.finishOnly && state.reviews.size < MAX_REVIEWS_PER_SESSION && state.tabId === tabId && state.page === page && state.documentId === documentId &&
            state.exactFile === exactFile && state.offered === offered && state.offeredPost === offeredPost &&
            state.session?.expires > Date.now() / 1000 + 60 && JSON.stringify(state.origins) === JSON.stringify(origins)) return state.session;
      }
      // Opening reviews is serialized. An unbound file here belongs to an
      // earlier scan cancelled before it could save a request for the desktop.
      if (offeredPost || (exactFile && this.sessions.size >= MAX_SESSIONS)) {
        for (const state of this.sessions.values()) {
          if (state.exactFile && state.session && !state.reviews.size && !state.finishOnly && !state.busy()) state.close();
        }
      }
      if (this.sessions.size >= MAX_SESSIONS) {
        const error = Error("Four browser video connections are in use. Finish a download, dismiss a review or close a finished video’s tab.");
        error.relayFull = true;
        throw error;
      }
      const playing = !!exactFile && !offered && IDMCore.tiktokHost(pageUrl.hostname);
      const name = "de-video-relay-" + crypto.randomUUID();
      const injected = await this.api.scripting.executeScript({ target: { tabId, frameIds: [0] }, func: installPage, args: [name, page, origins, exactFile, offered, offeredPost] });
      const result = injected.find(row => row.frameId === 0);
      if (!result?.result || result.error || (documentId && result.documentId !== documentId)) throw Error("The video page changed. Find videos again.");
      // The page answers as soon as it is connected. Nothing below waits before the listeners
      // are added, so that one answer cannot be missed.
      const nativePort = await this.connect();
      let pagePort;
      try { pagePort = this.api.tabs.connect(tabId, documentId ? { documentId, name } : { frameId: 0, name }); }
      catch (error) { nativePort.disconnect(); throw error; }
      let readyResolve, readyReject, finished = false, pageReady = false, session = null;
      const ready = new Promise((resolve, reject) => { readyResolve = resolve; readyReject = reject; });
      // The native host assigns a fresh random request ID to each transfer. Only
      // its first 32 bits appear in diagnostics, never the session credential.
      const inflight = new Map();
      const awaitingCancel = new Set();
      const transferFields = id => ({ site, tab: tabId, transfer: Number.parseInt(id.slice(0, 8), 16),
        source: exactFile ? "playing_file" : "stream", phase: inflight.get(id) });
      const retired = new Set();
      const retire = id => { inflight.delete(id); retired.add(id); if (retired.size > 64) retired.delete(retired.values().next().value); };
      const timer = setTimeout(() => state.close(), 15000);
      const state = { tabId, documentId, page, origins, exactFile, offered, offeredPost, reviews: new Set(), session: null,
        busy: () => inflight.size > 0 || awaitingCancel.size > 0, finishOnly: false,
        finishAt: address => {
          // A matched playing file stays available while its document moves
          // between pages of the same site. The caller checks the document.
          if (playing) { try { return new URL(address).origin === pageUrl.origin; } catch { return false; } }
          if (!offeredPost || !offered || !exactFile || !IDMCore.tiktokDownloadPage(pageUrl.origin,address)) return false;
          if (!state.finishOnly && !awaitingCancel.size && !Array.from(inflight.values()).includes("body")) return false;
          state.finishOnly = true;
          return true;
        }, close: () => {
        if (finished) return; finished = true; clearTimeout(timer); this.sessions.delete(name);
        try { pagePort.disconnect(); } catch { /* Closed. */ }
        try { nativePort.disconnect(); } catch { /* Closed. */ }
        if (exactFile && inflight.size) {
          for (const id of inflight.keys()) this.trace("relay_closed", { ...transferFields(id), count: inflight.size });
        } else this.trace("relay_closed", { site, tab: tabId, count: inflight.size });
        readyReject(Error("Browser video connection closed. Keep the video tab open and find videos again."));
      } };
      this.sessions.set(name, state);
      const confirm = () => { if (pageReady && session && !finished) {clearTimeout(timer); state.session = session; readyResolve(session); this.trace("relay_ready", { site, count: origins.length });} };
      pagePort.onDisconnect.addListener(state.close); nativePort.onDisconnect.addListener(state.close);
      pagePort.onMessage.addListener(message => {
        if (message?.kind === "page_ready") {pageReady = true; confirm(); return;}
        if (message && retired.has(message.id)) return; // A reply already in transit when Pause cancelled it.
        if (!message || !UUID.test(message.id || "") || !inflight.has(message.id) || !["head", "chunk", "end", "failed"].includes(message.kind)) {state.close(); return;}
        // The native host sends cancel when it consumes the terminal frame.
        // Keep its port until then so closing a retired session cannot truncate the file.
        if (exactFile && (message.kind === "failed" || message.kind === "end")) awaitingCancel.add(message.id);
        if (message.kind === "failed") {
          const failure = ["network", "timeout", "too_large", "unsupported", "cancelled", "protocol", "http", "download_permission"].includes(message.reason) ? message.reason : "network";
          const fields = transferFields(message.id);
          const status = failure === "http" && fields.phase === "headers" && Number.isInteger(message.status)
            && message.status >= 100 && message.status <= 599 ? message.status : undefined;
          this.trace("relay_failed", { ...fields, reason: failure, status });
          retire(message.id);
          // Existing hosts understand a non-success HTTP head and end the request.
          // Forward only an observed error status, never site headers or its body.
          if (status >= 400) nativePort.postMessage({ kind: "head", id: message.id, status, headers: [] });
          else nativePort.postMessage({ kind: "failed", id: message.id, reason: failure });
          return;
        }
        if (message.kind === "head") {
          if (exactFile) this.trace("playing_response", { ...transferFields(message.id), status: message.status });
          inflight.set(message.id, "body");
        } else if (message.kind === "end") {
          if (exactFile) {
            const {receivedBytes,expectedBytes}=message;
            const short = offered && Number.isSafeInteger(receivedBytes) && Number.isSafeInteger(expectedBytes) &&
              receivedBytes >= 0 && receivedBytes < expectedBytes && expectedBytes <= 256*1024*1024;
            if (short) this.trace("playing_incomplete",{...transferFields(message.id),receivedBytes,expectedBytes});
            else this.trace("playing_end",transferFields(message.id));
          }
          retire(message.id);
          nativePort.postMessage({kind:"end",id:message.id});
          return;
        }
        nativePort.postMessage(message);
      });
      nativePort.onMessage.addListener(message => {
        if (message?.browser_relay) {
          const value = message.browser_relay;
          if (session || message.ok !== true || !UUID.test(value.token || "") || !Number.isInteger(value.port) || value.port <= 0 || value.port > 65535 || value.page !== page || JSON.stringify(value.origins) !== JSON.stringify(origins) || !Number.isInteger(value.expires) || value.expires <= Date.now() / 1000 || value.expires > Date.now() / 1000 + 21660) {state.close(); return;}
          session = value; confirm(); return;
        }
        if (!session || !message || !UUID.test(message.id || "") || !["fetch", "read", "cancel"].includes(message.kind)) {state.close(); return;}
        if (message.kind === "fetch") {
          if (state.finishOnly) { nativePort.postMessage({kind:"failed",id:message.id,reason:"cancelled"}); return; }
          if (inflight.has(message.id) || awaitingCancel.has(message.id) || inflight.size + awaitingCancel.size >= 8 || (exactFile && message.url !== exactFile) ||
              (message.approved_file === true) !== offered || (offered && message.range != null)) {state.close(); return;}
          inflight.set(message.id, "headers");
          if (exactFile) this.trace("playing_request", { ...transferFields(message.id), range: message.range != null });
        } else if (message.kind === "cancel") {
          if (exactFile && inflight.has(message.id)) this.trace("playing_cancelled", transferFields(message.id));
          retire(message.id);
          awaitingCancel.delete(message.id);
        }
        else if (!inflight.has(message.id)) {state.close(); return;}
        pagePort.postMessage(message);
        if (message.kind === "cancel" && state.finishOnly && !inflight.size && !awaitingCancel.size) state.close();
      });
      nativePort.postMessage({ action: "open_browser_video_relay", page, origins });
      return ready;
    }
  }
  root.IDMBrowserRelay = { Manager, installPage };
})(globalThis);
