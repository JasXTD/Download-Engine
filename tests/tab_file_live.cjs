// Optional real-Chrome test. Pass Chrome, de-host and the browser_video Rust test
// executable. With no fourth argument it uses only a disposable loopback site.
// An explicit public TikTok permalink compares the app's output with the site's Save.
'use strict';
const fs = require('node:fs/promises'), path = require('node:path'), os = require('node:os');
const {createReadStream, constants} = require('node:fs');
const http = require('node:http'), {once} = require('node:events'), {spawn} = require('node:child_process');
const {randomUUID, createHash} = require('node:crypto'), assert = require('node:assert/strict');
const {chromium} = require(process.env.PLAYWRIGHT_MODULE || 'playwright');

// Run only in a DevTools isolated world. The adapter replaces extension IPC;
// the button, source selection, relay manager, browser fetch and native host are real.
function extensionFixture() {
  const event = () => {const listeners=new Set();return {addListener:f=>listeners.add(f),removeListener:f=>listeners.delete(f),emit:m=>listeners.forEach(f=>f(m))};};
  const port = () => ({onMessage:event(),onDisconnect:event()});
  const onConnect=event(), storage=new Map(), documentId='test-document';
  const tab = () => ({id:1,url:location.href,incognito:false});
  const api = {permissions:{contains:async()=>true},storage:{local:{get:async()=>({})},onChanged:event(),
    session:{get:async k=>({[k]:storage.get(k)}),set:async v=>Object.entries(v).forEach(([k,x])=>storage.set(k,x)),remove:async k=>storage.delete(k)}},
    tabs:{get:async()=>tab(),connect:(_id,{name})=>{
      const local=port(),remote=port();remote.name=name;remote.sender={id:'de-fixture'};
      local.postMessage=m=>queueMicrotask(()=>remote.onMessage.emit(m));
      remote.postMessage=m=>queueMicrotask(()=>local.onMessage.emit(m));
      let closed=false;local.disconnect=remote.disconnect=()=>{if(!closed){closed=true;local.onDisconnect.emit();remote.onDisconnect.emit();}};
      queueMicrotask(()=>onConnect.emit(remote));return local;
    }},scripting:{executeScript:async spec=>[{documentId,frameId:0,result:await spec.func(...(spec.args||[]))}]},
    runtime:{id:'de-fixture',onConnect}};
  const nativePort=port();
  nativePort.postMessage=m=>deFixture(JSON.stringify({native:m}));
  nativePort.disconnect=()=>{};
  globalThis.deNativeReply=m=>nativePort.onMessage.emit(m);
  const relay=new IDMBrowserRelay.Manager({api,connect:()=>nativePort});
  const manager=new IDMPageLinks.Manager({api,relay,native:async m=>{
    if(m.action==='ping')return {capabilities:['tab_download_v1','tiktok_post_fallback_v1']};
    if(m.action!=='review_browser_video')throw Error('Unexpected command');
    deFixture(JSON.stringify({review:m.review}));return {ok:true,preview_id:m.request_id};
  }});
  const buttons=new IDMVideoButtons.Manager({api,pageLinks:manager});
  api.runtime.sendMessage=async m=>{
    if(m.action==='video_button_state')return {ok:true,enabled:true};
    if(m.action!=='on_page_videos')throw Error('Unexpected button action');
    try {return await buttons.open({frameId:0,documentId,tab:tab(),url:location.href},m.tiktokPost,null,m.tiktokPlayer,m.offeredFile);}
    catch(e){deFixture(JSON.stringify({error:e.message}));throw e;}
  };
  globalThis.chrome=api;
}

async function saveReviewedFile(testExe,review,savedFile,{pause=false,queued,expectShortRetry=false}={}) {
  const driver=spawn(testExe,['--exact','--ignored','live_tiktok_playing_file_matches_chrome','--nocapture'],{
    stdio:['pipe','pipe','pipe'],windowsHide:true,env:{...process.env,DE_TAB_TEST_SAVE_TO:savedFile}
  });
  let output='';driver.stdout.on('data',b=>output+=b);driver.stderr.on('data',b=>output+=b);
  const exited=once(driver,'exit'),timer=setTimeout(()=>driver.kill(),120000);
  try {
    driver.stdin.end(JSON.stringify({review,pause,queued,expect_short_retry:expectShortRetry}));
    const [code]=await exited;
    if(code!==0)throw Error(output.replace(/https?:\/\/[^\s"]+/g,'[address]').slice(-1200));
    assert(output.includes('1 passed'));
  } finally {clearTimeout(timer);if(driver.exitCode===null)driver.kill();}
}

async function digestMp4(stream) {
  const h=createHash('sha256');let size=0;
  for await(const chunk of stream){size+=chunk.length;assert(size<=256*1024*1024);h.update(chunk);}
  return {size,sha256:h.digest('hex')};
}

async function main(){
  const [chrome,hostExe,testExe,post,mode,previewDb,previewId]=process.argv.slice(2);
  const feedFixture=mode==='--profile-document';
  const pausedPost=mode==='--paused-retry';
  let queued;
  const extensionDir=process.env.DE_BROWSER_EXTENSION_DIR || 'extension';
  for(const file of [chrome,hostExe,testExe])await fs.access(file);
  if(post)assert.match(post,/^https:\/\/www\.tiktok\.com\/@[\w.]+\/video\/\d{1,25}(?:\?lang=en)?$/);
  if(mode)assert(post && (feedFixture || pausedPost || mode==='--queued-refresh'));
  const canonical=post && new URL(post).origin+new URL(post).pathname;
  if(mode==='--queued-refresh'){
    assert(previewDb && previewId,'Pass the database and ID of the previously previewed job');
    const db=new(require('node:sqlite').DatabaseSync)(previewDb,{readOnly:true});
    try{
      const row=db.prepare('SELECT data FROM jobs WHERE id=?').get(previewId);
      assert(row,'No such previewed job');
      queued=JSON.parse(row.data).hls;
      assert(queued?.tiktok && queued.playlist.source===canonical,'The saved preview must belong to this post');
    }finally{db.close();}
  }
  const selector=post && '[id$="-'+new URL(post).pathname.split('/').pop()+'"] video';
  const token=randomUUID(), root=await fs.mkdtemp(path.join(os.tmpdir(),'de-tab-file-'));
  const sample=Buffer.alloc(4*1024*1024,37);sample.writeUInt32BE(24);sample.write('ftypisom',4);
  const server=http.createServer((req,res)=>{
    if(req.url==='/watch'){res.writeHead(200,{'Content-Type':'text/html','Set-Cookie':'test_session='+token+'; Path=/; HttpOnly; SameSite=Strict'}).end(
      '<!doctype html><title>Local export</title><video style="margin:90px;width:400px;height:260px" preload="metadata" src="/export.mp4"></video><a href="/export.mp4" download="Sample.mp4">Download MP4</a>');return;}
    if(req.url!=='/export.mp4'){res.writeHead(404).end();return;}
    if(req.headers.cookie!=='test_session='+token){res.writeHead(403).end();return;}
    res.writeHead(200,{'Content-Type':'video/mp4','Content-Length':sample.length,'Cache-Control':'no-store'});
    let pos=0;const timer=setInterval(()=>{const end=Math.min(sample.length,pos+32768);res.write(sample.subarray(pos,end));pos=end;if(pos===sample.length){clearInterval(timer);res.end();}},12);
    res.on('close',()=>clearInterval(timer));
  });
  let browser,host,timeout;
  try{
    let pageUrl=post;
    if(!post){server.listen(0,'127.0.0.1');await once(server,'listening');pageUrl='http://127.0.0.1:'+server.address().port+'/watch';
      assert.equal((await fetch(new URL('/export.mp4',pageUrl))).status,403);}
    browser=await chromium.launch({executablePath:chrome,headless:true,chromiumSandbox:true});
    const context=await browser.newContext({viewport:{width:1360,height:820},acceptDownloads:true});
    let page,cdp,review;
    for(const profileDocument of (feedFixture?[true,false]:[false])) {
      page=await context.newPage();await page.goto(pageUrl,{waitUntil:'domcontentloaded',timeout:40000});
      if(post){
        const player=page.locator(selector).first();
        await player.waitFor({timeout:25000});
        if(await page.getByRole('button',{name:'Not now',exact:true}).isVisible())await page.getByRole('button',{name:'Not now',exact:true}).click();
        await player.evaluate(v=>{v.muted=true;v.play().catch(()=>{});});
        await page.waitForFunction(s=>document.querySelector(s)?.readyState>=2,selector);
      }
      cdp=await context.newCDPSession(page);const frame=(await cdp.send('Page.getFrameTree')).frameTree.frame.id;
      const worldName='DownloadEngineFileTest';
      const {executionContextId}=await cdp.send('Page.createIsolatedWorld',{frameId:frame,worldName});
      await cdp.send('Runtime.addBinding',{name:'deFixture',executionContextName:worldName});
      const run=async expression=>{
        const r=await cdp.send('Runtime.evaluate',{expression,contextId:executionContextId,awaitPromise:true,returnByValue:true});
        if(r.exceptionDetails)throw Error('Isolated extension script failed: '+r.exceptionDetails.text);return r.result.value;
      };
      let resolveReview,rejectReview;const reviewReady=new Promise((resolve,reject)=>{resolveReview=resolve;rejectReview=reject;});reviewReady.catch(()=>{});
      host=spawn(hostExe,[],{windowsHide:true,env:{...process.env,DOWNLOAD_ENGINE_HOME:root},stdio:['pipe','pipe','ignore']});
      host.stdin.on('error',rejectReview);host.on('error',rejectReview);
      let bytes=Buffer.alloc(0),responses=Promise.resolve();
      host.stdout.on('data',chunk=>{
        bytes=Buffer.concat([bytes,chunk]);
        while(bytes.length>=4){const n=bytes.readUInt32LE();assert(n>0&&n<=1024*1024);if(bytes.length<n+4)break;
          const m=JSON.parse(bytes.subarray(4,n+4));bytes=bytes.subarray(n+4);
          responses=responses.then(()=>run('deNativeReply('+JSON.stringify(m)+')')).catch(rejectReview);}
      });
      cdp.on('Runtime.bindingCalled',e=>{
        if(e.executionContextId!==executionContextId||e.name!=='deFixture')return;
        const m=JSON.parse(e.payload);
        if(m.review){resolveReview(m.review);return;}if(m.error){rejectReview(Error(m.error));return;}
        const b=Buffer.from(JSON.stringify(m.native)),h=Buffer.alloc(4);h.writeUInt32LE(b.length);host.stdin.write(Buffer.concat([h,b]));
      });
      for(const filename of ['i18n.js','core.js','page-links.js','browser-video-relay.js','video-button-manager.js'])await run(await fs.readFile(path.join(extensionDir,filename),'utf8'));
      if(profileDocument){
        // Reproduce a profile document's missing video-detail scope only in the
        // extension's isolated world. The public permalink, player and Save stay real.
        await run(`const readElement=document.getElementById.bind(document);
          document.getElementById=id=>id==='__UNIVERSAL_DATA_FOR_REHYDRATION__'
            ? {textContent:JSON.stringify({__DEFAULT_SCOPE__:{'webapp.user-detail':{}}})} : readElement(id);`);
      }
      await run('('+extensionFixture.toString()+')()');await run(await fs.readFile(path.join(extensionDir,'video-button.js'),'utf8'));
      // CDP can inspect the closed shadow root without changing production code.
      function button(n){
        if(n.localName==='button'&&n.attributes?.includes('Download video with Download Engine — review first'))return n.nodeId;
        for(const child of [...(n.children||[]),...(n.shadowRoots||[])]){const id=button(child);if(id)return id;}
      }
      if(pausedPost){
        await page.locator(selector).first().evaluate(v=>{v.pause();v.currentTime=0;});
        assert(await page.locator(selector).first().evaluate(v=>v.paused && v.currentTime===0));
      }
      let id;
      for(let n=0;n<30&&!id;n++){id=button((await cdp.send('DOM.getDocument',{depth:-1,pierce:true})).root);if(!id)await page.waitForTimeout(150);}
      assert(id,'Missing blue button');const box=(await cdp.send('DOM.getBoxModel',{nodeId:id})).model.border;
      await page.mouse.click((box[0]+box[4])/2,(box[1]+box[5])/2);
      timeout=setTimeout(()=>rejectReview(Error('Blue button review timed out')),20000);
      review=await reviewReady;clearTimeout(timeout);
      if(profileDocument){
        assert.equal(review.offered_file,undefined,'An anonymous public lookup must not offer a session-specific download');
        assert.equal(review.tiktok_post_fallback,canonical);
        pageUrl=review.tiktok_post_fallback; // The destination of the desktop’s explicit recovery link.
        await page.close();host.stdin.end();host.kill();
      }
    }
    assert(review.offered_file,'The selected page did not offer an eligible MP4');
    // Complete the ordinary app transfer before using TikTok's Download menu
    // even once. Otherwise the reference download can hide a missing permission.
    const savedFile=path.join(root,'engine-result.mp4');
    await saveReviewedFile(testExe,review,savedFile,{pause:!post,queued});
    let size=sample.length,sha256=createHash('sha256').update(sample).digest('hex');
    if(post){
      assert.equal(review.offered_file.post,canonical);
      const player=page.locator(selector).first();
      const own=page.locator('[data-e2e="context-menu"] [data-e2e="right-click-menu-popover_download-video"]');
      const showOfficialMenu=async()=>{for(let attempt=0;attempt<3;attempt++){
        await player.scrollIntoViewIfNeeded();
        const b=await player.boundingBox();await page.mouse.click(b.x+b.width*.4,b.y+b.height*.6,{button:'right'});
        if(await own.waitFor({timeout:3500}).then(()=>true,()=>false))return;
        await page.keyboard.press('Escape');
      }throw Error('The current player did not display its Download command');};
      await showOfficialMenu();
      const pending=page.waitForEvent('download',{timeout:45000});await own.click();
      const download=await pending;({size,sha256}=await digestMp4(await download.createReadStream()));await download.delete();
    }
    assert.equal((await fs.stat(savedFile)).size,size);
    assert.deepEqual(await digestMp4(createReadStream(savedFile)),{size,sha256});
    if(process.env.DE_TAB_TEST_SAVE_TO)await fs.copyFile(savedFile,process.env.DE_TAB_TEST_SAVE_TO,constants.COPYFILE_EXCL);
    console.log((queued?'Public clip after a failed queued refresh':feedFixture?'Public clip with missing profile post details':pausedPost?'Public clip from a paused player':post?'Public clip':'Loopback with pause/resume')+' verified '+size+' bytes, SHA-256 '+sha256);
  }finally{
    clearTimeout(timeout);host?.stdin.end();host?.kill();
    if(browser)await browser.close();if(server.listening){server.closeAllConnections();await new Promise(r=>server.close(r));}
    if(path.dirname(root)===os.tmpdir()&&path.basename(root).startsWith('de-tab-file-'))await fs.rm(root,{recursive:true,force:true,maxRetries:3});
  }
}
if (require.main===module) main().catch(e=>{console.error(String(e.message).replace(/https?:\/\/[^\s"]+/g,'[address]'));process.exitCode=1;});
module.exports={saveReviewedFile,digestMp4};
