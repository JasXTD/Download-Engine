/* Recoverable browser handoff. All browser effects are injected for contract tests. */
(function (root) {
  "use strict";
  const __xdL = globalThis.IDMI18n;
  const PREFIX = "capture.";
  const safeDanger = value => value === undefined || value === "safe";
  const activeCandidate = item => item?.state === "in_progress" && !item.paused &&
    !item.incognito && !item.byExtensionId && safeDanger(item.danger);
  // Firefox reports a resumable pause as interrupted. Chromium may retain its
  // paused flag after cancellation, when canResume is false and the copy is done.
  const pausedDownload = item => item?.paused === true &&
    (item.state === "in_progress" || (item.state === "interrupted" && item.canResume === true));
  const mimeType = item => (item.mime || "").split(";")[0].trim().toLowerCase();
  const validMime = mime => mime.includes("/") && mime.length <= 200 &&
    !["text/html", "application/xhtml+xml"].includes(mime);
  function candidate(item) {
    if (!activeCandidate(item) ||
        !Number.isSafeInteger(item.totalBytes) || item.totalBytes <= 0) return null;
    const mime = mimeType(item);
    if (!validMime(mime) || /mpegurl|dash\+xml/.test(mime)) return null;
    try {
      if (/\.(m3u8|mpd)$/i.test(new URL(item.finalUrl || item.url).pathname)) return null;
      let source_page; try {if(item.referrer)source_page=IDMCore.normalizeUrl(item.referrer);}catch{}
      return {
        url: IDMCore.normalizeUrl(item.finalUrl || item.url),
        filename: (item.filename || "").split(/[\\/]/).pop() || undefined,
        size: item.totalBytes, mime, ...(source_page?{source_page}:{})
      };
    } catch { return null; }
  }
  // Capture rules choose which downloads automatic capture may take over.
  // Downloads outside them are never paused, journaled or reported.
  const RULES_KEY = "captureFilters";
  const DEFAULT_TYPES = Object.freeze(("3gp 7z aac ace aif aiff apk arj asf avi bin bz2 cab deb dmg exe flac flv gz img " +
    "iso lzh m4a m4v mkv mov mp3 mp4 mpa mpeg mpg msi msix msu ogg ogv opus pdf pkg qt r0* r1* ra rar rm rmvb rpm " +
    "sit sitx tar tgz torrent wav webm wma wmv xz z zip zst").split(" "));
  const LIMITS = Object.freeze({ types: 200, sites: 100, input: 32768, minSizeKB: 1024 ** 3 });
  const rulesOf = (types, minSizeKB = 0, sites = [], captureRiskyFiles = false) => Object.freeze({
    version: 1, types: Object.freeze(types), minSizeKB, sites: Object.freeze(sites),
    ...(captureRiskyFiles === true ? { captureRiskyFiles: true } : {})
  });
  const DEFAULT_RULES = rulesOf(DEFAULT_TYPES);
  // Before capture rules existed, automatic capture took every file type.
  const LEGACY_RULES = rulesOf(["*"]);
  const tokens = value => String(value).split(/[\s,;]+/).filter(Boolean);
  function normalizeType(token) {
    if (typeof token !== "string") return null;
    const value = token.trim().toLowerCase().replace(/^\*?\./, "").replace(/\*+/g, "*");
    return /^[a-z0-9*]{1,16}$/.test(value) ? value : null;
  }
  function normalizeSite(token) {
    if (typeof token !== "string") return null;
    let value = token.trim().toLowerCase();
    if (!value || value.length > 2048) return null;
    try {
      // Accept pasted addresses but keep only the host. Chromium escapes * in hosts.
      value = new URL(/^[a-z][a-z0-9+.-]*:\/\//.test(value) ? value : "http://" + value).hostname
        .replace(/%2a/gi, "*").replace(/\*+/g, "*").replace(/\.$/, "");
    } catch { return null; }
    return value.length <= 253 && /[a-z0-9]/.test(value) &&
      /^(?:\[[0-9a-f:.]+\]|[a-z0-9*_-]+(?:\.[a-z0-9*_-]+)*)$/.test(value) ? value : null;
  }
  function unique(values, normalize) {
    const valid = new Set(), invalid = [];
    for (const value of values) {
      const normalized = normalize(value);
      if (normalized) valid.add(normalized); else invalid.push(String(value).slice(0, 40));
    }
    return { valid: [...valid], invalid };
  }
  // Stored rules were validated when saved; damaged fields fall back individually.
  function normalizeRules(saved, legacy = false) {
    if (saved === undefined) return legacy ? LEGACY_RULES : DEFAULT_RULES;
    if (!saved || typeof saved !== "object") return DEFAULT_RULES;
    const types = Array.isArray(saved.types) ? unique(saved.types, normalizeType).valid.slice(0, LIMITS.types) : [];
    const sites = Array.isArray(saved.sites) ? unique(saved.sites, normalizeSite).valid.slice(0, LIMITS.sites) : [];
    const minSizeKB = Number.isSafeInteger(saved.minSizeKB) && saved.minSizeKB >= 0 && saved.minSizeKB <= LIMITS.minSizeKB ? saved.minSizeKB : 0;
    return rulesOf(types.length ? types : DEFAULT_TYPES, minSizeKB, sites, saved.captureRiskyFiles);
  }
  // Parses popup input. Nothing is saved unless every entry is valid.
  function parseRules(input) {
    const fields = ["types", "minSize", "unit", "sites"];
    if (!input || typeof input !== "object" || fields.some(name => typeof input[name] !== "string" || input[name].length > LIMITS.input) ||
        !["KB", "MB"].includes(input.unit)) return { error: __xdL.t("Invalid capture rules.") };
    const types = unique(tokens(input.types), normalizeType);
    if (types.invalid.length) return { error: __xdL.f("Check these file types: {0}", types.invalid.slice(0, 5).join(", ")) };
    if (!types.valid.length) return { error: __xdL.t("Add at least one file type, or enter * to capture every type.") };
    if (types.valid.length > LIMITS.types) return { error: __xdL.f("Use up to {0} file types.", LIMITS.types) };
    const size = input.minSize.trim() === "" ? 0 : Number(input.minSize.trim());
    const minSizeKB = Math.round(size * (input.unit === "MB" ? 1024 : 1));
    if (!Number.isFinite(size) || size < 0 || minSizeKB > LIMITS.minSizeKB) return { error: __xdL.t("Enter a minimum size between 0 and 1 TB.") };
    const sites = unique(tokens(input.sites), normalizeSite);
    if (sites.invalid.length) return { error: __xdL.f("Check these sites: {0}", sites.invalid.slice(0, 5).join(", ")) };
    if (sites.valid.length > LIMITS.sites) return { error: __xdL.f("Use up to {0} sites.", LIMITS.sites) };
    return { rules: rulesOf(types.valid, minSizeKB, sites.valid, input.captureRiskyFiles) };
  }
  const wildcard = pattern => new RegExp("^" + pattern.split("*").map(part => part.replace(/[.^$+?()[\]{}|\\-]/g, "\\$&")).join(".*") + "$");
  function extension(item) {
    let name = (item.filename || "").split(/[\\/]/).pop();
    // Chromium may report the chosen filename after the download starts.
    if (!name) try { name = decodeURIComponent(new URL(item.finalUrl || item.url).pathname.split("/").pop()); } catch { return ""; }
    const dot = name.lastIndexOf(".");
    return dot >= 0 ? name.slice(dot + 1).toLowerCase() : "";
  }
  const hostOf = url => { try { return new URL(url).hostname; } catch { return ""; } };
  const browserTypes = new Set(("7z ace apk apks app appimage appinstaller appx appxbundle arj bat bin bz2 cab cmd com command " +
    "cpl crx deb desktop dll dmg exe gz hta img iso jar js jse lnk lzh msi msix msixbundle msp msu pif pkg ps1 " +
    "rar reg rpm scr sh sit sitx tar tgz vbe vbs vhd vhdx wsf wsh xpi xz z zip zst").split(" "));
  const browserMimeTypes = new Set(("application/zip application/gzip application/vnd.android.package-archive " +
    "application/vnd.microsoft.portable-executable application/java-archive application/vnd.rar application/zstd " +
    "application/x-zip-compressed application/x-7z-compressed application/x-rar-compressed application/x-msdownload " +
    "application/x-msdos-program application/x-msi application/x-executable application/x-iso9660-image " +
    "application/x-apple-diskimage application/x-tar application/x-bzip2 application/x-xz").split(" "));
  function browserHandlesFile(rules, item) {
    if (rules.captureRiskyFiles === true) return false;
    if (!item?.filename || browserMimeTypes.has(mimeType(item))) return true;
    const names = [item.filename];
    for (const url of [item.url, item.finalUrl].filter(Boolean)) {
      try { names.push(decodeURIComponent(new URL(url).pathname).split("/").pop()); } catch { return true; }
    }
    return names.some(name => {
      const suffix = /\.([^.\\/]+)$/.exec(name.replace(/[. ]+$/, ""))?.[1]?.toLowerCase();
      return browserTypes.has(suffix) || /^r\d\d$/.test(suffix);
    });
  }
  function matchesRules(rules, item) {
    if (browserHandlesFile(rules, item) || !(item.totalBytes >= rules.minSizeKB * 1024)) return false;
    const type = extension(item);
    if (!rules.types.some(pattern => pattern === "*" || (type && wildcard(pattern).test(type)))) return false;
    const hosts = [item.url, item.finalUrl, item.referrer].map(hostOf).filter(Boolean);
    return !rules.sites.some(site => hosts.some(host => site.includes("*") ? wildcard(site).test(host) : host === site || host.endsWith("." + site)));
  }
  // Capture and fresh-link recovery use different receipts and saved URL fields.
  // Resolve api.downloads at use time because permission can change after startup.
  class DownloadHandoff {
    constructor({ api, enabled, rules, native, report,
      wait = ms => new Promise(resolve => setTimeout(resolve, ms)), now = () => performance.now() },
      prefix, urlField) {
      Object.assign(this, { api, enabled, rules, native, report, wait, prefix, urlField });
      // Firefox implements pause by cancelling the request. Its restart can
      // fail for a one-time URL or a form submission, so check first.
      this.checkBeforePause = !!api.runtime?.getManifest?.()?.browser_specific_settings?.gecko;
      this.storage = api.storage.local;
      this.metadataNow = now;
      this.running = new Set();
    }
    async file(id) {
      const [first] = await this.api.downloads.search({ id });
      let item = first;
      const deadline = this.metadataNow() + 10000;
      while (activeCandidate(item)) {
        const file = candidate(item);
        if (file) return { item, file };
        // Firefox can fill totalBytes without emitting a metadata onChanged.
        // Leave the browser running while briefly rechecking missing metadata.
        const mime = mimeType(item);
        if ((mime && (!validMime(mime) || ![undefined, -1, 0].includes(item.totalBytes))) ||
            this.metadataNow() >= deadline) return null;
        try { IDMCore.normalizeUrl(item.finalUrl || item.url); } catch { return null; }
        await this.wait(200);
        if (!await this.enabled()) return null;
        [item] = await this.api.downloads.search({ id });
        if (!item || item.url !== first.url || item.startTime !== first.startTime) return null;
      }
      return null;
    }
    key(id) { return this.prefix + id; }
    async read(id) {
      const key = this.key(id);
      return (await this.storage.get(key))[key];
    }
    async save(record) { await this.storage.set({ [this.key(record.id)]: record }); }
    async item(record) {
      const [item] = await this.api.downloads.search({ id: record.id });
      // Never act on a reused browser ID or an unrelated history entry.
      return item && item.id === record.id && item.url === record[this.urlField] && item.startTime === record.startTime ? item : null;
    }
    async pause(record, file, allowed) {
      const stillEligible = async () => {
        if (!await this.enabled()) return false;
        const rules = await this.rules();
        const item = await this.item(record);
        const current = candidate(item);
        return current && current.url === file.url && current.filename === file.filename &&
          current.size === file.size && current.mime === file.mime &&
          current.source_page === file.source_page && allowed(rules, item, current);
      };
      // A checking journal owns no browser pause. Keep that distinction if
      // the user paused the file while Firefox waited for the desktop.
      if (record.phase === "checking") {
        if (!await stillEligible()) return false;
        await this.save({ ...record, phase: "pausing" });
      }
      if (!await stillEligible()) return false;
      record.phase = "pausing";
      await this.api.downloads.pause(record.id);
      return true;
    }
    // Firefox may keep the promise pending until the whole file arrives.
    // A timeout only tells us when to check the browser, never that it restarted.
    async unpause(record) {
      await Promise.race([this.api.downloads.resume(record.id), this.wait(1000)]);
      const [item] = await this.api.downloads.search({ id: record.id });
      if (item?.id !== record.id || item.url !== record[this.urlField] ||
          !(item.state === "complete" || (item.state === "in_progress" && !item.paused))) {
        // Both callers provide localized recovery instructions and keep the journal.
        throw new Error();
      }
      // Firefox gives a restarted download a new start time.
      record.startTime = item.startTime;
    }
    async note(ok, message) {
      try { await this.report(ok, message); } catch (error) { console.warn(error); }
    }
    async canTakePaused(item) {
      if (!pausedDownload(item) || !safeDanger(item.danger)) return false;
      try { return !browserHandlesFile(await this.rules(), item); }
      catch { return false; } // Release the browser copy if settings cannot be read.
    }
    async recoverAll() {
      const values = await this.storage.get(null);
      for (const key of Object.keys(values)) {
        if (key.startsWith(this.prefix)) await this.recover(values[key].id);
      }
    }
  }
  class Manager extends DownloadHandoff {
    constructor(options) {
      super(options, PREFIX, "browserUrl");
      this.uuid = options.uuid ?? IDMCore.randomUUID;
    }
    async terminal(record, phase) {
      record.phase = phase;
      const item = await this.item(record);
      if (!item || (item.state !== "in_progress" && !pausedDownload(item))) await this.storage.remove(this.key(record.id));
      else await this.save(record); // Suppress recapture of our resumed fallback.
    }
    async resume(record) {
      // After a successful fallback, later pauses belong to the user.
      if (record.browserResumed || record.phase === "checking") return;
      const item = await this.item(record);
      if (pausedDownload(item)) await this.unpause(record);
      record.browserResumed = true;
    }
    async committed(record) {
      // An acknowledgement is durable even if saving the local journal fails.
      record.phase = "committed";
      await this.save(record).catch(console.warn);
      const item = await this.item(record);
      if (await this.canTakePaused(item)) {
        try {
          await this.api.downloads.cancel(record.id);
          const afterCancel = await this.item(record);
          if (afterCancel?.state === "complete" || afterCancel?.state === "in_progress" || pausedDownload(afterCancel)) {
            throw new Error(__xdL.t("The browser copy finished or continued during cancellation"));
          }
          await this.terminal(record, "captured");
          await this.note(true, __xdL.t("Download sent to Download Engine."));
          return;
        } catch {
          // The queue is committed; a browser API failure cannot undo it.
          await this.resume(record);
        }
      }
      if (pausedDownload(item)) await this.resume(record);
      if (!item || (item.state === "interrupted" && !pausedDownload(item))) {
        await this.terminal(record, "captured");
        await this.note(true, __xdL.t("Download sent to Download Engine."));
        return;
      }
      await this.terminal(record, "browser");
      await this.note(false, __xdL.t("Download Engine has this file in its queue, but the browser copy could not be stopped. Check both download lists."));
    }
    async release(record, reason) {
      // Abort is atomic with commit. A confirmed abort prevents late requests
      // from queueing a file after we have resumed its browser copy.
      let reply;
      try {
        reply = await this.native({ action: "capture_abort", request_id: record.request_id });
      } catch (error) {
        // Only a commit can queue the file. Without one there is nothing to ask the app later.
        if (!["committing", "uncertain"].includes(record.phase)) {
          await this.resume(record);
          await this.terminal(record, "browser");
          await this.note(false, reason || __xdL.t("Download kept in the browser: ") + error.message);
          return;
        }
        const reported = record.phase === "uncertain";
        record.phase = "uncertain";
        await this.save(record).catch(console.warn);
        await this.resume(record);
        await this.save(record);
        if (!reported) await this.note(false, __xdL.t("The app did not confirm the handoff. The browser download was kept; check Download Engine too if a copy appears there."));
        return;
      }
      if (reply.capture_state === "committed" && !["checking", "uncertain"].includes(record.phase)) {
        await this.committed(record);
        return;
      }
      await this.resume(record);
      await this.terminal(record, "browser");
      await this.note(reply.capture_state !== "committed",
        reply.capture_state === "committed"
          ? __xdL.t("The browser download was kept, and Download Engine also received it. Check both download lists.")
          : reason || __xdL.t("Download kept in the browser."));
    }
    async consider(id) {
      if (this.running.has(id)) return;
      this.running.add(id);
      let record;
      let journalSaved = false;
      try {
        if (await this.read(id) || !await this.enabled()) return;
        if (typeof this.rules !== "function") throw new TypeError("Capture rules are required.");
        const ready = await this.file(id);
        if (!ready || !matchesRules(await this.rules(), ready.item)) return;
        const { item, file } = ready;
        // The browser's final URL may be a one-use signed address. Probe and
        // save the original link so Resume can follow a fresh redirect.
        const url = IDMCore.normalizeUrl(item.url);
        record = { id, browserUrl: item.url, startTime: item.startTime,
          request_id: "capture:" + this.uuid(), phase: this.checkBeforePause ? "checking" : "pausing" };
        await this.save(record); // No pause unless recovery state is durable.
        journalSaved = true;
        const request = { action: "capture_prepare", request_id: record.request_id, ...file, url };
        if (this.checkBeforePause) {
          const reply = await this.native({ ...request, require_desktop: true });
          if (reply.capture_state === "committed") {
            await this.release(record);
            return;
          }
        }
        if (!await this.pause(record, file, matchesRules)) {
          if (this.checkBeforePause) await this.release(record);
          else await this.terminal(record, "browser");
          return;
        }
        if (!this.checkBeforePause) {
          record.phase = "preparing";
          await this.save(record);
          if (!await this.canTakePaused(await this.item(record)) || !await this.enabled()) {
            await this.release(record);
            return;
          }
          const reply = await this.native(request);
          if (reply.capture_state === "committed") {
            await this.committed(record);
            return;
          }
        }
        const current = await this.item(record);
        if (!await this.canTakePaused(current) || !await this.enabled()) {
          await this.release(record);
          return;
        }
        record.phase = "committing";
        await this.save(record);
        await this.native({ action: "capture_commit", request_id: record.request_id });
        await this.committed(record);
      } catch (error) {
        if (journalSaved) {
          try { await this.release(record, __xdL.t("Download kept in the browser: ") + error.message); }
          catch (recoveryError) {
            await this.note(false, __xdL.t("Could not resume the browser download. Use Resume in the browser Downloads list. ") + recoveryError.message);
          }
        } else {
          await this.note(false, __xdL.t("Automatic capture could not start: ") + error.message);
        }
      } finally { this.running.delete(id); }
    }
    async recover(id) {
      if (this.running.has(id)) return;
      this.running.add(id);
      try {
        const record = await this.read(id);
        if (!record) return;
        if (["browser", "captured"].includes(record.phase)) {
          await this.terminal(record, record.phase);
        } else {
          await this.release(record, __xdL.t("Interrupted handoff recovered; download kept in the browser."));
        }
      } catch (error) {
        await this.note(false, __xdL.t("A handoff needs attention. Use Resume in the browser Downloads list if it is paused. ") + error.message);
      } finally { this.running.delete(id); }
    }
  }
  root.IDMCapture = { DownloadHandoff, Manager, candidate, pausedDownload, browserHandlesFile,
    rules: Object.freeze({ KEY: RULES_KEY, DEFAULT_TYPES, DEFAULTS: DEFAULT_RULES,
      LEGACY: LEGACY_RULES, normalize: normalizeRules, parse: parseRules, matches: matchesRules }) };
})(globalThis);

