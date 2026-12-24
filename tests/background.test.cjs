const { test } = require("node:test");
const assert = require("node:assert/strict");
const { randomUUID } = require("node:crypto");
const fs = require("node:fs");
const path = require("node:path");
const vm = require("node:vm");
require("../extension/i18n.js");
require("../extension/core.js");
require("../extension/capture.js");
function event() {
  const listeners = [];
  return { addListener: fn => listeners.push(fn), emit: (...args) => listeners.map(fn => fn(...args)) };
}
async function flush() { for (let i = 0; i < 12; i++) await new Promise(setImmediate); }
test('a loading tab preserves a review only while its original top document and URL still match', async () => {
  const url = 'https://example.test/page';
  for (const situation of ['same document', 'reload', 'different post', 'lookup failed', 'legacy', 'URL change']) {
    const { state, api } = background('chromium', {}, true);
    await flush();
    let checks = 0;
    api.scripting = { executeScript: async ({ func }) => {
      if (func.name === 'collect') return [{ frameId: 0, documentId: situation === 'legacy' ? undefined : 'clicked',
        result: { url, mode: 'videos', links: [{ url: 'https://cdn.example.test/main.m3u8', hls: true }] } }];
      checks++;
      if (situation === 'lookup failed') throw Error('Tab closed');
      return [{ frameId: 0, documentId: situation === 'reload' ? 'replacement' : 'clicked',
        result: situation === 'different post' ? url + '?clip=next' : url }];
    } };
    api.runtime.sendNativeMessage = async (_host, request) => {
      state.native.push(request.action);
      if (request.action === 'ping') {
        api.tabs.onUpdated.emit(7, situation === 'URL change' ? { url: url + '/other' } : { status: 'loading' });
        return { ok: true, version: 1, capabilities: [] };
      }
      return { ok: true, version: 1, preview_id: request.request_id };
    };
    const reply = await state.request({ action: 'scan_videos' });
    assert.equal(reply.ok, situation === 'same document', situation);
    assert.equal(state.native.includes('review_browser_video'), situation === 'same document', situation);
    assert.equal(checks, ['legacy', 'URL change'].includes(situation) ? 0 : 1);
  }
});
test('Chrome with both API namespaces keeps browser identity without Firefox data consent',async()=>{
  const userAgent='Mozilla/5.0 (Offline browser) Chrome/157.0.0.0';
  const {state,api}=background('chromium',{},true,userAgent,true);await flush();
  let technicalChecks=0,loseReply=true;
  api.permissions.contains=async grant=>{
    if(grant.data_collection){technicalChecks++;throw Error('Unexpected property: data_collection');}
    return state.granted;
  };
  api.scripting={executeScript:async()=>[{frameId:0,result:{url:'https://example.test/page',title:'Video',mode:'videos',links:[{url:'https://cdn.example.test/master.m3u8',hls:true}]}}]};
  api.runtime.sendNativeMessage=async(_host,request)=>{
    state.native.push(structuredClone(request));
    if(request.action==='ping')return {ok:true,version:1,capabilities:['browser_video_user_agent_v1']};
    if(loseReply)throw Error('Native reply lost');
    return {ok:true,version:1,preview_id:request.request_id};
  };
  assert.equal((await state.request({action:'scan_videos'})).ok,false);
  const pending=structuredClone(state.session['pending-video-review']);
  assert.equal(pending.review.user_agent,userAgent);
  loseReply=false;
  assert((await state.request({action:'recover_capture'})).ok);
  assert.deepEqual(state.native.at(-1),pending);
  assert.equal(technicalChecks,0,'Chrome must never receive Firefox-only consent arguments');
  const log=await state.request({action:'diagnostics_get'});
  assert(log.trace.some(row=>row.message.includes('browser_agent=true')));
  assert(!JSON.stringify(log).includes(userAgent));
});
for(const variant of ['chromium','firefox']) {
  test(variant+': TikTok button submits the normal media review and recovers its optional post fallback',async()=>{
    const {state,api}=background(variant,{},true); await flush();
    const post='https://www.tiktok.com/@creator/video/1234567890123456789';
    const tab={id:7,url:'https://www.tiktok.com/@profile?modal_id=1234567890123456789'};
    const sender={id:api.runtime.id,url:tab.url,tab,frameId:0,documentId:'clicked'};
    api.tabs.get=async()=>tab;
    api.scripting={executeScript:async({target,func})=>{
      assert.deepEqual(structuredClone(target),{tabId:7,frameIds:[0]});
      assert.equal(func.name,'collect');
      const result={url:tab.url,title:'Clip',mode:'videos',links:[{url:'https://cdn.example.test/play/',filename:'video.mp4',size:8912896}]};
      return [{frameId:0,documentId:'clicked',result}];
    }};
    let loseReply=true;
    api.runtime.sendNativeMessage=async(_host,request)=>{
      state.native.push(structuredClone(request));
      if(request.action==='ping') return {ok:true,version:1,capabilities:['tiktok_post_fallback_v1']};
      if(loseReply) throw Error('Native reply lost');
      return {ok:true,version:1,preview_id:request.request_id};
    };
    const reply=await new Promise(resolve=>api.runtime.onMessage.emit({action:'on_page_videos',tiktokPost:post},sender,resolve));
    assert.equal(reply.ok,false);
    const {trace}=await state.request({action:'diagnostics_get'});
    assert.match(trace.find(row=>row.message.startsWith('Download video button clicked')).message,/site=www\.tiktok\.com, tab=7/);
    assert(!JSON.stringify(trace).includes('1234567890123456789'));
    assert.deepEqual(state.native.map(r=>r.action),['ping','review_browser_video']);
    const sent=state.native[1];
    assert.equal(sent.review.page_url,tab.url);
    assert.equal(sent.review.tiktok_post_fallback,post);
    assert.deepEqual(sent.review.items.map(i=>[i.kind,i.filename,i.size]),[['file','video.mp4',8912896]]);
    assert.deepEqual(structuredClone(state.session['pending-video-review']),sent);
    loseReply=false;
    assert((await state.request({action:'recover_capture'})).ok);
    assert.deepEqual(state.native.at(-1),sent);
    assert.equal(state.session['pending-video-review'],undefined);
  });
  test(variant+': stream handoff reads the extension navigator identity and logs only its presence',async()=>{
    const userAgent='Mozilla/5.0 (Offline browser) '+variant;
    const {state,api}=background(variant,{},true,userAgent);await flush();
    state.browserIdentityConsent=true;
    api.scripting={executeScript:async()=>[{frameId:0,result:{url:'https://example.test/page',title:'Video',mode:'videos',user_agent:'Page controlled',links:[{url:'https://cdn.example.test/master.m3u8',hls:true}]}}]};
    api.runtime.sendNativeMessage=async(_host,request)=>{state.native.push(request);return {ok:true,version:1,preview_id:request.request_id,capabilities:['browser_video_user_agent_v1']};};
    const result=await state.request({action:'scan_videos'});assert(result.ok,result.message);
    assert.deepEqual(state.native.map(r=>r.action),['ping','review_browser_video']);
    assert.equal(state.native[1].review.user_agent,userAgent);
    const log=await state.request({action:'diagnostics_get'});
    assert(log.trace.some(row=>row.message.includes('browser_agent=true')));
    assert(!JSON.stringify(log).includes(userAgent));
  });
  test(variant+': magnet offers require the trusted extension frame, capture enabled and a validated magnet',async()=>{
    const {state,api}=background(variant, {}, true); await flush();
    const calls=[]; api.runtime.sendNativeMessage=async(_host,request)=>{calls.push(request);return {version:1,ok:true,preview_id:request.request_id,message:'Ready for review'};};
    const sender={id:api.runtime.id,url:'https://example.test/page',frameId:0,tab:{id:7}};
    const url='magnet:?xt=urn:btih:0123456789012345678901234567890123456789';
    const ask=(value=url,overrides={})=>new Promise(resolve=>{
      const handled=api.runtime.onMessage.emit({action:'on_page_torrent',url:value},{...sender,...overrides},resolve)[0];
      if(!handled)resolve(undefined);
    });
    assert.equal((await ask()).ok,true); assert.equal(calls.length,1); assert.equal(calls[0].action,'review_torrent');
    for(const overrides of [{tab:{id:7,incognito:true}},{frameId:1}]) assert.equal((await ask(url,overrides)).ok,false);
    assert.equal(await ask(url,{id:'foreign'}),undefined);
    for(const invalid of ['file:///C:/secret.torrent','https://example.test/file.torrent','magnet:?xt=urn:btih:invalid']) assert.equal((await ask(invalid)).ok,false);
    state.values.autoCapture=false; assert.equal((await ask()).ok,false);
    state.values.autoCapture=true; state.granted=false; assert.equal((await ask()).ok,false);
    assert.equal(calls.length,1);
  });
  test(variant+': content status honors default-on access and saved off without a native call',async()=>{
    const {state,api}=background(variant);await flush();
    const sender={id:api.runtime.id,url:'https://example.test/page',frameId:0,tab:{id:7}};
    const ask=overrides=>new Promise(resolve=>{
      const handled=api.runtime.onMessage.emit({action:'video_button_state'},{...sender,...overrides},resolve)[0];
      if(!handled)resolve(undefined);
    });
    assert.equal((await ask()).enabled,false);
    state.granted=true;assert.equal((await ask()).enabled,true);
    assert.equal((await ask({frameId:1})).enabled,false);
    assert.equal((await ask({tab:{id:7,incognito:true}})).enabled,false);
    assert.equal(await ask({id:'other-extension'}),undefined);
    state.values.videoButtonDisabledSites=['https://example.test/*'];
    state.values.mediaDetection=true;assert.equal((await ask()).enabled,false);
    assert.equal(state.native.length,0);
  });
  test(variant+': connection and on-page video results persist in the redacted diagnostic log',async()=>{
    const {state,api}=background(variant);await flush();
    assert.equal((await state.request({action:'ping'})).ok,true);
    let log=await state.request({action:'diagnostics_get'});
    assert.equal(log.entries.at(-1).setting,'connection');assert.equal(log.entries.at(-1).ok,true);
    assert.equal(log.entries.at(-1).enabled,undefined);
    api.runtime.sendNativeMessage=async()=>{throw Error('Failed at https://private.test/watch?token=secret');};
    assert.equal((await state.request({action:'ping'})).ok,false);
    log=await state.request({action:'diagnostics_get'});
    assert.equal(log.entries.at(-1).ok,false);assert(!JSON.stringify(log).includes('secret'));assert(log.entries.at(-1).message.includes('[address]'));
    const reply=await new Promise(resolve=>api.runtime.onMessage.emit({action:'on_page_videos'},
      {id:api.runtime.id,url:'https://example.test/page',frameId:0,tab:{id:7}},resolve));
    assert.equal(reply.ok,false);assert.match(reply.message,/disabled/);
    log=await state.request({action:'diagnostics_get'});
    assert.equal(log.entries.at(-1).setting,'review');assert.equal(log.entries.at(-1).ok,false);
    assert.equal(state.values.lastResult.message,reply.message);
    await state.request({action:'diagnostics_clear'});
    assert.equal((await state.request({action:'diagnostics_get'})).entries.length,0);
  });
}
function holdNativePing(api) {
  const native = api.runtime.sendNativeMessage;
  let release, reached;
  const pending = new Promise(resolve => { release = resolve; });
  const started = new Promise(resolve => { reached = resolve; });
  api.runtime.sendNativeMessage = async (host, request) => {
    if (request.action === "ping") { reached(); await pending; }
    return native(host, request);
  };
  return { started, release };
}
test('Firefox browser identity requires optional consent and a revoked pending review cannot be resent',async()=>{
  const userAgent='Mozilla/5.0 (Offline Firefox)';
  const {state,api}=background('firefox',{},true,userAgent);await flush();
  api.scripting={executeScript:async()=>[{frameId:0,result:{url:'https://example.test/page',title:'Video',mode:'videos',links:[{url:'https://cdn.example.test/master.m3u8',hls:true}]}}]};
  let loseReply=false,revokeOnPing=false;
  api.runtime.sendNativeMessage=async(_host,request)=>{
    state.native.push(structuredClone(request));
    if(request.action==='ping'){
      if(revokeOnPing)state.browserIdentityConsent=false;
      return {ok:true,version:1,capabilities:['browser_video_user_agent_v1']};
    }
    if(loseReply)throw Error('Native reply lost');
    return {ok:true,version:1,preview_id:request.request_id};
  };
  // Website access alone does not authorize sending the browser's identity.
  assert((await state.request({action:'scan_videos'})).ok);
  assert(!Object.hasOwn(state.native.at(-1).review,'user_agent'));
  state.browserIdentityConsent=true;revokeOnPing=true;
  assert((await state.request({action:'scan_videos'})).ok);
  assert(!Object.hasOwn(state.native.at(-1).review,'user_agent'));
  state.browserIdentityConsent=true;revokeOnPing=false;loseReply=true;
  assert.equal((await state.request({action:'scan_videos'})).ok,false);
  const pending=structuredClone(state.session['pending-video-review']);
  assert.equal(pending.review.user_agent,userAgent);
  state.browserIdentityConsent=false;loseReply=false;
  const count=state.native.length;
  const denied=await state.request({action:'recover_capture'});
  assert.equal(denied.ok,false);assert.match(denied.message,/Permission revoked/);
  assert.equal(state.native.length,count);
  assert.deepEqual(state.session['pending-video-review'],pending);
  state.browserIdentityConsent=true;
  assert((await state.request({action:'recover_capture'})).ok);
  assert.deepEqual(state.native.at(-1),pending);
  assert.equal(state.session['pending-video-review'],undefined);
});
for(const variant of ['firefox','chromium']) {
  for(const compatible of [true,false]) test(variant+': browser-readable metadata sends '+(compatible?'grouped alternatives':'separate streams for an older desktop')+' in the actual native message',async()=>{
    const {state,api}=background(variant,{},true);await flush();
    const tab={id:7,url:'https://www.dailymotion.com/video/xbv5ovm'};
    const primary='https://cdndirector.dailymotion.com/cdn/manifest/video/xbv5ovm.m3u8?token=SECRET';
    const alternate='https://vod.dmcdn.net/cloud/fmp4/717461554/h264_aac_hd/1/manifest.m3u8?token=SECRET';
    api.tabs.get=async()=>({...tab});api.tabs.query=async()=>[{...tab}];
    api.scripting={executeScript:async()=>[{frameId:0,result:{url:tab.url,title:'Fixture video',mode:'videos',links:[]}}]};
    let fetches=0;
    state.fetch=async()=>++fetches===1?new Response(JSON.stringify({qualities:{auto:[{url:primary}]}}),{headers:{'content-type':'application/json'}}):new Response('#EXTM3U\n#EXTINF:1,\nvideo.ts\n#EXT-X-ENDLIST');
    const captured={requestId:'dm',tabId:7,method:'GET',type:'xmlhttprequest',statusCode:200,url:alternate,responseHeaders:[{name:'content-type',value:'video/mp4'}]};
    api.webRequest.onBeforeRequest.emit(captured);api.webRequest.onHeadersReceived.emit(captured);await flush();
    api.runtime.sendNativeMessage=async(host,request)=>{state.native.push(request);return {ok:true,version:1,preview_id:request.request_id,capabilities:compatible?['browser_video_alternatives_v1']:[]};};
    const result=await state.request({action:'scan_videos'});assert(result.ok,result.message);
    assert.equal(state.native.length,2);assert.equal(state.native[0].action,'ping');
    const items=state.native[1].review.items;
    assert.equal(items.length,compatible?1:2);
    if(compatible)assert.deepEqual(Array.from(items[0].fallback_urls),[alternate]);
    else { assert.deepEqual(Array.from(items,item=>item.url),[primary,alternate]);assert(items.every(item=>!Object.hasOwn(item,'fallback_urls'))); }
    const log=await state.request({action:'diagnostics_get'});
    assert(log.trace.some(row=>row.message.includes('Same-video alternatives retained for desktop preview; site=www.dailymotion.com, tab=7, count=1')));
    assert(!JSON.stringify(log).includes('SECRET'));
  });
  for(const fallback of [false,true]) test(variant+': Dailymotion review uses '+(fallback?'browser fallback after blocked metadata playlist':'validated metadata')+' and exposes a redacted trace',async()=>{
    const {state,api}=background(variant,{},true);await flush();
    const tab={id:7,url:'https://www.dailymotion.com/video/xbv5ovm'};
    api.tabs.get=async()=>({...tab});api.tabs.query=async()=>[{...tab}];
    api.scripting={executeScript:async()=>[{frameId:0,result:{url:tab.url,title:'Fixture video',mode:'videos',links:[]}}]};
    let fetches=0;
    state.fetch=async()=>++fetches===1?new Response(JSON.stringify({qualities:{auto:[{url:'https://cdndirector.dailymotion.com/master.m3u8?token=SECRET'}]}}),{headers:{'content-type':'application/json'}}):
      fallback?new Response('',{status:403}):new Response('#EXTM3U\n#EXTINF:1,\nvideo.ts\n#EXT-X-ENDLIST');
    if(fallback){const d={requestId:'dm',tabId:7,method:'GET',type:'xmlhttprequest',statusCode:200,url:'https://vod.dmcdn.net/browser/manifest.m3u8?token=SECRET',responseHeaders:[{name:'content-type',value:'video/mp4'}]};api.webRequest.onBeforeRequest.emit(d);api.webRequest.onHeadersReceived.emit(d);await flush();}
    api.runtime.sendNativeMessage=async(host,request)=>{state.native.push(request);return {ok:true,version:1,preview_id:request.request_id,message:'Review opened'};};
    const reply=await state.request({action:'scan_videos'});assert(reply.ok,reply.message);
    assert.deepEqual(state.native.map(row=>row.action),['ping','review_browser_video']);
    assert.equal(state.native[1].review.items.length,1);
    assert.equal(state.native[1].review.items[0].kind,'hls');
    assert.match(state.native[1].review.items[0].url,fallback?/browser/:/master/);
    const log=await state.request({action:'diagnostics_get'});
    assert(!JSON.stringify(log).includes('SECRET'));assert(!JSON.stringify(log).includes(tab.url));
    assert(log.trace.some(row=>row.message.includes(fallback?'Using browser detection fallback':'Dailymotion metadata resolved')));
    assert(log.trace.some(row=>row.message.includes('Desktop accepted video review; site=www.dailymotion.com, count=1')));
    await state.request({action:'diagnostics_clear'});assert.equal((await state.request({action:'diagnostics_get'})).trace.length,0);
  });
}
for (const variant of ["chromium", "firefox"]) {
  test(variant + ": a fourth concurrent capture waits for a slot and rechecks the browser item", async () => {
    const { api, downloads, item } = background(variant, {}, true);
    await flush();
    const items = Array.from({ length: 5 }, (_, id) => ({
      ...item, id, filename: id + ".pdf", url: "https://example.test/" + id + ".pdf"
    }));
    downloads.search = async ({ id }) => [structuredClone(items[id])];
    downloads.pause = async id => { items[id].paused = true; };
    downloads.cancel = async id => { items[id].state = "interrupted"; items[id].paused = false; };
    const native = api.runtime.sendNativeMessage;
    const prepared = [], release = [];
    api.runtime.sendNativeMessage = async (host, request) => {
      if (request.action === "capture_prepare") {
        prepared.push(request.filename);
        if (prepared.length <= 3) await new Promise(resolve => release.push(resolve));
      }
      return native(host, request);
    };
    let suggestions = 0;
    try {
      for (const file of items.slice(0, 3)) downloads.onCreated.emit(file);
      await flush();
      assert.equal(release.length, 3);
      downloads.onCreated.emit(items[3]);
      downloads.onChanged.emit({ id: 3, totalBytes: { current: item.totalBytes } });
      downloads.onDeterminingFilename?.emit(items[3], () => { suggestions++; });
      downloads.onCreated.emit(items[4]);
      await flush();
      assert.equal(prepared.length, 3);
      assert.equal(items[3].paused, false);
      assert.equal(suggestions, 0);
      items[4].state = "complete";
      release[0]();
      await flush();
      assert.deepEqual(prepared.slice(3), ["3.pdf"]);
      assert.equal(items[3].state, "interrupted");
      assert.equal(items[4].state, "complete");
      assert.equal(suggestions, variant === "chromium" ? 1 : 0);
    } finally {
      release.forEach(resolve => resolve());
      await flush();
    }
  });
  test(variant + ": fresh install captures clicked downloads and detects media without toggling", async () => {
    const { state, downloads, item } = background(variant, {}, true);
    await flush();
    assert.equal(state.native.length, 0, "Installation does not queue or fetch anything");
    assert.equal((await state.request({ action: "media_status" })).enabled, true);
    downloads.onCreated.emit(item); await flush();
    assert.equal(state.receipt, "committed"); assert.equal(state.cancel, 1);
    const prepare = state.native.find(r => r.action === "capture_prepare");
    assert.equal(prepare.require_desktop, variant === "firefox" ? true : undefined);
    downloads.onCreated.emit(item); await flush(); assert.equal(state.cancel, 1);
  });
  test(variant + ": saved off choices survive startup and later permission grants", async () => {
    const { state, api, downloads, item } = background(variant, { autoCapture: false, mediaDetection: false }, true);
    await flush();
    api.permissions.onAdded.emit({ permissions: ["downloads", "webRequest"] }); await flush();
    downloads.onCreated.emit(item); await flush();
    assert(!state.native.some(request => request.action.startsWith("capture_") || request.action === "add"));
    assert.equal(state.cancel, 0); // A pending link-recovery lookup is independent of capture.
    assert.equal((await state.request({ action: "media_status" })).enabled, false);
  });
  test(variant + ": default capture leaves the browser download intact when desktop is unavailable", async () => {
    const { state, api, downloads, item } = background(variant, {}, true);
    await flush(); api.runtime.sendNativeMessage = async () => { throw Error("Host unavailable"); };
    downloads.onCreated.emit(item); await flush();
    assert.equal(state.cancel, 0); assert.equal(item.state, "in_progress"); assert.equal(item.paused, false);
  });
  test(variant + ": granting withheld website access starts default detection without resetting saved choices", async () => {
    const { state, api } = background(variant);
    await flush(); assert.equal((await state.request({ action: "media_status" })).enabled, false);
    state.granted = true; api.permissions.onAdded.emit({ permissions: ["webRequest"], origins: ["https://*/*", "http://*/*"] }); await flush();
    assert.equal((await state.request({ action: "media_status" })).enabled, true);
  });
}
test("chromium: fast downloads wait for the existing recovery-first capture decision", async () => {
  const {state,api,downloads,item}=background("chromium",{},true); await flush();
  const native=api.runtime.sendNativeMessage;
  let release, reached;
  const pending=new Promise(resolve=>{release=resolve;});
  const started=new Promise(resolve=>{reached=resolve;});
  api.runtime.sendNativeMessage=async(host,request)=>{
    if(request.action==="recovery_pending"){reached();await pending;}
    return native(host,request);
  };
  downloads.onCreated.emit(item); await started;
  let suggestions=0;
  const held=downloads.onDeterminingFilename.emit(item,(...args)=>{
    assert.equal(args.length,0,"Keep the browser's chosen filename"); suggestions++;
    if(item.state==="in_progress" && !item.paused)item.state="complete";
  });
  downloads.onChanged.emit({id:item.id,filename:{current:item.filename}});
  await flush();
  // Chrome completes a small transfer if no filename listener holds it open.
  if(held[0]!==true && suggestions===0)item.state="complete";
  assert.equal(suggestions,0,"Do not release while the earlier recovery lookup is pending");
  release(); await flush();
  assert.equal(state.receipt,"committed"); assert.equal(state.cancel,1);
  assert.equal(suggestions,1); assert.equal(item.state,"interrupted");
  assert.equal(state.native.filter(r=>r.action==="recovery_pending").length,1);
  assert.equal(state.native.filter(r=>r.action==="capture_commit").length,1);
});
for(const scenario of ["capture off","excluded type","host unavailable","storage failure"]) {
  test("chromium: filename decision releases the browser on "+scenario,async()=>{
    const {state,api,downloads,item}=background("chromium",scenario==="capture off"?{autoCapture:false}:{},true); await flush();
    if(scenario==="excluded type")item.filename="notes.docx";
    if(scenario==="host unavailable")api.runtime.sendNativeMessage=async()=>{throw Error("Host unavailable");};
    if(scenario==="storage failure")api.storage.local.get=async()=>{throw Error("Storage unavailable");};
    let suggestions=0;
    downloads.onDeterminingFilename.emit(item,(...args)=>{assert.equal(args.length,0);suggestions++;});
    await flush();
    assert.equal(suggestions,1);assert.equal(item.paused,false);assert.equal(state.cancel,0);
    assert(!state.native.some(r=>r.action==="capture_commit"));
  });
}

test("chromium: filename hold preserves explicit link recovery when capture is off",async()=>{
  const {state,api,downloads,item}=background("chromium",{autoCapture:false},true); await flush();
  item.startTime=new Date().toISOString();
  const session={id:"existing-recovery",state:"waiting",name:item.filename,size:item.totalBytes,
    page:"https://example.test/page",expires:Math.floor(Date.now()/1000)+1800};
  api.runtime.sendNativeMessage=async(host,request)=>{
    state.native.push(request);
    return {ok:true,version:1,recovery:{...session,state:request.action==="recovery_offer"?"accepted":"waiting"}};
  };
  let suggestions=0;
  downloads.onCreated.emit(item);
  assert.equal(downloads.onDeterminingFilename.emit(item,()=>{suggestions++;})[0],true);
  downloads.onChanged.emit({id:item.id,filename:{current:item.filename}});
  await flush();
  assert.deepEqual(state.native.map(r=>r.action),["recovery_pending","recovery_offer"]);
  assert.equal(suggestions,1);assert.equal(state.cancel,1);assert.equal(state.receipt,"missing");
});
test("chromium: ineligible files are released synchronously without native handoff",async()=>{
  const {state,downloads,item}=background("chromium",{},true);await flush();
  for(const change of [{incognito:true},{byExtensionId:"another-extension"},{danger:"dangerous"},
    {paused:true},{mime:"text/html"},{url:"blob:https://example.test/file"},{state:"complete"}]) {
    let suggestions=0;
    const returned=downloads.onDeterminingFilename.emit({...item,...change},(...args)=>{
      assert.equal(args.length,0);suggestions++;
    });
    assert.equal(returned[0],undefined);assert.equal(suggestions,1);
  }
  await flush();assert.equal(state.native.length,0);assert.equal(state.cancel,0);
});
test("chromium: setup failure releases the filename decision exactly once",async()=>{
  const {api,downloads,item}=background("chromium",{},true);await flush();
  api.alarms.get=async()=>{throw Error("Alarm unavailable");};
  let suggestions=0;
  downloads.onDeterminingFilename.emit(item,()=>{suggestions++;});
  await flush();assert.equal(suggestions,1);assert.equal(item.paused,false);
});

function background(variant, values = {}, granted = false, userAgent = '', browserNamespace = false, session = {}) {
  const state = { granted, compatible: true, values: structuredClone(values), session: structuredClone(session), menus: 0, native: [], receipt: "missing", cancel: 0, alarms: [] };
  const item = { id: 42, url: "https://example.test/file.pdf", startTime: "today", filename: "file.pdf",
    mime: "application/pdf", totalBytes: 100000, state: "in_progress", paused: false, danger: "safe" };
  const downloads = {
    onCreated: event(), onChanged: event(),
    ...(variant === "chromium" ? { onDeterminingFilename: event() } : {}),
    search: async () => [structuredClone(item)],
    pause: async () => { item.paused = true; },
    resume: async () => { item.paused = false; },
    cancel: async () => { item.state = "interrupted"; item.paused = false; state.cancel++; }
  };
  const api = {
    runtime: {
      id: "extension-id", getURL: part => "extension://extension-id/" + part,
      getManifest: () => JSON.parse(fs.readFileSync(path.join(__dirname, '../extension/manifest.' + variant + '.json'), 'utf8')),
      onInstalled: event(), onStartup: event(), onMessage: event(), onConnect: event(),
      sendNativeMessage: async (host, req) => {
        assert.equal(host, "com.xetro.downloadengine"); state.native.push(req);
        if (req.action === "ping") return { ok: true, version: 1, message: "Connected",
          capabilities: state.compatible ? ["automatic_capture_v1"] : [] };
        if (req.action === "add") return { ok: true, version: 1, message: "Added", job_id: "manual" };
        if (req.action === "capture_prepare") state.receipt = "prepared";
        if (req.action === "capture_commit") state.receipt = "committed";
        if (req.action === "capture_abort" && state.receipt !== "committed") state.receipt = "aborted";
        return { ok: true, version: 1, capture_state: state.receipt, job_id: "captured" };
      }
    },
    storage: { local: {
      get: async key => structuredClone(key === null ? state.values : Array.isArray(key) ? Object.fromEntries(key.map(k => [k,state.values[k]])) : { [key]: state.values[key] }),
      set: async values => Object.assign(state.values, structuredClone(values)),
      remove: async key => { for (const name of Array.isArray(key) ? key : [key]) delete state.values[name]; }
    }, session: {
      get: async key => structuredClone(key === null ? state.session : { [key]: state.session[key] }),
      set: async values => Object.assign(state.session, structuredClone(values)),
      remove: async key => { delete state.session[key]; }
    } },
    tabs: { onRemoved: event(), onUpdated: event(), query: async () => [{id:7,url:'https://example.test/page'}], get: async id => ({id,url:'https://example.test/page'}) },
    webRequest: {onBeforeRequest:event(),onHeadersReceived:event(),onCompleted:event(),onErrorOccurred:event()},
    permissions: { getAll: async () => ({ permissions: [], origins: [] }),
      contains: async grant => grant.data_collection?.includes('technicalAndInteraction') ? state.browserIdentityConsent === true : state.granted, onAdded: event(), onRemoved: event() },
    alarms: {
      get: async () => state.alarms.length ? { name: "idm-ex-capture-recovery" } : undefined,
      create: async (...args) => { state.alarms.push(args); }, onAlarm: event()
    },
    contextMenus: { removeAll: async () => { state.menus++; }, create: () => {}, onClicked: event() },
    [variant === "firefox" ? "browserAction" : "action"]: {
      setBadgeText: async () => {}, setBadgeBackgroundColor: async () => {}
    }
  };
  Object.defineProperty(api, "downloads", { get: () => state.granted ? downloads : undefined });
  const context = vm.createContext({ [variant === "firefox" ? "browser" : "chrome"]: api,
    navigator: {userAgent},
    URL, performance, structuredClone, TextEncoder, TextDecoder, AbortController, fetch: (...args) => state.fetch(...args), crypto: { randomUUID }, setTimeout, clearTimeout, console });
  // Chrome 148+ exposes browser alongside chrome, including in service workers.
  if (variant === 'chromium' && browserNamespace) context.browser=api;
  const load = name => vm.runInContext(fs.readFileSync(path.join(__dirname, "../extension", name), "utf8"), context, { filename: name });
  if (variant === "chromium") {
    context.importScripts = (...files) => files.forEach(load);
    load(require("../extension/manifest.chromium.json").background.service_worker);
  } else {
    require("../extension/manifest.firefox.json").background.scripts.forEach(load);
  }
  state.request = message => new Promise(resolve => {
    const handled = api.runtime.onMessage.emit(message, {
      id: "extension-id", url: "extension://extension-id/popup.html"
    }, resolve)[0];
    if (!handled) resolve(undefined);
  });
  return { state, api, downloads, item, browserRelay: vm.runInContext("browserRelay", context) };
}
for (const variant of ["chromium", "firefox"]) {
  test(variant+': browser recovery permission failures remain readable in diagnostics',async()=>{
    const {state}=background(variant);await flush();
    state.values.lastPopupError={time:123,setting:'recovery',ok:false,message:'Cannot reach https://site.test/file?secret=token'};
    const reply=await state.request({action:'diagnostics_get'});
    assert(reply.ok);assert.equal(reply.entries.at(-1).setting,'recovery');
    assert(!reply.entries.at(-1).message.includes('secret'));assert.match(reply.entries.at(-1).message,/\[address\]/);
  });
  test(variant + ": setting diagnostics retain concurrent results and popup errors across openings", async () => {
    const {state}=background(variant);await flush();
    const replies=await Promise.all([state.request({action:'configure_capture',enabled:false}),state.request({action:'configure_media',enabled:false})]);
    assert(replies.every(reply=>reply.ok));
    let log=await state.request({action:'diagnostics_get'});
    assert.equal(log.entries.length,2);
    assert.deepEqual(new Set(log.entries.map(entry=>entry.setting)),new Set(['capture','media']));
    assert(log.entries.every(entry=>entry.ok && entry.enabled===false));
    state.values.lastPopupError={time:123,setting:'capture',enabled:true,ok:false,message:'Permission bridge failed'};
    log=await state.request({action:'diagnostics_get'});
    assert.equal(log.entries.length,3);assert.equal(log.entries[0].time,123);
    await state.request({action:'permission_popup_opened',returnTo:{windowId:2,tabId:7}});
    assert.equal((await state.request({action:'diagnostics_get'})).entries.length,3);
    await state.request({action:'diagnostics_clear'});
    assert.equal((await state.request({action:'diagnostics_get'})).entries.length,0);
  });
  test(variant + ": setting diagnostics preserve failure reasons, redact addresses and paths, and stay bounded", async () => {
    const {state,api}=background(variant);await flush();state.granted=true;
    api.runtime.sendNativeMessage=async()=>{throw Error('Unavailable at https://fixture.test/private?token=secret or C:\\fixture\\secret.exe');};
    assert.equal((await state.request({action:'configure_capture',enabled:true})).ok,false);
    let log=await state.request({action:'diagnostics_get'});
    assert.equal(log.entries.length,1);assert.equal(log.entries[0].ok,false);
    assert.match(log.entries[0].message,/Unavailable/);
    assert(!JSON.stringify(log).includes('secret'));assert.match(log.entries[0].message,/\[address\]/);assert.match(log.entries[0].message,/\[path\]/);
    for(let i=0;i<35;i++)await state.request({action:'configure_media',enabled:false});
    log=await state.request({action:'diagnostics_get'});assert.equal(log.entries.length,30);
    assert(log.entries.every(entry=>entry.setting==='media' && entry.ok));
  });
  test(variant + ": diagnostic storage failure and malformed input cannot break subsequent toggles", async () => {
    const {state,api}=background(variant);await flush();state.granted=true;
    state.values.lastResult={ok:false,message:'Previous permission error'};
    const save=api.storage.local.set;
    api.storage.local.set=async values=>{if(Object.hasOwn(values,'settingDiagnostics'))throw Error('Fixture diagnostic storage failure');return save(values);};
    assert.equal((await state.request({action:'configure_media',enabled:true})).ok,true);
    assert.equal(state.values.mediaDetection,true);
    assert.equal(state.values.lastResult.ok,true,'Re-enabling clears a stale permission error when the popup is opened again');
    assert.match(state.values.lastResult.message,/Media detection is on/);
    api.storage.local.set=save;
    assert.equal((await state.request({action:'configure_media',enabled:'invalid'})).ok,false);
    assert.equal((await state.request({action:'configure_media',enabled:false})).ok,true);
    assert.equal((await state.request({action:'diagnostics_get'})).entries.length,1);
  });
  test(variant + ": missing desktop connector explains setup and allows retry", async () => {
    const { state, api } = background(variant);
    await flush();
    state.granted = true;
    const connected = api.runtime.sendNativeMessage;
    const unavailable = variant === "firefox"
      ? "No such native application com.xetro.downloadengine"
      : "Specified native messaging host not found.";
    api.runtime.sendNativeMessage = async () => { throw Error(unavailable); };
    const reply = await state.request({ action: "configure_capture", enabled: true });
    assert.equal(reply.ok, false);
    assert.notEqual(state.values.autoCapture, true);
    assert(reply.message.includes(unavailable), "Keep the browser's diagnostic");
    assert.match(reply.message, /Browser setup/);
    assert.match(reply.message, /Connect browser/);
    assert.equal(state.values.lastResult?.message, reply.message, "Explain the failure when the popup reopens");
    assert.equal(state.values.lastResult?.ok, false);
    assert.equal(state.cancel, 0);
    api.runtime.sendNativeMessage = connected;
    assert.equal((await state.request({ action: "configure_capture", enabled: true })).ok, true);
    assert.equal(state.values.autoCapture, true);
    assert.equal(state.values.lastResult.ok, true);
  });
  test(variant + ": a later capture setting wins while an earlier host check is pending", async t => {
    const { state, api } = background(variant);
    await flush();
    state.granted = true;
    const ping = holdNativePing(api);
    t.after(ping.release);
    const enabling = state.request({ action: "configure_capture", enabled: true });
    await ping.started;
    const disabling = state.request({ action: "configure_capture", enabled: false });
    ping.release();
    const replies = await Promise.all([enabling, disabling]);
    assert(replies.every(reply => reply.ok));
    assert.equal(state.values.autoCapture, false);
    assert.equal(state.values.lastResult.message, "Automatic capture is off.");
  });
  test(variant + ": revoking download access during a host check keeps capture off", async t => {
    for (const regrantBeforeReply of [false, true]) {
      const { state, api } = background(variant);
      await flush();
      state.granted = true;
      const ping = holdNativePing(api);
      t.after(ping.release);
      const enabling = state.request({ action: "configure_capture", enabled: true });
      await ping.started;
      state.granted = false;
      api.permissions.onRemoved.emit({ permissions: ["downloads"] });
      if (regrantBeforeReply) {
        state.granted = true;
        api.permissions.onAdded.emit({ permissions: ["downloads"] });
      }
      ping.release();
      assert.equal((await enabling).ok, false);
      await flush();
      assert.equal(state.values.autoCapture, false);
      state.granted = true;
      api.permissions.onAdded.emit({ permissions: ["downloads"] });
      await flush();
      assert.equal(state.values.autoCapture, false, "Regranting access cannot re-enable an old request");
      assert.equal((await state.request({ action: "configure_capture", enabled: true })).ok, true);
      assert.equal(state.values.autoCapture, true, "A failed update must not block later explicit changes");
    }
  });
  test(variant + ": background works without optional access; enable checks permission and host", async () => {
    const { state, api, downloads, item } = background(variant);
    await flush();
    assert.equal((await state.request({ action: "ping" })).ok, true);
    assert.equal((await state.request({ action: "configure_capture", enabled: true })).ok, false);
    assert.notEqual(state.values.autoCapture, true);
    state.granted = true; api.permissions.onAdded.emit({ permissions: ["downloads"] });
    state.compatible = false;
    assert.equal((await state.request({ action: "configure_capture", enabled: true })).ok, false);
    state.compatible = true;
    assert.equal((await state.request({ action: "configure_capture", enabled: true })).ok, true);
    downloads.onCreated.emit(item); await flush();
    assert.equal(state.cancel, 1);
    assert.equal(state.receipt, "committed");
    assert(state.alarms.some(([name, details]) => name === "idm-ex-capture-recovery" && details.periodInMinutes === 1));
    assert.equal((await state.request({ action: "configure_capture", enabled: false })).ok, true);
    assert.equal(state.values.autoCapture, false);
    assert.equal(state.alarms.length, 1, "Download events must not postpone the recovery alarm");
  });
  test(variant + ": rejects page messages and preserves manual link handoff", async () => {
    const { state, api } = background(variant);
    let replied = false;
    assert.equal(api.runtime.onMessage.emit({ action: "configure_capture", enabled: true },
      { id: "extension-id", url: "https://untrusted.test/" }, () => { replied = true; })[0], false);
    assert.equal(replied, false);
    const reply = await state.request({ action: "add", url: "https://example.test/file.zip", request_id: "manual-1" });
    assert.equal(reply.job_id, "manual");
    assert.equal(state.native.at(-1).request_id, "manual-1");
    assert.notEqual(state.values.autoCapture, true);
  });
  test(variant + ": popup pastes supply only a matching regular tab origin to the desktop", async () => {
    const { state, api } = background(variant);
    await flush();
    for (const [tab, expected] of [
      [{ url: "https://ExAmPlE.test:443/account?secret=1#private" }, "https://example.test/"],
      [{ url: "https://other.test/account?secret=1" }, undefined],
      [{ url: "https://cdn.example.test/account?secret=1" }, undefined],
      [{ url: "https://example.test:8443/account" }, undefined],
      [{ url: "http://example.test/account" }, undefined],
      [{ url: "https://user:pass@example.test/account" }, undefined],
      [{ url: "file:///private/file" }, undefined],
      [{ incognito: true, url: "https://example.test/private" }, undefined],
      [{}, undefined], [null, undefined]
    ]) {
      api.tabs.query = async () => { if (!tab) throw Error("Tab closed"); return [tab]; };
      const reply = await state.request({ action: "add", url: "https://example.test/file.zip", request_id: "pasted" });
      assert.equal(reply.job_id, "manual");
      assert.equal(state.native.at(-1).source_page, expected, JSON.stringify(tab));
    }
  });
  test(variant + ": an orphaned login grant is released without interrupting browser video", async () => {
    const { api, browserRelay } = background(variant);
    await flush();
    let closes = 0, cookieAccess = true;
    browserRelay.closeAll = () => { closes++; };
    api.permissions.getAll = async () => ({ permissions: cookieAccess ? ["cookies", "webRequest"] : ["webRequest"] });
    api.permissions.remove = async grant => {
      assert.deepEqual(structuredClone(grant), { permissions: ["cookies"] });
      cookieAccess = false;
      api.permissions.onRemoved.emit(grant);
      return true;
    };
    api.permissions.onAdded.emit({ permissions: ["cookies"] }); await flush();
    assert.equal(cookieAccess, false);
    assert.equal(closes, 0);
    api.permissions.onRemoved.emit({ permissions: ["webRequest"] }); await flush();
    assert.equal(closes, 1);
  });
  test(variant + ": spoofed or missing sender identity cannot reach native messaging", async () => {
    const { state, api } = background(variant);
    await flush();
    for (const sender of [{}, {id:"other-extension",url:"extension://extension-id/popup.html"},
      {id:"extension-id",url:"extension://extension-id.attacker/popup.html"},
      {id:"extension-id",url:"https://attacker.test/extension://extension-id/"}]) {
      let replied=false;
      const before=state.native.length;
      assert.equal(api.runtime.onMessage.emit({action:"add",url:"https://example.test/file",request_id:"spoof"},
        sender,()=>{replied=true;})[0],false);
      await flush();
      assert.equal(state.native.length,before);
      assert.equal(replied,false);
    }
  });

}


for (const variant of ["chromium", "firefox"]) {
  test(variant + ": background finishes approved settings and returns to the originating popup", async () => {
    const {state,api} = background(variant); await flush();
    const opened=[]; api.windows={get:async () => ({focused:true})}; api.extension={getViews:() => []};
    (api.action || api.browserAction).openPopup=async value => opened.push(value);
    for (const setting of ["capture", "media"]) {
      state.granted=false;
      let approve;
      api.permissions.request=() => new Promise(resolve => { approve=() => {state.granted=true;resolve(true);}; });
      const received=[];
      api.runtime.onMessage.emit({action:"request_setting_permission",setting,returnTo:{windowId:2,tabId:7}},
        {id:api.runtime.id,url:api.runtime.getURL("popup.html")}, value => received.push(value));
      assert.equal(typeof approve,"function");
      approve(); await flush();
      assert.equal(received.at(-1)?.ok,true);
      assert.equal(state.values[setting === "capture" ? "autoCapture" : "mediaDetection"],true);
      assert.equal(opened.at(-1).windowId,2);
    }
    assert.equal(opened.length,2);
  });
  test(variant + ": media commands require optional access and revocation clears discovery without native calls", async () => {
    const {state,api}=background(variant);await flush();
    assert.equal((await state.request({action:'media_status'})).enabled,false);
    assert.equal((await state.request({action:'configure_media',enabled:true})).ok,false);
    state.granted=true;api.permissions.onAdded.emit({permissions:['webRequest'],origins:['https://*/*','http://*/*']});await flush();
    assert.equal((await state.request({action:'configure_media',enabled:true})).ok,true);
    const details={requestId:'one',tabId:7,type:'xmlhttprequest',method:'GET',url:'https://example.test/clip.mp4',statusCode:200,responseHeaders:[{name:'Content-Type',value:'video/mp4'}]};
    api.webRequest.onBeforeRequest.emit(details);api.webRequest.onHeadersReceived.emit(details);await flush();
    assert.equal((await state.request({action:'media_status'})).items.length,1);
    state.granted=false;api.permissions.onRemoved.emit({permissions:['webRequest']});await flush();
    assert.equal((await state.request({action:'media_status'})).enabled,false);
    assert.deepEqual(Object.keys(state.session).filter(key=>!['mediaDiagnostics','sessionPrepared'].includes(key)),[]);
    assert(!JSON.stringify(state.session).includes('example.test'));assert.equal(state.native.length,0);
  });
  test(variant + ": menus and open pages are prepared once per browser session, not at every worker start", async () => {
    const first = background(variant).state; await flush();
    assert.equal(first.menus, 1); assert.equal(first.session.sessionPrepared, true);
    const next = background(variant, {}, false, '', false, first.session).state; await flush();
    assert.equal(next.menus, 0);
  });
  test(variant + ": page collection and batch commands require their exact extension page", async () => {
    const { state, api } = background(variant);
    await flush();
    for (const [action, page] of [["diagnostics_get", "links.html"], ["diagnostics_clear", "links.html"], ["request_setting_permission", "links.html"], ["scan_page", "links.html"], ["scan_videos", "links.html"], ["page_links_get", "popup.html"],
      ["page_links_submit", "popup.html"], ["page_links_hls", "popup.html"], ["page_links_hls", "links.html#wrong"], ["preview_hls", "popup.html"], ["review_browser_video", "popup.html"], ["review_browser_video", "links.html"], ["add_batch", "links.html"], ["batch_options", "popup.html"], ["browser_login_submit", "popup.html"], ["browser_login_get", "links.html"], ["add_browser_login", "login.html"], ["media_status", "links.html"], ["configure_media", "login.html"], ["review_media", "links.html"], ["clear_media", "links.html"]]) {
      const before = state.native.length;
      let replied = false;
      assert.equal(api.runtime.onMessage.emit({ action, id: "00000000-0000-4000-8000-000000000001" },
        { id: "extension-id", url: "extension://extension-id/" + page }, () => { replied = true; })[0], false);
      await flush();
      assert.equal(state.native.length, before);
      assert.equal(replied, false);
    }
    for (const action of ["diagnostics_get", "diagnostics_clear", "request_setting_permission", "scan_page", "scan_videos", "page_links_get", "page_links_submit", "media_status", "configure_media", "review_media", "clear_media"]) {
      assert.equal(api.runtime.onMessage.emit({ action },
        { id: "extension-id", url: "https://untrusted.test/links.html" }, () => {})[0], false);
    }
  });
  test(variant + ": new users get default capture rules; unmatched downloads and the context menu bypass capture", async () => {
    const { state, api, downloads, item } = background(variant);
    await flush();
    assert.equal(state.values.captureFilters, undefined, "No rules are written before capture is enabled");
    const current = await state.request({ action: "capture_rules_get" });
    // Replies come from the background's VM realm; compare their values.
    assert.deepEqual([...current.rules.types], [...IDMCapture.rules.DEFAULT_TYPES]);
    assert.deepEqual([...current.defaults], [...IDMCapture.rules.DEFAULT_TYPES]);
    state.granted = true; api.permissions.onAdded.emit({ permissions: ["downloads"] }); await flush();
    assert.equal((await state.request({ action: "configure_capture", enabled: true })).ok, true);
    assert.deepEqual(state.values.captureFilters.types, [...IDMCapture.rules.DEFAULT_TYPES]);
    Object.assign(item, { filename: "notes.docx", url: "https://example.test/notes.docx" });
    downloads.onCreated.emit(item); await flush();
    assert.equal(state.cancel, 0); assert(!state.native.some(r => r.action === "capture_prepare"));
    const saved = await state.request({ action: "capture_rules_save", rules: { types: "docx", minSize: "", unit: "MB", sites: "Example.TEST" } });
    assert.equal(saved.ok, true); assert.deepEqual(state.values.captureFilters.sites, ["example.test"]);
    const rejected = await state.request({ action: "capture_rules_save", rules: { types: "bad/x", minSize: "", unit: "MB", sites: "" } });
    assert.equal(rejected.ok, false); assert.deepEqual(state.values.captureFilters.types, ["docx"], "Invalid input never saves");
    downloads.onCreated.emit(item); await flush();
    assert.equal(state.cancel, 0, "Skipped site stays in the browser");
    api.contextMenus.onClicked.emit({ menuItemId: "idm-ex-download", linkUrl: "https://cdn.example.test/notes.docx", pageUrl: "https://example.test/notes" }, { url: "https://example.test/notes" });
    await flush();
    assert.equal(state.native.at(-1).action, "add", "The context menu ignores capture rules");
    assert.equal(state.native.at(-1).source_page, "https://example.test/notes");
    assert.equal(api.runtime.onMessage.emit({ action: "capture_rules_save", rules: {} }, { id: "extension-id", url: "extension://extension-id/links.html" }, () => {})[0], false);
    assert.equal((await state.request({ action: "capture_rules_save", rules: { types: "docx", minSize: "", unit: "MB", sites: "" } })).ok, true);
    downloads.onCreated.emit(item); await flush();
    assert.equal(state.cancel, 1, "The same download is captured once its site is no longer skipped");
  });
  test(variant + ": users who enabled capture before rules existed keep capturing every type", async () => {
    const { state, api, downloads, item } = background(variant, { autoCapture: true });
    state.granted = true; api.permissions.onAdded.emit({ permissions: ["downloads"] }); await flush();
    assert.deepEqual(state.values.captureFilters, { version: 1, types: ["*"], minSizeKB: 0, sites: [] });
    Object.assign(item, { filename: "notes.docx", url: "https://example.test/notes.docx" });
    downloads.onCreated.emit(item); await flush();
    assert.equal(state.cancel, 1);
    const off = background(variant, { autoCapture: false }); await flush();
    assert.equal(off.state.values.captureFilters, undefined);
    const kept = background(variant, { autoCapture: true, captureFilters: { version: 1, types: ["zip"], minSizeKB: 0, sites: [] } }); await flush();
    assert.deepEqual(kept.state.values.captureFilters.types, ["zip"]);
  });
}
