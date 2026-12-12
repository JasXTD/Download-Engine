// Opt-in live check. Run with Chrome, de-host, the browser_video Rust test
// executable and a source or staged extension directory. Requires Playwright.
// Chrome uses a disposable profile and the app uses a disposable download queue.
// --explore-visible <permalink> accepts the exact tile in TikTok's Explore UI.
// A direct navigation to the permalink cannot satisfy the scroll check.
'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs/promises'), {createReadStream} = require('node:fs');
const os = require('node:os'), path = require('node:path');
const {spawn, spawnSync} = require('node:child_process');
const {createHash} = require('node:crypto');
const {chromium} = require(process.env.PLAYWRIGHT_MODULE || 'playwright');
const {digestMp4, saveReviewedFile} = require('./tab_file_live.cjs');

function frame(message) {
  const bytes=Buffer.from(JSON.stringify(message)), length=Buffer.alloc(4);
  length.writeUInt32LE(bytes.length);
  return Buffer.concat([length,bytes]);
}

// Run this DOM check in the ordinary site page. It uses only the visible
// player, independently of the extension's card metadata and source selection.
function playingId({except, only} = {}) {
  // Explore keeps the grid mounted behind the visible video dialog.
  const dialog=Array.from(document.querySelectorAll('[role="dialog"][aria-modal="true"]'))
    .find(d=>d.getClientRects().length && d.querySelector('[data-e2e="browse-video"]'));
  for (const v of (dialog || document).querySelectorAll('[id^="xgwrapper-"] video')) {
    const r=v.getBoundingClientRect();
    const id=v.closest('[id^="xgwrapper-"]').id.split('-').pop();
    if (id!==except && (!only || id===only) &&
        r.top<innerHeight/2 && r.bottom>innerHeight/2 && r.right>0 && r.left<innerWidth &&
        r.width>180 && !v.paused && v.readyState>=2) return id;
  }
}

async function scrollToNextClip(page, from) {
  const selector='[id^="xgwrapper-"][id$="-'+from+'"] video:visible';
  const modal=page.locator('[role="dialog"][aria-modal="true"]:visible');
  const rect=await ((await modal.locator(selector).count())?modal:page).locator(selector).first().boundingBox();
  await page.mouse.move(rect.x+rect.width/2,rect.y+rect.height/2);
  await page.mouse.wheel(0,850);
  const different = () => page.waitForFunction(playingId, {except:from}, {timeout:7000});
  const changed = await different().catch(async error=>{
    // The wheel can land on a card without a playing video (e.g. a photo).
    if(error.name!=='TimeoutError')throw error;
    await page.keyboard.press('ArrowDown');
    return different();
  });
  return changed.jsonValue();
}

async function waitForVerification(page, assisted) {
  const barrier=page.locator('.captcha-verify-container:visible, iframe[src*="captcha"]:visible').first();
  if (!await barrier.isVisible()) return;
  if (!assisted) throw Error('TikTok is showing a verification dialog over the player. The live download was not tested.');
  console.log('TikTok verification is visible. Waiting for you to finish it in the test Chrome window.');
  await barrier.waitFor({state:'hidden',timeout:15*60*1000});
}

// Keep the public site, player, bytes and Save command live. Model the stale
// startup script seen after scrolling and refuse only the optional HTML read.
async function refuseClickedLookup(page, id, previous, status=403) {
  const madeStale=await page.evaluate(({id,previous})=>{
    const script=document.getElementById('__UNIVERSAL_DATA_FOR_REHYDRATION__');
    if(!script)return false;
    const data=JSON.parse(script.textContent),item=data.__DEFAULT_SCOPE__?.['webapp.video-detail']?.itemInfo?.itemStruct;
    if(item?.id!==id)return false;
    item.id=previous;
    script.textContent=JSON.stringify(data);
    return true;
  },{id,previous});
  let refusals=0;
  await page.route(url=>url.origin==='https://www.tiktok.com' && url.pathname.endsWith('/video/'+id),route=>{
    const request=route.request();
    if(request.method()==='GET' && request.resourceType()==='fetch' && !request.isNavigationRequest()){
      refusals++;
      return route.fulfill({status,contentType:'text/html',body:'Post metadata unavailable'});
    }
    return route.continue();
  });
  return {madeStale,status,count:()=>refusals};
}

async function blueButton(page, previousButton = null) {
  const session = await page.context().newCDPSession(page);
  function find(node) {
    if (node.backendNodeId !== previousButton && node.localName === 'button' &&
        node.attributes?.includes('Download video with Download Engine — review first')) return node;
    for (const child of [...(node.children || []), ...(node.shadowRoots || [])]) {
      const id = find(child);
      if (id) return id;
    }
  }
  for (let i = 0; i < 35; i++) {
    const button = find((await session.send('DOM.getDocument', {depth:-1, pierce:true})).root);
    if(button) {
      try {
        const box=(await session.send('DOM.getBoxModel',{nodeId:button.nodeId})).model.border;
        return {session,button:button.nodeId,backendId:button.backendNodeId,x:(box[0]+box[4])/2,y:(box[1]+box[5])/2};
      } catch(error) {
        // The feed may replace its DOM node between inspection and hit testing.
        // Retry selecting the button only before issuing the single real click.
        if(!/Could not find node|Could not compute box model/.test(error.message))throw error;
      }
    }
    await page.waitForTimeout(120);
  }
  await session.detach();
  assert.fail('Missing blue button on the selected player');
}

async function openSiteDownload(page, id) {
  // The menu shell can remain mounted after TikTok removes the visible commands.
  await page.waitForFunction(()=>!Array.from(document.querySelectorAll('[data-e2e="context-menu"]')).some(menu=>
    menu.getClientRects().length && getComputedStyle(menu).visibility==='visible' && menu.innerText.trim()),null,{timeout:4000});
  const point=await page.evaluate(id=>{
    for(const video of document.querySelectorAll('[id^="xgwrapper-"] video')){
      const wrapper=video.closest('[id^="xgwrapper-"]'),r=video.getBoundingClientRect();
      if(wrapper.id.split('-').pop()!==id || r.top>=innerHeight/2 || r.bottom<=innerHeight/2 || r.width<=180)continue;
      const left=Math.max(0,r.left),top=Math.max(0,r.top),w=Math.min(innerWidth,r.right)-left,h=Math.min(innerHeight,r.bottom)-top;
      if(w>0 && h>0)return {x:left+w*.4,y:top+h*.6};
    }
  },id);
  assert(point,'The selected post must have a visible player for the independent site download');
  await page.mouse.click(point.x,point.y,{button:'right'});
  const save=page.locator('[data-e2e="context-menu"] [data-e2e="right-click-menu-popover_download-video"]:visible');
  await save.waitFor({timeout:5000});
  return save;
}

async function siteFileFromPost(browser,post,id,compare=null) {
  const reference=await browser.newContext({viewport:{width:1360,height:820},acceptDownloads:true});
  try {
    const page=await reference.newPage();
    await page.goto(post,{waitUntil:'domcontentloaded',timeout:45000});
    const dismiss=page.getByRole('button',{name:'Not now',exact:true});
    if(await dismiss.isVisible())await dismiss.click();
    assert.equal(await (await page.waitForFunction(playingId,{only:id},{timeout:15000})).jsonValue(),id);
    const command=await openSiteDownload(page,id);
    if(!await command.isEnabled() || await command.getAttribute('aria-disabled')==='true')return null;
    const responses=[];
    if(compare) page.on('response',response=>{if(responses.length<32)responses.push(response);});
    const [file]=await Promise.all([page.waitForEvent('download',{timeout:45000}),command.click({timeout:5000})]);
    try {
      const result=await digestMp4(await file.createReadStream());
      if(compare) {
        const saved=new URL(file.url()),offered=new URL(compare.offered);
        compare.result={blob:saved.protocol==='blob:',sameAddress:saved.href===offered.href,
          samePath:saved.origin===offered.origin && saved.pathname===offered.pathname,media:[]};
        for(const response of responses) {
          if(!/^(video\/|application\/octet-stream)/i.test(await response.headerValue('content-type')||''))continue;
          const request=response.request(),url=new URL(response.url());
          compare.result.media.push({status:response.status(),range:!!(await request.headerValue('range')),
            length:Number(await response.headerValue('content-length'))||null,
            samePath:url.origin===offered.origin && url.pathname===offered.pathname});
        }
      }
      return result;
    } finally {await file.delete();}
  } finally {await reference.close();}
}

// Separate selection coverage from file validation. Review ten consecutive
// public clips in one real tab, and compare up to two complete transfers.
async function samplePublicFeed(page, worker, driver, root, first, transport, limit) {
  const opened = new Set(), seen = new Set([first]);
  const onPage = tab => opened.add(tab);
  const context=page.context(), documentStart=await page.evaluate(()=>performance.timeOrigin);
  let current=first, transfers=0, failed=0, reviewed=0;
  context.on('page',onPage);
  try {
    for(let i=0;i<limit;i++) {
      try { current=await scrollToNextClip(page,current); }
      catch(error) {
        if(error.name!=='TimeoutError' || !reviewed) throw error;
        console.log(JSON.stringify({reviewed,transferAttempts:transfers,stop:'no_next_playing_video'}));
        break;
      }
      assert(!seen.has(current),'The feed repeated a clip');seen.add(current);
      await worker.evaluate(()=>{reviews.length=0;globalThis.selection=null;globalThis.clicks=0;});
      const {session,button,x,y}=await blueButton(page);
      try {
        await page.mouse.click(x,y);
        let state,title;
        for(let attempt=0;attempt<80;attempt++) {
          const {attributes}=await session.send('DOM.getAttributes',{nodeId:button});
          state=attributes[attributes.indexOf('data-state')+1];
          title=attributes[attributes.indexOf('title')+1] || '';
          if(['ok','err','unavailable'].includes(state))break;
          await page.waitForTimeout(100);
        }
        const {review,reason,clicks}=await worker.evaluate(()=>({
          review:reviews[0],reason:globalThis.selection?.reason,clicks:globalThis.clicks}));
        assert(clicks<=1,'A click must never dispatch twice');
        assert(['ok','err','unavailable'].includes(state),'The button did not finish');
        const post=review?.offered_file?.post || review?.tiktok_post_fallback || review?.tiktok_playing_post;
        if(review)assert.equal(post?.split('/').pop(),current,'The review must identify the selected clip');
        const outcome={clip:i+1,button:state,reason,route:review?.offered_file?'tab_file':review?'post_lookup':'no_review'};
        if(state==='err') outcome.error=/page changed/i.test(title)?'player_changed':/No supported video/i.test(title)?'unmatched':
          /already opening/i.test(title)?'busy':/extension|connect/i.test(title)?'connection':'other';
        if(review?.offered_file && transfers<2) {
          transfers++;
          const requests=new Map();
          transport.observe=m=>{
            if(!['head','chunk','end','failed'].includes(m.kind))return;
            if(!requests.has(m.id))requests.set(m.id,{receivedBytes:0});
            const wire=requests.get(m.id);
            if(m.kind==='head'){
              wire.status=m.status;
              const length=new Map(m.headers).get('content-length');
              if(length!==undefined)wire.expectedBytes=Number(length);
            }
            if(m.kind==='chunk')wire.receivedBytes+=Buffer.byteLength(m.data,'base64');
            if(m.kind==='end' || m.kind==='failed')wire.terminal=m.kind;
            if(m.kind==='failed' && ['network','timeout','download_permission','unsupported','cancelled','protocol','http','too_large'].includes(m.reason))wire.reason=m.reason;
          };
          const file=path.join(root,'feed-sample-'+i+'.mp4');
          let actual, response;
          const ids=new Set(), network={};
          const requested=e=>{if(e.request.method==='GET' && e.request.url===review.offered_file.url)ids.add(e.requestId);};
          const headers=e=>{if(ids.has(e.requestId) && Number.isInteger(e.statusCode))network.http=e.statusCode;};
          const failedLoad=e=>{
            if(!ids.has(e.requestId))return;
            if(/^net::ERR_[A-Z0-9_]{1,64}$/.test(e.errorText))network.failure=e.errorText;
            if(e.corsErrorStatus)network.cors=true;
          };
          await session.send('Network.enable');
          session.on('Network.requestWillBeSent',requested);
          session.on('Network.responseReceivedExtraInfo',headers);
          session.on('Network.loadingFailed',failedLoad);
          const observeResponse=r=>{
            if(r.url()===review.offered_file.url && r.request().resourceType()==='fetch') response=r;
          };
          page.on('response',observeResponse);
          try {
            await saveReviewedFile(driver,review,file);
            actual=await digestMp4(createReadStream(file));
            outcome.savedBytes=actual.size;
          } catch(error) {
            failed++;
            outcome.failed=error.message.includes('before its advertised size')?'short_body':
              error.message.includes('connection ended')?'connection_closed':'transfer_failed';
          } finally {
            transport.observe=null;page.off('response',observeResponse);
            session.off('Network.requestWillBeSent',requested);
            session.off('Network.responseReceivedExtraInfo',headers);
            session.off('Network.loadingFailed',failedLoad);
          }
          outcome.requests=[...requests.values()];
          if(Object.keys(network).length)outcome.network=network;
          if(response) {
            const encoding=await response.headerValue('content-encoding');
            outcome.browser={serviceWorker:response.fromServiceWorker(),encoded:!!encoding && encoding!=='identity',
              partial:!!(await response.headerValue('content-range'))};
            const sizes=await response.request().sizes().catch(()=>null);
            if(sizes) outcome.browser.wireBytes=sizes.responseBodySize;
          }
          let command;
          try {command=await openSiteDownload(page,current);}
          catch(error){if(error.name!=='TimeoutError')throw error;}
          if(command) {
            const [reference]=await Promise.all([page.waitForEvent('download',{timeout:45000}),command.click()]);
            try {
              const expected=await digestMp4(await reference.createReadStream());outcome.siteBytes=expected.size;
              if(actual){assert.deepEqual(actual,expected);outcome.siteBytesMatch=true;}
            }
            finally {await reference.delete();}
          } else {
            outcome.siteCommandVisible=false;await page.keyboard.press('Escape');
            // A feed overlay can cover the video. Compare the user's normal
            // Download command on the same public post in an independent profile.
            try {
              const compare={offered:review.offered_file.url};
              const reference=await siteFileFromPost(context.browser(),review.offered_file.post,current,compare);
              if(reference) {
                outcome.postSiteBytes=reference.size;
                outcome.postDownload=compare.result;
                if(actual){assert.deepEqual(actual,reference);outcome.siteBytesMatch=true;}
              } else outcome.postSiteDownload=false;
            } catch(error) {if(error.name!=='TimeoutError')throw error;outcome.postSiteDownload=false;}
          }
          if(actual)await fs.unlink(file);
        } else if(!review?.offered_file) {
          try {
            const command=await openSiteDownload(page,current);
            outcome.siteCommandVisible=await command.isEnabled() && await command.getAttribute('aria-disabled')!=='true';
          } catch(error) {
            if(error.name!=='TimeoutError')throw error;
            outcome.siteCommandVisible=false;
          } finally {await page.keyboard.press('Escape');}
        }
        console.log(JSON.stringify(outcome));reviewed++;
        assert.equal(opened.size,0);assert.equal(await page.evaluate(()=>performance.timeOrigin),documentStart);
      } finally {await session.detach();}
    }
    assert.equal(failed,0,'One or more selected public MP4s did not transfer completely');
  } finally {context.off('page',onPage);}
}

// Reproduce a scrolled modal whose inline data still names the old clip. All
// site responses in this case are local, including the refused permalink.
async function checkRefusedPermalink(context, worker, ffmpeg, driver, root, scenario, transport) {
  const feedPage = ['feed-setting','feed-no-record','short-then-scroll'].includes(scenario);
  const explore = scenario.startsWith('explore');
  const emptyPageDetails = scenario.startsWith('explore-missing-details');
  const missingItem = scenario.endsWith('no-record');
  const scrollDuringTransfer = scenario === 'scroll-during-transfer';
  const shortResponse = scenario.startsWith('short-then-');
  const first = feedPage ? 'https://www.tiktok.com/foryou' : 'https://www.tiktok.com/@fixture/video/11';
  const selected = 'https://www.tiktok.com/@fixture/video/22';
  const feed = explore ? selected : feedPage ? first : first + '?modal_id=22';
  // Explore preloads neighbors. A successful HTTP response alone cannot identify
  // which of those files belongs to the user's click.
  const neighbors=Array.from({length:7},(_,i)=>'/neighbor-'+i+'.mp4');
  const hasExport = (explore && !missingItem) || scrollDuringTransfer || shortResponse || ['menu','setting','feed-setting'].includes(scenario);
  const samples=new Map();
  for(const [id,color] of [['11','red'],['22','blue']]) {
    const video=spawnSync(ffmpeg,['-v','error','-nostdin','-f','lavfi','-i','color='+color+':s=64x64:r=5:d=2',
      '-c:v','libx264','-threads','1','-movflags','frag_keyframe+empty_moov','-f','mp4','pipe:1'],{windowsHide:true});
    assert.equal(video.status,0,'Bundled FFmpeg must generate the local clip');
    if (scrollDuringTransfer) {
      // A valid MP4 free-space box keeps the response open over several native reads.
      const box=Buffer.alloc(512*1024);box.writeUInt32BE(box.length);box.write('free',4);
      samples.set(id,Buffer.concat([video.stdout,box]));
    } else samples.set(id,video.stdout);
  }
  const cards=[...samples.keys()].map(id=>'<article'+(explore?'':' data-e2e="recommend-list-item-container"')+'><div><section data-e2e="'+(explore?'browse-video':'feed-video')+'">'+
    '<div id="xgwrapper-0-'+id+'"><video loop muted autoplay src="/fixture-'+id+'.mp4"></video></div>'+
    '</section></div><a href="/@fixture/video/'+id+'">Open post</a></article>').join('');
  const detail=emptyPageDetails ? {} : {itemInfo:{itemStruct:{id:'11'}}};
  const metadata=JSON.stringify({__DEFAULT_SCOPE__:{'webapp.video-detail':detail}});
  let permalinkReads = 0, newTabs = 0, fileRequests=0;
  const route = async r => {
    if(explore && neighbors.includes(new URL(r.request().url()).pathname)) {
      return r.fulfill({contentType:'video/mp4',body:samples.get('11')});
    }
    switch (r.request().url()) {
    case first: return r.fulfill({contentType:'text/html', body:
      '<script type="application/json" id="__UNIVERSAL_DATA_FOR_REHYDRATION__">'+metadata+'</script>' +
      '<style>body{margin:0}article{height:100vh;display:grid;place-content:center}video{width:450px;height:350px}</style>'+
      (explore?'<div role="dialog" aria-modal="true"><div><button data-e2e="browse-close">Close</button>'+cards+'</div></div>':cards)});
    case 'https://www.tiktok.com/fixture-11.mp4':
    case 'https://www.tiktok.com/fixture-22.mp4': {
      const id=r.request().url().includes('22.mp4')?'22':'11';
      const full=samples.get(id);
      let body=full;
      if(shortResponse && id==='22' && r.request().resourceType()==='fetch') {
        fileRequests++;
        if(fileRequests===1)body=full.subarray(0,128);
        else if(scenario==='short-then-changed'){body=Buffer.from(full);body[40]^=1;}
      }
      return r.fulfill({headers:{'content-type':'video/mp4','content-length':String(full.length)},body});
    }
    case selected:
      if (!r.request().isNavigationRequest()) permalinkReads++;
      return r.fulfill({status:explore?200:403, contentType:'text/html', body:'<html><title>No post details</title></html>'});
    default: return r.abort();
    }
  };
  const page = await context.newPage();
  const countTab = () => { newTabs++; };
  await context.route('https://www.tiktok.com/**', route);
  context.on('page', countTab);
  try {
    await page.goto(first);
    const navigation = await page.evaluate(({first,feed,scenario,feedPage,explore,missingItem}) => {
      // As in TikTok's single-post layout, only the component around a
      // particular player supplies its item. Preloaded neighbours have their own.
      for(const section of document.querySelectorAll('section')) {
        const video=section.querySelector('video'),id=video.parentElement.id.split('-').pop();
        if(missingItem && id==='22') continue;
        const item={id,author:'fixture',video:{downloadAddr:video.src}};
        if(scenario==='setting' || scenario==='scroll-during-transfer' || scenario.startsWith('short-then-') || feedPage) item.videoControl={allowDownload:true};
        const owner=explore ? section.closest('[role="dialog"]').firstElementChild : feedPage ? section.closest('article') : section.parentElement;
        if(!owner.__reactProps$fixture)Object.defineProperty(owner,'__reactProps$fixture',{enumerable:true,value:{children:[]}});
        owner.__reactProps$fixture.children.push({props:{item}});
        video.oncontextmenu=event=>{
          event.preventDefault();
          const menu=document.createElement('div');
          menu.dataset.e2e='context-menu';
          menu.style.cssText='position:fixed;top:4px;left:4px';
          menu.innerHTML=scenario==='menu' || explore ? '<button data-e2e="right-click-menu-popover_download-video">Download video</button>' : '<button>Copy link</button>';
          document.body.append(menu);
        };
      }
      document.addEventListener('keydown',e=>{if(e.key==='Escape')document.querySelector('[data-e2e="context-menu"]')?.remove();});
      window.addEventListener('scroll',()=>{
        const visiblePost=scrollY>innerHeight/2 ? feed : first;
        if(location.href!==visiblePost) history.pushState(null,'',visiblePost);
      });
      return performance.timeOrigin;
    }, {first,feed,scenario,feedPage,explore,missingItem});
    assert.equal(await (await page.waitForFunction(playingId)).jsonValue(),'11');
    const previousButton=await blueButton(page);
    assert.equal(await scrollToNextClip(page,'11'),'22');
    await page.waitForURL(feed);
    async function captureMedia(files) {
      await page.evaluate(async paths=>{
        for(const path of paths){
          const response=await fetch(path,{cache:'no-store'});
          if(response.status!==200 || !(await response.arrayBuffer()).byteLength) throw Error('Missing local test media');
        }
      },files);
      const urls=files.map(path=>new URL(path,feed).href);
      let captured=0;
      for(let attempt=0;attempt<50 && captured!==urls.length;attempt++) {
        captured=await worker.evaluate(async({feed,urls})=>{
          const [tab]=await chrome.tabs.query({url:feed});
          const key='media-tab:'+tab.id, record=(await chrome.storage.session.get(key))[key];
          return record?.url===feed?urls.filter(url=>record.items.some(item=>item.url===url)).length:0;
        },{feed,urls});
        if(captured!==urls.length) await page.waitForTimeout(50);
      }
      assert.equal(captured,files.length,'Chrome must record each requested fixture response');
    }
    const mediaFiles=[...neighbors];
    mediaFiles.splice(3,0,'/fixture-22.mp4');
    if(explore) await captureMedia(emptyPageDetails ? mediaFiles.slice(0,6) : mediaFiles);
    const {session,button,x,y}=await blueButton(page,previousButton.backendId);
    await page.mouse.click(x, y);
    let review,buttonState;
    for (let i = 0; i < 80 && !review && !newTabs; i++) {
      review = await worker.evaluate(() => reviews[0]);
      const {attributes}=await session.send('DOM.getAttributes',{nodeId:button});
      buttonState=attributes[attributes.indexOf('data-state')+1];
      if(buttonState==='unavailable' || buttonState==='err') break;
      if (!review) await page.waitForTimeout(100);
    }
    const unavailable=buttonState==='unavailable', unmatched=scenario==='feed-no-record' && buttonState==='err';
    // This was the order in the reported failure. Late preloads cannot supply the missing post identity.
    if(emptyPageDetails) await captureMedia(mediaFiles.slice(6));
    assert.equal(newTabs, 0, 'A refused post lookup must not create even an inactive tab');
    if(!review && !unavailable && !unmatched) {
      const node=await session.send('DOM.resolveNode',{nodeId:button}).catch(()=>null);
      const title=node && await session.send('Runtime.callFunctionOn',{objectId:node.object.objectId,functionDeclaration:'function(){return this.title}',returnByValue:true});
      const diagnostics=await worker.evaluate(async()=>({
        clicks,selection:globalThis.selection,events:((await chrome.storage.session.get('mediaDiagnostics')).mediaDiagnostics||[]).slice(-8)
          .map(row=>[row.event,row.fields?.reason])
      }));
      throw Error('No review after fixture scroll ('+scenario+'); lookup count '+permalinkReads+', button '+
        (title?.result.value||'replaced')+', '+JSON.stringify(diagnostics));
    }
    assert.equal(permalinkReads,missingItem && !feedPage?1:0,
      'Unexpected public lookup; review='+ (review?.offered_file?'file':review?.tiktok_post_fallback?'post only':'none')+
      ', selection='+JSON.stringify(await worker.evaluate(()=>selection)));
    assert.equal(unavailable,scenario==='unavailable');
    assert.equal(unmatched,scenario==='feed-no-record');
    if(review) {
      assert.equal(review.page_url,feed);
      assert.deepEqual(review.items, [], 'The other preloaded files do not belong to this click');
    }
    if(hasExport){
      assert.equal(review.offered_file?.post,selected);assert.equal(review.offered_file.filename,'TikTok 22.mp4');
      assert.equal(review.tiktok_post_fallback,undefined);
      const saved=path.join(root,scenario+'-selected-blue-clip.mp4');
      let chunks=0;
      const scrollBack=async()=>{
        await page.mouse.wheel(0,-1000);
        await page.waitForURL(first,{timeout:5000});
        assert.equal(await (await page.waitForFunction(playingId,{only:'11'},{timeout:5000})).jsonValue(),'11');
      };
      if(scrollDuringTransfer) transport.onChunk=async()=>{if(++chunks===2)await scrollBack();};
      if(scenario==='short-then-scroll')transport.onEnd=scrollBack;
      const rejected=scenario==='short-then-changed' || scenario==='short-then-scroll';
      try {
        const transfer=saveReviewedFile(driver,review,saved,{expectShortRetry:shortResponse});
        if(rejected) {
          await assert.rejects(transfer,scenario==='short-then-scroll'?/site no longer confirms this download/:/remote file differs from the saved bytes/);
          await assert.rejects(fs.access(saved),{code:'ENOENT'});
        } else await transfer;
      }
      finally { transport.onChunk=null;transport.onEnd=null; }
      if(shortResponse)assert.equal(fileRequests,scenario==='short-then-scroll'?1:2,'A retry can reach the server only for a still-approved clip');
      if(scrollDuringTransfer) assert(chunks>2,'the selected MP4 must keep transferring after moving to the other clip');
      if(!rejected){
        const result=await digestMp4(createReadStream(saved));
        const hash=id=>createHash('sha256').update(samples.get(id)).digest('hex');
        assert.equal(result.sha256,hash('22'));assert.notEqual(result.sha256,hash('11'));assert.equal(result.size,samples.get('22').length);
      }
    } else if(unavailable || unmatched) {
      assert.equal(review,undefined,'An unidentified or unavailable clip cannot open a desktop review');
      if(unmatched) assert.equal(await worker.evaluate(()=>selection.reason),'wrong_video');
    } else {
      assert.equal(review.tiktok_post_fallback,selected);assert.equal(review.offered_file,undefined);
      if(explore)assert.deepEqual(await worker.evaluate(()=>selection),{reason:emptyPageDetails?'post_details_missing':'wrong_video',lookup:200,offered:false});
    }
    assert.equal(await worker.evaluate(() => clicks), 1);
    assert.equal(page.url(), scrollDuringTransfer ? first : feed);
    assert.equal(await page.evaluate(() => performance.timeOrigin), navigation);
    assert.equal(newTabs,0);
    console.log('Scrolled fixture ('+scenario+(explore?', eight recorded media responses':'')+'), one blue click, zero new tabs or reloads: '+
      (scenario==='short-then-scroll'?'retry stopped after scrolling; no second file request':
        scenario==='short-then-changed'?'changed retry refused; no file published':hasExport?'saved MP4 matched clicked clip byte for byte':unavailable?'Unavailable in the tab; no desktop job':
        unmatched?'wrong_video logged; no neighbor offered':'only the selected post offered'));
  } finally {
    await page.close();
    context.off('page', countTab);
    await context.unroute('https://www.tiktok.com/**', route);
  }
}

async function run() {
  const [chrome,host,driver,source='extension',mode,argument]=process.argv.slice(2);
  const post=mode==='--feed-sample'?undefined:argument;
  const limit=mode==='--feed-sample' && argument!==undefined?Number(argument):10;
  assert(Number.isInteger(limit) && limit>=1 && limit<=10,'Expected from one to ten public feed clips');
  const scrollBack=mode==='--scrolled-post';
  const assisted=mode==='--explore-visible', explore=assisted || mode==='--explore';
  const directMode=scrollBack || ['--failed-post','--retained-menu-post','--fresh-post'].includes(mode);
  assert(!mode || directMode || explore || ['--stale-only','--failed-feed','--feed-sample'].includes(mode));
  const scenarios=['no-record','menu','setting','feed-setting','feed-no-record','explore','explore-no-record','explore-missing-details','explore-missing-details-no-record','unavailable','scroll-during-transfer','short-then-complete','short-then-changed','short-then-scroll'];
  if(directMode || (explore && post))assert.match(post||'',/^https:\/\/www\.tiktok\.com\/@[\w.]+\/video\/\d{1,25}$/);
  else if(mode==='--stale-only' && post)assert(scenarios.includes(post),'Unknown fixture scenario');
  else assert.equal(post,undefined);
  const ffmpeg=process.env.DE_TEST_FFMPEG || path.resolve('tools','ffmpeg',process.platform==='win32'?'ffmpeg.exe':'ffmpeg');
  for(const file of [chrome,host,driver])await fs.access(file);
  const root=await fs.mkdtemp(path.join(os.tmpdir(),'de-feed-check-'));
  const env={...process.env,DOWNLOAD_ENGINE_HOME:path.join(root,'app')};
  let context,pipeError;
  const hosts=new Map();
  const transport={onChunk:null,observe:null};
  try {
    const extension=path.join(root,'extension');
    await fs.cp(source,extension,{recursive:true});
    try {await fs.access(path.join(extension,'manifest.json'));}
    catch {await fs.copyFile(path.join(extension,'manifest.chromium.json'),path.join(extension,'manifest.json'));}
    await fs.writeFile(path.join(extension,'feed-qa.html'),'<!doctype html><title>Test native connection</title>',{flag:'wx'});
    const ping=spawnSync(host,[],{env,input:frame({action:'ping'}),windowsHide:true,timeout:15000});
    assert.equal(ping.status,0,'The isolated native host must answer ping');
    const caps=JSON.parse(ping.stdout.subarray(4)).capabilities;
    context=await chromium.launchPersistentContext(path.join(root,'profile'),{executablePath:chrome,headless:!assisted,chromiumSandbox:true,
      ignoreDefaultArgs:['--disable-extensions'],args:['--enable-unsafe-extension-debugging'],viewport:{width:1360,height:820},acceptDownloads:true});
    const cdp=await context.browser().newBrowserCDPSession();
    const {id}=await cdp.send('Extensions.loadUnpacked',{path:extension});
    const worker=context.serviceWorkers().find(w=>w.url().startsWith('chrome-extension://'+id+'/')) ||
      await context.waitForEvent('serviceworker',{predicate:w=>w.url().startsWith('chrome-extension://'+id+'/')});
    // Only native process discovery is adapted. Real extension messaging,
    // content and page worlds, review, native port and transfer run normally.
    const bridge=await context.newPage();await bridge.goto('chrome-extension://'+id+'/feed-qa.html');
    // A real connectNative port owns a separate process and stdin lifetime.
    await bridge.exposeFunction('writeTestFrame',async(key,message)=>{
      let child=hosts.get(key);
      if (!child) {
        child=spawn(host,[],{env,stdio:['pipe','pipe','ignore'],windowsHide:true});
        hosts.set(key,child);
        let bytes=Buffer.alloc(0),pending=Promise.resolve();
        child.stdin.on('error',e=>{if(hosts.has(key))pipeError=e;});
        child.stdout.on('data',chunk=>{
          bytes=Buffer.concat([bytes,chunk]);
          while(bytes.length>=4){
            const n=bytes.readUInt32LE();assert(n>0 && n<=1024*1024);if(bytes.length<4+n)break;
            const reply=JSON.parse(bytes.subarray(4,4+n));bytes=bytes.subarray(4+n);
            pending=pending.then(()=>bridge.evaluate(([key,reply])=>globalThis.testPorts.get(key)?.postMessage(reply),[key,reply]))
              .catch(e=>{if(hosts.has(key))pipeError=e;});
          }
        });
      }
      transport.observe?.(message);
      if(transport.onChunk && message.kind==='chunk') await transport.onChunk();
      if(transport.onEnd && message.kind==='end') await transport.onEnd();
      child.stdin.write(frame(message));
    });
    await bridge.exposeFunction('closeTestHost',key=>{
      const child=hosts.get(key);hosts.delete(key);child?.stdin.end();
    });
    await bridge.evaluate(()=>{
      globalThis.testPorts=new Map();
      chrome.runtime.onConnect.addListener(port=>{
        if(port.name!=='test-native' || port.sender.id!==chrome.runtime.id)return;
        const key=crypto.randomUUID();testPorts.set(key,port);
        let sent=Promise.resolve();
        port.onMessage.addListener(m=>{sent=sent.then(()=>writeTestFrame(key,m));});
        port.onDisconnect.addListener(()=>{testPorts.delete(key);void sent.finally(()=>closeTestHost(key));});
      });
    });
    await worker.evaluate(async caps=>{
      globalThis.reviews=[];globalThis.clicks=0;
      chrome.runtime.onMessage.addListener(m=>{
        if(m.action!=='on_page_videos')return;
        ++globalThis.clicks;
        globalThis.selection={reason:m.tiktokPlayer?.reason,lookup:m.tiktokPlayer?.permalink?.status,offered:!!m.offeredFile};
      });
      chrome.runtime.connectNative=()=>chrome.runtime.connect({name:'test-native'});
      chrome.runtime.sendNativeMessage=async(_,m)=>{
        if(m.action==='ping')return {ok:true,version:1,capabilities:caps};
        if(m.action!=='review_browser_video')throw Error('Unexpected native request');
        reviews.push(m.review);return {ok:true,version:1,preview_id:m.request_id};
      };
      await chrome.storage.local.set({autoCapture:false});
    },caps);
    if (mode === '--stale-only') {
      for (const scenario of post ? [post] : scenarios) {
        await worker.evaluate(()=>{reviews.length=0;globalThis.clicks=0;globalThis.selection=null;});
        await checkRefusedPermalink(context,worker,ffmpeg,driver,root,scenario,transport);
        if(pipeError)throw pipeError;
      }
      return;
    }
    const page=await context.newPage();
    const requested=post?.split('/').pop();
    const startAddress=scrollBack ? new URL('https://www.tiktok.com/foryou') : null;
    if(startAddress) startAddress.searchParams.set('modal_id',requested);
    await page.goto(explore?'https://www.tiktok.com/explore':startAddress?.href || post || 'https://www.tiktok.com/foryou',{waitUntil:'domcontentloaded',timeout:45000});
    const dismiss=page.getByRole('button',{name:'Not now',exact:true});
    if(await dismiss.isVisible())await dismiss.click();
    if(explore) {
      const exploreDocument=await page.evaluate(()=>performance.timeOrigin);
      await waitForVerification(page,assisted);
      const gridLinks='[data-e2e="explore-item"] a[href*="/video/"]';
      const cards=page.locator(gridLinks);
      const postPath='/video/'+requested;
      const tile=requested ? page.locator(gridLinks+`:is([href$="${postPath}"],[href*="${postPath}?"],[href*="${postPath}#"],[href$="${postPath}/"])`).first() : cards.first();
      await cards.first().waitFor({timeout:25000});
      // Explore only renders some recommendations initially. Look through a few
      // more batches in the real grid without navigating directly to the post.
      for(let batch=0;requested && batch<3 && !await tile.count();batch++) {
        await waitForVerification(page,assisted);
        const last=cards.last(),previous=await last.getAttribute('href');
        await last.scrollIntoViewIfNeeded();
        try {
          await page.waitForFunction(({gridLinks,previous})=>{
            const links=document.querySelectorAll(gridLinks);
            return links.length && links[links.length-1].getAttribute('href')!==previous;
          },{gridLinks,previous},{timeout:4000});
        } catch(error) { if(error.name!=='TimeoutError')throw error; break; }
      }
      await waitForVerification(page,assisted);
      if (assisted && requested && !await tile.count()) {
        console.log('Waiting for the requested clip to be opened from the Explore grid in this test Chrome window. Leave Download video for the test.');
      } else {
        if(requested && !await tile.count())throw Error('The requested clip did not appear in the live Explore grid. No blue click or MP4 save was tested.');
        await tile.click();
      }
      await page.locator('[role="dialog"][aria-modal="true"] [data-e2e="browse-video"] video:visible').first()
        .waitFor({timeout:assisted?15*60*1000:20000});
      if(assisted && requested) await page.waitForFunction(playingId,{only:requested},{timeout:15*60*1000});
      assert.equal(await page.evaluate(()=>performance.timeOrigin),exploreDocument,'The clip must be opened in the same Explore document');
      await waitForVerification(page,assisted);
    }
    let first;
    try {
      const playing=await page.waitForFunction(playingId,{only:requested},{timeout:30000});
      first=await playing.jsonValue();
    } catch(error) {
      if(!scrollBack || error.name!=='TimeoutError')throw error;
      // Some public feeds ignore modal_id. The standard post page can also
      // have a navigable player. It still has to scroll to a different ID and
      // back in this document before it can count as a scrolled-post pass.
      await page.goto(post,{waitUntil:'domcontentloaded',timeout:45000});
      if(await dismiss.isVisible())await dismiss.click();
      first=await (await page.waitForFunction(playingId,{only:requested},{timeout:15000})).jsonValue();
    }
    if(!post && !explore)await page.waitForFunction(()=>document.querySelectorAll('article[data-e2e="recommend-list-item-container"]').length>1 ||
      document.querySelector('[data-e2e="feed-navigation-next"]'),null,{timeout:25000});
    if(await dismiss.isVisible())await dismiss.click();
    if(mode==='--feed-sample')return await samplePublicFeed(page,worker,driver,root,first,transport,limit);
    const navStart=await page.evaluate(()=>performance.timeOrigin);
    let openedTabs=0;
    context.on('page',()=>{openedTabs++;});
    let selected, refusal;
    if(post){
      assert.equal(first,requested);
      // A direct public post can present only one player. Exercise the exact
      // reported clip here; the feed and modal cases exercise scrolling.
      selected=first;
      if(scrollBack || explore) {
        try { await scrollToNextClip(page,selected); }
        catch(error) {
          if(error.name!=='TimeoutError')throw error;
          throw Error('The public site did not supply a different playing clip to scroll to from the requested post.');
        }
        if(explore) { await waitForVerification(page,assisted); await page.mouse.wheel(0,-850); }
        else await page.keyboard.press('ArrowUp');
        assert.equal(await (await page.waitForFunction(playingId,{only:selected},{timeout:10000})).jsonValue(),selected,
          'Scrolling back must select the exact requested post');
        assert.equal(await page.evaluate(()=>performance.timeOrigin),navStart);
      } else if(mode!=='--fresh-post')refusal=await refuseClickedLookup(page,selected,first==='11'?'22':'11',mode==='--retained-menu-post'?200:403);
    } else selected=await scrollToNextClip(page,first);
    if(explore) await waitForVerification(page,assisted);
    if(mode==='--failed-feed'){
      // Model the failing modal layout on a genuinely scrolled live feed.
      // Withhold only the old outer-card lookup. The inner player's item,
      // download settings, Save command and file bytes all come from TikTok.
      await worker.evaluate(id=>{
        const execute=chrome.scripting.executeScript.bind(chrome.scripting);
        globalThis.outerMisses=0;
        chrome.scripting.executeScript=(spec,...rest)=>{
          if(spec.world==='MAIN' && spec.func?.name==='readRenderedCard' && spec.args?.[0]===id && !spec.args[1]){
            outerMisses++;
            return Promise.resolve([{frameId:0,documentId:spec.target.documentIds[0],result:null}]);
          }
          return execute(spec,...rest);
        };
      },selected);
      await page.evaluate(id=>{
        const url=new URL(location.href);url.searchParams.set('modal_id',id);history.replaceState(history.state,'',url);
      },selected);
      refusal=await refuseClickedLookup(page,selected,first);
    }
    const original=page.url();
    // Resolve the button after scrolling has settled. Its trusted click is the
    // only extension click in the run. Compare the native offer to the visible ID.
    const {session,button,x,y}=await blueButton(page);
    assert.equal(await page.evaluate(playingId),selected);
    if(explore) await waitForVerification(page,assisted);
    if(mode==='--retained-menu-post'){
      // Exercise TikTok's actual transition. It unmounts the commands first
      // and the outer element later. Leave that shell in place for the click.
      await openSiteDownload(page,selected);
      await page.keyboard.press('Escape');
      await page.waitForFunction(()=>{
        const root=document.querySelector('[data-e2e="context-menu"]');
        return root && !root.innerText.trim() && !root.querySelector('[data-e2e="right-click-menu-popover_download-video"]')?.getClientRects().length;
      },null,{timeout:1500});
    }
    await page.mouse.click(x,y);
    let review;
    for(let i=0;i<80 && !review;i++){
      review=await worker.evaluate(()=>reviews[0]);
      if(!review)await page.waitForTimeout(150);
    }
    if(!review) {
      const state=await session.send('DOM.resolveNode',{nodeId:button}).catch(()=>null);
      const result=state && await session.send('Runtime.callFunctionOn',{objectId:state.object.objectId,functionDeclaration:'function(){return this.title}',returnByValue:true});
      throw Error('No desktop review after one click. '+(result?.result.value||'The original button was replaced.'));
    }
    if(explore) await waitForVerification(page,assisted);
    assert.equal(await worker.evaluate(()=>clicks),1);assert.equal(review.page_url,original);
    if(refusal) {
      const local=await worker.evaluate(()=>selection.offered && ['player_export','feed_card'].includes(selection.reason) && selection.lookup===undefined);
      assert.equal(refusal.count(),local?0:1,'A verified player skips the lookup; other sources try it once');
    }
    if(mode==='--failed-feed')assert.equal(await worker.evaluate(()=>outerMisses),1);
    if(!review.offered_file) {
      const evidence=await worker.evaluate(async()=>({selection,events:((await chrome.storage.session.get('mediaDiagnostics')).mediaDiagnostics||[])
        .filter(e=>['tiktok_card','tiktok_match','review_sent'].includes(e.event)).slice(-6).map(e=>[e.event,e.fields?.reason])}));
      const player=await page.evaluate(id=>{
        const v=document.querySelector('[id^="xgwrapper-"][id$="-'+id+'"] video'),dialog=v?.closest('[role="dialog"]');
        const source=v?.currentSrc?new URL(v.currentSrc):null;
        return {browse:!!v?.closest('[data-e2e="browse-video"]'),modal:dialog?.getAttribute('aria-modal'),ready:v?.readyState,
          paused:v?.paused,source:source?.protocol==='blob:'?'blob':source?.hostname,knownAddress:location.pathname.endsWith('/'+id)};
      },selected);
      throw Error('The clicked player supplied no downloadable MP4: '+JSON.stringify({player,...evidence}));
    }
    assert.equal(review.offered_file?.post?.split('/').pop(),selected);
    assert.equal(review.offered_file.filename,'TikTok '+selected+'.mp4');
    assert.equal(review.tiktok_post_fallback,undefined,'A confirmed file should not start a second desktop lookup');
    assert.deepEqual(review.items,[]);
    const saved=path.join(root,'engine-result.mp4');
    await saveReviewedFile(driver,review,saved);if(pipeError)throw pipeError;
    const result=await digestMp4(createReadStream(saved));
    const fd=await fs.open(saved);try{const header=Buffer.alloc(12);await fd.read(header);assert.equal(header.toString('ascii',4,8),'ftyp');}finally{await fd.close();}
    const decoded=spawnSync(ffmpeg,['-v','error','-nostdin','-progress','pipe:1','-protocol_whitelist','file,pipe',
      '-f','mov','-i',saved,'-map','0:v:0','-an','-frames:v','1','-f','null','-'],{encoding:'utf8',windowsHide:true,timeout:20000});
    assert.equal(decoded.status,0,'The saved MP4 must contain decodable video');assert.match(decoded.stdout,/^frame=1\s*$/m);
    assert.equal(page.url(),original);assert.equal(await page.evaluate(()=>performance.timeOrigin),navStart);
    assert.equal(openedTabs,0);assert.equal(await page.evaluate(playingId),selected);
    // A feed can cover the player with navigation controls. Obtain the site's
    // independent reference from the same public post in a separate QA context
    // after the feed download finishes. The user's feed stays on its original tab.
    if(!post) assert.deepEqual(result,await siteFileFromPost(context.browser(),review.offered_file.post,selected));
    else {
      if(explore) await waitForVerification(page,assisted);
      const save=await openSiteDownload(page,selected);
      const [download]=await Promise.all([page.waitForEvent('download',{timeout:45000}),save.click({timeout:5000})]);
      try{assert.deepEqual(result,await digestMp4(await download.createReadStream()));}
      finally{await download.delete();}
    }
    assert.equal(openedTabs,0);assert.equal(await page.evaluate(()=>performance.timeOrigin),navStart);
    console.log(JSON.stringify({...(explore?{view:'Explore'}:{}),...(post?{}:{previous:first}),clicked:selected,scrolled:scrollBack||explore||!post,blueClicks:1,refreshes:0,newTabs:openedTabs,
      ...(refusal?{lookupStatus:refusal.status,unavailableLookups:refusal.count(),staleData:refusal.madeStale?'simulated':'already stale'}:{}),
      bytes:result.size,sha256:result.sha256}));
  } finally {
    for(const child of hosts.values()){child.stdin.end();child.kill();}hosts.clear();
    if(context)await context.close();
    if(path.dirname(root)===os.tmpdir() && path.basename(root).startsWith('de-feed-check-'))
      await fs.rm(root,{recursive:true,force:true,maxRetries:3});
  }
}
run().catch(e=>{console.error(String(e.message).replace(/https?:\/\/[^\s"]+/g,'[address]').slice(-1800));process.exitCode=1;});
