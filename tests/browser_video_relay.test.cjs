'use strict';
const test=require('node:test'),assert=require('node:assert/strict'),fs=require('node:fs'),vm=require('node:vm');
const http=require('node:http'),{once}=require('node:events'),{randomUUID,createHash}=require('node:crypto');
require('../extension/i18n.js');
require('../extension/core.js');
require('../extension/media-diagnostics.js');
require('../extension/browser-video-relay.js');
require('../extension/page-links.js');
function event(){const listeners=new Set();return{addListener:f=>listeners.add(f),removeListener:f=>listeners.delete(f),emit:(...args)=>{for(const f of [...listeners])f(...args)}}}
function ports(name){
  const a={name,sender:{id:'fixture'},onMessage:event(),onDisconnect:event()},b={...a,onMessage:event(),onDisconnect:event()};
  let closed=false;
  a.postMessage=m=>{if(!closed)queueMicrotask(()=>b.onMessage.emit(structuredClone(m)))};
  b.postMessage=m=>{if(!closed)queueMicrotask(()=>a.onMessage.emit(structuredClone(m)))};
  a.disconnect=b.disconnect=()=>{if(!closed){closed=true;a.onDisconnect.emit();b.onDisconnect.emit()}};
  return[a,b];
}
async function server(t){
  const requests=[],handlers=new Map();
  const s=http.createServer((req,res)=>{requests.push({url:req.url,headers:req.headers});const h=handlers.get(req.url);if(h)h(req,res);else{res.writeHead(404);res.end()}});
  s.listen(0,'127.0.0.1');await once(s,'listening');
  t.after(()=>{s.closeAllConnections();s.close()});
  return{url:`http://127.0.0.1:${s.address().port}`,requests,handlers};
}
function page(t,origin,options={}){
  const api={runtime:{id:'fixture',onConnect:event()}},window={};window.top=window;
  const location={href:options.post || origin+'/page'},events=new Map(),calls=[];
  const fetcher=async(...args)=>{calls.push(args);return (options.fetch || fetch)(...args)};
  const context=vm.createContext({chrome:api,window,location,URL,AbortController,setTimeout,clearTimeout,btoa,IDMCore,
    __idmVideoButton:options.player,fetch:options.firefox?()=>{throw Error('Privileged extension fetch must not be used')}:fetcher,
    ...(options.firefox?{content:{fetch:fetcher}}:{}),addEventListener:(n,f)=>events.set(n,f),removeEventListener:n=>events.delete(n)});
  vm.runInContext(fs.readFileSync(require.resolve('../extension/browser-video-relay.js'),'utf8'),context);
  assert.notEqual(vm.runInContext('Uint8Array',context),Uint8Array,'Fetch bytes must cross a realm, as Firefox content.fetch does');
  if(options.firefox){const View=vm.runInContext('Uint8Array',context);context.Uint8Array=new Proxy(View,{construct(target,args){const view=Reflect.construct(target,args);Object.defineProperty(view,'constructor',{get(){throw Error('Forbidden cross-context constructor')}});return view}})}
  const name='de-video-relay-'+randomUUID();
  assert.equal(context.IDMBrowserRelay.installPage(name,location.href,[origin],options.exactFile,options.offered,options.post),true);
  const [background,content]=ports(name),messages=[],waiters=[];
  background.onMessage.addListener(m=>{if(waiters.length)waiters.shift()(m);else messages.push(m)});
  api.runtime.onConnect.emit(content);
  t.after(()=>background.disconnect());
  async function next(){if(messages.length)return messages.shift();return new Promise((resolve,reject)=>{const timer=setTimeout(()=>reject(Error('No relay reply')),2500);waiters.push(m=>{clearTimeout(timer);resolve(m)})})}
  return{background,location,calls,messages,next,events};
}
async function readAll(p,id){const chunks=[];for(let i=0;i<100;i++){p.background.postMessage({kind:'read',id});const m=await p.next();assert.equal(m.id,id);if(m.kind==='end')return Buffer.concat(chunks);assert.equal(m.kind,'chunk');const bytes=Buffer.from(m.data,'base64');assert(bytes.length<=48*1024);chunks.push(bytes)}throw Error('Unbounded stream')}

test('a playing-file connection can read only the one confirmed URL, including its query',async t=>{
  const s=await server(t), matched=s.url+'/clip.mp4?version=one', p=page(t,s.url,{exactFile:matched});
  await p.next();
  for(const url of [s.url+'/clip.mp4?version=two',s.url+'/other.mp4']){
    const id=randomUUID();
    p.background.postMessage({kind:'fetch',id,url,range:null});
    assert.deepEqual(await p.next(),{kind:'failed',id,reason:'unsupported'});
  }
  assert.equal(s.requests.length,0);
  s.handlers.set('/clip.mp4?version=one',(_req,res)=>{res.writeHead(200,{'Content-Type':'video/mp4'});res.end('same player');});
  const id=randomUUID();
  p.background.postMessage({kind:'fetch',id,url:matched,range:null});
  assert.equal((await p.next()).status,200);
  assert.equal((await readAll(p,id)).toString(),'same player');
  assert.equal(p.calls[0][1].credentials,'omit');
  assert.equal(p.calls[0][1].redirect,'error');
  assert.equal(p.calls[0][1].cache,'default');
});

test('a TikTok playing file is requested with the site’s cookies, as its player requests it',async t=>{
  // TikTok's video servers answer 403 to the same address without them.
  const origin='https://v16-webapp-prime.tiktok.com',matched=origin+'/video/tos/clip?tk=tt_chain_token',post='https://www.tiktok.com/@creator/video/22';
  const served=[];
  const reply=(status,type,text)=>({url:matched,status,headers:new Headers({'content-type':type}),
    body:new ReadableStream({start(c){c.enqueue(Buffer.from(text));c.close();}})});
  const fetcher=async(url,init)=>{served.push(url);return init.credentials==='include'
    ? reply(200,'video/mp4','playing clip') : reply(403,'text/html','Access Denied');};
  const p=page(t,origin,{exactFile:matched,post,fetch:fetcher});await p.next();
  for(const url of [matched+'&other=1',origin+'/video/tos/another-clip']){
    const id=randomUUID();p.background.postMessage({kind:'fetch',id,url,range:null});
    assert.deepEqual(await p.next(),{kind:'failed',id,reason:'unsupported'});
  }
  assert.deepEqual(served,[]);
  const id=randomUUID();p.background.postMessage({kind:'fetch',id,url:matched,range:{start:0,length:12}});
  const head=await p.next();assert.equal(head.kind,'head');assert.equal(head.status,200);
  assert(!head.headers.some(([key])=>/cookie/i.test(key)));
  assert.equal((await readAll(p,id)).toString(),'playing clip');
  const init=p.calls[0][1];
  assert.equal(init.credentials,'include');assert.equal(init.mode,'cors');assert.equal(init.redirect,'error');
  assert.equal(init.cache,'default');assert.equal(init.headers.Range,'bytes=0-11');
  // Moving to another clip in the same document keeps the connection, so a
  // download chosen afterwards still gets this one file and nothing else.
  p.location.href='https://www.tiktok.com/@creator/video/33';
  const other=randomUUID();p.background.postMessage({kind:'fetch',id:other,url:origin+'/video/tos/another-clip',range:null});
  assert.deepEqual(await p.next(),{kind:'failed',id:other,reason:'unsupported'});
  const later=randomUUID();p.background.postMessage({kind:'fetch',id:later,url:matched,range:null});
  assert.equal((await p.next()).status,200);
  assert.equal((await readAll(p,later)).toString(),'playing clip');
  assert.equal(p.calls.length,2);assert.equal(p.calls[1][1].credentials,'include');
  assert.equal(typeof p.events.get('pagehide'),'function','A real navigation still closes it');
});

test('a page that answers at once is heard while the app is still connecting', async t=>{
  const page='https://player.example/watch';
  const api={runtime:{},tabs:{get:async()=>({url:page}),connect:()=>{
    const [port,peer]=ports('page');peer.postMessage({kind:'page_ready'});return port;
  }},scripting:{executeScript:async()=>[{frameId:0,documentId:'document',result:true}]}};
  const relay=new IDMBrowserRelay.Manager({api,connect:async()=>{
    await new Promise(resolve=>setTimeout(resolve,20)); // A paired browser reads its key first.
    const [port,host]=ports('host');
    host.onMessage.addListener(({page,origins})=>host.postMessage({ok:true,
      browser_relay:{page,origins,token:randomUUID(),port:5000,expires:Math.floor(Date.now()/1000)+300}}));
    return port;
  }});
  t.after(()=>relay.closeAll());
  const session=await relay.open(1,'document',page,[{kind:'hls',url:'https://cdn.example/master.m3u8'}]);
  assert.equal(session.page,page);
});

for (const kind of ['hls','dash']) test('dismissed '+kind+' reviews free a slot without closing paused streams', async t=>{
  const address=i=>'https://player.example/watch/'+i;
  const closed=[], reviews=[], checks=[], released=new Set(), storage={};
  let legacy=false;
  let player, tab;
  const api={runtime:{},storage:{session:{
    get:async key=>({[key]:storage[key]}),set:async data=>Object.assign(storage,data),remove:async key=>{delete storage[key]}
  }},tabs:{get:async id=>({url:address(id)}),connect:id=>{
    tab=id;const [port,peer]=ports('page');player=peer;return port;
  }},scripting:{executeScript:async info=>[{frameId:0,documentId:'doc'+info.target.tabId,result:true}]}};
  const relay=new IDMBrowserRelay.Manager({api,connect:()=>{
    const [port,host]=ports('host');let id;
    host.onDisconnect.addListener(()=>closed.push(id));
    host.onMessage.addListener(({page,origins})=>{
      id=tab;
      assert.deepEqual(origins,['https://cdn.example']);
      player.postMessage({kind:'page_ready'});
      host.postMessage({ok:true,browser_relay:{page,origins,token:randomUUID(),port:5000,expires:Math.floor(Date.now()/1000)+300}});
    });
    return port;
  }});
  t.after(()=>relay.closeAll());
  const manager=new IDMPageLinks.Manager({api,relay,userAgent:'',native:async message=>{
    if(message.action==='ping')return {capabilities:['released_video_reviews_v1','browser_video_relay_v1',...(legacy?[]:['released_stream_reviews_v1'])]};
    if(message.action==='released_video_reviews'){
      checks.push(message.request_ids);
      return {ok:true,released_reviews:message.request_ids.filter(id=>released.has(id))};
    }
    assert.equal(message.action,'review_browser_video');
    assert(message.review.browser_relay);
    assert.equal(message.review.truncated,false);
    assert.deepEqual(message.review.items.map(item=>item.kind),message.review.page_url===address(1)?['file',kind]:[kind]);
    reviews.push(message.request_id);
    return {ok:true,preview_id:message.request_id,message:'Received'};
  }});
  const open=i=>manager.openScan({mode:'videos',url:address(i),title:'Test',links:[
    ...(i===1?[{url:'https://files.example/video.mp4',filename:'video.mp4',text:'Direct file'}]:[]),
    {url:'https://cdn.example/playlist.'+(kind==='hls'?'m3u8':'mpd'),filename:'Video',text:'Video',[kind]:true}
  ]},{tabId:i,documentId:'doc'+i});
  for (const i of [1,2,2,3,4])await open(i);
  released.add(reviews[1]); // The second tab also has a paused job on the same connection.
  await assert.rejects(open(5),e=>e.relayFull===true);
  assert.deepEqual(checks[0],reviews);
  assert.deepEqual(closed,[]);
  released.add(reviews[3]);
  await open(5);
  assert.deepEqual(closed,[3]);
  assert.equal(relay.sessions.size,4);
  legacy=true;
  released.add(reviews[0]);
  await assert.rejects(open(6),e=>e.relayFull===true);
  assert.deepEqual(closed,[3], 'a legacy host cannot release a newer stream');
  relay.closeAll();
  await open(7);
  legacy=false;
  const save=api.storage.session.set;
  api.storage.session.set=async()=>{throw Error('Storage full')};
  await assert.rejects(open(8),/Storage full/);
  api.storage.session.set=save;
  await open(9);
  await open(10);
  await open(11);
  assert(closed.includes(8),'a cancelled review must not occupy a slot');
  assert(!closed.includes(7),'a legacy session must survive a desktop switch');
  assert.equal(relay.sessions.size,4);
});

test('a fifth video keeps active, paused and pending files and only reclaims released reviews',async t=>{
  const cdn='https://v16-webapp-prime.tiktok.com',post=n=>'https://www.tiktok.com/@creator/video/'+n,file=n=>cdn+'/video/tos/clip'+n;
  let address=post(1),player,activeHost;
  const hosts=new Map(),closed=[];
  const api={runtime:{},tabs:{get:async()=>({url:address}),connect:()=>{const [port,peer]=ports('page');player=peer;return port;}},
    scripting:{executeScript:async()=>[{frameId:0,documentId:'document',result:true}]}};
  const manager=new IDMBrowserRelay.Manager({api,connect:()=>{
    const [port,host]=ports('host'),page=address;activeHost=host;
    host.onDisconnect.addListener(()=>closed.push(page));
    host.onMessage.addListener(message=>{
      if(message.action!=='open_browser_video_relay')return;
      player.postMessage({kind:'page_ready'});
      host.postMessage({ok:true,browser_relay:{page,origins:[cdn],token:randomUUID(),port:5000,expires:Math.floor(Date.now()/1000)+300}});
    });
    return port;
  }});
  t.after(()=>manager.closeAll());
  const open=async n=>{
    address=post(n);
    const session=await manager.open(1,'document',address,[{kind:'file',url:file(n)}],file(n));
    manager.bindReview(session,'video:'+n);
    hosts.set(n,activeHost);
    return session;
  };
  const sameDocument=async state=>state.documentId==='document';
  const settle=()=>new Promise(setImmediate);
  const first=await open(1);
  // The tab moves to the next clip before Download is chosen for the first.
  manager.closeTab(1,sameDocument,post(2));await settle();
  assert.deepEqual(closed,[]);assert.equal(manager.sessions.size,1);
  const second=await open(2);
  const paused=randomUUID();
  hosts.get(2).postMessage({kind:'fetch',id:paused,url:file(2),range:null});
  hosts.get(2).postMessage({kind:'cancel',id:paused});
  await settle();
  address=post(1);assert.equal(await manager.open(1,'document',post(1),[{kind:'file',url:file(1)}],file(1)),first,'The first clip’s connection is still the same one');
  // One transfer active, one paused, two pending (one with another review).
  const id=randomUUID();hosts.get(1).postMessage({kind:'fetch',id,url:file(1),range:null});await settle();
  const third=await open(3);manager.bindReview(third,'video:another');
  await open(4);assert.equal(manager.sessions.size,4);
  await assert.rejects(open(5), error=>error.relayFull===true);
  await assert.rejects(manager.releaseFinished(async()=>{throw Error('Disconnected');}),/Disconnected/);
  await manager.releaseFinished(async()=>({ok:false,released_reviews:['video:2','video:4']}));
  await manager.releaseFinished(async request=>{
    assert.deepEqual(request,{action:'released_video_reviews',request_ids:['video:2','video:3','video:another','video:4']});
    return {ok:true,released_reviews:['video:3']};
  });
  assert.deepEqual(closed,[]);
  await assert.rejects(open(5), error=>error.relayFull===true);
  address=post(2);
  assert.equal(await manager.open(1,'document',post(2),[{kind:'file',url:file(2)}],file(2)),second);
  await manager.releaseFinished(async request=>{
    assert.deepEqual(request.request_ids,['video:2','video:another','video:4']);
    return {ok:true,released_reviews:['video:another']};
  });
  await open(5);
  assert.deepEqual(closed,[post(3)]);assert.equal(manager.sessions.size,4);
  // A reload, a new page in the tab, another site and a closed tab all end them.
  manager.closeTab(1,sameDocument,'https://example.test/elsewhere');await settle();
  assert.deepEqual(closed.sort(),[1,2,3,4,5].map(post).sort());assert.equal(manager.sessions.size,0);
  await open(6);manager.closeTab(1,async()=>false,post(7));await settle();assert.equal(manager.sessions.size,0,'A new document');
  await open(8);manager.closeTab(1,async()=>false);await settle();assert.equal(manager.sessions.size,0,'A reload');
  await open(9);manager.closeTab(1);assert.equal(manager.sessions.size,0,'A closed tab');
  // A cancelled scan can leave a connection before a receipt has been saved.
  address=post(10);
  await manager.open(1,'document',address,[{kind:'file',url:file(10)}],file(10));
  for(const n of [11,12,13,14])await open(n);
  assert.equal(manager.sessions.size,4);
  assert.equal(closed.at(-1),post(10));
});

test('tab sessions require separate approval for the exact full MP4',async t=>{
  const s=await server(t), url=s.url+'/export.mp4', bytes=Buffer.from('0000ftypfixture-media');
  const p=page(t,s.url,{exactFile:url,offered:true});await p.next();
  for(const change of [{approved_file:false},{url:url+'?other'},{range:{start:0,length:1}}]){
    const id=randomUUID();p.background.postMessage({kind:'fetch',id,url,approved_file:true,range:null,...change});
    assert.deepEqual(await p.next(),{kind:'failed',id,reason:'unsupported'});
  }
  assert.equal(s.requests.length,0);
  s.handlers.set('/export.mp4',(_req,r)=>r.writeHead(200,{'content-type':'video/mp4','content-length':bytes.length}).end(bytes));
  const id=randomUUID();p.background.postMessage({kind:'fetch',id,url,approved_file:true,range:null});
  const header=await p.next();assert.equal(header.status,200);assert.equal(Object.fromEntries(header.headers)['content-length'],String(bytes.length));
  assert.equal(p.calls[0][1].credentials,'include');assert.equal(p.calls[0][1].mode,'cors');
  assert.equal(p.calls[0][1].redirect,'error');assert.equal(p.calls[0][1].cache,'no-store');
  assert.deepEqual(await readAll(p,id),bytes);
  const ordinary=page(t,s.url,{exactFile:url});await ordinary.next();
  ordinary.background.postMessage({kind:'fetch',id,url,approved_file:true,range:null});
  assert.deepEqual(await ordinary.next(),{kind:'failed',id,reason:'unsupported'});
  assert.equal(s.requests.length,1);
});

test('tab downloads reject partial files, HTML, missing lengths and redirects',async t=>{
  const s=await server(t),url=s.url+'/file.mp4', p=page(t,s.url,{exactFile:url,offered:true});await p.next();
  for(const [status,headers] of [[206,{'content-length':12,'content-type':'video/mp4'}],[200,{'content-length':12,'content-type':'text/html'}],[200,{'content-type':'video/mp4','transfer-encoding':'chunked'}],[302,{location:'/other.mp4'}]]){
    s.handlers.set('/file.mp4',(_req,r)=>r.writeHead(status,headers).end('0000ftyp1234'));
    const id=randomUUID();p.background.postMessage({kind:'fetch',id,url,approved_file:true,range:null});
    assert.equal((await p.next()).kind,'failed');
  }
  assert(s.requests.every(req=>req.url==='/file.mp4'));
});

test('TikTok exports cannot use a session unless the selected player confirms site permission',async t=>{
  const origin='https://www.tiktok.com',url=origin+'/export.mp4',p=page(t,origin,{exactFile:url,offered:true});
  await p.next();const id=randomUUID();
  p.background.postMessage({kind:'fetch',id,url,approved_file:true,range:null});
  assert.deepEqual(await p.next(),{kind:'failed',id,reason:'download_permission'});
  assert.equal(p.calls.length,0);
});

test('a short approved response reports actual and expected bytes on its terminal frame',async t=>{
  const origin='https://fixture.example',url=origin+'/offered.mp4',bytes=Buffer.from('0000ftypshort');
  const p=page(t,origin,{exactFile:url,offered:true,fetch:async()=>({
    url,status:200,headers:new Headers({'content-type':'video/mp4','content-length':'48'}),
    body:new ReadableStream({start(c){c.enqueue(bytes);c.close();}})
  })});
  await p.next();const id=randomUUID();
  p.background.postMessage({kind:'fetch',id,url,approved_file:true,range:null});
  assert.equal((await p.next()).status,200);
  p.background.postMessage({kind:'read',id});assert.equal((await p.next()).kind,'chunk');
  p.background.postMessage({kind:'read',id});
  const end=await p.next();
  assert.deepEqual(end,{kind:'end',id,receivedBytes:bytes.length,expectedBytes:48});
  const storage={},log=new IDMMediaDiagnostics.Log({get:async()=>storage,set:async data=>Object.assign(storage,data)});
  await log.add('playing_incomplete',{...end,secret:'ignore'});
  assert.equal((await log.read()).trace[0].message,'Browser received an incomplete video file; receivedBytes='+bytes.length+', expectedBytes=48');
});

test('scrolling can finish a verified response but cannot start or resume a request from the old post',async t=>{
  const origin='https://www.tiktok.com', post=origin+'/@creator/video/11', url=origin+'/selected.mp4';
  const bytes=Buffer.from('0000ftypselected-file');
  const p=page(t,origin,{exactFile:url,post,offered:true,
    player:{confirmPostDownload:async(p,u)=>p===post && u===url},
    fetch:async()=>({url,status:200,headers:new Headers({'content-type':'video/mp4','content-length':String(bytes.length)}),
      body:new ReadableStream({start(c){c.enqueue(bytes);c.close();}})})});
  await p.next();
  const id=randomUUID(),start={kind:'fetch',url,approved_file:true,range:null};
  p.background.postMessage({...start,id});
  assert.equal((await p.next()).status,200);
  p.location.href=origin+'/@next/video/22';
  for(const address of [url,origin+'/unsolicited.mp4']){
    const other=randomUUID();
    p.background.postMessage({...start,id:other,url:address});
    assert.deepEqual(await p.next(),{kind:'failed',id:other,reason:'cancelled'});
  }
  assert.deepEqual(await readAll(p,id),bytes);
  assert.equal(p.calls.length,1);
  p.location.href=post;
  const retry=randomUUID();
  p.background.postMessage({...start,id:retry});
  assert.deepEqual(await p.next(),{kind:'failed',id:retry,reason:'cancelled'});
  let closed=false;p.background.onDisconnect.addListener(()=>closed=true);
  p.events.get('pagehide')();
  assert.equal(closed,true);
});

test('large browser stream reads are split into bounded IPC chunks without truncation',async t=>{
  const data=Buffer.alloc(2*1024*1024+7);for(let i=0;i<data.length;i++)data[i]=i%251;
  const origin='https://fixture.example';
  const p=page(t,origin,{fetch:async url=>({url,status:200,redirected:false,headers:new Headers(),body:new ReadableStream({start(controller){controller.enqueue(data);controller.close()}})})});
  await p.next();const id=randomUUID();
  p.background.postMessage({kind:'fetch',id,url:origin+'/video',range:null});
  assert.equal((await p.next()).kind,'head');
  assert.deepEqual(await readAll(p,id),data);
});

test('streamed range overflow and body failure retain safe error reasons',async t=>{
  const origin='https://fixture.example';
  for(const fail of [false,true]){
    const p=page(t,origin,{fetch:async url=>({url,status:206,redirected:false,headers:new Headers(),body:new ReadableStream({pull(controller){if(fail)controller.error(Error('secret site token'));else controller.enqueue(new Uint8Array(5))}})})});
    await p.next();const id=randomUUID();
    p.background.postMessage({kind:'fetch',id,url:origin+'/video',range:{start:0,length:4}});
    assert.equal((await p.next()).kind,'head');
    p.background.postMessage({kind:'read',id});
    assert.deepEqual(await p.next(),{kind:'failed',id,reason:fail?'network':'too_large'});
  }
});

for(const firefox of [false,true])test(`${firefox?'Firefox page fetch':'Chromium page fetch'}: real HTTP bytes, pull backpressure, no credentials and bounded frames`,async t=>{
  const s=await server(t),data=Buffer.alloc(48*1024*3+29);for(let i=0;i<data.length;i++)data[i]=i%251;
  s.handlers.set('/video',(_req,res)=>{res.setHeader('Set-Cookie','private=DO_NOT_FORWARD');res.end(data)});
  const p=page(t,s.url,{firefox});assert.equal((await p.next()).kind,'page_ready');const id=randomUUID();
  p.background.postMessage({kind:'fetch',id,url:s.url+'/video',range:null});const head=await p.next();assert.equal(head.kind,'head');assert(!head.headers.some(([k])=>/cookie|length|encoding/.test(k)));
  await new Promise(resolve=>setImmediate(resolve));assert.equal(p.messages.length,0,'No body without a read command');
  const bytes=await readAll(p,id);assert.equal(createHash('sha256').update(bytes).digest('hex'),createHash('sha256').update(data).digest('hex'));
  assert.equal(s.requests.length,1);assert.equal(s.requests[0].headers.cookie,undefined);assert.equal(s.requests[0].headers.authorization,undefined);
  assert.equal(p.calls[0][1].credentials,'omit');assert.equal(p.calls[0][1].mode,'cors');assert.equal(p.calls[0][1].redirect,'error');
});

test('redirects, unreviewed origins and oversized bodies are rejected without following a target',async t=>{
  const s=await server(t),other=await server(t);
  s.handlers.set('/redirect',(_req,res)=>{res.writeHead(302,{Location:other.url+'/private'});res.end()});
  s.handlers.set('/large',(_req,res)=>{res.writeHead(200,{'Content-Length':256*1024*1024+1});res.end()});
  const p=page(t,s.url);await p.next();
  for(const [url,reason] of [[s.url+'/redirect','network'],[other.url+'/private','unsupported'],[s.url+'/large','too_large']]){
    const id=randomUUID();p.background.postMessage({kind:'fetch',id,url,range:null});assert.deepEqual(await p.next(),{kind:'failed',id,reason});
  }
  assert.equal(other.requests.length,0);
});

test('a refusal reports the HTTP status without exposing its body or issuing another request',async t=>{
  const s=await server(t), address=s.url+'/selected?token=SECRET';
  s.handlers.set('/selected?token=SECRET',(_req,res)=>{res.writeHead(403);res.end('PRIVATE response body');});
  const p=page(t,s.url,{exactFile:address});await p.next();const id=randomUUID();
  p.background.postMessage({kind:'fetch',id,url:address,range:null});
  assert.deepEqual(await p.next(),{kind:'failed',id,reason:'http',status:403});
  assert.equal(s.requests.length,1);
});

test('byte ranges retain Content-Range; invalid ranges never reach the server',async t=>{
  const s=await server(t);s.handlers.set('/range',(req,res)=>{assert.equal(req.headers.range,'bytes=4-7');res.writeHead(206,{'Content-Range':'bytes 4-7/12','Content-Type':'video/mp4'});res.end('4567')});
  const p=page(t,s.url);await p.next();const id=randomUUID();
  p.background.postMessage({kind:'fetch',id,url:s.url+'/range',range:{start:4,length:4}});const head=await p.next();assert.equal(head.status,206);assert(head.headers.some(([k,v])=>k==='content-range'&&v==='bytes 4-7/12'));
  assert.equal((await readAll(p,id)).toString(),'4567');
  for(const range of [{start:-1,length:4},{start:0,length:0},{start:Number.MAX_SAFE_INTEGER,length:2}]){
    const bad=randomUUID();p.background.postMessage({kind:'fetch',id:bad,url:s.url+'/range',range});assert.equal((await p.next()).kind,'failed');
  }
  assert.equal(s.requests.length,1);
});

test('cancel interrupts a pending body read and the same page connection can resume with a fresh request',async t=>{
  const s=await server(t);let closedResolve;const closed=new Promise(r=>closedResolve=r);
  s.handlers.set('/slow',(_req,res)=>{res.writeHead(200);res.flushHeaders();res.once('close',closedResolve)});
  s.handlers.set('/done',(_req,res)=>res.end('resumed'));
  const p=page(t,s.url);await p.next();const id=randomUUID();
  p.background.postMessage({kind:'fetch',id,url:s.url+'/slow',range:null});assert.equal((await p.next()).kind,'head');
  p.background.postMessage({kind:'read',id});p.background.postMessage({kind:'cancel',id});
  await Promise.race([closed,new Promise((_,reject)=>{const timer=setTimeout(()=>reject(Error('Server not cancelled')),2000);timer.unref()})]);
  const resumed=randomUUID();p.background.postMessage({kind:'fetch',id:resumed,url:s.url+'/done',range:null});const head=await p.next();assert.equal(head.id,resumed);assert.equal(head.kind,'head');assert.equal((await readAll(p,resumed)).toString(),'resumed');
});

test('navigation closes the page connection before a further fetch',async t=>{
  const s=await server(t),p=page(t,s.url);await p.next();let disconnected=false;p.background.onDisconnect.addListener(()=>disconnected=true);
  p.location.href=s.url+'/another';p.background.postMessage({kind:'fetch',id:randomUUID(),url:s.url+'/video',range:null});
  await new Promise(resolve=>setImmediate(resolve));assert.equal(disconnected,true);assert.equal(s.requests.length,0);
});

test('manager refuses private tabs, non-HTTPS remote pages and unbounded reviewed origins',async()=>{
  const manager=new IDMBrowserRelay.Manager({api:{runtime:{connectNative:()=>{throw Error('Not expected')}},tabs:{connect(){},get:async()=>({incognito:true,url:'https://example.test/'})}}});
  assert.equal(await manager.open(1,'document','https://example.test/',[{kind:'file',url:'https://cdn.test/video.mp4'}]),null);
  await assert.rejects(manager.open(1,'document','https://example.test/',[{kind:'hls',url:'https://cdn.test/video.m3u8'}]),/changed/);
  assert.equal(await manager.open(1,null,'http://example.test/',[{kind:'hls',url:'http://cdn.test/video.m3u8'}]),null);
  assert.equal(await manager.open(1,null,'https://example.test/',Array.from({length:17},(_,i)=>({kind:'hls',url:`https://cdn${i}.test/video.m3u8`}))),null);
});

test('ten posts in one feed can be reviewed in order even when they share the same MP4 address', async t => {
  const feed = 'https://www.tiktok.com/foryou';
  const first = 'https://www.tiktok.com/@first/video/11', second = 'https://www.tiktok.com/@second/video/22';
  const url = 'https://v16.tiktok.com/shared.mp4', origin = new URL(url).origin;
  const installed = [];
  let player,activeHost;
  const api = {
    runtime: {},
    tabs: {
      get: async () => ({ url: feed }),
      connect: () => { const [port, peer] = ports('page'); player = peer; return port; }
    },
    scripting: { executeScript: async spec => {
      installed.push(spec.args.at(-1));
      return [{ frameId: 0, documentId: 'document', result: true }];
    } }
  };
  const manager = new IDMBrowserRelay.Manager({ api, connect: () => {
    const [port, host] = ports('host');
    activeHost=host;
    host.onMessage.addListener(message => {
      if (message.action!=='open_browser_video_relay') return;
      player.postMessage({ kind: 'page_ready' });
      host.postMessage({ ok: true, browser_relay: { page: feed, origins: [origin], token: randomUUID(),
        port: 5000, expires: Math.floor(Date.now()/1000) + 300 } });
    });
    return port;
  } });
  t.after(() => manager.closeAll());
  const open = (post, page=feed) => manager.open(1, 'document', page, [{kind:'file',url}], url, true, post);
  assert.equal(await open(null), null);
  assert.equal(await open(second, first), null, 'a permalink cannot grant access to a different post');
  const original = await open(first);
  assert.equal(await open(first), original);
  const originalHost=activeHost, originalPlayer=player, id=randomUUID(), frames=[];
  originalHost.onMessage.addListener(message=>frames.push(message));
  let closed=false;
  originalHost.onDisconnect.addListener(()=>{closed=true;});
  originalHost.postMessage({kind:'fetch',id,url,range:null,approved_file:true});
  await new Promise(setImmediate);
  originalPlayer.postMessage({kind:'head',id,status:200,headers:[]});
  originalPlayer.postMessage({kind:'end',id,receivedBytes:24,expectedBytes:48});
  await new Promise(setImmediate);
  assert.deepEqual(frames.at(-1),{kind:'end',id},'Diagnostics do not change the native wire format');
  manager.closeTab(1,async()=>true,second);
  const next=await open(second);
  assert.notEqual(next.token,original.token);
  assert.equal(closed,false,'A later review must not discard the terminal frame before the native reader gets it');
  originalHost.postMessage({kind:'cancel',id});
  await new Promise(setImmediate);
  assert.equal(closed,true);
  const rest = Array.from({length:8},(_,i)=>'https://www.tiktok.com/@creator/video/'+(30+i));
  const tokens = new Set([original.token,next.token]);
  for (const post of rest) {
    const session=await open(post);
    assert(!tokens.has(session.token));
    tokens.add(session.token);
  }
  assert.deepEqual(installed, [first, second, ...rest]);
});

test('temporary tab loading keeps only the connection for the active top document', async () => {
  const manager = new IDMBrowserRelay.Manager({ api: { runtime: {} } });
  const closed = [];
  for (const [key, tabId, documentId] of [['current', 5, 'document-A'], ['old', 5, 'document-B'], ['legacy', 5, null], ['other tab', 6, 'document-C']]) {
    manager.sessions.set(key, { tabId, documentId, close() { closed.push(key); manager.sessions.delete(key); } });
  }
  manager.closeTab(5, async state => state.documentId === 'document-A');
  await new Promise(setImmediate);
  assert.deepEqual(closed.sort(), ['legacy', 'old']);
  manager.closeTab(5);
  assert.deepEqual([...manager.sessions.keys()], ['other tab']);
});

test('reviewed playing-file trace ties each request to its result without storing the post or media URL', async t => {
  const post = 'https://www.tiktok.com/@PRIVATE/video/22?lang=SECRET';
  const url = 'https://v16.tiktok.com/PRIVATE.mp4?token=SECRET';
  const origin = new URL(url).origin;
  const [pagePort, player] = ports('page'), [nativePort, host] = ports('host');
  const values = {}, wire = [];
  const log = new IDMMediaDiagnostics.Log({
    get: async key => ({[key]: values[key]}), set: async entries => Object.assign(values, entries)
  });
  const api = { runtime: {}, tabs: { get: async () => ({ url: post }), connect: () => pagePort },
    scripting: { executeScript: async () => [{ frameId: 0, documentId: 'doc', result: true }] } };
  const manager = new IDMBrowserRelay.Manager({ api, connect: () => nativePort, trace: (event, fields) => log.add(event, fields) });
  t.after(() => manager.closeAll());
  const token = randomUUID();
  host.onMessage.addListener(message => {
    if (message.action === 'open_browser_video_relay') {
      player.postMessage({kind: 'page_ready'});
      host.postMessage({ok: true, browser_relay: { page: post, origins: [origin], token, port: 5000, expires: Math.floor(Date.now()/1000)+300 }});
    } else wire.push(message);
  });
  await manager.open(4, 'doc', post, [{kind: 'file', url}], url);
  async function start() {
    const id = randomUUID();
    host.postMessage({ kind: 'fetch', id, url, range: null });
    await new Promise(setImmediate);
    return id;
  }
  async function reply(id, fields) {
    player.postMessage({ id, ...fields });
    await new Promise(setImmediate);
    return wire.at(-1);
  }
  async function trace(id) {
    const key = 'transfer=' + Number.parseInt(id.slice(0, 8), 16) + ',';
    return (await log.read()).trace.map(entry => entry.message).filter(line => line.includes(key));
  }
  for (const status of [401, 403, 404, 502]) {
    const id = await start();
    assert.deepEqual(await reply(id, {kind: 'failed', reason: 'http', status, body: 'SECRET'}),
      {kind: 'head', id, status, headers: []}, 'only the real error status reaches the desktop');
    const lines = await trace(id);
    assert.equal(lines.length, 2);
    assert.match(lines[0], /Browser requested the playing file; site=www\.tiktok\.com, tab=4/);
    assert.match(lines[0], /range=false/);
    assert.match(lines[1], new RegExp('status=' + status + ','));
    assert.match(lines[1], /source=playing_file, phase=headers, reason=http/);
    assert.equal(lines[1].startsWith('Server refused the matched video file'), [401, 403].includes(status));
    host.postMessage({kind: 'cancel', id}); // Native teardown after a failure.
    await new Promise(setImmediate);
    assert.equal((await trace(id)).length, 2);
  }
  const broken = await start();
  await reply(broken, {kind: 'head', status: 200, headers: []});
  assert.deepEqual(await reply(broken, {kind: 'failed', reason: 'network', status: 403}), {kind:'failed', id:broken, reason:'network'});
  const bodyError = (await trace(broken)).at(-1);
  assert.match(bodyError, /phase=body, reason=network/);
  assert.doesNotMatch(bodyError, /status=/);
  const complete = await start();
  await reply(complete, {kind: 'head', status: 200, headers: []});
  await reply(complete, {kind: 'end'});
  assert.match((await trace(complete)).at(-1), /Browser finished sending the playing file/);
  const cancelled = await start();
  host.postMessage({kind:'cancel', id:cancelled});
  await new Promise(setImmediate);
  await reply(cancelled, {kind: 'failed', reason:'http', status:403});
  assert.match((await trace(cancelled)).at(-1), /Playing-file request cancelled/);
  const lost = await start();
  player.disconnect();
  assert.match((await trace(lost)).at(-1), /connection closed.*phase=headers/);
  const saved = JSON.stringify(values);
  for (const secret of ['PRIVATE', 'SECRET', token, complete, broken]) assert(!saved.includes(secret));
});
