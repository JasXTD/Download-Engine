const {test} = require('node:test');
const assert = require('node:assert/strict');
require('../extension/i18n.js');
require('../extension/core.js');
require('../extension/page-links.js');
require('../extension/media-diagnostics.js');
const {collect, normalizeScan, category, visibleLinks, selection, Manager} = globalThis.IDMPageLinks;
require('../extension/dailymotion.js');
const options = {queues:[{id:'main',name:'Main queue',running:true}],destinations:[{id:'automatic',name:'Automatic folders',path:null}]};
const scan = () => ({url:'https://example.test/list',title:'Files',links:[{url:'https://example.test/a.pdf#x',filename:'a.pdf',text:'Report'},{url:'https://example.test/b.zip',filename:'b.zip',text:'Archive'}]});
test('a TikTok click matches a file its document loaded before the clip’s address appeared',async()=>{
  const post='https://www.tiktok.com/@selected/video/22',url='https://v16.tiktok.com/second22',other='https://v16.tiktok.com/first11';
  const row=u=>({url:u,kind:'video',mime:'video/mp4',source:'network',size:4096});
  const f=fixture(),tab=f.tabs.get(0),trace=[];tab.url=post;f.manager.trace=(event,fields)=>trace.push([event,fields]);
  f.api.scripting.executeScript=async()=>[{frameId:0,documentId:'doc',result:{url:post,mode:'videos',title:'Selected',links:[]}}];
  // The page's own list restarts at each address. TikTok requested this clip before it.
  f.manager.detected=async()=>[];
  f.manager.tiktokFiles=async()=>[row(other),row(url)];
  let checked=false,bound;
  f.manager.relay={
    releaseFinished:async native=>{assert.equal(native,f.native);checked=true;},
    open:async(_tab,_doc,page,files,exact)=>{assert(checked);assert.equal(exact,url);return {port:42000,token:'fixture',page,origins:['https://v16.tiktok.com']};},
    bindReview:(session,id)=>{bound={session,id};}
  };
  f.send=async req=>req.action==='ping'?{capabilities:['tiktok_playing_file_v1','tiktok_post_fallback_v1','released_video_reviews_v1']}:{ok:true,version:1,preview_id:req.request_id};
  await f.manager.scan(tab,'videos','doc',post,{sources:[url],primary:url});
  const review=f.requests.at(-1).review;
  assert.deepEqual(bound,{session:review.browser_relay,id:f.requests.at(-1).request_id});
  assert.equal(review.tiktok_playing_post,post);assert.equal(review.tiktok_post_fallback,undefined);
  assert.deepEqual(review.items.map(item=>item.url),[url]);
  const match=trace.find(([event])=>event==='tiktok_match')[1];
  assert.equal(match.matches,1);assert.equal(match.observed,2);
});
test('a full relay reports the limit instead of silently sending a post-only lookup',async()=>{
  const post='https://www.tiktok.com/@selected/video/22',url='https://v16.tiktok.com/second22';
  const f=fixture();
  f.manager.relay={open:async()=>{throw Object.assign(Error('Four connections in use'),{relayFull:true});}};
  f.send=async()=>({capabilities:['tiktok_playing_file_v1','tiktok_post_fallback_v1']});
  await assert.rejects(f.manager.openScan({url:post,title:'Selected',mode:'videos',links:[]},{
    tabId:0,documentId:'doc',tiktokPostFallback:post,playingFile:{url,size:4096}
  }),/Four connections in use/);
  assert.deepEqual(f.requests.map(r=>r.action),['ping']);
  assert.equal(f.values['pending-video-review'],undefined);
});
test('a TikTok clip opened from the suggestion list uses the file its player loaded after the hover preview',async()=>{
  const post='https://www.tiktok.com/@selected/video/22',cdn='https://v16-webapp-prime.tiktok.com/video/tos/';
  const published=cdn+'normal-720',preview='https://v19-webapp-prime.tiktok.com/video/tos/normal-720',playing=cdn+'adaptive-1080';
  const row=u=>({url:u,kind:'video',mime:'video/mp4',source:'network',size:4096});
  const f=fixture(),tab=f.tabs.get(0),trace=[],opened=[];tab.url=post;f.manager.trace=(event,fields)=>trace.push([event,fields]);
  f.api.scripting.executeScript=async()=>[{frameId:0,documentId:'doc',result:{url:post,mode:'videos',title:'Selected',links:[]}}];
  f.manager.detected=async()=>[];
  // Hovering the tile loaded one address of the clip. Opening it loaded another. Its published primary was never requested.
  f.manager.tiktokFiles=async()=>[row(cdn+'another-clip'),row(preview),row(playing)];
  f.manager.relay={open:async(_tab,_doc,page,files,exact)=>{opened.push(exact);return {port:42000,token:'fixture',page,origins:['https://v16-webapp-prime.tiktok.com']};}};
  f.send=async req=>req.action==='ping'?{capabilities:['tiktok_playing_file_v1','tiktok_post_fallback_v1']}:{ok:true,version:1,preview_id:req.request_id};
  await f.manager.scan(tab,'videos','doc',post,{sources:[published,playing,preview],primary:published});
  const review=f.requests.at(-1).review;
  assert.equal(review.tiktok_playing_post,post);assert.equal(review.tiktok_post_fallback,undefined);
  assert.deepEqual(review.items.map(item=>item.url),[playing]);assert.deepEqual(opened,[playing]);
  const match=trace.find(([event])=>event==='tiktok_match')[1];
  assert.equal(match.matches,2);assert.equal(match.reason,'latest_match');
});
function fixture(userAgent = '') {
  const f={values:{},tabs:new Map([[0,{id:0,url:'https://example.test/list'}]]),requests:[],scans:0,sequence:0};
  f.uuid=()=>`00000000-0000-4000-8000-${String(++f.sequence).padStart(12,'0')}`;
  f.api={runtime:{getURL:file=>'extension://id/'+file,getManifest:()=>({manifest_version:3})},storage:{session:{
    get:async key=>structuredClone(key===null?f.values:{[key]:f.values[key]}),
    set:async value=>{ if(f.failSave?.(value)) throw Error('Storage unavailable'); Object.assign(f.values,structuredClone(value)); },
    remove:async key=>{delete f.values[key];}
  }},tabs:{
    query:async query=>query.active ? [f.tabs.get(0)] : [...f.tabs.values()],
    create:async args=>{const tab={id:f.tabs.size+1,...args}; f.tabs.set(tab.id,tab); return structuredClone(tab);},
    get:async id=>{if(!f.tabs.has(id)) throw Error('Missing tab'); return structuredClone(f.tabs.get(id));},
    update:async(id,args)=>{const tab=f.tabs.get(id); if(!tab) throw Error('Missing tab'); Object.assign(tab,args); await f.onNavigate?.(tab); return structuredClone(tab);}
  },scripting:{executeScript:async spec=>{ f.scans++; assert.deepEqual(spec.target,{tabId:0,frameIds:[0]}); assert.equal(spec.func,collect); return [{frameId:0,result:{...scan(),mode:spec.args[0]}}]; }}};
  f.native=async req=>{f.requests.push(structuredClone(req)); if(req.action==='batch_options') return {batch_options:options}; if(f.send) return f.send(req); if(req.action==='ping')return {ok:true,version:1,capabilities:['browser_video_alternatives_v1']}; if(req.action==='review_browser_video')return {ok:true,version:1,preview_id:req.request_id,message:'Review in Download Engine'}; return {job_ids:req.links.map((_,i)=>'job-'+i),message:'Saved '+req.links.length+' files'};};
  f.manager=new Manager({api:f.api,native:f.native,uuid:f.uuid,userAgent});
  f.start=async()=>{await f.manager.scan(); return Object.keys(f.values)[0].slice('page-links:'.length);};
  f.input={indices:[0,1],queue_id:'main',destination:'automatic'};
  return f;
}

test('browser stream user agent is negotiated, bounded and retained across a lost native reply',async()=>{
  const ua='Mozilla/5.0 (Test browser) Chrome/130.0.0.0';
  const f=fixture(ua);
  const value={url:'https://example.test/watch',mode:'videos',user_agent:'Page-controlled value',links:[{url:'https://cdn.example.test/master.m3u8',hls:true}]};
  f.send=async request=>{
    if(request.action==='ping')return {capabilities:['browser_video_user_agent_v1']};
    throw Error('Reply lost');
  };
  await assert.rejects(f.manager.openScan(value),/Reply lost/);
  const pending=structuredClone(f.values['pending-video-review']);
  assert.equal(pending.review.user_agent,ua);
  assert.deepEqual(f.requests.map(r=>r.action),['ping','review_browser_video']);
  f.manager.userAgent='Different browser after restart';
  f.send=undefined;
  await f.manager.recover();
  assert.deepEqual(f.requests[2],pending);
  assert.deepEqual(f.values,{});
});

test('older desktops and invalid browser user agents keep the legacy video request',async()=>{
  const value={url:'https://example.test/watch',mode:'videos',links:[{url:'https://cdn.example.test/master.m3u8',hls:true}]};
  for(const [index,ua] of ['Mozilla/5.0 (Test browser)','','bad\r\nCookie: secret','Mozilla/5.0\n','Mozilla/5.0\r','x'.repeat(513),'hidden\u200bvalue'].entries()){
    const f=fixture(ua);
    f.send=async request=>request.action==='ping'
      ? {capabilities:index===0?[]:['browser_video_user_agent_v1']} : {ok:true,version:1,preview_id:request.request_id};
    await f.manager.openScan(value);
    const request=f.requests.find(r=>r.action==='review_browser_video');
    assert(!Object.hasOwn(request.review,'user_agent'));
    assert.deepEqual(f.values,{});
  }
});

function dailymotionFixture() {
  const f=fixture();f.tabs.get(0).url='https://www.dailymotion.com/video/xbv5ovm';
  f.api.scripting.executeScript=async()=>[{frameId:0,documentId:'dm-document',result:{url:f.tabs.get(0).url,title:'Test video',mode:'videos',links:[]}}];
  f.events=[];f.manager.trace=(...event)=>f.events.push(event);
  f.manager.detected=async()=>[{url:'https://vod.dmcdn.net/browser/manifest.m3u8',hls:true,text:'Browser fallback'}];
  return f;
}

test('TikTok playing-file fallback uses an observed rendition belonging to the clicked player',async()=>{
  const post='https://www.tiktok.com/@selected/video/22', url='https://v16.tiktok.com/media?asset=one';
  const other='https://v16.tiktok.com/media?asset=other';
  const item={id:'22',video:{playAddr:url,bitrateInfo:[]}};
  const page={baseURI:post,getElementById:()=>({textContent:JSON.stringify({__DEFAULT_SCOPE__:{'webapp.video-detail':{statusCode:0,itemInfo:{itemStruct:item}}}})})};
  const player={readyState:4,currentSrc:'blob:https://www.tiktok.com/object',paused:false,currentTime:1};
  const row=u=>({url:u,kind:'video',mime:'video/mp4',source:'network',filename:'video.mp4',size:4096});
  const sources=IDMCore.tiktokPlayerSources(player,'22',page);
  assert.deepEqual(sources,{sources:[url],primary:url});
  assert.equal(IDMCore.tiktokPlayingFile(sources,[row(other),row(url)]).file.url,url);
  for(const bad of [[row(other)],[],[{...row(url),source:'dom'}],[{...row(url),mime:'audio/mp4'}]])assert.equal(IDMCore.tiktokPlayingFile(sources,bad).reason,'no_match');
  const both=IDMCore.tiktokPlayingFile([url,other],[row(other),row(url)]);
  assert.equal(both.file.url,url);assert.equal(both.reason,'latest_match');assert.equal(both.matches,2);
  assert.equal(IDMCore.tiktokPlayingFile(sources,[{...row(url),size:null}]).reason,'unknown_size');
  assert.equal(IDMCore.tiktokPlayingFile(sources,[{...row(url),size:256*1024*1024+1}]).reason,'too_large');
  for(const change of [{mediaKeys:{}},{readyState:1},{paused:true,currentTime:0},{currentSrc:'blob:https://evil.test/id'},{controlsList:{contains:()=>true}}])
    assert.equal(IDMCore.tiktokPlayerSources({...player,...change},'22',page).sources,undefined);
  assert.equal(IDMCore.tiktokPlayerSources(player,'21',page).reason,'wrong_video');
  assert.deepEqual(IDMCore.tiktokPlayerSources({...player,currentSrc:url},'22',page),{sources:[url]});
  item.videoControl={allowDownload:false};assert.equal(IDMCore.tiktokPlayerSources({...player,currentSrc:url},'22',page).reason,'restricted');
  for(const [clicked,capable,confirmed] of [[true,true,true],[true,false,false],[false,true,false]]) {
    const f=fixture(), tab=f.tabs.get(0);tab.url=post;
    f.api.scripting.executeScript=async()=>[{frameId:0,documentId:'doc',result:{url:post,mode:'videos',title:'Selected',links:[]}}];
    f.manager.detected=async()=>[row(other),row(url)];
    f.manager.relay={open:async(_tab,_doc,page,files,exact)=>{assert.equal(exact,url);assert.equal(files.length,1);return {port:42000,token:'fixture',page,origins:['https://v16.tiktok.com']};}};
    f.send=async req=>req.action==='ping'?{capabilities:capable?['tiktok_playing_file_v1','tiktok_post_fallback_v1']:['tiktok_post_fallback_v1']}:{ok:true,version:1,preview_id:req.request_id};
    await f.manager.scan(tab,'videos','doc',clicked?post:undefined,sources);
    const review=f.requests.at(-1).review;
    assert.equal(review.tiktok_playing_post,confirmed?post:undefined);
    assert.equal(review.tiktok_post_fallback,clicked&&!capable?post:undefined);
    if (clicked && !confirmed) assert.deepEqual(review.items,[],'An older desktop receives only the clicked post');
    else assert.equal(review.items.length,confirmed?1:2);
    if(confirmed){assert.equal(review.items[0].url,url);assert.equal(review.items[0].filename,'TikTok 22.mp4');assert(review.browser_relay&&review.single_connection&&!review.public_only);}
  }
});

test('a site export is distinct from playback and is negotiated only for a current button click',async()=>{
  const post='https://www.tiktok.com/@selected/video/22',play='https://v16.tiktok.com/play',exportUrl='https://v16.tiktok.com/export';
  const item={id:'22',video:{playAddr:play,downloadAddr:exportUrl}};
  const page={baseURI:post,getElementById:()=>({textContent:JSON.stringify({__DEFAULT_SCOPE__:{'webapp.video-detail':{itemInfo:{itemStruct:item}}}})})};
  const player={readyState:4,currentTime:1,currentSrc:'blob:https://www.tiktok.com/player'};
  const read=()=>IDMCore.tiktokPlayerSources(player,'22',page,true);
  assert.equal(read().exportUrl,exportUrl);assert.equal(read().allowDownload,false);
  item.videoControl={allowDownload:true};assert.equal(read().allowDownload,true);
  item.videoControl={allowDownload:false};assert.equal(read().exportUrl,undefined);
  item.videoControl={};item.video.downloadAddr='https://unrelated.test/export';assert.equal(read().exportUrl,undefined);
  for(const [supported,doc] of [[true,'doc'],[false,'doc'],[true,null]]){
    const f=fixture(),tab=f.tabs.get(0);tab.url=post;
    f.api.scripting.executeScript=async()=>[{frameId:0,documentId:'doc',result:{url:post,mode:'videos',title:'Selected',links:[]}}];
    const opened=[];f.manager.relay={open:async(...args)=>{opened.push(args);return{page:post,origins:['https://v16.tiktok.com']};}};
    f.send=async req=>req.action==='ping'?{capabilities:supported?['tab_download_v1','tiktok_post_fallback_v1']:['tiktok_post_fallback_v1']}:{preview_id:req.request_id};
    await f.manager.scan(tab,'videos',doc,post,null,{url:exportUrl,filename:'TikTok 22.mp4',confirmInTab:true});
    const review=f.requests.at(-1).review;
    assert.equal(review.tiktok_post_fallback,post);assert.equal(review.items.length,0);
    if(supported && doc){assert.equal(review.offered_file.url,exportUrl);assert.equal(review.offered_file.confirm_in_tab,true);assert.equal(opened[0][4],exportUrl);assert.equal(opened[0][5],true);}
    else{assert.equal(review.offered_file,undefined);assert.equal(opened.length,0);}
  }
});

test('verified post, feed and modal files go straight to review without preloaded clips',async()=>{
  const post='https://www.tiktok.com/@selected/video/22', url='https://v16.tiktok.com/export22';
  for(const page of ['https://www.tiktok.com/foryou',post,'https://www.tiktok.com/@previous/video/11?modal_id=22']){
    const feed=page.endsWith('/foryou');
    // A content script loaded before the extension update can still send the old marker.
    const offer={url,filename:'TikTok 22.mp4',...(feed?{feedCard:true}:{verifiedPlayer:true})};
    const f=fixture(), tab=f.tabs.get(0);tab.url=page;
    f.api.scripting.executeScript=async spec=>{
      assert.notEqual(spec.func,collect);
      return [{frameId:0,documentId:'doc',result:{url:page,mode:'videos',links:[]}}];
    };
    f.manager.detected=async()=>assert.fail('A verified offer must not scan preloads');
    f.manager.relay={open:async(id,doc,source,items,address,offered,offeredPost)=>{
      assert.equal(offeredPost,post);
      assert.equal(id,tab.id);assert.equal(doc,'doc');assert.equal(source,page);
      assert.deepEqual(items,[{url,kind:'file'}]);assert.equal(address,url);assert.equal(offered,true);
      return {page,origins:['https://v16.tiktok.com']};
    }};
    const caps=['tab_download_v1','tiktok_feed_offer_v1','tiktok_post_fallback_v1'];
    f.send=async req=>req.action==='ping'?{capabilities:caps}:{preview_id:req.request_id};
    const log=new IDMMediaDiagnostics.Log(f.api.storage.session);
    f.manager.trace=(event,fields)=>log.add(event,fields);
    const recovered=page.includes('modal_id');
    const player=recovered?{reason:'player_export',permalink:{reason:'http',status:403}}:{reason:feed?'feed_card':'success'};
    await f.manager.scan(tab,'videos','doc',post,player,offer);
    if(recovered){
      const {trace}=await log.read();
      assert(trace.some(row=>row.message.includes('status=403') && row.message.includes('reason=http')));
      assert(trace.some(row=>row.message.includes('reason=player_export')));
    }
    const review=f.requests.at(-1).review;
    assert.deepEqual(review.items,[]);assert.equal(review.page_url,page);assert.equal(review.offered_file.post,post);
    assert.equal(review.tiktok_post_fallback,undefined);
    assert((await log.read()).trace.some(row=>row.message.includes('count=1') && row.message.includes('tiktok=player_export') && row.message.includes('tab_offer=true')));
    caps.splice(1,1);
    if(feed)await assert.rejects(f.manager.scan(tab,'videos','doc',post,null,offer),/Update Download Engine/);
    else {
      await f.manager.scan(tab,'videos','doc',post,null,offer);assert.equal(f.requests.at(-1).review.tiktok_post_fallback,post);
      caps.splice(caps.indexOf('tab_download_v1'),1);
      await f.manager.scan(tab,'videos','doc',post,null,offer);
      assert.equal(f.requests.at(-1).review.tiktok_post_fallback,post);
      assert.equal(f.requests.at(-1).review.offered_file,undefined);
    }
  }
});

test('a refused modal lookup never sends its underlying post to an older desktop',async()=>{
  const post='https://www.tiktok.com/@selected/video/22', previous='https://www.tiktok.com/@previous/video/11';
  for(const [page,supported] of [[previous+'?modal_id=22',false],[previous+'?modal_id=22',true],[post,false]]){
    const f=fixture(),tab=f.tabs.get(0);tab.url=page;
    f.api.scripting.executeScript=async()=>[{frameId:0,documentId:'doc',result:{url:page,mode:'videos',links:[]}}];
    f.send=async req=>req.action==='ping'?{capabilities:supported?['tiktok_post_fallback_v1']:[]}:{preview_id:req.request_id};
    const review=f.manager.scan(tab,'videos','doc',post,{reason:'wrong_video',permalink:{reason:'http',status:403}});
    if(!supported && page!==post){
      await assert.rejects(review,/Update Download Engine/);assert.deepEqual(f.requests.map(r=>r.action),['ping']);
    }else{
      await review;const payload=f.requests.at(-1).review;
      assert.equal(payload.page_url,page);assert.deepEqual(payload.items,[]);
      assert.equal(payload.tiktok_post_fallback,supported?post:undefined);
    }
    assert.equal(f.tabs.size,1);
  }
});

test('a paused player can offer only its own public post export',()=>{
  const post='https://www.tiktok.com/@selected/video/22', file='https://v16.tiktok.com/export';
  const item={id:'22',video:{playAddr:'https://v16.tiktok.com/play',downloadAddr:file},videoControl:{allowDownload:true}};
  const page={baseURI:post,getElementById:()=>({textContent:JSON.stringify({__DEFAULT_SCOPE__:{'webapp.video-detail':{itemInfo:{itemStruct:item}}}})})};
  const paused={currentSrc:'',paused:true,currentTime:0,readyState:0};
  const read=(video=paused,canonical=post)=>IDMCore.tiktokPlayerSources(video,'22',page,true,canonical);
  assert.equal(read().exportUrl,file);assert.equal(read().allowDownload,true);
  assert.equal(read().sources,undefined);
  assert.equal(IDMCore.tiktokPlayerSources(paused,'22',page,true).exportUrl,undefined);
  assert.equal(read(paused,post+'0').exportUrl,undefined);
  for(const change of [{mediaKeys:{}},{controlsList:{contains:()=>true}},{currentSrc:'blob:https://other.test/abc'}]){
    assert.equal(read({...paused,...change}).exportUrl,undefined);
  }
  item.id='33';assert.equal(read().exportUrl,undefined);item.id='22';
  item.privateItem=true;assert.equal(read().exportUrl,undefined);delete item.privateItem;
  item.video.isDRM=true;assert.equal(read().exportUrl,undefined);delete item.video.isDRM;
  item.videoControl.allowDownload=false;assert.equal(read().exportUrl,undefined);
  delete item.videoControl.allowDownload;assert.equal(read().allowDownload,false);
});

test('multiple captured qualities prefer the clicked post’s published, observed primary MP4, then the one seen last',()=>{
  const primary='https://v16.tiktok.com/primary', alternate='https://v16.tiktok.com/alternate', other='https://v16.tiktok.com/another-post';
  const video={readyState:4,currentSrc:'blob:https://www.tiktok.com/object',paused:false,currentTime:1};
  const item={id:'22',video:{playAddr:primary,bitrateInfo:[{PlayAddr:{UrlList:[alternate]}}]}};
  const page={baseURI:'https://www.tiktok.com/@creator/video/22',getElementById:()=>({textContent:JSON.stringify({__DEFAULT_SCOPE__:{'webapp.video-detail':{statusCode:0,itemInfo:{itemStruct:item}}}})})};
  const observed=[other,alternate,primary].map(url=>({url,source:'network',mime:'video/mp4',kind:'video',size:4096}));
  const player=IDMCore.tiktokPlayerSources(video,'22',page);
  const result=IDMCore.tiktokPlayingFile(player,observed);
  assert.equal(result.file.url,primary);assert.equal(result.matches,2);assert.equal(result.reason,'primary_match');
  // A hover preview in TikTok's suggestion list loads one rendition and the
  // opened player another. With no primary among them, the one seen last wins.
  const unlisted={...player,primary:other};
  const latest=IDMCore.tiktokPlayingFile(unlisted,observed);
  assert.equal(latest.file.url,primary);assert.equal(latest.matches,2);assert.equal(latest.reason,'latest_match');
  assert.equal(IDMCore.tiktokPlayingFile(unlisted,[...observed].reverse()).file.url,alternate);
  assert.equal(IDMCore.tiktokPlayingFile({sources:player.sources},observed).file.url,primary);
  assert.equal(IDMCore.tiktokPlayingFile(unlisted,observed.map(row=>({...row,size:null}))).reason,'unknown_size');
  assert.equal(IDMCore.tiktokPlayingFile(player,observed.slice(0,1)).reason,'no_match');
  assert.equal(IDMCore.tiktokPlayingFile(player,[observed[1],{...observed[2],size:null}]).reason,'unknown_size');
});

test('TikTok reports why a playing clip has no verified file and preserves the post-only handoff',async()=>{
  const post='https://www.tiktok.com/@creator/video/22';
  const video={currentSrc:'blob:https://www.tiktok.com/player',readyState:4,paused:false,currentTime:2};
  const detail=item=>JSON.stringify({__DEFAULT_SCOPE__:{'webapp.video-detail':{itemInfo:{itemStruct:item}}}});
  const cases=[
    [null,'post_data_missing'],
    [' '.repeat(6*1024*1024+1),'post_data_too_large'],
    ['{PRIVATE','invalid_json'],
    [JSON.stringify({__DEFAULT_SCOPE__:{'webapp.user-detail':{}}}),'post_details_missing'],
    [detail({id:'23'}),'wrong_video'],
    [detail({id:'22',video:{playAddr:'https://other.example/PRIVATE'}}),'no_eligible_sources'],
    [detail({id:'22',videoControl:{allowDownload:false}}),'restricted'],
  ];
  for(const [json,reason] of cases){
    const f=fixture(),tab=f.tabs.get(0);tab.url=post;
    const log=new IDMMediaDiagnostics.Log(f.api.storage.session);
    f.manager.trace=(event,fields)=>log.add(event,fields);
    f.api.scripting.executeScript=async()=>[{frameId:0,documentId:'doc',result:{url:post,mode:'videos',links:[]}}];
    f.manager.detected=async()=>[1,2,3].map(n=>({url:'https://v16.tiktok.com/video.mp4?q=PRIVATE'+n,
      filename:'video.mp4',mime:'video/mp4',kind:'video',source:'network',size:4096}));
    f.send=async req=>req.action==='ping'?{capabilities:['tiktok_playing_file_v1','tiktok_post_fallback_v1']}:{preview_id:req.request_id};
    const player=IDMCore.tiktokPlayerSources(video,'22',{baseURI:post,getElementById:()=>json===null?null:{textContent:json}});
    await f.manager.scan(tab,'videos','doc',post,player);
    const lines=(await log.read()).trace.map(row=>row.message);
    assert(lines.some(line=>line.includes('observed=3, sources=0, matches=0, reason='+reason)),reason);
    assert(!lines.some(line=>line.includes('metadata=')||line.includes('PRIVATE')),reason);
    for(const label of ['Video review sent to desktop','Desktop accepted video review']){
      assert(lines.some(line=>line.startsWith(label)&&line.includes('tab=0,')&&line.includes('tiktok=post_lookup')));
    }
    const review=f.requests.at(-1).review;
    assert.equal(review.tiktok_post_fallback,post);
    assert.equal(review.tiktok_playing_post,undefined);
    assert.equal(review.browser_relay,undefined);
  }
});

test('full video scans bind the relay to the scanned document and explain legacy hosts',async()=>{
  for(const supported of [true,false]){
    const f=fixture(),events=[],opened=[];
    const session={port:40000,token:'00000000-0000-4000-8000-000000000099',page:f.tabs.get(0).url};
    f.api.scripting.executeScript=async()=>[{frameId:0,documentId:'scanned-document',result:{...scan(),mode:'videos',links:[{url:'https://cdn.test/main.m3u8',hls:true}]}}];
    f.manager.relay={open:async(...args)=>{opened.push(args);return session;}};
    f.manager.trace=(...args)=>events.push(args);
    f.send=async request=>request.action==='ping'
      ? {capabilities:supported?['browser_video_relay_v1']:[]}
      : {ok:true,version:1,preview_id:request.request_id};
    await f.manager.scan(f.tabs.get(0),'videos','scanned-document');
    assert.equal(opened.length,supported?1:0);
    if(supported)assert.deepEqual(opened[0].slice(0,3),[0,'scanned-document',f.tabs.get(0).url]);
    assert.deepEqual(f.requests.map(r=>r.action),['ping','review_browser_video']);
    assert.deepEqual(f.requests[1].review.browser_relay,supported?session:undefined);
    assert(events.some(([event,fields])=>event==='handoff'&&fields.browser_relay===supported));
    if(!supported)assert(events.some(([event,fields])=>event==='relay_unavailable'&&fields.reason==='legacy_desktop'));
  }
});

test('Dailymotion native handoff keeps alternatives after successful browser metadata validation',async()=>{
  const f=dailymotionFixture();
  const primary='https://cdndirector.dailymotion.com/cdn/manifest/video/xbv5ovm.m3u8';
  const fallback='https://vod.dmcdn.net/cloud/fmp4/717461554/h264_aac_hd/1/manifest.m3u8';
  f.manager.resolveVideo=async()=>({links:[{url:primary,hls:true}],reason:'success'});
  f.manager.detected=async()=>[{url:fallback,hls:true},{url:fallback.replace('717461554','717479018'),hls:true}];
  await f.manager.scan(null,'videos');
  assert.deepEqual(f.requests.map(r=>r.action),['ping','review_browser_video']);
  const items=f.requests[1].review.items;
  assert.equal(items.length,2);assert.equal(items[0].url,primary);assert.deepEqual(items[0].fallback_urls,[fallback]);
  assert.equal(items[1].url,fallback.replace('717461554','717479018'));
  assert(!Object.hasOwn(items[1],'fallback_urls'));
  assert(f.events.some(([event,fields])=>event==='desktop_alternatives'&&fields.count===1));
  assert.throws(()=>normalizeScan({url:f.tabs.get(0).url,links:[{url:primary,hls:true,fallback_urls:['https://127.0.0.1/private.m3u8']}]}),/Invalid video alternatives/);
  assert.throws(()=>normalizeScan({url:f.tabs.get(0).url,links:[{url:primary,hls:true,fallback_urls:Array(5).fill(fallback)}]}),/Invalid video alternatives/);
});
test('older desktops receive separate streams without the new alternative field',async()=>{
  const f=dailymotionFixture();
  const primary='https://cdndirector.dailymotion.com/cdn/manifest/video/xbv5ovm.m3u8';
  const alternate='https://vod.dmcdn.net/cloud/fmp4/717461554/h264_aac_hd/1/manifest.m3u8';
  f.send=async request=>{
    if(request.action==='ping')return {ok:true,version:1,capabilities:['browser_video_review_v1']};
    for(const item of request.review.items)assert.deepEqual(Object.keys(item).sort(),['filename','kind','label','size','url']);
    return {ok:true,version:1,preview_id:request.request_id};
  };
  await f.manager.openScan({url:f.tabs.get(0).url,mode:'videos',links:[
    {url:primary,hls:true,fallback_urls:[alternate]}, {url:alternate,hls:true}
  ]});
  assert.deepEqual(f.requests.map(r=>r.action),['ping','review_browser_video']);
  assert.deepEqual(f.requests[1].review.items.map(item=>item.url),[primary,alternate]);
  assert.equal(f.requests[1].review.items[1].label,'HLS · alternate playlist 1');
  assert.deepEqual(f.values,{});
});

test('alternative capability failures leave no pending review and allow a fresh retry',async()=>{
  const f=dailymotionFixture();
  const value={url:f.tabs.get(0).url,mode:'videos',links:[{
    url:'https://cdndirector.dailymotion.com/cdn/manifest/video/xbv5ovm.m3u8',hls:true,
    fallback_urls:['https://vod.dmcdn.net/cloud/fmp4/717461554/h264_aac_hd/1/manifest.m3u8']
  }]};
  f.send=async()=>{throw Error('Desktop unavailable');};
  await assert.rejects(f.manager.openScan(value),/Desktop unavailable/);
  assert.deepEqual(f.values,{});assert.deepEqual(f.requests.map(r=>r.action),['ping']);
  f.send=undefined;await f.manager.openScan(value);
  assert.deepEqual(f.requests.map(r=>r.action),['ping','ping','review_browser_video']);
  assert.equal(f.requests[2].review.items.length,1);
});

test('legacy video recovery reuses the saved request even if desktop capabilities change',async()=>{
  const f=dailymotionFixture();
  const value={url:f.tabs.get(0).url,mode:'videos',links:[{
    url:'https://cdndirector.dailymotion.com/cdn/manifest/video/xbv5ovm.m3u8',hls:true,
    fallback_urls:['https://vod.dmcdn.net/cloud/fmp4/717461554/h264_aac_hd/1/manifest.m3u8']
  }]};
  f.send=async request=>{
    if(request.action==='ping')return {ok:true,version:1};
    throw Error('Reply lost');
  };
  await assert.rejects(f.manager.openScan(value),/Reply lost/);
  const pending=structuredClone(f.values['pending-video-review']);
  assert.equal(pending.review.items.length,2);
  f.send=undefined;assert.equal(await f.manager.recover(),1);
  assert.deepEqual(f.requests.map(r=>r.action),['ping','review_browser_video','review_browser_video']);
  assert.deepEqual(f.requests[2],pending);assert.deepEqual(f.values,{});
});

test('navigation while checking native alternatives cancels before saving or sending the review',async()=>{
  const f=dailymotionFixture();
  const primary='https://cdndirector.dailymotion.com/cdn/manifest/video/xbv5ovm.m3u8';
  const alternate='https://vod.dmcdn.net/cloud/fmp4/717461554/h264_aac_hd/1/manifest.m3u8';
  f.manager.resolveVideo=async()=>({links:[{url:primary,hls:true}],reason:'success'});
  f.manager.detected=async()=>[{url:alternate,hls:true}];
  f.send=async()=>{f.manager.cancelScan(0);return {capabilities:['browser_video_alternatives_v1']};};
  await assert.rejects(f.manager.scan(null,'videos'),/page changed/i);
  assert.deepEqual(f.requests.map(r=>r.action),['ping']);assert.deepEqual(f.values,{});
});

test('metadata-only discovery opens one native video review even with no top-frame video',async()=>{
  const f=dailymotionFixture();
  f.manager.detected=async()=>[];
  f.manager.resolveVideo=async()=>({links:[{url:'https://vod.dmcdn.net/metadata/master.m3u8',hls:true}],reason:'success'});
  await f.manager.scan(null,'videos','dm-document');
  assert.equal(f.requests.length,1);assert.equal(f.requests[0].action,'review_browser_video');
  assert.equal(f.requests[0].review.items.length,1);assert.match(f.requests[0].review.items[0].url,/metadata/);
  assert.deepEqual(f.events.map(event=>event[0]),['scan_result','handoff','acknowledged']);
  assert.equal(f.events[0][1].metadata,true);
});
test('a rejected metadata playlist falls back to the browser and logs the exact reason',async()=>{
  const f=dailymotionFixture();
  let calls=0;
  const resolver=new IDMDailymotion.Resolver({fetch:async()=>++calls===1?new Response(JSON.stringify({qualities:{auto:[{url:'https://cdndirector.dailymotion.com/master.m3u8'}]}}),{headers:{'content-type':'application/json'}}):new Response('',{status:403}),trace:f.manager.trace});
  f.manager.resolveVideo=(tab,signal)=>resolver.lookup(tab,signal);
  await f.manager.scan(null,'videos');
  assert.equal(f.requests.length,1);assert.equal(f.requests[0].review.items.length,1);assert.match(f.requests[0].review.items[0].url,/browser/);
  assert(f.events.some(([event,data])=>event==='metadata_fallback'&&data.reason==='playlist_http'));
  assert.equal(f.events.find(([event])=>event==='scan_result')[1].metadata,false);
});
test('empty Dailymotion results show an actionable extension error instead of an empty desktop review',async()=>{
  const f=dailymotionFixture();f.manager.detected=async()=>[];f.manager.resolveVideo=async()=>({links:[],reason:'no_formats'});
  await assert.rejects(f.manager.scan(null,'videos'),/Diagnostic log/);assert.equal(f.requests.length,0);
});
test('navigation or closing the tab cancels metadata and prevents stale native handoffs',async()=>{
  for(const changed of ['cancel','different-url','private']) {
    const f=dailymotionFixture();let release,started;
    const pending=new Promise(resolve=>{release=resolve;});const ready=new Promise(resolve=>{started=resolve;});
    f.manager.resolveVideo=async()=>{started();await pending;return {links:[{url:'https://vod.dmcdn.net/master.m3u8',hls:true}]};};
    const scan=f.manager.scan(null,'videos');await ready;
    if(changed==='cancel')f.manager.cancelScan(0);
    if(changed==='different-url')f.tabs.get(0).url='https://www.dailymotion.com/video/x123';
    if(changed==='private')f.tabs.get(0).incognito=true;
    release();await assert.rejects(scan,/page changed/);assert.equal(f.requests.length,0);assert.equal(f.manager.scanning,false);
  }
});

test('collector resolves base URLs, skips unsafe links, deduplicates and never traverses frames',()=>{
  const node=(href,filename='',text='')=>({getAttribute:name=>({href,download:filename}[name]||''),textContent:text});
  globalThis.document={baseURI:'https://example.test/sub/',title:'Files',links:[node('../a.pdf#one','report.pdf','Report'),node('../a.pdf#two'),node('#section'),node('mailto:a@b'),node('data:text/plain,x'),node('blob:https://example.test/x'),node('https://user:secret@example.test/a'),node('/b.zip'),node('/b.zip')]};
  globalThis.location={href:'https://example.test/sub/list'};
  try {
    const result=collect(); assert.equal(result.links.length,2); assert.equal(result.links[0].url,'https://example.test/a.pdf'); assert.equal(result.links[0].filename,'report.pdf'); assert.equal(result.truncated,false);
    document.links=Array.from({length:1001},(_,i)=>node('/'+i)); assert.equal(collect().links.length,1000); assert.equal(collect().truncated,true);
    document.links=Array.from({length:100},(_,i)=>node('/'+i+'x'.repeat(16000))); const bounded=collect(); assert(bounded.links.length<100); assert.equal(bounded.truncated,true); assert(JSON.stringify(bounded).length<701000);
  } finally {delete globalThis.document; delete globalThis.location;}
});
function collectAssets(elements, links = []) {
  globalThis.location = {href:'https://page.test/list/'};
  globalThis.document = {baseURI:location.href, title:'Assets', links, createTreeWalker:()=>{
    const iterator = elements.values();
    return {nextNode:()=>iterator.next().value};
  }};
  try { return normalizeScan(collect()); }
  finally { delete globalThis.document; delete globalThis.location; }
}

test('a typed media source upgrades a matching anchor or selected media URL to a preview',()=>{
  const url = 'https://cdn.test/watch/123';
  const anchor = {localName:'a',textContent:'Watch',getAttribute:name=>({href:url,download:'my-video'}[name] || '')};
  const video = {localName:'video',currentSrc:url,getAttribute:()=>''};
  for (const [type,kind] of [['application/vnd.apple.mpegurl','hls'],['application/dash+xml','dash']]) {
    const source = {localName:'source',getAttribute:name=>({src:url,type}[name] || '')};
    for (const anchors of [[],[anchor]]) {
      const scan = collectAssets([video,source],anchors);
      assert.equal(scan.links.length,1);
      assert.equal(scan.links[0][kind],true);
      if (anchors.length) assert.equal(scan.links[0].filename,'my-video');
      assert.throws(()=>selection(scan,[0],'main','downloads'), /Preview HLS or Preview DASH/);
    }
  }
});

test('srcset preserves commas in URLs and collects HTTP siblings of inline images',()=>{
  const one='https://cdn.test/w_400,h_250/image.jpg', two='https://cdn.test/w_800,h_500/image.jpg';
  const image = {localName:'img',currentSrc:one,getAttribute:name=>({
    srcset:one+' 1x, '+two+' 2x',
    'data-srcset':'data:image/gif;base64,AAAA 1x, ../large.jpg 2x, plain.jpg, last.jpg'
  }[name] || '')};
  assert.deepEqual(collectAssets([image]).links.map(row=>row.url),[
    one,two,'https://page.test/large.jpg','https://page.test/list/plain.jpg','https://page.test/list/last.jpg'
  ]);
});

test('normalized names are safe text; search, final-suffix categories and indices agree',()=>{
  const input=scan(); input.links.push({...input.links[0],url:'https://example.test/a.pdf#duplicate'});
  input.links[1].filename='../CON.\u202eexe';
  const normalized=normalizeScan(input); assert.equal(normalized.links.length,2); assert(!normalized.links[1].filename.includes('/')&&!normalized.links[1].filename.includes('\u202e'));
  assert.equal(category('report.pdf.exe'),'programs'); assert.equal(category('pdf'),'other'); assert.equal(category('.pdf'),'other'); assert.equal(category('a.TAR.GZ'),'compressed');
  assert.deepEqual(visibleLinks(normalized.links,'report','documents').map(x=>x.index),[0]);
  assert.deepEqual(selection(normalized,[1,0],'main','downloads').indices,[0,1]);
  for(const indices of [[],[0,0],[-1],[2],['0'],[0.5]]) assert.throws(()=>selection(normalized,indices,'main','automatic'));
  assert.throws(()=>selection(normalized,[0],'main','C:\\Windows'));
  assert.throws(()=>normalizeScan({...scan(),links:[{url:'javascript:alert(1)'}]}));
  const unicode=normalizeScan({...scan(),links:[{url:'https://example.test/a',filename:'x'.repeat(159)+'\ud83d'}]});
  assert(unicode.links[0].filename.isWellFormed());
});
test('page collection and batch selection preserve MEGA public file keys', () => {
  const url = 'https://mega.nz/file/abcdefgh#AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8';
  globalThis.document = {baseURI:'https://example.test/', title:'Files', links:[{getAttribute: name => name === 'href' ? url : '', textContent:'Shared file'}]};
  globalThis.location = {href:'https://example.test/'};
  try {
    const collected = collect();
    assert.equal(collected.links[0].url, url);
    assert.equal(normalizeScan(collected).links[0].url, url);
  } finally { delete globalThis.document; delete globalThis.location; }
});
test('scan is explicit, main-frame only and binds a session before loading its picker',async()=>{
  const f=fixture(); assert.equal(f.scans,0); assert.equal(f.requests.length,0);
  f.onNavigate=async tab=>{if(tab.url.includes('links.html')) {const id=tab.url.split('#')[1]; assert.equal((await f.manager.read(id)).picker,tab.id);}};
  const id=await f.start(); assert.equal(f.scans,1); assert.equal(f.requests.length,0);
  const state=await f.manager.get(id); assert.deepEqual(state.options,options); assert.equal(state.pending,null);
  assert.equal(state.scan.links.length,2);
  await assert.rejects(f.manager.scan({id:0,url:'chrome://settings'}),/HTTP/);
  await assert.rejects(f.manager.scan({id:0,url:'https://example.test/',incognito:true}),/private/);
});

test('asset metadata filters and sorting preserve original submission indices',()=>{
  const normalized=normalizeScan({...scan(),links:[
    {url:'https://example.test/z',filename:'z',source:'network',mime:'video/mp4',size:300},
    {url:'https://example.test/a.jpg',source:'asset',size:100},
    {url:'https://example.test/b.jpg',source:'asset'},
    {url:'https://example.test/c.mp3',source:'network',mime:'audio/mpeg',size:200}
  ]});
  assert.deepEqual(visibleLinks(normalized.links,'','video').map(x=>x.index),[0]);
  assert.deepEqual(visibleLinks(normalized.links,'','music','network').map(x=>x.index),[3]);
  assert.deepEqual(visibleLinks(normalized.links,'','all','asset',1).map(x=>x.index),[1]);
  assert.deepEqual(visibleLinks(normalized.links,'','all','all',0,'size').map(x=>x.index),[0,3,1,2]);
  assert.deepEqual(visibleLinks(normalized.links,'','all','all',0,'name').map(x=>x.index),[1,2,3,0]);
  assert.deepEqual(selection(normalized,[3,1],'main','downloads').indices,[1,3]);
});

test('network discoveries enrich native video reviews with kind and size only',async()=>{
  const f=fixture();
  f.manager.detected=async tab=>{assert.equal(tab.id,0);return [{url:'https://example.test/a.pdf',hls:true,source:'network'}, {url:'https://example.test/opaque',filename:'clip.mp4',mime:'video/mp4',source:'network',size:300}];};
  await f.manager.scan(null,'videos');const review=f.requests[0].review;
  assert.equal(review.items.length,3);assert.equal(review.items[0].kind,'hls');assert.equal(review.items[2].size,300);
  assert.deepEqual(review.items[2],{url:'https://example.test/opaque',filename:'clip.mp4',label:'',kind:'file',size:300});
  assert.equal(f.tabs.size,1);
});

test('older hosts still receive the ordinary TikTok review and manual Find videos never supplies a fallback',async()=>{
  const f=fixture();
  const post='https://www.tiktok.com/@creator/video/12345';
  f.tabs.get(0).url=post;
  f.api.scripting.executeScript=async()=>[{frameId:0,documentId:'clicked',result:{
    mode:'videos',url:post,tiktok_post_fallback:post,links:[{url:'https://example.test/video.mp4',filename:'video.mp4'}]}}];
  await f.manager.scan(f.tabs.get(0),'videos','clicked',post);
  await f.manager.scan(f.tabs.get(0),'videos');
  assert.deepEqual(f.requests.map(r=>r.action),['ping','review_browser_video','review_browser_video']);
  for(const {review} of f.requests.filter(r=>r.review)) {
    assert.equal(review.page_url,post); assert.equal(review.items[0].filename,'video.mp4');
    assert.equal(review.tiktok_post_fallback,undefined);
  }
});

test('page scans do not merge detections attributed to a different navigated document',async()=>{
  const f=fixture();f.api.scripting.executeScript=async()=>[{frameId:0,result:{...scan(),url:'https://example.test/new',mode:'videos'}}];
  f.manager.detected=async()=>{throw Error('Must not read a different page');};
  await f.manager.scan(null,'videos');const review=f.requests[0].review;assert.equal(review.page_url,'https://example.test/new');assert.equal(review.items.length,2);
});

test('on-page video scans accept the clicked document after pushState and reject replacement documents before handoff',async()=>{
  const f=fixture();let documentId='new-document';
  f.api.scripting.executeScript=async spec=>{
    assert.deepEqual(spec.target,{tabId:0,frameIds:[0]});
    return [{frameId:0,documentId,result:{...scan(),url:'https://example.test/watch?v=next',mode:'videos'}}];
  };
  for(const id of ['new-document',undefined]) {
    documentId=id;
    await assert.rejects(f.manager.scan(f.tabs.get(0),'videos','clicked-document'),/page changed/);
    assert.equal(f.requests.length,0);assert.deepEqual(f.values,{});
  }
  documentId='clicked-document';
  await f.manager.scan(f.tabs.get(0),'videos','clicked-document');
  assert.equal(f.requests.length,1);assert.equal(f.requests[0].review.page_url,'https://example.test/watch?v=next');
});
test('invalid selections never send native data; successful replay sends no second batch',async()=>{
  const f=fixture(),id=await f.start();
  await assert.rejects(f.manager.submit(id,{...f.input,indices:[100]}),/Select/); assert.equal(f.requests.length,0);
  const reply=await f.manager.submit(id,f.input); assert.equal(reply.count,2);
  assert.equal(f.requests.length,1); assert.deepEqual(f.requests[0].links.map(x=>x.url),['https://example.test/a.pdf','https://example.test/b.zip']);
  assert.equal((await f.manager.submit(id,f.input)).count,2); assert.equal(f.requests.length,1);
});
test('lost acknowledgements survive worker restart and closed-tab recovery with the same request',async()=>{
  const f=fixture(),id=await f.start(); f.send=async()=>{throw Error('Connection lost after commit');};
  await assert.rejects(f.manager.submit(id,f.input),/Connection lost/);
  const original=f.requests[0]; const tab=(await f.manager.read(id)).picker;
  f.tabs.delete(tab); await f.manager.closed(tab); assert((await f.manager.get(id)).pending);
  f.manager=new Manager({api:f.api,native:f.native,uuid:f.uuid});
  assert.equal(await f.manager.recover(),1);
  await assert.rejects(f.manager.submit(id,{...f.input,indices:[0]}),/Retry/);
  f.send=async()=>({job_ids:['one','two'],message:'Saved'});
  await f.manager.submit(id,{retry:true}); assert.deepEqual(f.requests[1],original);
  const picker=(await f.manager.read(id)).picker; f.tabs.delete(picker); await f.manager.closed(picker);
  await assert.rejects(f.manager.get(id),/expired/);
});
test('definitive native rejection unlocks corrections, uncertain receipt keeps the batch locked',async()=>{
  const f=fixture(),id=await f.start(); f.send=async()=>{const error=Error('Queue removed');error.definitive=true;throw error;};
  await assert.rejects(f.manager.submit(id,f.input),/Queue/); assert.equal((await f.manager.get(id)).pending,null);
  f.send=async()=>({job_ids:['a'],message:'Saved'});
  await f.manager.submit(id,{...f.input,indices:[0]});
  const batchRequests=f.requests.filter(x=>x.action==='add_batch'); assert.notEqual(batchRequests[0].request_id,batchRequests[1].request_id);
});
test('session storage failure before send leaves no desktop batch',async()=>{
  const f=fixture(),id=await f.start(); f.failSave=value=>Object.values(value).some(x=>x.pending);
  await assert.rejects(f.manager.submit(id,f.input),/Storage/); assert.equal(f.requests.length,0);
});
test('receipt-save failure retries original native ID instead of a new submission',async()=>{
  const f=fixture(),id=await f.start(); f.failSave=value=>Object.values(value).some(x=>x.receipt);
  await assert.rejects(f.manager.submit(id,f.input),/Storage/); assert((await f.manager.read(id)).pending);
  f.failSave=null; await f.manager.submit(id,{retry:true}); assert.deepEqual(f.requests[0],f.requests[1]);
});
test('double submission is blocked and closing a sending picker cleans up after success',async()=>{
  const f=fixture(),id=await f.start(); let release,entered; const sending=new Promise(resolve=>{entered=resolve;});
  f.send=()=>new Promise(resolve=>{release=resolve;entered();});
  const first=f.manager.submit(id,f.input); await sending;
  await assert.rejects(f.manager.submit(id,f.input),/already/);
  const picker=(await f.manager.read(id)).picker; f.tabs.delete(picker); await f.manager.closed(picker);
  assert((await f.manager.read(id)).pending); release({job_ids:['a','b'],message:'Saved'}); await first;
  await assert.rejects(f.manager.get(id),/expired/);
});
test('picker navigation cannot overwrite a request that starts as soon as the page loads',async()=>{
  const f=fixture(); f.onNavigate=async tab=>{await f.manager.submit(tab.url.split('#')[1],f.input);};
  const id=await f.start(); assert((await f.manager.read(id)).receipt); assert.equal(f.requests.length,1);
});
test('at most five outstanding page scans are held in memory',async()=>{
  const f=fixture(); for(let n=0;n<5;n++) await f.manager.scan();
  await assert.rejects(f.manager.scan(),/Close another/); assert.equal(f.scans,5);
});

test('abandoned picker tabs release capacity while live and pending pickers retain their slots',async()=>{
  const f=fixture();
  const pending=await f.start();
  f.send=async()=>{throw Error('Lost reply');};
  await assert.rejects(f.manager.submit(pending,f.input),/Lost reply/);
  const pendingTab=(await f.manager.read(pending)).picker;
  await f.api.tabs.update(pendingTab,{url:'https://example.test/elsewhere'});
  for(let i=0;i<4;i++) await f.manager.scan();
  await assert.rejects(f.manager.scan(),/Close another/);
  const records=Object.entries(f.values).filter(([key])=>!key.endsWith(pending));
  const get=f.api.tabs.get;
  f.api.tabs.get=async()=>{throw Error('Tab lookup unavailable');};
  await assert.rejects(f.manager.scan(),/Close another/);
  assert.equal(Object.keys(f.values).length,5);
  f.api.tabs.get=get;
  for(const [,record] of records) await f.api.tabs.update(record.picker,{url:'https://example.test/elsewhere'});
  f.manager=new Manager({api:f.api,native:f.native,uuid:f.uuid});
  await f.manager.scan();
  assert((await f.manager.read(pending)).pending);
  for(const [key] of records) assert.equal(f.values[key],undefined);
  assert.equal(Object.keys(f.values).length,2);
});

test('closing a picker during a stream preview releases its saved scan when the reply settles',async()=>{
  const f=fixture();
  await f.manager.openScan({...scan(),links:[{url:'https://cdn.test/video.m3u8'}]});
  const [key, record]=Object.entries(f.values)[0], id=key.slice('page-links:'.length);
  let started, finish;
  const ready=new Promise(resolve=>{started=resolve;});
  f.send=req=>new Promise(resolve=>{finish=()=>resolve({ok:true,preview_id:req.request_id});started();});
  const preview=f.manager.previewHls(id,0);
  await ready;
  f.tabs.delete(record.picker);
  await f.manager.closed(record.picker);
  finish();
  assert((await preview).ok);
  await assert.rejects(f.manager.get(id),/expired/);
});

test('revoked Firefox video consent leaves the review pending and recovers an unrelated closed batch',async()=>{
  const f=fixture('Mozilla/5.0 test');
  let allowed=true;
  f.api.runtime.getManifest=()=>({browser_specific_settings:{gecko:{}}});
  f.api.permissions={contains:async()=>allowed};
  const id=await f.start();
  f.send=async req=>{
    if(req.action==='ping')return {capabilities:['browser_video_user_agent_v1']};
    throw Error('Lost reply');
  };
  await assert.rejects(f.manager.submit(id,f.input),/Lost reply/);
  const {picker,pending}=await f.manager.read(id);
  f.tabs.delete(picker);
  await f.manager.closed(picker);
  await assert.rejects(f.manager.openScan({...scan(),mode:'videos',links:[{url:'https://cdn.test/video.m3u8'}]}),/Lost reply/);
  const video=structuredClone(f.values['pending-video-review']);
  allowed=false;
  f.send=undefined;
  const calls=f.requests.length;
  await assert.rejects(f.manager.recover(),/Permission revoked/);
  assert.equal(f.requests.length,calls);
  assert.deepEqual(f.values['pending-video-review'],video);
  assert([...f.tabs.values()].some(tab=>tab.url.endsWith('#'+id)));
  await f.manager.submit(id,{retry:true});
  assert.deepEqual(f.requests.at(-1),pending.request);
  allowed=true;
  assert.equal(await f.manager.recover(),1);
  assert.deepEqual(f.requests.at(-1),video);
});
test('native batch acknowledgement must cover every selected link with distinct IDs',async()=>{
  const request={action:'add_batch',links:[{},{}]};
  for(const job_ids of [undefined,[],['a'],['a','a'],['a',null]]) {
    await assert.rejects(IDMCore.handoff(async()=>({version:1,ok:true,job_ids}),request),/complete saved batch/);
  }
  const reply=await IDMCore.handoff(async()=>({version:1,ok:true,job_ids:['a','b']}),request); assert.equal(reply.job_ids.length,2);
  await assert.rejects(IDMCore.handoff(async()=>({version:1,ok:false,message:'Rejected'}),request),error=>error.definitive===true);
});

test('video collection separates HLS and DASH previews and excludes blobs, DRM and non-video links',()=>{
  const node=(attrs, sources=[], currentSrc='')=>({getAttribute:n=>attrs[n]||'',textContent:attrs.text||'',currentSrc,querySelectorAll:()=>sources,mediaKeys:attrs.drm?{}:null});
  const videos=[node({src:'/clip.mp4'},[node({src:'/clip.mp4#duplicate'}),node({src:'/second.webm',type:'video/webm'}),node({src:'/opaque?id=3',type:'video/mp4'}),node({src:'/live.m3u8',type:'video/mp4'}),node({src:'/dash',type:'application/dash+xml'})], 'https://example.test/clip.mp4'),node({src:'blob:https://example.test/abc'}),node({src:'/private.mp4',drm:true}),node({src:'/unknown'})];
  globalThis.document={baseURI:'https://example.test/page',title:'Videos',querySelectorAll:()=>videos,links:[node({href:'/linked.MP4',download:'movie.mp4'}),node({href:'/document.pdf'}),node({href:'https://u:p@example.test/leak.mp4'}),node({href:'/stream.mpd'}),node({href:'javascript:alert(1)'})]};
  globalThis.location={href:'https://example.test/page'};
  try {
    const value=collect('videos'); assert.equal(value.mode,'videos');
    assert.deepEqual(value.links.map(x=>x.url),['https://example.test/clip.mp4','https://example.test/second.webm','https://example.test/opaque?id=3','https://example.test/live.m3u8','https://example.test/dash','https://example.test/linked.MP4','https://example.test/stream.mpd']);
    assert.equal(value.links[3].hls,true);
    assert.equal(value.links[4].dash,true); assert.equal(value.links[6].dash,true);
    assert.throws(()=>selection(normalizeScan(value),[4],'main','video'),/Preview DASH/);
    assert.throws(()=>selection(normalizeScan(value),[3],'main','video'),/Preview HLS/);
    assert.equal(value.links[2].filename,'video.mp4'); assert.equal(normalizeScan(value).mode,'videos');
    document.querySelectorAll=()=>Array.from({length:1001},(_,i)=>node({src:`/${i}.mp4`}));
    const bounded=collect('videos'); assert.equal(bounded.links.length,1000); assert(bounded.truncated);
  } finally {delete globalThis.document;delete globalThis.location;}
});
test('video scans open a native review without a browser tab or a download request',async()=>{
  const f=fixture(); f.api.scripting.executeScript=async spec=>{assert.deepEqual(spec.args,['videos']); assert.deepEqual(spec.target.frameIds,[0]); return [{frameId:0,result:{...scan(),mode:'videos',links:[{url:'https://example.test/clip.mp4'}]}}];};
  await assert.rejects(f.manager.scan(undefined,'streams'),/Invalid/);
  await f.manager.scan(undefined,'videos'); assert.equal(f.requests.length,1);
  assert.equal(f.tabs.size,1); assert.deepEqual(f.values,{});
  assert.equal(f.requests[0].action,'review_browser_video');
  assert(f.requests[0].request_id.startsWith('video:'));
  assert.deepEqual(f.requests[0].review.items,[{url:'https://example.test/clip.mp4',filename:'clip.mp4',label:'',kind:'file',size:null}]);
});

test('empty video scans and HLS/DASH candidates reach the desktop without queueing files',async()=>{
  const f=fixture();
  await f.manager.openScan({...scan(),mode:'videos',links:[]});
  assert.deepEqual(f.requests[0].review.items,[]);
  await f.manager.openScan({...scan(),mode:'videos',links:[{url:'https://example.test/master.m3u8',cookies:['not forwarded']},{url:'https://example.test/video.mpd'},{url:'https://example.test/opaque',mime:'audio/mp4',size:4200}]});
  assert.deepEqual(f.requests[1].review.items.map(item=>item.kind),['hls','dash','file']);
  assert.equal(f.requests[1].review.items[2].size,4200);
  assert(!JSON.stringify(f.requests).includes('not forwarded'));
  assert.equal(f.tabs.size,1); assert.deepEqual(f.values,{});
});

test('lost native video replies survive worker restart and recover with the same receipt',async()=>{
  const f=fixture();f.send=async()=>{throw Error('Lost reply')};
  await assert.rejects(f.manager.openScan({...scan(),mode:'videos'}),/Lost reply/);
  const first=structuredClone(f.requests[0]);
  await assert.rejects(f.manager.openScan({...scan(),mode:'videos'}),/awaiting confirmation/);
  assert.equal(f.requests.length,1);
  const restarted=new Manager({api:f.api,native:f.native,uuid:f.uuid});
  f.send=async req=>({ok:true,version:1,preview_id:req.request_id});
  assert.equal(await restarted.recover(),1);assert.deepEqual(f.requests[1],first);
  assert.deepEqual(f.values,{});assert.equal(f.tabs.size,1);
});

test('an app the browser cannot start leaves nothing pending, unlike a lost reply',async()=>{
  const request={action:'capture_abort',request_id:'fixture'};
  for(const [message,definitive] of [
    ['Specified native messaging host not found.',true],['No such native application com.example',true],
    ['Access to the specified native messaging host is forbidden.',true],['Native host has exited.',undefined]
  ]) await assert.rejects(IDMCore.handoff(async()=>{throw Error(message);},request),error=>error.definitive===definitive);
});
test('native video review rejects a wrong acknowledgement and releases definitive failures for retry',async()=>{
  const f=fixture();f.send=async()=>({ok:true,version:1,job_id:'not-a-review'});
  await assert.rejects(f.manager.openScan({...scan(),mode:'videos'}),/did not confirm/);
  assert(f.values['pending-video-review']);
  f.send=async()=>{throw Object.assign(Error('Update Download Engine'),{definitive:true});};
  await assert.rejects(f.manager.recover(),/Update/);assert.deepEqual(f.values,{});
  const request=f.requests[0];
  await assert.rejects(IDMCore.handoff(async()=>({ok:true,version:1,preview_id:'wrong'}),request),/did not confirm/);
});

test('HLS preview survives a lost reply with its original ID and cannot enter a direct-file batch',async()=>{
  const f=fixture(),id=await f.start(),record=await f.manager.read(id);
  record.scan=normalizeScan({...scan(),mode:'videos',links:[{url:'https://example.test/master.m3u8'},{url:'https://example.test/direct.mp4'}]});
  await f.manager.save(id,record);
  await assert.rejects(f.manager.submit(id,{indices:[0,1],queue_id:'main',destination:'video'}),/Preview HLS/);
  assert.equal(f.requests.length,0);
  f.send=async()=>{throw Error('Lost reply')};
  await assert.rejects(f.manager.previewHls(id,0),/Lost reply/);
  const first=f.requests[0]; assert.equal(first.action,'preview_hls');assert.equal(first.url,'https://example.test/master.m3u8');
  const restarted=new Manager({api:f.api,native:f.native,uuid:f.uuid});
  f.send=async req=>({ok:true,version:1,preview_id:req.request_id,message:'Review in Download Engine'});
  await restarted.previewHls(id,0);
  assert.deepEqual(f.requests[1],first);
  await assert.rejects(restarted.previewHls(id,1),/listed HLS/);
  await assert.rejects(restarted.previewHls(id,-1),/listed HLS/);
  assert.equal(f.requests.length,2);
  await restarted.previewHls(id,0);assert.notEqual(f.requests[2].request_id,first.request_id);
});

test('HLS manual handoff validates a preview receipt rather than a download receipt',async()=>{
  const request=IDMCore.makeRequest('https://example.test/master.M3U8?token=x','00000000-0000-4000-8000-000000000001');
  assert.equal(request.action,'preview_hls');assert(request.request_id.startsWith('hls:'));
  await assert.rejects(IDMCore.handoff(async()=>({ok:true,version:1,job_id:'fake'}),request),/video preview/);
  const reply=await IDMCore.handoff(async()=>({ok:true,version:1,preview_id:request.request_id,message:'Preview ready'}),request);
  assert.equal(reply.preview_id,request.request_id);assert.equal(reply.job_id,undefined);
});
