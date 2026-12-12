/* Shared page-link validation and session-owned batch handoffs. */
(function (root) {
  "use strict";
  const __xdL = globalThis.IDMI18n || {t: text => text, f: (text, ...values) => text.replace(/\{(\d+)\}/g, (_, n) => String(values[n]))};
  const PREFIX = "page-links:";
  const VIDEO_PENDING = "pending-video-review";
  const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;
  const DESTINATIONS = ["automatic", "downloads", "documents", "programs", "compressed", "music", "video", "other"];
  function text(value, limit = 200) {
    return Array.from(String(value || "").toWellFormed().replace(/[\u0000-\u001f\u007f\u061c\u200e\u200f\u202a-\u202e\u2066-\u2069]/g, " ").replace(/\s+/g, " ").trim()).slice(0, limit).join("");
  }
  function filename(value) {
    let name = text(value, 160).replace(/[<>:"/\\|?*]/g, "_").replace(/[. ]+$/, "");
    if (!name) name = "download";
    if (/^(con|prn|aux|nul|com[1-9]|lpt[1-9])(?:\.|$)/i.test(name)) name = "_" + name;
    return name;
  }
  // This function is copied into the isolated top frame. Keep every dependency
  // inside it: no page scripts, network requests, messages, cookies, or frames.
  function collect(mode = "links") {
    const links = [], seen = new Map(), encoder = new TextEncoder();
    const maxBytes = 700000;
    let bytes = 0, truncated = false, examined = 0;
    const videos = mode === "videos";
    const direct = /\.(mp4|webm|m4v|mov|ogv|avi|mkv|mpg|mpeg|3gp)$/i;
    const streaming = /\.(m3u8?|mpd|ism|ismc)(?:\/|$)/i;
    const mimeExtension = { "video/mp4": "mp4", "video/webm": "webm", "video/ogg": "ogv", "video/quicktime": "mov" };
    function add(raw, label, name, mime = "", media = false, source = "link", size = null) {
      if (truncated || ++examined > 10000) { truncated = true; return false; }
      if (!raw || raw.trim().startsWith("#") || /^data:/i.test(raw)) return true;
      let url;
      try { url = new URL(raw, document.baseURI); } catch { return true; }
      if (!["http:", "https:"].includes(url.protocol) || url.username || url.password || url.href.length > 16384) return true;
      // This collector runs without IDMCore in the isolated page frame.
      const megaShare = ["mega.nz", "www.mega.nz", "mega.co.nz", "www.mega.co.nz", "mega.io", "www.mega.io"].includes(url.hostname)
        && /^(?:\/$|\/(?:file|folder)(?:\/|$))/.test(url.pathname);
      if (!megaShare) url.hash = "";
      const type = mime.split(";")[0].trim().toLowerCase();
      // Manifests only open the desktop preview; never queue them as files.
      const hls = /\.m3u8$/i.test(url.pathname) || (media && /^(application\/(vnd\.apple\.mpegurl|x-mpegurl|mpegurl)|audio\/(x-)?mpegurl)$/i.test(type));
      const dash = /\.mpd$/i.test(url.pathname) || (media && type === "application/dash+xml");
      if (videos && !hls && !dash && (streaming.test(url.pathname) || /mpegurl|dash\+xml/i.test(type) ||
          (!direct.test(url.pathname) && !(media && mimeExtension[type])))) return true;
      const existing = seen.get(url.href);
      if (existing) {
        // Anchors and currentSrc can be visited before a typed <source>.
        if ((hls || dash) && !existing.hls && !existing.dash) {
          const kind = hls ? "hls" : "dash";
          existing[kind] = true;
          bytes += (',"' + kind + '":true').length;
          if (bytes > maxBytes) {
            // One row always covers the extra bytes of a stream flag.
            links.pop(); truncated = true; return false;
          }
        }
        return true;
      }
      if (links.length >= 1000) { truncated = true; return false; }
      if (videos && !hls && !dash && !direct.test(url.pathname) && media && mimeExtension[type]) name = "video." + mimeExtension[type];
      const row = { url: url.href, text: (label || "").slice(0, 200), filename: (name || "").slice(0, 160), source };
      if (/^(video|audio)\//.test(type)) row.mime = type.slice(0, 100);
      if (Number.isSafeInteger(size) && size > 0 && !hls && !dash) row.size = size;
      if (hls) row.hls = true;
      if (dash) row.dash = true;
      const rowBytes = encoder.encode(JSON.stringify(row)).length;
      if (bytes + rowBytes > maxBytes) { truncated = true; return false; }
      bytes += rowBytes; seen.set(url.href, row); links.push(row); return true;
    }
    // Resource timing exposes manifest URLs used by many blob/MSE players.
    // Read only this document's entries; never hook page code or request headers.
    if (videos && document.querySelectorAll("video").length && !Array.from(document.querySelectorAll("video")).every(v => v.mediaKeys)) {
      const resources = globalThis.performance?.getEntriesByType?.("resource") || [];
      for (const entry of resources.slice(-5000)) {
        let path; try { path = new URL(entry.name).pathname; } catch { continue; }
        if (/\.(m3u8|mpd)$/i.test(path) && !add(entry.name, "Video stream", "", "", true)) break;
      }
    }
    if (videos) {
      const elements = document.querySelectorAll("video");
      for (let i = 0; i < elements.length && !truncated; i++) {
        if (++examined > 10000) { truncated = true; break; }
        const video = elements[i];
        if (video.mediaKeys) continue;
        const label = video.getAttribute("title") || video.getAttribute("aria-label") || "Video file";
        if (!add(video.currentSrc, label, "", "", true) || !add(video.getAttribute("src"), label, "", video.getAttribute("type") || "", true)) break;
        const sources = video.querySelectorAll("source[src]");
        for (let n = 0; n < sources.length; n++) {
          const source = sources[n];
          if (!add(source.getAttribute("src"), label, "", source.getAttribute("type") || "", true)) break;
        }
      }
    }
    const nodes = document.links;
    for (let i = 0; i < nodes.length && !truncated; i++) {
      const node = nodes[i];
      if (!add(node.getAttribute("href"), node.textContent || node.getAttribute("alt") || "", node.getAttribute("download") || "")) break;
    }
    // Read existing page assets only. This never fetches images or follows frames.
    // Walking rather than querying every element keeps very large pages bounded.
    if (!videos && document.createTreeWalker && !truncated) {
      const roots = [document]; let visited = 0, styled = 0;
      const srcset = (value, label) => {
        // A URL token can contain commas. Trailing commas separate bare URLs;
        // otherwise the separator follows the descriptors, outside parentheses.
        const tokens = /[^\t\n\f\r ,][^\t\n\f\r ]*/g;
        let match;
        while ((match = tokens.exec(value))) {
          const token = match[0];
          let end = token.length;
          while (token[end - 1] === ",") end--;
          if (!add(token.slice(0, end), label, "", "", false, "asset")) break;
          if (end !== token.length) continue;
          let depth = 0;
          while (tokens.lastIndex < value.length) {
            const c = value[tokens.lastIndex++];
            if (c === "," && depth === 0) break;
            if (c === "(") depth++;
            else if (c === ")" && depth) depth--;
          }
        }
      };
      while (roots.length && !truncated) {
        const walker = document.createTreeWalker(roots.shift(), 1);
        let el;
        while ((el = walker.nextNode()) && !truncated) {
          if (++visited > 10000) { truncated = true; break; }
          if (el.shadowRoot && roots.length < 100) roots.push(el.shadowRoot);
          const tag = el.localName, attr = name => el.getAttribute(name) || "";
          const label = attr("alt") || attr("title") || attr("aria-label");
          if (tag === "a" || tag === "area") add(attr("href"), el.textContent, attr("download"));
          if (["img", "source", "audio", "video", "track"].includes(tag) && !el.mediaKeys) {
            if (el.currentSrc) add(el.currentSrc, label, "", attr("type"), ["audio", "video", "source"].includes(tag), "asset");
            add(attr("src"), label, "", attr("type"), ["audio", "video", "source"].includes(tag), "asset");
            srcset(attr("srcset"), label);
            if (tag === "video") add(attr("poster"), label, "", "", false, "asset");
          }
          if (["img", "source"].includes(tag)) {
            for (const name of ["data-src", "data-original", "data-lazy-src"]) add(attr(name), label, "", "", false, "asset");
            srcset(attr("data-srcset"), label);
          }
          if (typeof getComputedStyle === "function" && styled++ < 500) {
            const background = getComputedStyle(el).backgroundImage;
            for (const match of background.matchAll(/url\(\s*["']?([^"')]+)["']?\s*\)/g)) add(match[1], label, "", "", false, "asset");
          }
        }
      }
    }
    return { url: location.href, title: document.title.slice(0, 200), links, truncated, mode: videos ? "videos" : "links" };
  }
  function normalizeScan(value) {
    if (!value || !Array.isArray(value.links) || value.links.length > 1000) throw Error(__xdL.t("The page returned an invalid link list."));
    const seen = new Set(), links = [];
    for (const row of value.links) {
      const url = IDMCore.normalizeUrl(row.url);
      if (seen.has(url)) {
        const existing = links.find(link => link.url === url);
        if (Number.isSafeInteger(row.size) && row.size > 0) existing.size = row.size;
        if (row.hls === true) existing.hls = true;
        if (row.dash === true) existing.dash = true;
        if (/^(audio|video)\/[a-z0-9.+-]+$/.test(row.mime || "")) existing.mime = row.mime.slice(0, 100);
        continue;
      }
      seen.add(url);
      let inferred = new URL(url).pathname.split("/").pop() || "download";
      try { inferred = decodeURIComponent(inferred); } catch { /* Use the literal path if percent escapes are malformed. */ }
      const link = { url, filename: filename(row.filename || inferred), text: text(row.text) };
      link.source = ["asset", "network"].includes(row.source) ? row.source : "link";
      if (Number.isSafeInteger(row.size) && row.size > 0) link.size = row.size;
      if (/^(audio|video)\/[a-z0-9.+-]+$/.test(row.mime || "")) link.mime = row.mime.slice(0, 100);
      if (row.hls === true || /\.m3u8$/i.test(new URL(url).pathname)) link.hls = true;
      if (row.dash === true || /\.mpd$/i.test(new URL(url).pathname)) link.dash = true;
      if (row.fallback_urls !== undefined) {
        if (!Array.isArray(row.fallback_urls) || row.fallback_urls.length > 4 || !link.hls || link.dash ||
            !root.IDMDailymotion?.matchesVideo(value.url, url)) throw Error("Invalid video alternatives.");
        const alternatives = [...new Set(row.fallback_urls.map(value => IDMCore.normalizeUrl(value)))].filter(value => value !== url);
        if (alternatives.some(candidate => !root.IDMDailymotion.matchesVideo(value.url, candidate))) throw Error("Invalid video alternatives.");
        if (alternatives.length) link.fallback_urls = alternatives;
      }
      links.push(link);
    }
    const scan = { url: IDMCore.normalizeUrl(value.url), title: text(value.title), links, truncated: value.truncated === true, mode: value.mode === "videos" ? "videos" : "links" };
    if (new TextEncoder().encode(JSON.stringify(scan)).length > 850000) throw Error(__xdL.t("This page contains too much link data. Try a smaller page."));
    return scan;
  }
  function category(name) {
    const dot = name.lastIndexOf(".");
    const ext = dot > 0 ? name.slice(dot + 1).toLowerCase() : "";
    if (/^(pdf|docx?|odt|rtf|txt|md|csv|tsv|xlsx?|ods|pptx?|odp|epub|mobi)$/.test(ext)) return "documents";
    if (/^(exe|msi|msix|msixbundle|appx|appxbundle|msp|apk|dmg|pkg|deb|rpm|appimage|bat|cmd|ps1|com|scr)$/.test(ext)) return "programs";
    if (/^(zip|7z|rar|tar|gz|tgz|bz2|tbz2|xz|txz|zst|cab)$/.test(ext)) return "compressed";
    if (/^(mp3|flac|wav|m4a|aac|ogg|oga|opus|wma|aiff|aif|alac|mid|midi)$/.test(ext)) return "music";
    if (/^(mp4|m4v|mkv|webm|ogv|avi|mov|wmv|flv|mpg|mpeg|3gp|m2ts|vob)$/.test(ext)) return "video";
    if (/^(png|jpe?g|gif|webp|avif|bmp|svg|tiff?|ico|heic)$/.test(ext)) return "images";
    return "other";
  }
  function linkCategory(link) { return link.hls || link.dash || /^video\//.test(link.mime || "") ? "video" : /^audio\//.test(link.mime || "") ? "music" : category(link.filename); }
  function visibleLinks(links, search, type, source = "all", minSize = 0, sort = "page") {
    const needle = search.trim().toLowerCase();
    const result = links.map((link, index) => ({ ...link, index })).filter(link =>
      (type === "all" || linkCategory(link) === type) && (source === "all" || (link.source || "link") === source) &&
      (!minSize || link.size >= minSize) && [link.filename, link.text, link.url].some(value => value.toLowerCase().includes(needle)));
    if (sort === "name") result.sort((a, b) => a.filename.localeCompare(b.filename) || a.index - b.index);
    if (sort === "size") result.sort((a, b) => (b.size || 0) - (a.size || 0) || a.index - b.index);
    if (sort === "type") result.sort((a, b) => linkCategory(a).localeCompare(linkCategory(b)) || a.index - b.index);
    return result;
  }
  function selection(scan, indices, queue, destination) {
    if (!Array.isArray(indices) || !indices.length || indices.length > 1000 ||
        indices.some(index => !Number.isInteger(index) || index < 0 || index >= scan.links.length) || new Set(indices).size !== indices.length) throw Error(__xdL.t("Select between 1 and 1,000 listed links."));
    if (typeof queue !== "string" || !queue || queue.length > 64 || !DESTINATIONS.includes(destination)) throw Error(__xdL.t("Choose a saved queue and destination folder."));
    if (indices.some(index => scan.links[index].hls || scan.links[index].dash)) throw Error(__xdL.t("Use Preview HLS or Preview DASH to choose a quality before adding a stream."));
    return { indices: [...indices].sort((a, b) => a - b), queue_id: queue, destination };
  }
  // Older content scripts marked only feed-card offers. Both markers mean the
  // clicked player's own export was confirmed in its source document.
  function verifiedPlayerFile(offer) {
    return offer?.verifiedPlayer===true || offer?.feedCard===true;
  }
  class Manager {
    constructor({ api, native, uuid = () => crypto.randomUUID(), detected = async () => [], tiktokFiles = null, resolveVideo = null, trace = () => {}, userAgent = root.navigator?.userAgent || "", relay = null }) {
      this.api = api; this.native = native; this.uuid = uuid; this.detected = detected; this.tiktokFiles = tiktokFiles;
      this.resolveVideo = resolveVideo; this.trace = trace; this.activeScan = null;
      this.userAgent = userAgent;
      this.relay = relay;
      this.inflight = new Set(); this.scanning = false;
    }
    cancelScan(tabId, stillCurrent) {
      const scan = this.activeScan;
      if (!scan || scan.tabId !== tabId) return;
      if (!stillCurrent || !scan.documentId) { scan.controller.abort(); return; }
      scan.documentCheck = stillCurrent(scan).then(matches => { if (!matches) scan.controller.abort(); });
    }
    async browserIdentityAllowed() {
      // Use the packaged consent contract: Chrome 148+ also exposes `browser`.
      // Firefox's native-host transfer still needs optional technical consent.
      try {
        if (!this.api.runtime.getManifest().browser_specific_settings?.gecko) return true;
        return await this.api.permissions.contains({data_collection:["technicalAndInteraction"]});
      }
      catch { return false; }
    }
    key(id) {
      if (typeof id !== "string" || !UUID.test(id)) throw Error(__xdL.t("Invalid link picker identifier."));
      return PREFIX + id;
    }
    async read(id) {
      const key = this.key(id), record = (await this.api.storage.session.get(key))[key];
      if (!record) throw Error(__xdL.t("This link picker has expired. Collect the page links again from the extension."));
      return record;
    }
    async save(id, record) { await this.api.storage.session.set({ [this.key(id)]: record }); }
    pickerUrl(id) { return this.api.runtime.getURL("links.html") + "#" + id; }
    async pickerTab(id, record) {
      if (!Number.isInteger(record.picker)) return null;
      let tab;
      try { tab = await this.api.tabs.get(record.picker); }
      catch {
        // A lookup error alone is insufficient reason to discard a saved scan.
        tab = (await this.api.tabs.query({})).find(item => item.id === record.picker);
      }
      const url = this.pickerUrl(id);
      return tab?.url === url || tab?.pendingUrl === url ? tab : null;
    }
    async discardAbandoned(id, record, closed = false) {
      if (record.pending || this.opening === id || this.inflight.has(id)) return false;
      if (!closed && await this.pickerTab(id, record)) return false;
      if (this.inflight.has(id)) return false;
      // A batch or recovery could have started while we were looking up the tab.
      this.inflight.add(id);
      try {
        const key = this.key(id), latest = (await this.api.storage.session.get(key))[key];
        if (latest?.pending || (latest && latest.picker !== record.picker)) return false;
        if (latest) await this.api.storage.session.remove(key);
        return true;
      } finally { this.inflight.delete(id); }
    }
    async checkPickerLimit() {
      const records = Object.entries(await this.api.storage.session.get(null)).filter(([key]) => key.startsWith(PREFIX));
      let count = records.length;
      if (count < 5) return;
      for (const [key, record] of records) {
        if (await this.discardAbandoned(key.slice(PREFIX.length), record)) count--;
      }
      if (count >= 5) throw Error(__xdL.t("Close another link picker first. Use Recover handoffs for any pending batch."));
    }
    async finishPicker(id) {
      this.inflight.delete(id);
      try { await this.discardAbandoned(id, await this.read(id)); }
      catch { /* The slot can be reclaimed on the next scan. Preserve the native reply. */ }
    }
    async open(id, record) {
      // Bind the tab before its scripts can send anything back. Writing the old
      // record after loading links.html could overwrite an in-flight receipt.
      const tab = await this.api.tabs.create({ url: "about:blank", active: false });
      record.picker = tab.id;
      await this.save(id, record);
      await this.api.tabs.update(tab.id, { url: this.pickerUrl(id), active: true });
    }
    async scan(tab, mode = "links", expectedDocumentId = null, clickedPost, tiktokPlayer, offeredFile) {
      if (!["links", "videos"].includes(mode)) throw Error(__xdL.t("Invalid page scan mode."));
      if (this.scanning) throw Error(__xdL.t("A page scan is already in progress."));
      this.scanning = true;
      try {
        tab ||= (await this.api.tabs.query({ active: true, currentWindow: true }))[0];
        if (!tab || !Number.isInteger(tab.id) || !/^https?:\/\//.test(tab.url || "")) throw Error(__xdL.t("Open an HTTP or HTTPS web page, then click the extension on that page."));
        if (tab.incognito) throw Error(__xdL.t("Page-link collection is not available in private windows."));
        if (mode === "links") await this.checkPickerLimit();
        const clickedVideo = mode === "videos" && clickedPost !== undefined;
        const playerOffer = clickedVideo && !!expectedDocumentId && verifiedPlayerFile(offeredFile);
        // A TikTok feed preloads other clips. A click that identifies a player
        // can offer only a file matched to that post.
        const exactPostOnly = clickedVideo && !!tiktokPlayer;
        const results = await this.api.scripting.executeScript({ target: { tabId: tab.id, frameIds: [0] },
          func:playerOffer || exactPostOnly ? mode=>({mode,url:location.href,title:document.title,links:[]}) : collect, args:[mode] });
        const result = results.find(item => item.frameId === 0);
        // Scan the currently active top frame, then bind its result to the click.
        // A same-document URL change is fine; a replacement document is not.
        if (expectedDocumentId && result?.documentId !== expectedDocumentId) throw Error(__xdL.t("The page changed. Click its video button again."));
        if (!result?.result || result.error) throw Error(__xdL.t("The browser could not read this page. Try an ordinary web page."));
        const scan = normalizeScan(result.result);
        let tiktokPostFallback = null, playingFile = null;
        if (clickedPost !== undefined) {
          const clicked = IDMCore.tiktokPost(new URL(IDMCore.normalizeUrl(clickedPost)));
          const page = new URL(scan.url), active = IDMCore.tiktokPost(page, true);
          const feed = playerOffer && IDMCore.tiktokFeed(page);
          if (mode !== "videos" || !clicked || (!feed && clicked.id !== active?.id) || scan.url !== IDMCore.normalizeUrl(tab.url)) {
            throw Error(__xdL.t("The page changed. Click its video button again."));
          }
          tiktokPostFallback = active?.url ?? clicked.url;
          if (tiktokPlayer?.permalink) this.trace("tiktok_permalink", {site:IDMCore.diagnosticSite(scan.url),tab:tab.id,
            reason:tiktokPlayer.permalink.reason,status:tiktokPlayer.permalink.status});
          if (playerOffer) {
            if (clicked.url !== clickedPost || tiktokPostFallback !== clickedPost || offeredFile.filename !== "TikTok "+clicked.id+".mp4" ||
                !IDMCore.tiktokMediaUrl(offeredFile.url)) throw Error(__xdL.t("No supported video found"));
            this.trace("tiktok_match",{site:IDMCore.diagnosticSite(scan.url),tab:tab.id,
              reason:tiktokPlayer?.reason==="feed_card"?"feed_card":"player_export",matches:1});
            return await this.openScan(scan,{tabId:tab.id,documentId:expectedDocumentId,tiktokPostFallback,offeredFile});
          }
        }
        if (mode === "videos" && scan.url === IDMCore.normalizeUrl(tab.url)) {
          const site = IDMCore.diagnosticSite(scan.url);
          const dom = scan.links.length;
          let resolved = null;
          if (this.resolveVideo) {
            const controller = new AbortController();
            this.activeScan = { tabId: tab.id, controller, documentId: result.documentId, page: scan.url };
            resolved = await this.resolveVideo(tab, controller.signal);
            const current = await this.api.tabs.get(tab.id).catch(() => null);
            if (controller.signal.aborted || !current || current.incognito || IDMCore.normalizeUrl(current.url) !== scan.url) {
              this.trace("scan_cancelled", { site, tab: tab.id });
              throw Error(__xdL.t("The page changed. Click its video button again."));
            }
          }
          const observed = await this.detected(tab);
          if (tiktokPostFallback) {
            // TikTok loads the next clip before its address changes, so the
            // page's own list can lack the clicked clip's file.
            const played = this.tiktokFiles ? await this.tiktokFiles(tab) : observed;
            const match = IDMCore.tiktokPlayingFile(tiktokPlayer, played);
            playingFile = match.file;
            const sources = Array.isArray(tiktokPlayer) ? tiktokPlayer : tiktokPlayer?.sources;
            this.trace("tiktok_match", { site, tab: tab.id, sources: Array.isArray(sources) ? sources.length : 0,
              observed: played.length, matches: match.matches, reason: match.reason });
          }
          if (this.activeScan?.controller.signal.aborted) throw Error(__xdL.t("The page changed. Click its video button again."));
          if (resolved && !resolved.links.length) this.trace("metadata_fallback", { site, tab: tab.id, reason: resolved.reason, observed: observed.length });
          const browserLinks = exactPostOnly ? [] : [...scan.links, ...observed];
          const links = resolved && root.IDMDailymotion ? root.IDMDailymotion.groupStreams(scan.url, resolved.links, browserLinks) : browserLinks;
          scan.links = normalizeScan({ ...scan, links: links.slice(0, 1000) }).links;
          const alternatives = scan.links.reduce((sum, row) => sum + (row.fallback_urls?.length || 0), 0);
          if (alternatives) this.trace("desktop_alternatives", { site, tab: tab.id, count: alternatives });
          this.trace("scan_result", { site, tab: tab.id, dom, observed: observed.length, count: scan.links.length,
            ...(resolved ? { metadata: resolved.links.length > 0 } : {}) });
          if (resolved && !scan.links.length) throw Error(__xdL.t("Dailymotion did not provide a playable stream. Start playback, then retry. Open Diagnostic log in the extension for details."));
        }
        // If a navigation raced the scan, show what was actually scanned rather
        // than silently attributing another document's links to the first page.
        const offer = mode === "videos" && scan.url === IDMCore.normalizeUrl(tab.url) && expectedDocumentId &&
          result.documentId === expectedDocumentId ? offeredFile : null;
        return await this.openScan(scan, { tabId: tab.id, documentId: result.documentId || null, tiktokPostFallback, playingFile, offeredFile:offer });
      } finally { this.activeScan = null; this.scanning = false; }
    }
    async openScan(value, browserContext = null) {
      if (this.opening) throw Error(__xdL.t("A review is already opening."));
      const scan = normalizeScan(value);
      const id = scan.mode === "videos" ? VIDEO_PENDING : this.uuid();
      this.opening = id;
      try {
        if (scan.mode === "videos") return await this.openVideoReview(scan, browserContext);
        await this.checkPickerLimit();
        const record = { scan, pending: null, receipt: null };
        await this.save(id, record);
        try { await this.open(id, record); }
        catch (error) { await this.api.storage.session.remove(this.key(id)); throw error; }
        return { ok: true, message: __xdL.f("Found {0} {1}. Review them in the new tab.", scan.links.length, __xdL.t("files and links")) };
      } finally { this.opening = null; }
    }
    async openVideoReview(scan, browserContext = null) {
      if ((await this.api.storage.session.get(VIDEO_PENDING))[VIDEO_PENDING]) throw Error(__xdL.t("A video review is awaiting confirmation. Use Browser options → Recover handoffs first."));
      let items = scan.links.map(link => ({ url: link.url, filename: link.filename, label: link.text,
        kind: link.dash ? "dash" : link.hls ? "hls" : "file", size: link.size ?? null,
        ...(link.fallback_urls?.length ? { fallback_urls: link.fallback_urls } : {}) }));
      let streams = items.some(item => item.kind !== "file");
      // Read the extension's browser identity, never a page-supplied header.
      // No cookies, authorization headers, or arbitrary request headers are collected.
      let userAgent = streams && typeof this.userAgent === "string" &&
        this.userAgent.length <= 512 && !/[^\x20-\x7e]/.test(this.userAgent) && this.userAgent.trim()
        ? this.userAgent : null;
      let capabilities = [];
      const post = browserContext?.tiktokPostFallback;
      const site = IDMCore.diagnosticSite(scan.url);
      if (post || browserContext?.offeredFile || userAgent || items.some(item => item.fallback_urls?.length) || (this.relay && browserContext && streams)) {
        const host = await this.native({ action: "ping" });
        if (this.activeScan?.controller.signal.aborted) throw Error(__xdL.t("The page changed. Click its video button again."));
        capabilities = Array.isArray(host.capabilities) ? host.capabilities : [];
        if (!capabilities.includes("browser_video_user_agent_v1")) userAgent = null;
        if (items.some(item => item.fallback_urls?.length) && !capabilities.includes("browser_video_alternatives_v1")) {
          // Store extensions can update before the desktop. Older native hosts
          // reject unknown fields, so retain these streams as explicit choices.
          // Negotiate before saving the request: retries must keep its exact body.
          const separate = new Map();
          for (const { fallback_urls = [], ...item } of items) {
            if (!separate.has(item.url)) separate.set(item.url, item);
            for (const [index, url] of fallback_urls.entries()) if (!separate.has(url)) {
              separate.set(url, { ...item, url, size: null,
                label: __xdL.t("HLS · alternate playlist") + " " + (index + 1) });
            }
            if (separate.size > 1000) throw Error(__xdL.t("This page contains too much video data. Try a smaller page."));
          }
          items = [...separate.values()];
          this.trace("desktop_legacy", { site, count: items.length });
        }
      }
      let browserRelay = null, playing = false;
      let offered = null;
      const streamReceipts = capabilities.includes("released_stream_reviews_v1");
      if ((streams || browserContext?.playingFile || browserContext?.offeredFile) && capabilities.includes("released_video_reviews_v1")) {
        await this.relay?.releaseFinished?.(this.native, streams && browserContext?.offeredFile ? 2 : 1, streamReceipts);
      }
      const playerOffer = post && verifiedPlayerFile(browserContext?.offeredFile);
      const directOffer = playerOffer && capabilities.includes("tiktok_feed_offer_v1");
      if (playerOffer && !directOffer && IDMCore.tiktokFeed(new URL(scan.url)))
        throw Error(__xdL.t("The desktop app did not confirm the video preview. Update Download Engine or retry."));
      if (browserContext?.offeredFile && browserContext.documentId && this.relay && capabilities.includes("tab_download_v1")) {
        const { url, filename } = browserContext.offeredFile;
        if (typeof filename === "string" && filename.length <= 200 && filename.toLowerCase().endsWith(".mp4") &&
            (!post || filename === "TikTok " + IDMCore.tiktokPost(new URL(post)).id + ".mp4")) {
          try {
            const session = await this.relay.open(browserContext.tabId, browserContext.documentId, scan.url, [{url,kind:"file"}], url, true, post || null);
            if (session) offered = { url, filename, session, ...(post ? {post} : {}),
              ...(post && browserContext.offeredFile.confirmInTab ? {confirm_in_tab:true} : {}) };
          } catch (error) {
            if (error?.relayFull) throw error;
            this.trace("relay_unavailable", { site, reason:"unavailable" });
          }
        }
      }
      if (directOffer && !offered) throw Error(__xdL.t("Open the Download Engine extension and try again."));
      if (!offered && post && browserContext.playingFile && this.relay && capabilities.includes("tiktok_playing_file_v1")) {
        const file = browserContext.playingFile;
        const id = IDMCore.tiktokPost(new URL(post)).id;
        const matched = [{ url:file.url, filename:"TikTok " + id + ".mp4", label:"", kind:"file", size:file.size }];
        try {
          browserRelay = await this.relay.open(browserContext.tabId, browserContext.documentId, scan.url, matched, file.url);
        } catch (error) {
          if (error?.relayFull) throw error;
          this.trace("relay_unavailable", { site, reason:"unavailable" });
        }
        if (browserRelay) {
          items = matched;
          streams = false;
          userAgent = null;
          playing = true;
        }
      }
      // Older hosts can read a direct permalink, but a scrolled modal's
      // address can still name the previous post.
      if (post && !offered && !playing && !items.length && !capabilities.includes("tiktok_post_fallback_v1") &&
          IDMCore.tiktokPost(new URL(scan.url))?.url !== post)
        throw Error(__xdL.t("The desktop app did not confirm the video preview. Update Download Engine or retry."));
      if (userAgent && !await this.browserIdentityAllowed()) userAgent = null;
      if (this.relay && streams) {
        const reason = !browserContext ? "no_context" : !capabilities.includes("browser_video_relay_v1") ? "legacy_desktop" : null;
        if (reason) this.trace("relay_unavailable", { site, reason });
        else browserRelay = await this.relay.open(browserContext.tabId, browserContext.documentId, scan.url, items);
      }
      const active = this.activeScan;
      if (active?.documentCheck) await active.documentCheck;
      if (active?.controller.signal.aborted) throw Error(__xdL.t("The page changed. Click its video button again."));
      const request = {
        action: "review_browser_video", request_id: "video:" + this.uuid(),
        review: { page_url: scan.url, page_title: scan.title, truncated: playing ? false : scan.truncated,
          items, ...(playing ? { tiktok_playing_post:post, single_connection:true } :
            post && !directOffer && capabilities.includes("tiktok_post_fallback_v1") ? { tiktok_post_fallback: post } : {}),
          ...(userAgent ? { user_agent: userAgent } : {}), ...(browserRelay ? { browser_relay: browserRelay } : {}),
          ...(offered ? {offered_file:offered} : {}) }
      };
      if (new TextEncoder().encode(JSON.stringify(request)).length > 900000) throw Error(__xdL.t("This page contains too much video data. Try a smaller page."));
      // Save before sending: a lost reply must reuse the same desktop receipt.
      await this.api.storage.session.set({[VIDEO_PENDING]:request});
      if (offered) this.relay.bindReview?.(offered.session, request.request_id);
      // Legacy desktops finish the handoff before preview. Only newer ones
      // track a stream until cancellation, completion or removal of its job.
      if (browserRelay) this.relay.bindReview?.(browserRelay, playing || streamReceipts ? request.request_id : null);
      return this.sendVideoReview(request, browserContext?.tabId);
    }
    async sendVideoReview(request, tab) {
      if (this.inflight.has(VIDEO_PENDING)) throw Error(__xdL.t("A video review is already opening in Download Engine."));
      this.inflight.add(VIDEO_PENDING);
      const review = request.review;
      const traceFields = { site: IDMCore.diagnosticSite(review?.page_url), count: review?.items?.length || (review?.offered_file ? 1 : 0) };
      if (review?.tiktok_playing_post || review?.tiktok_post_fallback || review?.offered_file?.post) {
        traceFields.tab = tab;
        traceFields.tiktok = review.tiktok_playing_post ? "playing_file_ready" : review.tiktok_post_fallback ? "post_lookup" : "player_export";
      }
      try {
        // Recovery must keep its exact idempotent payload, but cannot resend
        // browser information after consent was revoked. Leave it pending.
        if (review?.user_agent && !await this.browserIdentityAllowed()) throw Error(__xdL.t("Permission revoked"));
        this.trace("handoff", { ...traceFields, browser_agent: !!review?.user_agent, browser_relay: !!(review?.browser_relay || review?.offered_file), tab_offer:!!review?.offered_file });
        const reply = await this.native(request);
        if (reply.preview_id !== request.request_id) throw Error(__xdL.t("The desktop app did not confirm the video review. Update Download Engine, then use Recover handoffs."));
        await this.api.storage.session.remove(VIDEO_PENDING);
        this.trace("acknowledged", traceFields);
        return {ok:true,message:reply.message || __xdL.t("Review the video in Download Engine. Nothing has been downloaded.")};
      } catch (error) {
        this.trace("handoff_failed", traceFields);
        if (error.definitive) await this.api.storage.session.remove(VIDEO_PENDING);
        throw error;
      } finally { this.inflight.delete(VIDEO_PENDING); }
    }
    async get(id) {
      const record = await this.read(id);
      let options = null, optionsError = null;
      if (!record.receipt && !record.pending) {
        try { options = (await this.native({ action: "batch_options" })).batch_options; }
        catch (error) { optionsError = error.message + " Open Browser integration in Download Engine or update the desktop app, then reload destinations."; }
      }
      return { ok: true, scan: record.scan, pending: record.pending?.selection || null, receipt: record.receipt, options, optionsError };
    }
    async previewHls(id, index) {
      if (this.inflight.has(id)) throw Error(__xdL.t("A request from this picker is already being sent."));
      this.inflight.add(id);
      try {
        const record = await this.read(id);
        if (record.pending) throw Error(__xdL.t("Resolve the pending batch before previewing a video."));
        if (!Number.isInteger(index) || index < 0 || !(record.scan.links[index]?.hls || record.scan.links[index]?.dash)) throw Error(__xdL.t("Choose a listed HLS or DASH video."));
        record.hlsRequests ||= {};
        record.hlsRequests[index] ||= { action: record.scan.links[index].dash ? "preview_video" : "preview_hls", request_id: "hls:" + this.uuid(), url: record.scan.links[index].url, source_page: new URL(record.scan.url).origin };
        await this.save(id,record);
        const reply = await this.native(record.hlsRequests[index]);
        delete record.hlsRequests[index];
        await this.save(id,record);
        return reply;
      } finally { await this.finishPicker(id); }
    }
    async submit(id, input) {
      if (this.inflight.has(id)) throw Error(__xdL.t("This batch is already being sent."));
      this.inflight.add(id);
      try {
        const record = await this.read(id);
        if (record.receipt) return { ok: true, ...record.receipt };
        if (record.pending) {
          if (input.retry !== true) throw Error(__xdL.t("Retry the pending batch before changing its selection."));
        } else {
          if (input.retry) throw Error(__xdL.t("There is no pending batch to retry."));
          const chosen = selection(record.scan, input.indices, input.queue_id, input.destination);
          const links = chosen.indices.map(index => ({ url: record.scan.links[index].url, filename: record.scan.links[index].filename }));
          const request = { action: "add_batch", request_id: "batch:" + this.uuid(), links, source_page: new URL(record.scan.url).origin, queue_id: chosen.queue_id, destination: chosen.destination };
          if (new TextEncoder().encode(JSON.stringify(request)).length > 900000) throw Error(__xdL.t("Select fewer links for this batch."));
          record.pending = { request, selection: chosen };
          // Persist before sending: a popup/tab close or worker restart must not
          // generate a new identifier for a request that might already commit.
          await this.save(id, record);
        }
        try {
          const reply = await this.native(record.pending.request);
          record.receipt = { count: reply.job_ids.length, message: reply.message };
          record.pending = null;
          await this.save(id, record);
          return { ok: true, ...record.receipt };
        } catch (error) {
          if (error.definitive) { record.pending = null; await this.save(id, record); }
          throw error;
        }
      } finally { await this.finishPicker(id); }
    }
    async closed(tabId) {
      const records = await this.api.storage.session.get(null);
      for (const [key, record] of Object.entries(records)) {
        if (key.startsWith(PREFIX) && record.picker === tabId) await this.discardAbandoned(key.slice(PREFIX.length), record, true);
      }
    }
    async recover() {
      const records = await this.api.storage.session.get(null);
      let count = 0;
      let firstError;
      // A video can be waiting on native confirmation or revoked consent while
      // unrelated file batches are ready to reopen.
      const video = records[VIDEO_PENDING];
      const videoRecovery = video && this.sendVideoReview(video).catch(error => { firstError ??= error; });
      for (const [key, record] of Object.entries(records)) {
        if (!key.startsWith(PREFIX) || !record.pending) continue;
        const id = key.slice(PREFIX.length);
        if (this.inflight.has(id)) continue;
        this.inflight.add(id);
        try {
          const latest = await this.read(id);
          if (!latest.pending) continue;
          const tab = await this.pickerTab(id, latest);
          if (tab) await this.api.tabs.update(tab.id, { active: true });
          else await this.open(id, latest);
          count++;
        } catch (error) { firstError ??= error; }
        finally { this.inflight.delete(id); }
      }
      if (await videoRecovery) count++;
      if (firstError) throw firstError;
      return count;
    }
  }
  root.IDMPageLinks = { collect, normalizeScan, category, linkCategory, visibleLinks, selection, Manager };
})(globalThis);
