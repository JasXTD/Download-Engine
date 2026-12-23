const {test}=require('node:test');
const assert=require('node:assert/strict');
require('../extension/i18n.js');
require('../extension/core.js');require('../extension/video-button-manager.js');require('../extension/page-links.js');require('../extension/capture.js');
function fixture(){
  const state={values:{},granted:false,mediaGranted:false,registered:[],injected:[],reviews:[],tab:{id:5,url:'https://example.test/video'}};
  const api={storage:{local:{get:async key=>({[key]:structuredClone(state.values[key])}),set:async value=>Object.assign(state.values,structuredClone(value))}},
    permissions:{getAll:async()=>({origins:state.mediaGranted?['https://*/*','http://*/*']:state.granted?['https://example.test/*']:[]}),contains:async request=>(request.permissions||[]).every(()=>state.mediaGranted) && (request.origins||[]).every(origin=>state.mediaGranted || state.granted && origin==='https://example.test/*')},
    tabs:{query:async()=>[state.tab],get:async()=>state.tab},
    scripting:{getRegisteredContentScripts:async()=>state.registered,unregisterContentScripts:async()=>{state.registered=[];},registerContentScripts:async values=>{state.registered=values;},executeScript:async spec=>{state.injected.push(spec);}}};
  const manager=new IDMVideoButtons.Manager({api,pageLinks:{scan:async(tab,mode,documentId)=>{state.reviews.push({tab,mode,documentId});return{ok:true};}}});
  return {state,manager,api};
}

test('video preference defaults on without requesting access and explicit off survives reloads',async()=>{
  const {state,manager,api}=fixture();
  assert.equal((await manager.status()).enabled,true);
  assert.equal((await manager.status()).permitted,false);
  await manager.sync(true);assert.deepEqual(state.injected,[]);
  state.mediaGranted=true;await manager.sync(true);
  assert.equal((await manager.status()).enabled,true);
  assert.equal(state.injected.length,1);
  await manager.configure(false,'https://example.test/*');
  state.values.mediaDetection=true;await manager.sync(true);
  assert.equal((await manager.status()).enabled,false);
  assert.deepEqual(state.registered[0].excludeMatches,['https://example.test/*']);
  const restarted=new IDMVideoButtons.Manager({api,pageLinks:{}});
  assert.equal((await restarted.status()).enabled,false);
  state.mediaGranted=false;await restarted.sync();
  state.mediaGranted=true;await restarted.sync();
  assert.equal((await restarted.status()).enabled,false);
  await restarted.configure(true,'https://example.test/*');
  assert.equal((await restarted.status()).enabled,true);
});
test('video button access is optional, scoped to one site and persisted without cookies',async()=>{
  const {state,manager}=fixture();const pattern='https://example.test/*';
  await manager.sync();assert.deepEqual(state.registered,[]);
  assert.deepEqual(await manager.status(),{ok:true,pattern,enabled:true,permitted:false});
  await assert.rejects(manager.configure(true,pattern),/Allow this site/);assert.deepEqual(state.injected,[]);
  state.granted=true;await manager.configure(true,pattern);
  assert.deepEqual(state.registered[0].matches,[pattern]);assert.equal(state.registered[0].allFrames,false);
  assert.deepEqual(state.injected[0],{target:{tabId:5,frameIds:[0]},files:['i18n-catalog.js','i18n.js','core.js','video-button.js']});
  await manager.configure(false,pattern);assert.deepEqual(state.registered,[]);assert.deepEqual(state.values.videoButtonDisabledSites,[pattern]);
});
test('on-page requests open only a review for the current approved top frame',async()=>{
  const {state,manager}=fixture();const sender={frameId:0,url:state.tab.url,tab:state.tab};
  await assert.rejects(manager.open(sender),/disabled/);state.granted=true;await manager.configure(true,'https://example.test/*');
  for(const invalid of [{...sender,frameId:1},{...sender,tab:{...sender.tab,incognito:true}},{...sender,url:'https://example.test/old'}])await assert.rejects(manager.open(invalid));
  assert.equal(state.reviews.length,0);await manager.open(sender);assert.equal(state.reviews.length,1);assert.equal(state.reviews[0].mode,'videos');
  await assert.rejects(manager.open(sender),/already opening/);
});
test('permission revocation removes registration and serial setting changes preserve the last choice',async()=>{
  const {state,manager}=fixture();state.granted=true;
  await Promise.all([manager.configure(true,'https://example.test/*'),manager.configure(false,'https://example.test/*')]);
  assert.deepEqual(state.values.videoButtonDisabledSites,['https://example.test/*']);assert.deepEqual(state.registered,[]);
  await manager.configure(true,'https://example.test/*');state.granted=false;await manager.sync();
  assert.deepEqual(state.values.videoButtonDisabledSites,[]);assert.deepEqual(state.registered,[]);
  assert.equal((await manager.status()).enabled,true);assert.equal((await manager.status()).permitted,false);
  state.granted=true;await manager.sync();assert.equal(state.registered.length,1);
});

test('same-document navigation uses browser document identity instead of the stale sender URL',async()=>{
  const {state,manager}=fixture();state.granted=true;await manager.configure(true,'https://example.test/*');
  const sender={frameId:0,url:state.tab.url,tab:{...state.tab},documentId:'document-one',documentLifecycle:'active'};
  state.tab.url='https://example.test/watch?v=next';
  await assert.rejects(manager.open({...sender,url:'https://other.test/video'}),/disabled/);
  for(const invalid of [{...sender,documentLifecycle:'cached'},{...sender,documentId:undefined}])await assert.rejects(manager.open(invalid),/page changed/);
  await manager.open(sender);
  assert.equal(state.reviews[0].tab.url,state.tab.url);assert.equal(state.reviews[0].documentId,'document-one');
});

test('TikTok handoff requires the same post, allowed site and current top document',async()=>{
  const post='https://www.tiktok.com/@creator/video/12345';
  const other='https://www.tiktok.com/@other/video/67890';
  for(const [tabUrl,clicked,liveUrl,liveDoc,overrides] of [
    [post,other,post,'doc',{}],
    [post,post,other,'doc',{}],
    [post,post,post,'replacement',{}],
    [post,post,post,undefined,{}],
    ['https://tiktok.com.example.test/@creator/video/12345',post,post,'doc',{}],
    [post,'https://user:password@www.tiktok.com/@creator/video/12345',post,'doc',{}],
    [post,'https://www.tiktok.com:444/@creator/video/12345',post,'doc',{}],
    [post,post,'https://other.test/@creator/video/12345','doc',{}],
    [post,post,post,'doc',{frameId:1}],
    [post,post,post+'?changed',undefined,{documentId:undefined}],
    [post,post,post,'doc',{documentLifecycle:'cached'}],
    [post,post,post,'doc',{tab:{id:5,incognito:true}}],
    ['https://www.tiktok.com/@profile?modal_id=12345&modal_id=67890',post,post,'doc',{}],
  ]) {
    const {api,manager,state}=fixture();
    state.mediaGranted=true; state.tab.url=tabUrl;
    api.scripting.executeScript=async()=>[{frameId:0,documentId:liveDoc,result:{url:liveUrl,mode:'videos',links:[]}}];
    manager.pageLinks=new IDMPageLinks.Manager({api});
    manager.pageLinks.openScan=async scan=>{state.reviews.push(scan);};
    await assert.rejects(manager.open({frameId:0,tab:state.tab,url:tabUrl,documentId:'doc',...overrides},clicked));
    assert.equal(state.reviews.length,0);
  }
});

test('the normal media scan carries the open TikTok modal as its fallback',async()=>{
  const {api,manager,state}=fixture(), clicked='https://www.tiktok.com/@selected/video/67890';
  const underlying='https://www.tiktok.com/@previous/video/12345';
  state.mediaGranted=true; state.tab.url=underlying+'?modal_id=67890';
  api.scripting.executeScript=async()=>[{frameId:0,documentId:'doc',result:{url:state.tab.url,mode:'videos',links:[]}}];
  manager.pageLinks=new IDMPageLinks.Manager({api});
  manager.pageLinks.openScan=async(scan,context)=>{state.reviews.push([scan.url,context.tiktokPostFallback]);};
  await manager.open({frameId:0,tab:state.tab,url:underlying,documentId:'doc'},clicked);
  assert.deepEqual(state.reviews,[[state.tab.url,clicked]]);
});

test('a stale TikTok click stays in its source document and never offers another feed file',async()=>{
  const previous='https://www.tiktok.com/@one/video/11', selected='https://www.tiktok.com/@two/video/22';
  const feed=previous+'?modal_id=22', file='https://v16.tiktok.com/play22';
  const neighbor='https://v16.tiktok.com/play33';
  const row=url=>({url,source:'network',mime:'video/mp4',kind:'video',filename:'video.mp4',size:2048});
  for(const outcome of ['matched','unrelated','refused','older content script','replaced document','scrolled again','permission revoked']) {
    const {api,manager,state}=fixture();
    state.tab.url=feed;state.mediaGranted=outcome!=='permission revoked';
    const sender={tab:state.tab,url:previous,frameId:0,documentId:'feed'};
    for(const method of ['create','update','remove']) api.tabs[method]=()=>assert.fail('A button click must stay in its tab');
    api.scripting.executeScript=async({target})=>{
      assert.deepEqual(target,{tabId:state.tab.id,frameIds:[0]});
      return [{frameId:0,documentId:outcome==='replaced document'?'other':'feed',
        result:{url:feed,mode:'videos',links:[]}}];
    };
    manager.pageLinks=new IDMPageLinks.Manager({api,
      resolveVideo:async()=>{if(outcome==='scrolled again')state.tab.url=previous+'?modal_id=33';return null;},
      detected:async()=>outcome==='matched'?[row(file),row(neighbor)]:[row(neighbor)]});
    manager.pageLinks.openScan=async(scan,context)=>{state.reviews.push({scan,context});return {ok:true};};
    const player=outcome==='older content script'?{reason:'wrong_video'}:
      outcome==='refused'?{reason:'wrong_video',permalink:{reason:'http',status:403}}:
        {sources:[file],permalink:{reason:'success',status:200}};
    const result=manager.open(sender,selected,undefined,player);
    if(['replaced document','scrolled again','permission revoked'].includes(outcome)){
      await assert.rejects(result);assert.equal(state.reviews.length,0);continue;
    }
    assert.deepEqual(await result,{ok:true});assert.equal(state.reviews.length,1);
    const {scan,context}=state.reviews[0];
    assert.deepEqual(scan.links,[]);assert.equal(scan.url,feed);
    assert.equal(context.tabId,state.tab.id);assert.equal(context.documentId,'feed');
    assert.equal(context.tiktokPostFallback,selected);
    assert.equal(context.playingFile?.url,outcome==='matched'?file:undefined);
  }
});

test('default-on buttons register and inject using existing access, independently of media detection',async()=>{
  const {state,manager,api}=fixture();state.values.mediaDetection=true;
  await manager.sync(true);assert.deepEqual(state.registered,[]);assert.deepEqual(state.injected,[]);
  state.mediaGranted=true;
  api.tabs.query=async query=>query.active?[state.tab]:[state.tab,{id:6,url:state.tab.url,incognito:true},{id:7,url:'chrome://settings'},{id:8,url:'https://other.test/player'},{id:9,url:'https://user:password@example.test/video'},{id:10,url:'https://['}];
  await manager.sync(true);
  assert.deepEqual(state.registered[0].matches,['http://*/*','https://*/*']);
  assert.deepEqual(state.injected.map(spec=>spec.target.tabId),[5,8]);
  assert.equal((await manager.status()).permitted,true);assert.equal((await manager.status()).enabled,true);
  assert.equal(state.values.videoButtonDisabledSites,undefined);
  await assert.rejects(manager.open({frameId:0,url:'https://other.test/video',tab:state.tab,documentId:'one'}),/page changed/);
  await manager.open({frameId:0,url:state.tab.url,tab:state.tab,documentId:'one'});
  assert.equal(state.reviews.length,1);
  await manager.configure(false,'https://example.test/*');assert.equal((await manager.status()).enabled,false);
  state.values.mediaDetection=false;await manager.sync();assert.equal(state.registered.length,1);
  assert.deepEqual(state.registered[0].excludeMatches,['https://example.test/*']);
  state.values.mediaDetection=true;state.mediaGranted=false;await manager.sync();assert.deepEqual(state.registered,[]);
});

test('per-site opt-outs survive media changes and permission changes without affecting other sites',async()=>{
  const {state,manager}=fixture();state.granted=true;await manager.configure(true,'https://example.test/*');
  await manager.configure(false,'https://example.test/*');
  state.values.mediaDetection=true;state.mediaGranted=true;await manager.sync();
  assert.equal(await manager.active(state.tab.url),false);assert.equal(await manager.active('https://other.test/player'),true);
  state.values.mediaDetection=false;await manager.sync();assert.equal(await manager.active(state.tab.url),false);
  state.values.mediaDetection=true;state.mediaGranted=false;await manager.sync();assert.deepEqual(state.registered,[]);
  state.mediaGranted=true;await manager.sync();assert.equal(await manager.active(state.tab.url),false);
  assert.equal(await manager.active('https://other.test/player'),true);
});

test('content status requires a regular top frame, site access and an enabled preference',async()=>{
  const {state,manager}=fixture(),sender={frameId:0,url:state.tab.url,tab:state.tab};
  assert.equal((await manager.pageStatus(sender)).enabled,false);
  state.granted=true;assert.equal((await manager.pageStatus(sender)).enabled,true);
  for(const invalid of [{...sender,frameId:1},{...sender,tab:{...state.tab,incognito:true}},{...sender,tab:null}])assert.equal((await manager.pageStatus(invalid)).enabled,false);
  await manager.configure(false,'https://example.test/*');assert.equal((await manager.pageStatus(sender)).enabled,false);
  state.granted=false;assert.equal((await manager.pageStatus(sender)).enabled,false);
});

test('registration accepts only web origins and sanitizes stored opt-outs',async()=>{
  const {state,manager,api}=fixture();
  state.values.videoButtonDisabledSites=[null,42,'file:///*','https://example.test/page','https://example.test/*','https://example.test/*'];
  api.permissions.getAll=async()=>({origins:['<all_urls>','file:///*','moz-extension://*/*','https://*/*']});
  await manager.sync();
  assert.deepEqual(state.registered[0].matches,['http://*/*','https://*/*']);
  assert.deepEqual(state.registered[0].excludeMatches,['https://example.test/*']);
});
test('DASH handoff requires an exact preview receipt and never an ordinary download acknowledgement',async()=>{
  const request=IDMCore.makeRequest('https://example.test/main.MPD?signature=abc','00000000-0000-4000-8000-000000000001');
  assert.equal(request.action,'preview_video');
  await assert.rejects(IDMCore.handoff(async()=>({ok:true,version:1,job_id:'unexpected'}),request),/preview/);
  assert.equal((await IDMCore.handoff(async()=>({ok:true,version:1,preview_id:request.request_id}),request)).preview_id,request.request_id);
});
test('automatic capture leaves manifests in the browser for explicit video review',()=>{
  const base={state:'in_progress',totalBytes:100,mime:'application/octet-stream',url:'https://example.test/file'};
  for(const value of [{url:'https://example.test/main.mpd'},{url:'https://example.test/main.m3u8'},{mime:'application/dash+xml'},{mime:'application/vnd.apple.mpegurl'}])assert.equal(IDMCapture.candidate({...base,...value}),null);
});
test('YouTube URL entry opens a native preview and does not queue the watch page as a file',()=>{
  for (const url of ['https://www.youtube.com/watch?v=YE7VzlLtp-4','https://youtu.be/YE7VzlLtp-4','https://m.youtube.com/shorts/YE7VzlLtp-4']) {
    const request=IDMCore.makeRequest(url,'00000000-0000-4000-8000-000000000001');
    assert.equal(request.action,'preview_video'); assert(request.request_id.startsWith('hls:'));
  }
  assert.equal(IDMCore.makeRequest('https://youtube.com.example.test/file.zip','id').action,'add');
});
test('content UI exits before observing a private document',()=>{
  const vm=require('node:vm'),fs=require('node:fs');
  const script=fs.readFileSync(require('node:path').join(__dirname,'../extension/video-button.js'),'utf8');
  vm.runInNewContext(script,{browser:{extension:{inIncognitoContext:true}}});
});

// Fake layout: a button is 40 px plus 7 px per character of its label.
const fakeWidth=text=>40+7*text.length;
async function contentFixture(rectangles,site={hostname:'example.test',pathname:'/video'},{translate,frames=[],permalinks=[]}={}) {
  const vm=require('node:vm'),fs=require('node:fs');
  const script=fs.readFileSync(require('node:path').join(__dirname,'../extension/video-button.js'),'utf8');
  const events={},timers=new Map(),buttons=[],hosts=[],replies=[],messages=[];let sequence=0,enabled=true,permitted=true,changed;
  const element=tag=>({tagName:tag,style:{},isConnected:true,children:[],listeners:{},setAttribute(){},addEventListener(name,fn){this.listeners[name]=fn;},remove(){this.removed=true;},append(...nodes){this.children.push(...nodes);},
    get firstChild(){return this.children[0];},replaceWith(){},
    getBoundingClientRect(){return {width:fakeWidth(this.children.map(node=>node.textContent||'').join('')),height:36};},
    attachShadow(){return{append:node=>{if(node.tagName==='button')buttons.push(node);}};}});
  const videos=rectangles.map(box=>({isConnected:true,readyState:box.readyState??4,getBoundingClientRect:()=>({...box,width:box.right-box.left,height:box.bottom-box.top}),
    closest:selector=>box.main && selector.split(', ').includes(box.main)?{}:null}));
  const iframes=frames.map(box=>({localName:'iframe',getAttribute:name=>name==='src'?box.src:null,
    getBoundingClientRect:()=>({...box,width:box.right-box.left,height:box.bottom-box.top}),
    get contentDocument(){throw Error('Must not read an embedded document');},
    get contentWindow(){throw Error('Must not access an embedded window');}}));
  const location=new URL('https://'+site.hostname+site.pathname+(site.search||''));
  const document={baseURI:location.href,documentElement:element(),createElement:tag=>{const node=element(tag);if(tag==='div')hosts.push(node);return node;},createElementNS:(_,tag)=>element(tag),querySelectorAll:selector=>selector==='video'?videos:selector==='iframe[src]'?iframes:selector.startsWith('a[href')?permalinks.map(url=>new URL(url)):[],addEventListener:(name,fn)=>events[name]=fn,removeEventListener:name=>delete events[name]};
  const browser={runtime:{sendMessage:async message=>{messages.push(structuredClone(message));return replies.length?replies.shift():{ok:true,enabled:enabled&&permitted};}},storage:{onChanged:{addListener:fn=>changed=fn}}};
  let now=0;
  function advance(ms) {
    const end=now+ms;
    while(timers.size) {
      const [id,{at,callback}]=[...timers].sort((a,b)=>a[1].at-b[1].at)[0];
      if(at>end)break;
      now=at;timers.delete(id);callback();
    }
    now=end;
  }
  const context={browser,document,location,URL,IDMCore,IDMI18n,AbortController,TextDecoder,requestAnimationFrame:queueMicrotask,innerHeight:850,innerWidth:1100,
    window:{addEventListener(){},removeEventListener(){}},getComputedStyle:el=>el.computedStyle||{},MutationObserver:class{observe(){}disconnect(){}},
    setTimeout:(callback,delay=0)=>{timers.set(++sequence,{at:now+delay,callback});return sequence;},clearTimeout:id=>timers.delete(id)};
  if(translate)context.IDMI18n={ready:Promise.resolve(),language:'de',t:translate};
  const settle=()=>new Promise(setImmediate);
  vm.runInNewContext(script,context);await settle();
  return {buttons,hosts,events,timers,replies,messages,settle,location,context,videos,refresh:()=>context.__idmVideoButton.refresh(),
    click:(button=buttons.at(-1),isTrusted=true)=>button.listeners.click({isTrusted,preventDefault(){},stopPropagation(){}}),
    async enable(value){enabled=value;changed({videoButtonDisabledSites:{}},'local');await settle();},
    async permission(value){permitted=value;changed({videoButtonPermissions:{}},'local');await settle();},
    advance,layout(){events.scroll();advance(150);}};
}

// Only the selected video can make the site's mock menu appear. Clicking its
// Download command would save a second file, so the fake exposes no click().
function playerDownloadMenu(f,video) {
  const doc=f.context.document, normalVisibility={visibility:'visible'};
  const state={mode:'enabled',opens:0,closes:0,menu:null,previous:[],afterOpen:null};
  const command={getClientRects:()=>[{}],computedStyle:normalVisibility,
    closest:s=>s.includes('disabled') && state.mode==='disabled'?{}:null};
  const menu={getClientRects:()=>[{}],computedStyle:normalVisibility,innerText:'Player menu',closest:()=>null,
    querySelector:s=>s==='[data-e2e="right-click-menu-popover_download-video"]' && state.mode!=='absent'?command:null};
  f.context.MouseEvent=f.context.KeyboardEvent=class{constructor(type,options){Object.assign(this,options,{type});}};
  doc.querySelector=s=>s==='[data-e2e="context-menu"]'?state.menu:null;
  const queryAll=doc.querySelectorAll.bind(doc);
  doc.querySelectorAll=s=>s==='[data-e2e="context-menu"]'?[...state.previous,...(state.menu?[state.menu]:[])]:queryAll(s);
  doc.dispatchEvent=e=>{assert.equal(e.key,'Escape');assert.equal(state.menu,menu);state.menu=null;state.closes++;};
  video.dispatchEvent=e=>{
    assert.equal(e.type,'contextmenu');assert.equal(e.button,2);state.opens++;
    f.events.contextmenu?.(e);
    state.menu=menu;state.afterOpen?.();
  };
  return state;
}

test('a scrolled feed card verifies its own download setting or enabled Download command',async()=>{
  const post='https://www.tiktok.com/@selected/video/22',url='https://v16.tiktok.com/export22';
  const f=await contentFixture([{top:150,bottom:600,left:150,right:650}],{hostname:'www.tiktok.com',pathname:'/foryou'});
  const video=f.videos[0],card={},wrapper={id:'xgwrapper-0-22'};
  video.closest=s=>s==='article[data-e2e="recommend-list-item-container"]'?card:s==='[id^="xgwrapper-"]'?wrapper:null;
  Object.assign(video,{currentSrc:'blob:https://www.tiktok.com/current',currentTime:1,readyState:4});
  f.context.document.getElementById=()=>({textContent:JSON.stringify({__DEFAULT_SCOPE__:{'webapp.video-detail':{itemInfo:{itemStruct:{id:'11'}}}}})});
  const menu=playerDownloadMenu(f,video);
  f.layout();f.replies.push({item:{id:'22',url,post}});
  await f.click();
  assert.equal(menu.opens,1);assert.equal(menu.closes,1);
  assert.equal(f.messages.at(-1).tiktokPost,post);
  assert.deepEqual(f.messages.at(-1).offeredFile,{url,filename:'TikTok 22.mp4',verifiedPlayer:true});
  f.replies.push({item:{id:'22',url,post}});
  assert.equal(await f.context.__idmVideoButton.confirmDownload(url),true);
  f.replies.push({item:{id:'22',restricted:true}});
  assert.equal(await f.context.__idmVideoButton.confirmDownload(url),false);
  wrapper.id='xgwrapper-0-33';
  assert.equal(await f.context.__idmVideoButton.confirmDownload(url),false);
  // A feed address names no post, so its playback addresses stay in the tab.
  const play='https://v16.tiktok.com/play22';
  wrapper.id='xgwrapper-0-22';menu.mode='disabled';f.replies.push({item:{id:'22',url,post,sources:[play],primary:play}},
    {ok:false,downloadUnavailable:true,message:'TikTok did not offer a download for this clip in this tab.'});
  await f.click();
  assert.deepEqual(f.messages.at(-1).tiktokPlayer,{reason:'download_disabled'});
  assert.equal(f.messages.at(-1).offeredFile,undefined);
  assert.equal(f.buttons.at(-1).children[1].textContent,'Unavailable');
  assert.match(f.buttons.at(-1).title,/did not offer a download/);
  assert.equal(await f.context.__idmVideoButton.confirmDownload(url),false);
  f.replies.push({item:{id:'11',post:'https://www.tiktok.com/@previous/video/11',url}});
  await f.click();
  const unmatched=f.messages.at(-1);
  assert.equal(IDMCore.tiktokPost(new URL(unmatched.tiktokPost)).id,'22');
  assert.deepEqual(unmatched.tiktokPlayer,{reason:'wrong_video'});
  assert.equal(unmatched.offeredFile,undefined);

  const allowed={id:'22',url,post,allowDownload:true}, opens=menu.opens;
  menu.mode='enabled';f.replies.push({item:allowed});
  await f.click();
  assert.equal(f.messages.at(-1).offeredFile.url,url);
  assert.equal(menu.opens,opens,'An explicit grant on the clicked card is sufficient');
  const confirm=()=>f.context.__idmVideoButton.confirmDownload(url);
  f.replies.push({item:allowed});assert.equal(await confirm(),true);
  assert.equal(menu.opens,opens);
  const readCount=f.messages.length;
  assert.equal(await f.context.__idmVideoButton.confirmPostDownload('https://www.tiktok.com/@previous/video/11',url),false);
  assert.equal(f.messages.length,readCount,'A transfer for another post cannot reuse this file or its grant');
  f.replies.push({item:{...allowed,url:url+'-different'}});assert.equal(await confirm(),false);
  f.replies.push({item:{id:'22',restricted:true}});assert.equal(await confirm(),false);
  menu.mode='disabled';f.replies.push({item:{id:'22',url,post}});
  assert.equal(await confirm(),false,'A withdrawn grant cannot authorize a later transfer');
  assert.equal(menu.opens,opens+1);
  video.currentSrc='blob:https://www.tiktok.com/next';
  assert.equal(await confirm(),false);
  const old=f.buttons.at(-1);
  wrapper.id='xgwrapper-0-33';f.layout();
  assert(old.removed);assert.equal(f.buttons.at(-1).children[1].textContent,'Download video');
});

test('a selected clip without a site download stops in its tab before contacting the native host',async()=>{
  const post='https://www.tiktok.com/@selected/video/22';
  for(const reason of ['restricted','download_command_missing','download_disabled']){
    const {manager,state}=fixture(),trace=[];
    state.mediaGranted=true;state.tab.url=post;
    manager.trace=(event,fields)=>trace.push([event,fields]);
    const sender={frameId:0,tab:state.tab,url:post,documentId:'doc'};
    const result=await manager.open(sender,post,()=>assert.fail('Unexpected desktop contact'),{reason});
    assert.equal(result.downloadUnavailable,true);assert.equal(result.ok,false);
    assert.equal(trace.at(-1)[1].reason,reason);assert.deepEqual(state.reviews,[]);
  }
});

test('missing feed data logs the clicked post failure without opening a native review',async()=>{
  const {manager,state}=fixture(),trace=[];
  state.mediaGranted=true;state.tab.url='https://www.tiktok.com/foryou';
  manager.trace=(event,fields)=>trace.push([event,fields]);
  const sender={frameId:0,tab:state.tab,url:state.tab.url,documentId:'doc'};
  const result=await manager.open(sender,'https://www.tiktok.com/@selected/video/22',
    ()=>assert.fail('No file was offered'),{reason:'post_data_missing'});
  assert.equal(result.ok,false);assert.equal(result.downloadUnavailable,undefined);
  assert.deepEqual(trace.at(-1),['tiktok_match',{site:'www.tiktok.com',tab:5,matches:0,reason:'post_data_missing'}]);
  assert.equal(state.reviews.length,0);
});

test('one feed tab accepts the next verified clip immediately and suppresses overlapping or repeated reviews',async()=>{
  const {manager,state}=fixture();
  state.mediaGranted=true;state.tab.url='https://www.tiktok.com/foryou';
  const sender={frameId:0,tab:state.tab,url:state.tab.url,documentId:'doc'};
  const open=(id,before)=>manager.open(sender,'https://www.tiktok.com/@creator/video/'+id,before,
    {reason:'feed_card'},{url:'https://v16.tiktok.com/clip'+id,filename:'TikTok '+id+'.mp4',verifiedPlayer:true});
  let release,started;
  const pending=new Promise(resolve=>{release=resolve;});
  const entered=new Promise(resolve=>{started=resolve;});
  const first=open('22',()=>{started();return pending;});
  await entered;
  await assert.rejects(open('33'),/already opening/);
  release();await first;
  await assert.rejects(open('22'),/already opening/);
  await open('33');
  await assert.rejects(open('33'),/already opening/);
  assert.equal(state.reviews.length,2);
});

test('reading a rendered TikTok card is confined to its permitted top document',async()=>{
  const {api,manager,state}=fixture(),url='https://www.tiktok.com/foryou';
  state.mediaGranted=true;state.tab.url=url;
  const sender={frameId:0,documentId:'feed',url,tab:state.tab};
  let item={id:'22',author:'selected',url:'https://v16.tiktok.com/file'};
  api.scripting.executeScript=async spec=>{
    assert.equal(spec.world,'MAIN');assert.deepEqual(spec.target,{tabId:5,documentIds:['feed']});assert.deepEqual(spec.args,['22',false]);
    return [{frameId:0,documentId:'feed',result:item}];
  };
  assert.equal((await manager.cardItem(sender,'22')).post,'https://www.tiktok.com/@selected/video/22');
  for(const override of [{frameId:1},{documentId:null},{tab:{...state.tab,incognito:true}},{documentLifecycle:'cached'}])
    assert.equal(await manager.cardItem({...sender,...override},'22'),null);
  item={...item,url:'https://v16.tiktok.com.example/file'};assert.equal(await manager.cardItem(sender,'22'),null);
  item={id:'11',restricted:true};assert.equal(await manager.cardItem(sender,'22'),null);
  item={id:'22',restricted:true};assert.deepEqual(await manager.cardItem(sender,'22'),item);
  state.mediaGranted=false;assert.equal(await manager.cardItem(sender,'22'),null);
});

test('the clicked playing section is verified before any public lookup and rechecked before transfer',async()=>{
  const post='https://www.tiktok.com/@selected/video/22', url='https://v16.tiktok.com/approved22';
  const f=await contentFixture([{top:120,bottom:460,left:100,right:600}],{hostname:'www.tiktok.com',pathname:'/@selected/video/22'});
  const video=f.videos[0],card={},wrapper={id:'xgwrapper-1-22'},section={parentElement:{}};
  video.closest=selector=>selector==='[id^="xgwrapper-"][id$="-22"]'?wrapper:
    selector==='article[data-e2e="recommend-list-item-container"]'?card:selector==='section[data-e2e="feed-video"]'?section:null;
  Object.assign(video,{currentSrc:'blob:https://www.tiktok.com/selected',currentTime:2,readyState:4});
  f.context.document.getElementById=()=>null;
  let reads=0;
  f.context.fetch=async(address,options)=>{
    assert.equal(address,post);assert.equal(options.credentials,'omit');assert.equal(options.redirect,'error');reads++;
    return new Response('Unavailable',{status:403});
  };
  const menu=playerDownloadMenu(f,video);
  const item={id:'22',post,url};
  const queueOffer=answer=>f.replies.push({item:null},{item:answer});
  const confirm=()=>f.context.__idmVideoButton.confirmDownload(url);
  f.layout();queueOffer(item);await f.click();
  const review=f.messages.at(-1);
  assert.equal(reads,0);assert.equal(menu.opens,1);assert.equal(menu.closes,1);
  assert.deepEqual(f.messages.filter(m=>m.action==='tiktok_card_item').map(m=>m.playing),[false,true]);
  assert.deepEqual(review.offeredFile,{url,filename:'TikTok 22.mp4',verifiedPlayer:true});
  assert.deepEqual(review.tiktokPlayer,{reason:'player_export'});
  f.replies.push({item});assert.equal(await confirm(),true);
  f.replies.push({item:{...item,id:'11'}});assert.equal(await confirm(),false);
  f.replies.push({item:{...item,url:url+'other'}});assert.equal(await confirm(),false);
  f.replies.push({item:{id:'22',restricted:true}});assert.equal(await confirm(),false);
  video.currentSrc='blob:https://www.tiktok.com/neighbour';assert.equal(await confirm(),false);
  video.currentSrc='blob:https://www.tiktok.com/selected';section.parentElement={};assert.equal(await confirm(),false);
  menu.mode='disabled';queueOffer(item);await f.click();assert.equal(f.messages.at(-1).offeredFile,undefined);
  assert.equal(f.messages.at(-1).tiktokPlayer.reason,'download_disabled');
  queueOffer({id:'11',post:'https://www.tiktok.com/@other/video/11',url});await f.click();
  assert.equal(f.messages.at(-1).offeredFile,undefined);
  const before=f.messages.filter(m=>m.action==='on_page_videos').length;
  const send=f.context.browser.runtime.sendMessage;
  f.context.browser.runtime.sendMessage=async message=>{
    const reply=await send(message);
    if(message.action==='tiktok_card_item' && message.playing) video.currentSrc='blob:https://www.tiktok.com/recycled';
    return reply;
  };
  queueOffer(item);await f.click();assert.equal(f.messages.filter(m=>m.action==='on_page_videos').length,before);

  f.context.browser.runtime.sendMessage=send;
  f.context.document.getElementById=()=>({textContent:JSON.stringify({__DEFAULT_SCOPE__:{'webapp.video-detail':{
    itemInfo:{itemStruct:{id:'22',video:{downloadAddr:url},videoControl:{allowDownload:true}}}}}})});
  for(const [record,reason] of [[{id:'22',restricted:true},'restricted'],[{id:'22',conflicting:true},'conflicting_player']]){
    f.replies.push({item:record});await f.click();
    assert.equal(f.messages.at(-1).offeredFile,undefined);
    assert.equal(f.messages.at(-1).tiktokPlayer.reason,reason,'An old inline grant cannot overrule the current card');
    assert.equal(await confirm(),false);
  }
});

test('the rendered player reads only its matching public export and refuses conflicting or restricted records',async()=>{
  const vm=require('node:vm'),{api,manager,state}=fixture();
  const page='https://www.tiktok.com/foryou', url='https://v16.tiktok.com/selected';
  state.mediaGranted=true;state.tab.url=page;
  const sender={frameId:0,documentId:'feed',url:page,tab:state.tab};
  const owner={},section={parentElement:owner},card={contains:el=>el===owner || el===card};
  const video={isConnected:true,getBoundingClientRect:()=>({width:400,height:300,left:100,right:500,top:100,bottom:400}),
    closest:s=>s.startsWith('article')?card:s.startsWith('section')?section:null};
  const doc={querySelectorAll:s=>{assert.equal(s,'[id^="xgwrapper-"][id$="-22"] video');return [video];}};
  api.scripting.executeScript=async spec=>[{
    frameId:0,documentId:sender.documentId,result:vm.runInNewContext('('+spec.func.toString()+')(...args)',
      {args:spec.args,document:doc,location:new URL(page),innerWidth:800,innerHeight:600})
  }];
  const node=item=>({props:{item}}),item={id:'22',author:'selected',video:{downloadAddr:url}};
  const records=[node({...item,id:'11',author:'previous'}),node(item)];
  owner.__reactProps$fixture={children:{props:{children:records}}};
  assert.equal(await manager.cardItem(sender,'22'),null);
  assert.deepEqual(await manager.cardItem(sender,'22',true),{id:'22',url,post:'https://www.tiktok.com/@selected/video/22'});
  video.currentSrc='blob:https://www.tiktok.com/selected';
  for(const flag of [true,1]){
    item.videoControl={allowDownload:flag};
    assert.equal((await manager.cardItem(sender,'22',true)).allowDownload,true);
  }
  records.push(node({...item,videoControl:{}}));
  assert.notEqual((await manager.cardItem(sender,'22',true)).allowDownload,true);
  records.pop();
  video.currentSrc='https://v16.tiktok.com/other';
  assert.notEqual((await manager.cardItem(sender,'22',true)).allowDownload,true);
  item.video.bitrateInfo=[{PlayAddr:{UrlList:[video.currentSrc]}}];
  assert.equal((await manager.cardItem(sender,'22',true)).allowDownload,true);
  item.videoControl.allowDownload='true';
  assert.notEqual((await manager.cardItem(sender,'22',true)).allowDownload,true);
  item.videoControl.allowDownload=0;
  assert.deepEqual(await manager.cardItem(sender,'22',true),{id:'22',restricted:true});
  item.videoControl.allowDownload=true;
  records.push(node({...item,video:{downloadAddr:url+'-other'}}));
  assert.deepEqual(await manager.cardItem(sender,'22',true),{id:'22',conflicting:true});
  records.push(node({...item,videoControl:{allowDownload:false}}));
  assert.deepEqual(await manager.cardItem(sender,'22',true),{id:'22',restricted:true});
  records.length=2;video.mediaKeys={};assert.equal(await manager.cardItem(sender,'22',true),null);
  video.mediaKeys=null;section.parentElement={};assert.equal(await manager.cardItem(sender,'22',true),null);
});

test('Explore reads the clicked player inside its dialog and ignores the previously displayed post',async()=>{
  const vm=require('node:vm'),{api,manager,state}=fixture();
  const page='https://www.tiktok.com/@selected/video/22',url='https://v16.tiktok.com/export22';
  state.mediaGranted=true;state.tab.url=page;
  const sender={frameId:0,documentId:'explore',url:page,tab:state.tab};
  const close={},dialog={querySelector:key=>key==='[data-e2e="browse-close"]'?close:null};
  const owner={parentElement:dialog,contains:node=>node===close};
  const browse={parentElement:owner,closest:()=>dialog,contains:()=>false};
  const video={isConnected:true,currentSrc:url,closest:s=>s==='[data-e2e="browse-video"]'?browse:null,
    getBoundingClientRect:()=>({width:400,height:300,top:100,bottom:400,left:100,right:500})};
  const doc={querySelectorAll:()=>[video]};
  api.scripting.executeScript=async spec=>[{frameId:0,documentId:sender.documentId,
    result:vm.runInNewContext('('+spec.func.toString()+')(...args)',
      {args:spec.args,document:doc,location:new URL(page),innerWidth:800,innerHeight:600})}];
  const clicked={id:'22',author:'selected',video:{downloadAddr:url},videoControl:{allowDownload:true}};
  const neighbor={...clicked,id:'11',author:'previous'};
  const records=[{props:{item:neighbor}},{props:{item:clicked}}];
  owner.__reactProps$fixture={children:records};
  dialog.__reactProps$fixture={children:[{props:{item:{...clicked,video:{downloadAddr:'https://v16.tiktok.com/stale'}}}}]};
  assert.equal(await manager.cardItem(sender,'22'),null);
  assert.deepEqual(await manager.cardItem(sender,'22',true),{id:'22',url,post:page,allowDownload:true});
  clicked.videoControl.allowDownload=false;
  assert.deepEqual(await manager.cardItem(sender,'22',true),{id:'22',restricted:true});
  records.pop();
  assert.equal(await manager.cardItem(sender,'22',true),null);
});

test('the rendered player returns the clicked post’s own playback addresses, with or without a download address',async()=>{
  const vm=require('node:vm'),{api,manager,state}=fixture(),reasons=[];
  const page='https://www.tiktok.com/@selected/video/22',post=page,url='https://v16.tiktok.com/export22';
  state.mediaGranted=true;state.tab.url=page;manager.trace=(event,fields)=>reasons.push(fields.reason);
  const sender={frameId:0,documentId:'post',url:page,tab:state.tab};
  const owner={},section={parentElement:owner},card={contains:el=>el===owner};
  const video={isConnected:true,currentSrc:'blob:https://www.tiktok.com/selected',
    getBoundingClientRect:()=>({width:400,height:300,left:100,right:500,top:100,bottom:400}),
    closest:s=>s.startsWith('article')?card:s.startsWith('section')?section:null};
  api.scripting.executeScript=async spec=>[{frameId:0,documentId:sender.documentId,
    result:vm.runInNewContext('('+spec.func.toString()+')(...args)',
      {args:spec.args,document:{querySelectorAll:()=>[video]},location:new URL(page),innerWidth:800,innerHeight:600})}];
  const play='https://v16.tiktok.com/play22',rates=['https://v19.tiktok.com/a','https://v16.tiktok.com/b',
    'https://v16.tiktok.com.example/c','https://v16.tiktok.com/d','https://v16.tiktok.com/fifth'];
  const item={id:'22',author:'selected',video:{downloadAddr:url,playAddr:play,bitrateInfo:[{PlayAddr:{UrlList:rates}}]}};
  const neighbour={id:'11',author:'previous',video:{downloadAddr:url+'-11',playAddr:'https://v16.tiktok.com/play11'}};
  owner.__reactProps$fixture={children:[{props:{item:neighbour}},{props:{item}},{props:{item}}]};
  // Four addresses per quality, and only TikTok's own HTTPS hosts.
  const sources=[play,rates[0],rates[1],rates[3]];
  assert.deepEqual(await manager.cardItem(sender,'22',true),{id:'22',url,post,sources,primary:play});
  assert.equal(reasons.at(-1),'needs_download_command');
  item.video.downloadAddr='';
  assert.deepEqual(await manager.cardItem(sender,'22',true),{id:'22',post,sources,primary:play});
  assert.equal(reasons.at(-1),'download_address_missing');
  delete item.video.playAddr;
  assert.deepEqual(await manager.cardItem(sender,'22',true),{id:'22',post,sources:sources.slice(1)});
  item.videoControl={allowDownload:false};
  assert.deepEqual(await manager.cardItem(sender,'22',true),{id:'22',restricted:true});
  delete item.videoControl;item.video={};
  assert.equal(await manager.cardItem(sender,'22',true),null);
  item.video={downloadAddr:'https://v16.tiktok.com.example/export',playAddr:play};
  assert.equal(await manager.cardItem(sender,'22',true),null,'A malformed download address is not a missing one');
});

test('a post page matches the clicked clip’s playing file when TikTok’s Download command cannot be confirmed',async()=>{
  const post='https://www.tiktok.com/@selected/video/22',url='https://v16.tiktok.com/export22';
  const play='https://v16.tiktok.com/play22',rate='https://v19.tiktok.com/rate22';
  const f=await contentFixture([{top:120,bottom:460,left:100,right:600}],{hostname:'www.tiktok.com',pathname:'/@selected/video/22'});
  const video=f.videos[0],card={},wrapper={id:'xgwrapper-1-22'},section={parentElement:{}};
  video.closest=selector=>selector==='[id^="xgwrapper-"][id$="-22"]'?wrapper:
    selector==='article[data-e2e="recommend-list-item-container"]'?card:selector==='section[data-e2e="feed-video"]'?section:null;
  Object.assign(video,{currentSrc:'blob:https://www.tiktok.com/selected',currentTime:2,readyState:4});
  // Explore and a scrolled post page hold no details for the clicked post.
  f.context.document.getElementById=()=>null;
  f.context.fetch=async()=>assert.fail('The clicked player already identified its post');
  const menu=playerDownloadMenu(f,video);
  const item={id:'22',post,url,sources:[play,rate],primary:play};
  // The card holds no record on a post page. Its playing section does.
  const click=async(answer,started=true)=>{
    f.replies.push(...(started?[{item:null}]:[]),{item:answer});
    const pending=f.click();await f.settle();f.advance(2000);await pending;
    return f.messages.at(-1);
  };
  f.layout();menu.mode='absent';
  const missing=await click(item);
  assert.equal(menu.opens,1);assert.equal(menu.closes,1);
  assert.equal(missing.tiktokPost,post);assert.equal(missing.offeredFile,undefined);
  assert.deepEqual(missing.tiktokPlayer,{sources:[play,rate],primary:play});
  assert.equal(await f.context.__idmVideoButton.confirmDownload(url),false,'The unconfirmed export stays unavailable');
  menu.mode='disabled';
  assert.deepEqual((await click(item)).tiktokPlayer,{sources:[play,rate],primary:play});

  // A clip without a download address needs no menu check.
  const opens=menu.opens,{url:_,...withheld}=item;
  const playingOnly=await click(withheld);
  assert.equal(menu.opens,opens);assert.equal(playingOnly.offeredFile,undefined);
  assert.deepEqual(playingOnly.tiktokPlayer,{sources:[play,rate],primary:play});

  // A confirmed command still sends TikTok's own export.
  menu.mode='enabled';
  const exported=await click(item);
  assert.deepEqual(exported.offeredFile,{url,filename:'TikTok 22.mp4',verifiedPlayer:true});
  assert.equal(exported.tiktokPlayer.reason,'player_export');

  // Only this clip's playback addresses qualify, never the unconfirmed export.
  menu.mode='absent';
  assert.deepEqual((await click({...item,sources:[url,play,'https://v16.tiktok.com.example/other'],primary:url})).tiktokPlayer,
    {sources:[play]});
  assert.deepEqual((await click({...item,sources:[url],primary:url})).tiktokPlayer,{sources:[],reason:'download_command_missing'});
  assert.deepEqual((await click({id:'22',restricted:true})).tiktokPlayer,{reason:'restricted'});

  // A player with a direct address can match only that address.
  video.currentSrc=rate;
  assert.deepEqual((await click(item)).tiktokPlayer,{sources:[rate]});
  video.currentSrc='https://v16.tiktok.com/another';
  assert.deepEqual((await click(item)).tiktokPlayer,{reason:'download_command_missing'});

  // The browser has loaded no file for a clip that never started.
  Object.assign(video,{currentSrc:'blob:https://www.tiktok.com/selected',paused:true,currentTime:0});
  assert.deepEqual((await click(item,false)).tiktokPlayer,{reason:'download_command_missing'});
});

test('a normal click verifies the exact player’s enabled export before the desktop job starts',async()=>{
  const main='[id^="xgwrapper-"][id$="-22"]';
  const f=await contentFixture([{main,top:200,bottom:500,left:200,right:700}],{hostname:'www.tiktok.com',pathname:'/@selected/video/22'});
  const doc=f.context.document,v=f.videos[0],url='https://v16.tiktok.com/export',control={};
  const item={id:'22',video:{playAddr:'https://v16.tiktok.com/play',downloadAddr:url},videoControl:control};
  doc.getElementById=()=>({textContent:JSON.stringify({__DEFAULT_SCOPE__:{'webapp.video-detail':{itemInfo:{itemStruct:item}}}})});
  Object.assign(v,{localName:'video',currentSrc:'blob:https://www.tiktok.com/selected',readyState:4,currentTime:1});
  const menu=playerDownloadMenu(f,v),confirm=(u=url)=>f.context.__idmVideoButton.confirmDownload(u,new AbortController().signal);
  let now=Date.now();f.context.Date={now:()=>now};
  await f.click(undefined,false);assert.equal(menu.opens,0);
  await f.click();assert.equal(f.messages.at(-1).offeredFile.url,url);
  assert.equal(f.messages.at(-1).offeredFile.confirmInTab,undefined);
  assert.equal(menu.opens,1);assert.equal(menu.closes,1);
  assert.equal(await confirm(url+'?other'),false);
  assert.equal(await confirm(),true);assert.equal(menu.opens,1);
  now+=11*60*1000;menu.mode='disabled';
  assert.equal(await confirm(),false);assert.equal(menu.opens,2);assert.equal(menu.closes,2);
  await f.click();assert.equal(f.messages.at(-1).offeredFile,undefined);
  assert(!f.messages.at(-1).tiktokPlayer.sources.includes(url));
  menu.mode='enabled';await f.click();control.allowDownload=false;assert.equal(await confirm(),false);
  delete control.allowDownload;f.location.pathname='/@other/video/33';assert.equal(await confirm(),false);
});

test('a stale clicked post retries once in place and a paused post keeps its download checks',async()=>{
  const post='https://www.tiktok.com/@selected/video/22', play='https://v16.tiktok.com/play22', file='https://v16.tiktok.com/export22';
  const main='[id^="xgwrapper-"][id$="-22"]', f=await contentFixture([{main,top:120,bottom:460,left:100,right:600}],
    {hostname:'www.tiktok.com',pathname:'/@selected/video/22'});
  const doc=f.context.document, video=f.videos[0], menu=playerDownloadMenu(f,video);
  const item={id:'11',video:{playAddr:play,downloadAddr:file},videoControl:{allowDownload:true}};
  doc.getElementById=()=>({textContent:JSON.stringify({__DEFAULT_SCOPE__:{'webapp.video-detail':{itemInfo:{itemStruct:item}}}})});
  Object.assign(video,{currentSrc:play,readyState:4,currentTime:2});
  let reads=0;
  f.context.fetch=async(url,options)=>{
    reads++;assert.equal(url,post);assert.equal(options.credentials,'omit');assert.equal(options.redirect,'error');
    return new Response('Unavailable',{status:403});
  };
  await f.click();
  const refused=f.messages.at(-1);
  assert.equal(reads,1);assert.equal(refused.tiktokPost,post);assert.equal(refused.tiktokPlayer.reason,'wrong_video');
  assert.equal(refused.tiktokPlayer.permalink.status,403);assert.equal(refused.offeredFile,undefined);

  // A second scroll during the refused request cannot hand off the wrong post.
  f.context.fetch=async()=>{f.location.search='?modal_id=33';return new Response('',{status:403});};
  const reviews=f.messages.length;await f.click();assert.equal(f.messages.length,reviews);
  f.location.search='';item.id='22';
  Object.assign(video,{paused:true,currentTime:0,readyState:1});
  await f.click();
  const paused=f.messages.at(-1);
  assert.equal(paused.offeredFile.url,file);assert.equal(paused.tiktokPlayer.sources,undefined);
  assert.equal(await f.context.__idmVideoButton.confirmDownload(file),true);
  item.videoControl.allowDownload=false;await f.click();
  assert.equal(f.messages.at(-1).tiktokPlayer.reason,'restricted');
  assert.equal(await f.context.__idmVideoButton.confirmDownload(file),false);
  delete item.videoControl.allowDownload;menu.mode='disabled';await f.click();
  assert.equal(f.messages.at(-1).offeredFile,undefined);assert.equal(menu.opens,1);
});

test('an absent command, stale player or unrelated open menu cannot grant an export',async()=>{
  const main='[id^="xgwrapper-"][id$="-22"]',url='https://v16.tiktok.com/export';
  const f=await contentFixture([{main,top:200,bottom:500,left:200,right:700}],{hostname:'www.tiktok.com',pathname:'/@selected/video/22'});
  const v=f.videos[0],item={id:'22',video:{playAddr:'https://v16.tiktok.com/play',downloadAddr:url}};
  Object.assign(v,{localName:'video',currentSrc:'blob:https://www.tiktok.com/selected',readyState:4,currentTime:1});
  f.context.document.getElementById=()=>({textContent:JSON.stringify({__DEFAULT_SCOPE__:{'webapp.video-detail':{itemInfo:{itemStruct:item}}}})});
  const menu=playerDownloadMenu(f,v);
  menu.menu={getClientRects:()=>[{}],computedStyle:{visibility:'visible'},innerText:'Unrelated menu',closest:()=>null};
  await f.click();assert.equal(f.messages.at(-1).offeredFile,undefined);
  assert.equal(menu.opens,0);assert.equal(menu.closes,0);
  menu.menu=null;menu.mode='absent';
  const clicking=f.click();await f.settle();f.advance(2000);await clicking;
  assert.equal(f.messages.at(-1).offeredFile,undefined);assert.equal(menu.closes,1);
  menu.mode='enabled';menu.afterOpen=()=>f.events.contextmenu({type:'contextmenu',target:{}});
  await f.click();assert.equal(f.messages.at(-1).offeredFile,undefined);
  assert.equal(menu.closes,1,'The other open menu belongs to the user');
  menu.menu=null;menu.afterOpen=()=>{f.location.pathname='/@switched/video/33';};
  const count=f.messages.length;await f.click();assert.equal(f.messages.length,count);
});

test('one player click waits for the previous menu to unmount and verifies only the new command',async()=>{
  const main='[id^="xgwrapper-"][id$="-22"]',url='https://v16.tiktok.com/export22';
  const f=await contentFixture([{main,top:200,bottom:500,left:200,right:700}],{hostname:'www.tiktok.com',pathname:'/@selected/video/22'});
  const video=f.videos[0],item={id:'22',video:{downloadAddr:url}};
  Object.assign(video,{currentSrc:'blob:https://www.tiktok.com/selected',readyState:4,currentTime:1});
  f.context.document.getElementById=()=>({textContent:JSON.stringify({__DEFAULT_SCOPE__:{'webapp.video-detail':{itemInfo:{itemStruct:item}}}})});
  const menu=playerDownloadMenu(f,video);
  let notify;
  f.context.MutationObserver=class{constructor(fn){notify=fn;}observe(){}disconnect(){}};
  const shell={getClientRects:()=>[{}],computedStyle:{visibility:'visible'},closest:()=>null,innerText:'',querySelectorAll:()=>[]};
  const hidden={getClientRects:()=>[],closest:()=>null};
  menu.previous=[shell];
  const pending=f.click();await f.settle();
  assert.equal(menu.opens,0);assert.equal(menu.closes,0);
  notify();assert.equal(menu.opens,0);
  menu.previous=[];
  menu.afterOpen=()=>{menu.previous=[hidden];};
  notify();await pending;
  assert.equal(menu.opens,1);assert.equal(menu.closes,1);
  assert.deepEqual(f.messages.at(-1).offeredFile,{url,filename:'TikTok 22.mp4',verifiedPlayer:true});

  // A permanently retained shell blocks TikTok's own menu. It cannot grant a download.
  const blocked=f.click();await f.settle();f.advance(2000);await blocked;
  assert.equal(menu.opens,1);assert.equal(menu.closes,1);
  assert.equal(f.messages.at(-1).offeredFile,undefined);
  assert.equal(f.messages.at(-1).tiktokPlayer.reason,'menu_busy');
});

async function permalinkFixture() {
  const main='[id^="xgwrapper-"][id$="-22"]',post='https://www.tiktok.com/@selected/video/22';
  const f=await contentFixture([{main,top:200,bottom:500,left:200,right:700}],{hostname:'www.tiktok.com',pathname:'/@selected',search:'?modal_id=22'},{permalinks:[post]});
  Object.assign(f.videos[0],{currentSrc:'blob:https://www.tiktok.com/selected',readyState:4,currentTime:2});
  f.context.document.getElementById=()=>null;
  return {f,post};
}

test('a TikTok modal can match playback from its public permalink without offering a different session’s export',async()=>{
  const {f,post}=await permalinkFixture();
  let id='22';
  f.context.fetch=async(url,options)=>{
    assert.equal(url,post);assert.equal(options.credentials,'omit');assert.equal(options.redirect,'error');
    const item={id,video:{playAddr:'https://v16.tiktok.com/play',downloadAddr:'https://v16.tiktok.com/export'},videoControl:{allowDownload:true}};
    const json=JSON.stringify({__DEFAULT_SCOPE__:{'webapp.video-detail':{itemInfo:{itemStruct:item}}}});
    const response=new Response('<script id="__UNIVERSAL_DATA_FOR_REHYDRATION__" type="application/json">'+json+'</script>',{headers:{'content-type':'text/html'}});
    Object.defineProperty(response,'url',{value:post});return response;
  };
  await f.click();assert(f.messages.at(-1).tiktokPlayer.sources.includes('https://v16.tiktok.com/play'));
  assert.equal(f.messages.at(-1).offeredFile,undefined);
  // A prior post left in the embedded data takes the same in-place lookup.
  f.context.document.getElementById=()=>({textContent:JSON.stringify({__DEFAULT_SCOPE__:{
    'webapp.video-detail':{itemInfo:{itemStruct:{id:'11'}}}}})});
  await f.click();const fromFeed=f.messages.at(-1);
  assert.equal(fromFeed.tiktokPost,post);assert(fromFeed.tiktokPlayer.sources.includes('https://v16.tiktok.com/play'));
  assert.equal(fromFeed.tiktokPlayer.permalink.reason,'success');assert.equal(fromFeed.offeredFile,undefined);
  id='33';await f.click();assert.equal(f.messages.at(-1).tiktokPlayer.sources,undefined);
  assert.equal(f.messages.at(-1).offeredFile,undefined);
});

test('a stalled public permalink lookup aborts after 3.5 seconds and reports a timeout',async()=>{
  const {f}=await permalinkFixture();
  let signal;
  f.context.fetch=(_url,options)=>new Promise((_,reject)=>{
    signal=options.signal;
    signal.addEventListener('abort',()=>reject(signal.reason),{once:true});
  });
  const pending=f.click();
  await f.settle();
  f.advance(3499);
  assert.equal(signal.aborted,false);
  f.advance(1);
  assert.equal(signal.aborted,true);
  await pending;
  assert.equal(f.messages.at(-1).tiktokPlayer.permalink.reason,'timeout');
});

test('newly signed exports from separate post lookups stay out of the review until the selected document offers the file',async()=>{
  const post='https://www.tiktok.com/@selected/video/22';
  const f=await contentFixture([{main:'[id^="xgwrapper-"][id$="-22"]',top:180,bottom:540,left:150,right:700}],
    {hostname:'www.tiktok.com',pathname:'/@selected/video/22',search:'?lang=en'});
  const video=f.videos[0], exportUrl='https://v16.tiktok.com/export';
  Object.assign(video,{currentSrc:'https://v16.tiktok.com/play?session=original',readyState:4,currentTime:2});
  f.context.document.getElementById=()=>({textContent:JSON.stringify({__DEFAULT_SCOPE__:{'webapp.user-detail':{}}})});
  const item={id:'22',video:{playAddr:'https://v16.tiktok.com/play?session=permalink',downloadAddr:exportUrl}};
  f.context.fetch=async(url,options)=>{
    assert.equal(url,post);assert.equal(options.credentials,'omit');assert.equal(options.redirect,'error');
    const data=JSON.stringify({__DEFAULT_SCOPE__:{'webapp.video-detail':{itemInfo:{itemStruct:item}}}});
    const r=new Response('<script id="__UNIVERSAL_DATA_FOR_REHYDRATION__">'+data+'</script>',{headers:{'content-type':'text/html'}});
    Object.defineProperty(r,'url',{value:post});return r;
  };
  await f.click();const first=f.messages.at(-1);
  assert.equal(first.offeredFile,undefined);
  assert.equal(first.tiktokPlayer.sources,undefined);
  assert.equal(first.tiktokPlayer.permalink?.reason,'no_match');
  assert.equal(first.tiktokPlayer.permalink?.status,200);
  for(const change of [{id:'33'},{id:'22',videoControl:{allowDownload:false}}]){
    Object.assign(item,change);await f.click();assert.equal(f.messages.at(-1).offeredFile,undefined);
  }
  f.context.fetch=async()=>new Response('unavailable',{status:403});
  await f.click();const refused=f.messages.at(-1);
  assert.equal(refused.offeredFile,undefined);assert.equal(refused.tiktokPlayer.permalink?.status,403);
  delete item.videoControl;
  f.context.document.getElementById=()=>({textContent:JSON.stringify({__DEFAULT_SCOPE__:{'webapp.video-detail':{itemInfo:{itemStruct:item}}}})});
  const menu=playerDownloadMenu(f,video);
  await f.click();const direct=f.messages.at(-1);
  assert.equal(direct.offeredFile?.url,exportUrl);
  assert.equal(direct.offeredFile.confirmInTab,undefined);
  assert.equal(menu.opens,1);
  assert.equal(direct.tiktokPlayer.sources,undefined);
});

test('Dailymotion iframe players get a top-page button without reading their documents',async()=>{
  for(const src of ['https://geo.dailymotion.com/player/xtv3w.html?', 'https://www.dailymotion.com/embed/video/xbv5ovm']) {
    const frame={src,top:100,bottom:460,left:200,right:840};
    const f=await contentFixture([],{hostname:'www.dailymotion.com',pathname:'/video/xbv5ovm'},{frames:[frame]});
    assert.equal(f.buttons.filter(b=>!b.removed).length,1,src);
    assert.equal(f.buttons.at(-1).style.top,'58px');
    frame.top=0;frame.bottom=360;f.layout();assert.equal(f.buttons.at(-1).style.top,'366px');
    frame.src='https://example.test/unrelated';f.layout();assert(f.buttons.every(b=>b.removed));
  }
});

test('embedded player detection rejects unrelated frames and respects visibility and site opt-outs',async()=>{
  for(const src of ['https://geo.dailymotion.com.attacker.test/player/xtv3w.html',
    'https://geo.dailymotion.com@attacker.test/player/xtv3w.html',
    'https://user:password@geo.dailymotion.com/player/xtv3w.html',
    'https://geo.dailymotion.com/ads/xtv3w.html','https://example.test/player/xtv3w.html',
    'javascript:alert(1)','http://geo.dailymotion.com/player/xtv3w.html']) {
    const f=await contentFixture([],undefined,{frames:[{src,top:100,bottom:460,left:200,right:840}]});
    assert.equal(f.buttons.filter(b=>!b.removed).length,0,src);
  }
  const frame={src:'https://geo.dailymotion.com/player/xtv3w.html',top:100,bottom:460,left:200,right:840};
  const f=await contentFixture([],undefined,{frames:[frame]});
  await f.enable(false);assert.equal(f.hosts.filter(h=>!h.removed).length,0);
  await f.enable(true);assert.equal(f.hosts.filter(h=>!h.removed).length,1);
  frame.bottom=frame.top;f.layout();assert(f.buttons.at(-1).removed);
});

test('revocation removes an existing overlay and an older refresh cannot resurrect a disabled overlay',async()=>{
  const f=await contentFixture([{top:100,bottom:460,left:0,right:640}]);
  assert.equal(f.hosts.filter(h=>!h.removed).length,1);
  await f.permission(false);assert.equal(f.hosts.filter(h=>!h.removed).length,0);
  await f.permission(true);assert.equal(f.hosts.filter(h=>!h.removed).length,1);
  let resolve;f.replies.push(new Promise(r=>resolve=r));const old=f.refresh();
  await f.enable(false);assert.equal(f.hosts.filter(h=>!h.removed).length,0);
  resolve({ok:true,enabled:true});await old;
  assert.equal(f.hosts.filter(h=>!h.removed).length,0);
});
test('re-enabling a button after pending layout work still follows the video',async()=>{
  const box={top:100,bottom:460,left:0,right:640},f=await contentFixture([box]);
  assert.equal(f.buttons.at(-1).style.top,'58px');f.events.scroll();assert.equal(f.timers.size,1);
  await f.enable(false);assert.equal(f.timers.size,0);await f.enable(true);
  box.top=200;box.bottom=560;f.layout();
  assert.equal(f.buttons.at(-1).style.top,'158px');
});
test('buttons stay outside players with below/side fallbacks and hide when no space exists',async()=>{
  const box={top:100,bottom:460,left:200,right:840},f=await contentFixture([box]);
  assert.equal(f.buttons.at(-1).style.top,'58px');
  box.top=0;box.bottom=360;f.layout();assert.equal(f.buttons.at(-1).style.top,'366px');
  box.bottom=850;f.layout();assert.equal(f.buttons.at(-1).style.left,'846px');
  box.left=0;box.right=1100;f.layout();assert(f.buttons.every(button=>button.removed));
  box.top=100;box.bottom=460;box.left=200;box.right=840;f.layout();assert.equal(f.buttons.at(-1).style.top,'58px');
});
test('buttons share the width of their widest state label, capped at 240 px',async()=>{
  const box={top:100,bottom:460,left:200,right:840},f=await contentFixture([box]);
  const widest=Math.max(...['Download video','Opening…','Opened in app','Try again'].map(fakeWidth));
  assert.equal(f.buttons.at(-1).style.width,`${widest}px`);assert.equal(f.buttons.at(-1).style.left,`${840-widest}px`);
  const long=await contentFixture([box],undefined,{translate:text=>`${text} in a very long translated wording`});
  assert.equal(long.buttons.at(-1).style.width,'240px');assert.equal(long.buttons.at(-1).style.left,'600px');
});
test('a button cannot cover a neighboring video or another button',async()=>{
  const players=[{left:200,right:840,top:100,bottom:460},{left:200,right:840,top:0,bottom:100}];
  const f=await contentFixture(players),placed=[];
  for(const button of f.buttons.filter(b=>!b.removed)) {
    const p={left:parseFloat(button.style.left),top:parseFloat(button.style.top)};p.right=p.left+parseFloat(button.style.width);p.bottom=p.top+36;
    for(const other of [...players,...placed])assert(p.right<=other.left || p.left>=other.right || p.bottom<=other.top || p.top>=other.bottom);
    placed.push(p);
  }
  assert.equal(placed.length,2);
});
test('YouTube offers the button only beside a video page main player, never banners or previews',async()=>{
  // The Music page carousel banner plays a muted preview; the watch player sits below it.
  const banner={top:100,bottom:560,left:40,right:858},player={top:600,bottom:800,left:40,right:400,main:'#movie_player'};
  const f=await contentFixture([banner,player],{hostname:'www.youtube.com',pathname:'/channel/UC-9-kyTW8ZkZNDHQJ6FgpwQ'});
  assert.equal(f.buttons.filter(b=>!b.removed).length,0);
  f.location.pathname='/watch';f.layout();
  const shown=f.buttons.filter(b=>!b.removed);
  // One button, below the player and clear of the banner it still avoids.
  assert.equal(shown.length,1);assert.equal(shown[0].style.left,'262px');assert.equal(shown[0].style.top,'806px');
  assert(parseFloat(shown[0].style.top)>=banner.bottom);
  player.main='#shorts-player';f.location.pathname='/shorts/1_CFSqGgvaI';f.layout();
  assert.equal(f.buttons.filter(b=>!b.removed).length,0);
  f.advance(2000);
  assert.equal(f.buttons.filter(b=>!b.removed).length,1);
  f.location.pathname='/results';f.layout();
  assert.equal(f.buttons.filter(b=>!b.removed).length,0);
});
test('Shorts wait two seconds per clip, ignore layout noise and send one review on click',async()=>{
  const f=await contentFixture([{top:100,bottom:740,left:300,right:660,main:'#shorts-player'}],
    {hostname:'www.youtube.com',pathname:'/shorts/cn1k-M5U5kc'});
  const visible=()=>f.buttons.filter(b=>!b.removed);
  f.advance(1500);f.layout();f.advance(349);
  assert.equal(visible().length,0);
  f.advance(1);assert.equal(visible().length,1);
  assert.deepEqual(f.messages.map(m=>m.action),['video_button_state']);
  const first=visible()[0];
  await f.click(first);
  assert.deepEqual(f.messages.map(m=>m.action),['video_button_state','on_page_videos']);
  f.location.pathname='/shorts/YE7VzlLtp-4';
  await f.click(first); // The old button is still painted during the scroll event.
  assert.equal(f.messages.length,2);
  f.layout();assert.equal(visible().length,0);
  f.advance(1600);
  f.location.pathname='/shorts/cn1k-M5U5kc';f.layout();
  f.advance(1999);assert.equal(visible().length,0);
  f.advance(1);assert.equal(visible().length,1);
  assert.notEqual(visible()[0],first);
});
test('Shorts wait for video data, reset on player reuse and cancel on disable',async()=>{
  const f=await contentFixture([{top:100,bottom:740,left:300,right:660,main:'#movie_player',readyState:1}],
    {hostname:'m.youtube.com',pathname:'/shorts/cn1k-M5U5kc/'});
  const count=()=>f.buttons.filter(b=>!b.removed).length;
  f.advance(2500);assert.equal(count(),0);
  const video=f.videos[0];
  video.readyState=2;f.events.loadeddata({target:video});f.advance(150);
  assert.equal(count(),1);
  video.currentSrc='blob:next';f.layout();f.advance(1999);assert.equal(count(),0);
  f.advance(1);assert.equal(count(),1);
  f.events.emptied({type:'emptied',target:video});f.advance(150);assert.equal(count(),0);
  await f.enable(false);assert.equal(f.timers.size,0);
  f.advance(3000);assert.equal(count(),0);
  await f.enable(true);f.advance(2000);assert.equal(count(),1);
  f.location.pathname='/shorts/invalid';f.layout();f.advance(2000);assert.equal(count(),0);
});
test('Shorts never offer a preloaded neighbor while the active player is unavailable',async()=>{
  const f=await contentFixture([
    {top:100,bottom:740,left:80,right:440,main:'#shorts-player'},
    {top:100,bottom:740,left:600,right:960,main:'#shorts-player',readyState:0}
  ],{hostname:'www.youtube.com',pathname:'/shorts/cn1k-M5U5kc'});
  const active=f.videos[1],closest=active.closest;
  active.closest=selector=>selector==='ytd-reel-video-renderer[is-active]'?{}:closest(selector);
  const visible=()=>f.buttons.filter(button=>!button.removed);
  f.layout();f.advance(2000);assert.equal(visible().length,0);
  active.readyState=4;f.layout();
  assert.equal(visible().length,1);
  assert(parseFloat(visible()[0].style.left)>=600);
  f.events.encrypted({target:active});f.advance(150);
  assert.equal(visible().length,0);
  assert.deepEqual(f.messages.map(m=>m.action),['video_button_state']);
});
test('other sites keep a button for every visible player',async()=>{
  const f=await contentFixture([{top:100,bottom:460,left:200,right:840}],{hostname:'youtube.com.example.test',pathname:'/channel/x'});
  assert.equal(f.buttons.filter(b=>!b.removed).length,1);
});
test('Bilibili offers the button only beside a video page main player, never card previews',async()=>{
  // Home page cards play muted hover previews; a video page has one main player.
  const card={top:100,bottom:300,left:40,right:400},player={top:400,bottom:800,left:40,right:700,main:'.bpx-player-container'};
  const f=await contentFixture([card,player],{hostname:'www.bilibili.com',pathname:'/'});
  assert.equal(f.buttons.filter(b=>!b.removed).length,0);
  f.location.pathname='/video/BV1hCnw65EaE/';f.layout();
  assert.equal(f.buttons.filter(b=>!b.removed).length,1);
  f.location.pathname='/video/av170001';f.layout();
  assert.equal(f.buttons.filter(b=>!b.removed).length,1);
  // Bangumi episode and season pages use the same player.
  f.location.pathname='/bangumi/play/ep733316';f.layout();
  assert.equal(f.buttons.filter(b=>!b.removed).length,1);
  f.location.pathname='/bangumi/play/ss28747/';f.layout();
  assert.equal(f.buttons.filter(b=>!b.removed).length,1);
  f.location.pathname='/bangumi/media/md28747';f.layout();
  assert.equal(f.buttons.filter(b=>!b.removed).length,0);
  f.location.pathname='/v/popular/all';f.layout();
  assert.equal(f.buttons.filter(b=>!b.removed).length,0);
});
test('Bilibili video links open a native preview and other Bilibili pages are not previews',()=>{
  for (const url of ['https://www.bilibili.com/video/BV1hCnw65EaE/?p=2','https://bilibili.com/video/BV1hCnw65EaE','https://m.bilibili.com/video/av170001','https://www.bilibili.com/bangumi/play/ep733316?from_spmid=666.25','https://m.bilibili.com/bangumi/play/ss28747/']) {
    const request=IDMCore.makeRequest(url,'00000000-0000-4000-8000-000000000001');
    assert.equal(request.action,'preview_video',url); assert(request.request_id.startsWith('hls:'));
  }
  for (const url of ['https://www.bilibili.com/','https://space.bilibili.com/1/video','https://bilibili.com.example.test/video/BV1hCnw65EaE','https://www.bilibili.com/video/BV1hCnw65EaE/extra','https://www.bilibili.com/bangumi/media/md28747','https://www.bilibili.com/bangumi/play/ep12x']) {
    assert.equal(IDMCore.makeRequest(url,'id').action,'add',url);
  }
});
test('TikTok offers the button only beside the page video, never the preloaded next one',async()=>{
  const id='7696495296011930887';
  const current={top:100,bottom:719,left:40,right:388,main:`[id^="xgwrapper-"][id$="-${id}"]`},next={top:100,bottom:719,left:500,right:848};
  const f=await contentFixture([current,next],{hostname:'www.tiktok.com',pathname:'/foryou'});
  assert.equal(f.buttons.filter(b=>!b.removed).length,0);
  f.location.pathname=`/@jannanickofficial/video/${id}`;f.layout();
  assert.equal(f.buttons.filter(b=>!b.removed).length,1);
  f.location.pathname='/@jannanickofficial/video/1234';f.layout();
  assert.equal(f.buttons.filter(b=>!b.removed).length,0);
});
test('the TikTok click carries only the selected post and rejects a stale or synthetic click',async()=>{
  const id='1234567890123456789', post='https://www.tiktok.com/@creator/video/'+id;
  const player={top:100,bottom:460,left:125,right:640,main:'[id^="xgwrapper-"][id$="-'+id+'"]'};
  const f=await contentFixture([player],{hostname:'m.tiktok.com',pathname:'/@creator/video/'+id+'/',search:'?tracking=unused'});
  const button=f.buttons.at(-1);
  await f.click(button,false);
  assert.equal(f.messages.length,1); // Initial permissions check only.
  await f.click(button);
  assert.deepEqual(f.messages.at(-1),{action:'on_page_videos',tiktokPost:post,tiktokPlayer:{reason:'player_not_ready'}});
  f.location.pathname='/@creator/video/1234';
  await f.click(button);
  assert.equal(f.messages.length,2);
  assert.match(button.title,/page changed/i);
});
test('a TikTok modal uses a matching post permalink, including when the profile belongs to someone else',async()=>{
  const id='1234567890123456789', post='https://www.tiktok.com/@creator/video/'+id;
  const player={top:100,bottom:460,left:125,right:640,main:'[id^="xgwrapper-"][id$="-'+id+'"]'};
  const page={hostname:'www.tiktok.com',pathname:'/@profile',search:'?modal_id='+id};
  for(const [permalinks,expected] of [
    [['https://www.tiktok.com/@next/video/1234','https://tiktok.com.example.test/@creator/video/'+id,post+'?tracking=unused'],post],
    [[], 'https://www.tiktok.com/@/video/'+id],
  ]) {
    const f=await contentFixture([player],page,{permalinks});
    await f.click();
    assert.deepEqual(f.messages.at(-1),{action:'on_page_videos',tiktokPost:expected,tiktokPlayer:{reason:'player_not_ready'}});
  }
});
test('a video button on another site keeps its normal media review',async()=>{
  const f=await contentFixture([{top:100,bottom:460,left:125,right:640}]);
  await f.click();
  assert.deepEqual(f.messages.at(-1),{action:'on_page_videos'});
});
test('Twitch offers the button only beside a video page player, never live previews',async()=>{
  const preview={top:100,bottom:300,left:40,right:400},player={top:400,bottom:800,left:40,right:700,main:'[data-a-target="video-player"]'};
  const f=await contentFixture([preview,player],{hostname:'www.twitch.tv',pathname:'/directory'});
  assert.equal(f.buttons.filter(b=>!b.removed).length,0);
  f.location.pathname='/videos/2902385151';f.layout();
  assert.equal(f.buttons.filter(b=>!b.removed).length,1);
  // Live channels are not finished videos.
  f.location.pathname='/twitch';f.layout();
  assert.equal(f.buttons.filter(b=>!b.removed).length,0);
});
test('Twitch video links open a native preview and other Twitch pages are not previews',()=>{
  for (const url of ['https://www.twitch.tv/videos/2902385151?t=1h2m3s','https://m.twitch.tv/videos/155322654/','https://twitch.tv/videos/1']) {
    const request=IDMCore.makeRequest(url,'00000000-0000-4000-8000-000000000001');
    assert.equal(request.action,'preview_video',url); assert(request.request_id.startsWith('hls:'));
  }
  for (const url of ['https://www.twitch.tv/twitch','https://www.twitch.tv/videos/0123','https://clips.twitch.tv/SomeClip','https://twitch.tv.example.test/videos/1','https://www.twitch.tv/videos/1/extra']) {
    assert.equal(IDMCore.makeRequest(url,'id').action,'add',url);
  }
});
test('TikTok video links open a native preview and other TikTok pages are not previews',()=>{
  for (const url of ['https://www.tiktok.com/@jannanickofficial/video/7696495296011930887?is_from_webapp=1','https://m.tiktok.com/@user.name_1/video/7696495296011930887/']) {
    const request=IDMCore.makeRequest(url,'00000000-0000-4000-8000-000000000001');
    assert.equal(request.action,'preview_video',url); assert(request.request_id.startsWith('hls:'));
  }
  for (const url of ['https://www.tiktok.com/foryou','https://www.tiktok.com/@jannanickofficial','https://www.tiktok.com/@user/photo/7696495296011930887','https://tiktok.com.example.test/@user/video/1']) {
    assert.equal(IDMCore.makeRequest(url,'id').action,'add',url);
  }
});
