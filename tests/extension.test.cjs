const { test } = require("node:test");
const assert = require("node:assert/strict");
require("../extension/i18n.js");
require("../extension/core.js");
const { normalizeUrl, makeRequest, handoff } = globalThis.IDMCore;
for (const namespace of ["browser", "chrome"]) {
  async function popup() {
    const fs = require("node:fs"), vm = require("node:vm");
    const read = name => fs.readFileSync(require.resolve("../extension/" + name), "utf8");
    const elements = new Map();
    let focused;
    for (const [, id] of read("popup.html").matchAll(/\bid="([^"]+)"/g)) {
      elements.set(id, { dataset: {}, focus() { focused = id; },
        setAttribute(name, value) { this[name] = value; },
        addEventListener(event, listener) { this[event] = listener; } });
    }
    const get = id => elements.get(id);
    const button = {};
    get("store-pair").querySelector = () => button;
    get("connection-settings").querySelector = () => ({ focus() { focused = "summary"; } });
    get("store-browser").hidden = true;
    const entered = [], forgotten = [];
    let paired = false;
    const api = {
      storage: { local: { get: async () => ({ storePaired: paired }) } }, permissions: {},
      tabs: { query: () => new Promise(() => {}) },
      windows: { getCurrent: () => new Promise(() => {}) },
      runtime: { sendMessage: ({ action }) => action === "browser_connection_status" ? Promise.resolve({ ok: true }) : new Promise(() => {}) }
    };
    vm.runInNewContext(read("popup.js"), {
      [namespace]: api, document: { getElementById: get }, console,
      IDMI18n,
      IDMStoreBrowser: {
        async pair(runtime, code) { entered.push([runtime, code]); paired = true; },
        async forget(runtime) { forgotten.push(runtime); paired = false; }
      }
    });
    await new Promise(setImmediate);
    return { api, get, button, entered, forgotten, get focused() { return focused; } };
  }
  test(namespace + ": the Store popup submits and forgets a pairing", async () => {
    const fixture = await popup();
    const { api, get, button, entered, forgotten } = fixture;
    get("connection-settings").open = true;
    get("store-choose").click();
    assert.equal(fixture.focused, "store-code");
    assert.equal(get("store-browser").hidden, false);
    get("store-code").value = "fixture-code";
    await get("store-pair").submit({ preventDefault() {} });
    await new Promise(setImmediate);
    assert.deepEqual(entered, [[api, "fixture-code"]]);
    assert.equal(get("store-code").value, "");
    assert.equal(get("store-browser").hidden, true);
    assert.equal(get("browser-connection").dataset.route, "store");
    assert.equal(fixture.focused, "summary");
    assert.equal(get("store-forget").hidden, false);
    assert.equal(button.disabled, false);
    await get("store-forget").click();
    await new Promise(setImmediate);
    assert.deepEqual(forgotten, [api]);
    assert.equal(get("store-forget").hidden, true);
    assert.equal(get("browser-connection").dataset.route, "desktop");
  });
  test(namespace + ": popup diagnostics interleave settings and media by time, keeping ties stable", async () => {
    const { api, get } = await popup();
    const entries = [{ time: 10, setting: "capture", ok: true, message: "first" },
      { time: 30, setting: "media", ok: false, message: "third" }];
    const trace = [{ time: 20, message: "second" }, { time: 30, message: "fourth" }];
    api.runtime.sendMessage = async () => ({ ok: true, entries, trace });
    get("refresh-log").click();
    await new Promise(setImmediate);
    const log = get("diagnostic-log").value;
    assert.deepEqual(log.match(/first|second|third|fourth/g), ["first", "second", "third", "fourth"]);
  });
}
test('Windows and Unix packaging include discovery and relay modules before the Firefox background',()=>{
  const fs=require('node:fs'),path=require('node:path');
  const manifest=require('../extension/manifest.firefox.json');
  for(const module of ['dailymotion.js','media-diagnostics.js','browser-video-relay.js','store-connection.js']){
    assert(manifest.background.scripts.indexOf(module)>=0);
    assert(manifest.background.scripts.indexOf(module)<manifest.background.scripts.indexOf('background.js'));
    for(const script of ['Package.ps1','Package-Unix.sh'])assert(fs.readFileSync(path.join(__dirname,'../scripts',script),'utf8').includes(module));
  }
});
test("Windows installer includes every background script in each browser payload", () => {
  const fs = require("node:fs"), path = require("node:path");
  const root = path.join(__dirname, "..");
  const installer = fs.readFileSync(path.join(root, "installer/DownloadEngine.iss"), "utf8");
  const background = fs.readFileSync(path.join(root, "extension/background.js"), "utf8");
  const imports = JSON.parse("[" + /importScripts\(([^)]+)\)/.exec(background)[1] + "]");
  for (const browser of ["chrome", "edge", "brave", "firefox"]) {
    const variant = browser === "firefox" ? "firefox" : "chromium";
    const manifest = require("../extension/manifest." + variant + ".json");
    const scripts = manifest.background.scripts || [manifest.background.service_worker, ...imports];
    const entries = new Set();
    for (const line of installer.split(/\r?\n/)) {
      const entry = /^Source: "\{#SourceRoot\}\\extension\\([^"\\]+\.js)"; DestDir: "\{app\}\\extensions\\([^"]+)";/.exec(line);
      if (entry?.[2] === browser) entries.add(entry[1]);
    }
    for (const script of scripts) assert(entries.has(script), `${browser} installer payload is missing ${script}`);
  }
});

test("v2 and hybrid magnets keep full identities and require review", () => {
  const v1="urn:btih:"+"ab".repeat(20),v2="urn:btmh:1220"+"cd".repeat(32);
  for(const topic of [v2,v1+"&xt="+v2,v2.toUpperCase(),"urn:btih:c12fe1c06bba254a9dc9f519b335aa7c1367a88a&xt=URN:BTIH:YEX6DQDLXISUVHOJ6UM3GNNKPQJWPKEK"]) {
    const url="magnet:?xt="+topic;
    assert.equal(makeRequest(url,"review").url,url);
    assert.equal(makeRequest(url,"review").action,"review_torrent");
  }
  for(const topic of ["urn:btmh:1220"+"cd".repeat(31),"urn:btmh:1120"+"cd".repeat(32),v2+"&xt=urn:btmh:1220"+"ef".repeat(32)]) {
    assert.throws(()=>makeRequest("magnet:?xt="+topic,"review"));
  }
});
test("magnet handoff requests review and requires its own acknowledgement", async () => {
  const url = "magnet:?xt=urn:btih:0123456789012345678901234567890123456789&dn=Sample";
  const request = makeRequest(url, "torrent-review");
  assert.deepEqual(request, { action: "review_torrent", request_id: "torrent-review", url });
  assert.throws(() => makeRequest("magnet:?xt=urn:btih:bad", "review"));
  assert.throws(() => makeRequest(url + "\ncommand", "review"));
  for (const preview_id of [undefined, "other"]) {
    await assert.rejects(handoff(async () => ({ok: true, version: 1, preview_id}), request));
  }
  assert.equal((await handoff(async () => ({ok: true, version: 1, preview_id: request.request_id}), request)).ok, true);
});
test("validates links and removes fragments", () => {
  assert.equal(normalizeUrl(" https://example.com/a.zip#x "), "https://example.com/a.zip");
  for (const url of ["javascript:alert(1)", "file:///C:/x", "data:abc", "blob:https://x/y", "https://user:password@example.com/x", "x"]) assert.throws(() => normalizeUrl(url));
});
test("pasted playlists use the same origin rule, while selected streams retain their page origin", () => {
  const page = "https://media.example.test/watch?private=fixture";
  for (const extension of ["m3u8", "mpd"]) {
    const playlist = "https://media.example.test/stream." + extension;
    const other = "https://files.example.test/stream." + extension;
    assert.equal(makeRequest(playlist, "pasted", page, { pasted: true }).source_page, "https://media.example.test");
    assert.equal(makeRequest(other, "pasted", page, { pasted: true }).source_page, undefined);
    assert.equal(makeRequest(other, "selected", page).source_page, "https://media.example.test");
  }
});
test("page links and stream previews negotiate the page origin without changing the pending request", async () => {
  const page = "https://example.test/page?private=fixture";
  for (const request of [
    makeRequest("https://cdn.example.test/video.m3u8", "a", page),
    makeRequest("https://cdn.example.test/video.mpd", "b", page),
    {action:"add_batch", request_id:"batch:c", links:[{url:"https://cdn.example.test/a.pdf"}],
      queue_id:"main", destination:"automatic", source_page:new URL(page).origin}
  ]) {
    const saved = structuredClone(request);
    for (const modern of [false, true]) {
      const calls = [];
      await handoff(async (_, payload) => {
        calls.push(payload);
        if (payload.action === "ping") {
          const capabilities = ["page_links_batch_v1", "hls_preview_v1", "video_preview_v1"];
          if (modern) capabilities.push("browser_source_page_v1");
          return {ok:true, version:1, capabilities};
        }
        if (!modern && "source_page" in payload) return {ok:false, version:1, message:"Invalid native request"};
        return {ok:true, version:1, job_ids:["one"], preview_id:payload.request_id};
      }, request);
      const expected = structuredClone(saved);
      if (!modern) delete expected.source_page;
      assert.deepEqual(calls, [{action:"ping"}, expected]);
      assert.deepEqual(request, saved);
    }
  }
});

test("a failed capability check or rejected request cannot trigger an unscoped retry", async () => {
  const original = makeRequest("https://example.test/a.m3u8", "a", "https://example.test/page");
  for (const capabilities of [undefined, [], ["browser_source_page_v1"]]) {
    const calls = [];
    await assert.rejects(handoff(async (_, payload) => {
      calls.push(payload);
      if (payload.action === "ping") return {ok:true, version:1, capabilities};
      return {ok:false, version:1, message:"Denied"};
    }, original));
    assert.deepEqual(calls, capabilities?.length ? [{action:"ping"}, original] : [{action:"ping"}]);
  }
});

test("MEGA handoff keeps public-file keys and legacy link fragments", () => {
  const key = "AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8";
  for (const host of ["mega.nz", "www.mega.nz", "mega.co.nz", "mega.io"]) {
    for (const path of [`/file/abcdefgh#${key}`, `/#!abcdefgh!${key}`]) {
      const url = `https://${host}${path}`;
      assert.equal(makeRequest(url, "mega-file").url, url);
      assert.equal(makeRequest(url, "mega-file").action, "add");
    }
  }
  assert.equal(normalizeUrl(`https://mega.nz.attacker.example/file/abcdefgh#${key}`), "https://mega.nz.attacker.example/file/abcdefgh");
  assert.equal(normalizeUrl("https://mega.nz/MEGAsyncSetup64.exe#anchor"), "https://mega.nz/MEGAsyncSetup64.exe");
});
test("handoff requires a durable queue acknowledgement", async () => {
  const request = makeRequest("https://example.com/a", "request-123");
  const reply = await handoff(async (host, body) => {
    assert.equal(host, "com.xetro.downloadengine");
    assert.deepEqual(body, request);
    return { ok: true, version: 1, job_id: "saved", message: "Added" };
  }, request);
  assert.equal(reply.job_id, "saved");
  for (const response of [null, {}, {ok:true,version:1}, {ok:false,version:1,message:"Disk full"}, {ok:true,version:2,job_id:"x"}]) await assert.rejects(handoff(async()=>response,request));
});
test("failed native connection is not acknowledged", async () => {
  await assert.rejects(handoff(async () => { throw new Error("host missing"); }, makeRequest("https://example.com/a", "r")), /host missing/);
});
test("automatic capture and detection have install access; login cookies stay optional", () => {
  for (const browser of ["chromium", "firefox"]) {
    const manifest = require("../extension/manifest." + browser + ".json");
    const origins = ["https://*/*", "http://*/*"];
    const permissions = ["activeTab", "alarms", "contextMenus", "nativeMessaging", "scripting", "storage", "downloads", "webRequest"];
    assert.deepEqual([...manifest.permissions].sort(), [...permissions, ...(browser === "firefox" ? origins : [])].sort());
    assert.deepEqual(manifest.optional_permissions, ["cookies"]);
    if (browser === "chromium") assert.deepEqual(manifest.host_permissions, origins);
  }
});

test("Firefox declares local data transfers and optional login consent for AMO", () => {
  const settings = require("../extension/manifest.firefox.json").browser_specific_settings;
  const gecko = settings.gecko;
  assert.equal(gecko.id, "download-engine@xetro", "Use the Download Engine identity for the first public listing");
  assert(Number.parseInt(gecko.strict_min_version, 10) >= 142,
    "AMO checks data consent against both desktop 140 and Android 142");
  assert.equal(settings.gecko_android, undefined,
    "The native Windows companion does not support Firefox for Android");
  assert.deepEqual(gecko.data_collection_permissions, {
    required: ["browsingActivity", "websiteContent"], optional: ["authenticationInfo", "technicalAndInteraction"]
  });
});

test("store and toolbar icons exist at the sizes declared by both manifests", () => {
  const fs = require("node:fs");
  const path = require("node:path");
  for (const variant of ["chromium", "firefox"]) {
    const manifest = require("../extension/manifest." + variant + ".json");
    const action = manifest.action || manifest.browser_action;
    assert(manifest.icons, `${variant}: store icons are required`);
    assert(action.default_icon, `${variant}: toolbar icons are required`);
    for (const size of [16, 32, 48, 128]) {
      const file = manifest.icons[size];
      assert.equal(typeof file, "string", `${variant}: missing ${size}px icon`);
      const png = fs.readFileSync(path.join(__dirname, "../extension", file));
      assert.equal(png.subarray(0, 8).toString("hex"), "89504e470d0a1a0a");
      assert.equal(png.readUInt32BE(16), size);
      assert.equal(png.readUInt32BE(20), size);
    }
    for (const size of [16, 32]) assert.equal(action.default_icon[size], manifest.icons[size]);
  }
});

test("extension and native registration use the same branded identities", () => {
  const fs = require("node:fs");
  const native = fs.readFileSync(require.resolve("../src/browser_setup.rs"), "utf8");
  const host = /pub const HOST_NAME: &str = "([^"]+)"/.exec(native)?.[1];
  const firefoxId = /pub const FIREFOX_ID: &str = "([^"]+)"/.exec(native)?.[1];
  assert.equal(globalThis.IDMCore.HOST, "com.xetro.downloadengine");
  assert.equal(host, globalThis.IDMCore.HOST);
  assert.equal(firefoxId, require("../extension/manifest.firefox.json").browser_specific_settings.gecko.id);
});



test("extension pages permit local scripts and only loopback pairing and Dailymotion metadata/CDN connections", () => {
  for (const variant of ["chromium", "firefox"]) {
    const manifest = require("../extension/manifest." + variant + ".json");
    const policy = variant === "chromium" ? manifest.content_security_policy.extension_pages : manifest.content_security_policy;
    for (const directive of ["default-src 'none'", "script-src 'self'", "object-src 'none'",
      "base-uri 'none'", "form-action 'none'"]) assert(policy.includes(directive));
    assert.equal(policy.split(';').map(part=>part.trim()).find(part=>part.startsWith('connect-src ')),
      'connect-src http://127.0.0.1:* https://www.dailymotion.com https://*.dailymotion.com https://dmcdn.net https://*.dmcdn.net');
    assert(!policy.includes("unsafe-inline") && !policy.includes("unsafe-eval"));
    assert.equal(manifest.externally_connectable, undefined);
    assert.equal(manifest.web_accessible_resources, undefined);
    assert.deepEqual(manifest.content_scripts, [{matches: ["https://*/*", "http://*/*"], js: ["torrent-links.js"], run_at: "document_start"}]);
  }
});
