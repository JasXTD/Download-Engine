"use strict";
// The shared key is never sent to a listener. A different program that takes the
// port after Download Engine exits cannot read a request or forge its receipt.
globalThis.IDMStoreBrowser = (() => {
  const utf8 = new TextEncoder(), text = new TextDecoder();
  const uuid = /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/;
  const max = 1024 * 1024 + 128;
  function box(api) { const u = new URL(api.runtime.getURL("/")); return u.protocol + "//" + u.host; }
  function decode(key) {
    if (!/^[A-Za-z0-9_-]{43}$/.test(key)) throw Error("Invalid pairing key.");
    const bytes = Uint8Array.from(atob(key.replace(/-/g, "+").replace(/_/g, "/") + "="), c => c.charCodeAt(0));
    return crypto.subtle.importKey("raw", bytes, "AES-GCM", false, ["encrypt", "decrypt"]).finally(() => bytes.fill(0));
  }
  async function record(operation, cfg) {
    const db = await new Promise((yes, no) => {
      const r = indexedDB.open("de-store-pairing", 1);
      r.onupgradeneeded = () => r.result.createObjectStore("keys");
      r.onerror = () => no(Error("Browser pairing storage is unavailable."));
      r.onsuccess = () => yes(r.result);
    });
    try {
      return await new Promise((yes, no) => {
        const tx = db.transaction("keys", operation === "get" ? "readonly" : "readwrite"), store = tx.objectStore("keys");
        const req = operation === "get" ? store.get("active") : operation === "put" ? store.put(cfg, "active") : store.delete("active");
        tx.oncomplete = () => yes(req.result);
        tx.onabort = tx.onerror = () => no(Error("Could not access the browser pairing."));
      });
    } finally { db.close(); }
  }
  async function active(api) {
    if (!(await api.storage.local.get("storePaired")).storePaired) return null;
    const cfg = await record("get");
    if (!cfg) throw Error("Reconnect the Microsoft Store app from Manage connection.");
    return cfg;
  }
  async function limited(response, size) {
    if (!response.ok || !response.body) throw Error("The Store connection was refused. Open Download Engine or reconnect the browser.");
    const read = response.body.getReader(), blocks = [];
    let count = 0;
    try {
      while (true) {
        const part = await read.read(); if (part.done) break;
        count += part.value.length;
        if (count > size) { await read.cancel(); throw Error("Invalid Store connection response."); }
        blocks.push(part.value);
      }
    } finally { read.releaseLock(); }
    const data = new Uint8Array(count);
    let pos = 0;
    for (const block of blocks) { data.set(block, pos); pos += block.length; }
    return data;
  }
  async function call(api, cfg, data, signal) {
    const base = "http://127.0.0.1:" + cfg.port + "/de/v1/";
    const headers = { "X-DE-Extension": box(api), "X-DE-Client": cfg.id };
    const controller = new AbortController(), abort = () => controller.abort();
    if (signal?.aborted) abort(); else signal?.addEventListener("abort", abort, { once:true });
    const timeout = setTimeout(abort, 15000);
    const init = { method:"POST", credentials:"omit", redirect:"error", cache:"no-store", referrerPolicy:"no-referrer", signal:controller.signal };
    try {
      const ticket = text.decode(await limited(await fetch(base+"challenge", {...init, headers}), 36));
      if (!uuid.test(ticket)) throw Error("Invalid Store connection challenge.");
      const iv = crypto.getRandomValues(new Uint8Array(12)), plain=utf8.encode(JSON.stringify(data));
      if (plain.length > max - 28) throw Error("Browser request is too large.");
      const ciphertext = await crypto.subtle.encrypt({name:"AES-GCM",iv,additionalData:utf8.encode("DE1/request/"+ticket)},cfg.key,plain);
      const body = new Uint8Array(12+ciphertext.byteLength); body.set(iv); body.set(new Uint8Array(ciphertext),12);
      const reply = await limited(await fetch(base+"message", {...init,headers:{...headers,"X-DE-Ticket":ticket,"Content-Type":"application/octet-stream"},body}),max);
      if (reply.length < 28) throw Error("Invalid Store connection reply.");
      const raw = await crypto.subtle.decrypt({name:"AES-GCM",iv:reply.subarray(0,12),additionalData:utf8.encode("DE1/reply/"+ticket)},cfg.key,reply.subarray(12));
      const result = JSON.parse(text.decode(raw));
      if (result.ok !== true) throw Error("Download Engine did not accept the browser request.");
      return result.value;
    } finally {clearTimeout(timeout); signal?.removeEventListener("abort",abort);}
  }
  async function pair(api, value) {
    const [version,p,id,secret,...extra] = String(value).trim().split(".");
    const port = Number(p);
    if (version !== "DE1" || extra.length || !uuid.test(id) || !/^[1-9][0-9]{0,4}$/.test(p) || port > 65535) throw Error("Paste the pairing code from Download Engine.");
    const peer = await call(api, {port,id,key:await decode(secret)}, {op:"pair"});
    if (!uuid.test(peer?.id)) throw Error("Invalid Store pairing response.");
    await record("put",{port,id:peer.id,key:await decode(peer.key)});
    await api.storage.local.set({storePaired:true});
  }
  async function forget(api) { await record("delete"); await api.storage.local.remove("storePaired"); }
  function event() { const listeners=[]; return {addListener(fn){listeners.push(fn);},emit(v){for(const fn of listeners)fn(v);}}; }
  function videoPort(api,cfg) {
    const onMessage=event(), onDisconnect=event(), aborter=new AbortController();
    let id=null, closed=false, opened=false, chain=Promise.resolve();
    const close = () => {
      if (closed) return;
      closed=true; aborter.abort();
      if(id) void call(api,cfg,{op:"close",port:id}).catch(()=>{});
      onDisconnect.emit();
    };
    async function poll() {
      while(!closed) {
        const value=await call(api,cfg,{op:"next",port:id},aborter.signal);
        if (value && !closed) onMessage.emit(value);
      }
    }
    async function post(message) {
      if(closed) return;
      if (!opened) {
        opened=true;
        if(message?.action!=="open_browser_video_relay") throw Error("Expected a video review.");
        const reply=await call(api,cfg,{op:"open",page:message.page,origins:message.origins},aborter.signal);
        if(!uuid.test(reply?.port)) throw Error("Invalid browser video port.");
        id=reply.port;
        if(closed){void call(api,cfg,{op:"close",port:id}).catch(()=>{});return;}
        onMessage.emit({ok:true,browser_relay:reply.session}); void poll().catch(close);
      } else { await call(api,cfg,{op:"send",port:id,message},aborter.signal); }
    }
    return {onMessage,onDisconnect,disconnect:close,postMessage(message){chain=chain.then(()=>post(message)).catch(close);}};
  }
  // Only run from the validated top-frame button click. Retrying a ping is safe:
  // the actual review is submitted once after the desktop is ready.
  async function beforeVideoReview(api, waking) {
    const cfg = await active(api);
    if (!cfg) return null;
    const end = Date.now() + (waking ? 12000 : 0);
    for (;;) {
      try {
        const reply = await call(api, cfg, {op:"request", message:{action:"ping"}});
        if (!reply?.ok) throw Error("Reconnect Download Engine in Manage connection.");
        return null;
      } catch (error) {
        if (error.name !== "TypeError" && error.name !== "AbortError") throw error;
        if (Date.now() >= end) return {ok:false, openStore:true, message:"Open Download Engine to review this video."};
        await new Promise(resolve => setTimeout(resolve, 500));
      }
    }
  }
  return {active,pair,forget,call,videoPort,beforeVideoReview};
})();
