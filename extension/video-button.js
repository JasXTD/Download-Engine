/* Isolated-world video controls. A TikTok modal may read its public permalink
   without credentials. The background owns all desktop handoffs. */
(async () => {
  "use strict";
  await globalThis.IDMI18n?.ready;
  const __xdL = globalThis.IDMI18n || {t: text => text, f: (text, ...values) => text.replace(/\{(\d+)\}/g, (_, n) => String(values[n]))};
  if(globalThis.__idmVideoButton) { globalThis.__idmVideoButton.refresh(); return; }
  const api=globalThis.browser||globalThis.chrome;
  if(api.extension?.inIncognitoContext)return;
  let host,shadow,observer,performanceObserver,timer,stopped=false,enabled=false,refreshId=0,buttonWidth=0;
  const buttons=new Map(), buttonPosts=new WeakMap(), encrypted=new WeakSet();
  const buttonHeight=36,maxButtonWidth=240;
  const labels={idle:"Download video",busy:"Opening…",ok:"Opened in app",err:"Try again",unavailable:"Unavailable"};
  const icons={idle:[["M12 4v10M8 10l4 4 4-4M6 19h12"]],busy:[["M12 4a8 8 0 1 1 0 16a8 8 0 1 1 0-16","track"],["M12 4a8 8 0 0 1 8 8"]],
    ok:[["M5.5 12.5l4 4 9-9"]],err:[["M19.5 12a7.5 7.5 0 1 1-2.2-5.3M19.5 4.5v4h-4"]],unavailable:[["M5 12h14"]]};
  // Every state keeps white text at 4.5:1 or more, so hover darkens rather than brightens.
  // The base background-color stays opaque because gradients cannot be transitioned.
  const buttonCss=`
    button {
      all:initial;position:fixed;box-sizing:border-box;pointer-events:auto;cursor:pointer;
      --top:#1873ea;--bottom:#0a5ad0;--edge:#084bb0;--glow:#0a5ad033;
      display:flex;align-items:center;justify-content:center;gap:7px;height:${buttonHeight}px;max-width:${maxButtonWidth}px;
      padding-block:0;padding-inline:10px 14px;border:1px solid var(--edge);border-radius:10px;
      background-color:var(--bottom);background-image:linear-gradient(180deg,var(--top),var(--bottom));
      color:#fff;font:600 13px/18px system-ui,sans-serif;white-space:nowrap;
      box-shadow:inset 0 1px 0 #ffffff33,0 1px 2px #00184a38,0 4px 12px var(--glow);
      transition:filter 140ms ease,box-shadow 140ms ease,transform 140ms ease;
    }
    button[data-state="ok"] {--top:#1d8c5f;--bottom:#116e4c;--edge:#0c5a3e;--glow:#116e4c33;}
    button[data-state="err"] {--top:#d9493f;--bottom:#b8352d;--edge:#982b24;--glow:#b8352d33;}
    button:hover:not(:disabled) {filter:brightness(.93);}
    button:active:not(:disabled) {filter:brightness(.86);box-shadow:inset 0 1px 3px #0000004d;transform:translateY(.5px);}
    button:focus-visible {outline:2px solid #fff;outline-offset:2px;box-shadow:0 0 0 6px #0a5ad0;}
    button:disabled {cursor:progress;}
    svg {display:block;flex:none;width:18px;height:18px;fill:none;stroke:currentColor;stroke-width:2.2;
      stroke-linecap:round;stroke-linejoin:round;pointer-events:none;}
    .track {opacity:.3;}
    button[data-state="busy"] svg {animation:spin 800ms linear infinite;}
    @keyframes spin {to {transform:rotate(360deg);}}
    .label {min-width:0;overflow:hidden;text-overflow:ellipsis;}
    @media (prefers-reduced-motion:reduce) {button {transition:none;} button[data-state="busy"] svg {animation-duration:2400ms;}}
  `;
  const style=(element,value)=>{element.style.cssText=value;};
  function icon(shapes) {
    const svg=document.createElementNS("http://www.w3.org/2000/svg","svg");
    svg.setAttribute("viewBox","0 0 24 24");svg.setAttribute("aria-hidden","true");
    svg.setAttribute("focusable","false");
    for(const [path,className] of shapes) {
      const shape=document.createElementNS("http://www.w3.org/2000/svg","path");
      shape.setAttribute("d",path);if(className)shape.setAttribute("class",className);svg.append(shape);
    }
    return svg;
  }
  function createButton() {
    const button=document.createElement("button"); button.type="button";
    button.lang=__xdL.language || "en";
    button.dir=__xdL.language === "ar" ? "rtl" : "ltr";
    const label=document.createElement("span");label.className="label";label.textContent=__xdL.t(labels.idle);
    label.setAttribute("aria-live","polite");
    button.append(icon(icons.idle),label);
    return {button,label};
  }
  function show(button,label,state) {
    button.setAttribute("data-state",state);
    button.firstChild.replaceWith(icon(icons[state]));
    label.textContent=__xdL.t(labels[state]);
  }
  // All buttons share the width of the widest state label in the current language, so a
  // button keeps its size and place when Opening…, Opened in app or Try again replaces the label.
  function measureWidth() {
    if(buttonWidth)return buttonWidth;
    const {button,label}=createButton();
    button.style.visibility="hidden"; shadow.append(button);
    let widest=0;
    for(const [state,text] of Object.entries(labels)) {
      if(state==="unavailable" && !onTikTok)continue;
      label.textContent=__xdL.t(text);widest=Math.max(widest,button.getBoundingClientRect().width);
    }
    button.remove();
    // A page that hides <html> measures 0. Place with the largest size and measure again next time.
    if(!(widest>0))return maxButtonWidth;
    return buttonWidth=Math.min(Math.ceil(widest),maxButtonWidth);
  }
  let tabExport = null;
  function cleanup() {
    tabExport?.cancelCheck?.(); tabExport=null;
    resetShort();
    enabled=false; observer?.disconnect(); performanceObserver?.disconnect(); clearTimeout(timer); timer=null;
    host?.remove(); host=null; buttons.clear(); buttonWidth=0;
    document.removeEventListener("scroll",schedule,true); window.removeEventListener("resize",schedule);
    document.removeEventListener("loadedmetadata",schedule,true); document.removeEventListener("encrypted",onEncrypted,true);
    document.removeEventListener("fullscreenchange",schedule);
    if(onYouTube) {
      for(const name of shortEvents)document.removeEventListener(name,shortChanged,true);
      window.removeEventListener("popstate",schedule);
    }
  }
  function onEncrypted(event) { encrypted.add(event.target); schedule(); }
  function embeddedPlayer(frame) {
    // Dailymotion's player lives in a cross-origin iframe, so the top document
    // has no <video>. Use only its public embed URL and rectangle as a UI anchor.
    // Stream URLs still come from permitted, tab-owned response metadata; never
    // read the frame document, run its code or treat the embed URL as a file.
    let url;
    try { url=new URL(frame.getAttribute("src"),document.baseURI); } catch { return false; }
    if(url.protocol!=="https:" || url.username || url.password || url.port)return false;
    return url.hostname==="geo.dailymotion.com" && /^\/player\/[a-zA-Z0-9]+\.html$/.test(url.pathname) ||
      ["www.dailymotion.com","dailymotion.com"].includes(url.hostname) && /^\/embed\/video\/[a-zA-Z0-9]+\/?$/.test(url.pathname);
  }
  const onTikTok=IDMCore.tiktokHost(location.hostname);
  function tiktokPlayerPost(video) {
    const page=new URL(location.href), post=IDMCore.tiktokPost(page,true);
    if (post) return video.closest('[id^="xgwrapper-"][id$="-'+post.id+'"]') ? post : null;
    if (!IDMCore.tiktokFeed(page) || !video.closest('article[data-e2e="recommend-list-item-container"]')) return null;
    const id=/^xgwrapper-\d+-(\d{1,25})$/.exec(video.closest('[id^="xgwrapper-"]')?.id || "")?.[1];
    return id ? {id,url:null} : null;
  }
  function clickedTikTokUrl(video) {
    const post=tiktokPlayerPost(video);
    if(!post || !video.isConnected || video.mediaKeys || encrypted.has(video)) throw Error(__xdL.t("The page changed. Click its video button again."));
    if(post.url) return post.url;
    // Profile modals can contain other authors' posts. Match the player ID to
    // its permalink, or use the desktop reader's ID-only TikTok post address.
    for(const link of document.querySelectorAll('a[href*="/video/'+post.id+'"]')) {
      const candidate=IDMCore.tiktokPost(link);
      if(candidate?.id===post.id) return candidate.url;
    }
    return "https://www.tiktok.com/@/video/"+post.id;
  }
  const feedCardSelector='article[data-e2e="recommend-list-item-container"]';
  function playerSection(video) {
    return video.closest('section[data-e2e="feed-video"]') ||
      video.closest('[role="dialog"][aria-modal="true"] [data-e2e="browse-video"]');
  }
  function sameRenderedPlayer(video, binding) {
    return video.closest(feedCardSelector)===binding.card && video.currentSrc===binding.src && (!binding.section ||
      (playerSection(video)===binding.section && binding.section.parentElement===binding.owner));
  }
  async function readCardItem(id, playing) {
    return (await api.runtime.sendMessage({action:"tiktok_card_item",id,playing}))?.item;
  }
  function currentExport(file) {
    if (!file || file !== tabExport || file.page !== location.href || !file.video.isConnected || (file.src && file.video.currentSrc!==file.src) ||
        file.video.mediaKeys || encrypted.has(file.video) || file.video.controlsList?.contains("nodownload") ||
        tiktokPlayerPost(file.video)?.id !== file.id) return false;
    if (file.binding) return sameRenderedPlayer(file.video,file.binding);
    const current=IDMCore.tiktokPlayerSources(file.video,file.id,document,true,file.post);
    if (current.exportUrl !== file.url) return false;
    file.allowDownload=current.allowDownload;
    return true;
  }
  async function confirmDownload(url, signal, expectedPost) {
    const file=tabExport;
    return !!file && file.url===url && (expectedPost===undefined || file.post===expectedPost) && verifyExport(file,signal);
  }
  // Review and transfer use the same verifier. Only the click can supply the
  // freshly read item. Starting or resuming a transfer always reads it again.
  async function verifyExport(file, signal, clickedItem) {
    const deny=reason=>{if(file && file===tabExport) file.checkFailure=reason;return false;};
    if (signal?.aborted || !currentExport(file) || file.cancelCheck) return false;
    if (file.binding) {
      const item=clickedItem || await readCardItem(file.id,!!file.binding.section);
      if (signal?.aborted || file.cancelCheck || !currentExport(file) || item?.id!==file.id ||
          item.restricted || item.url!==file.url || item.post!==file.post) return false;
      const src=file.video.currentSrc;
      if (item.allowDownload===true && (IDMCore.tiktokMediaUrl(src) || src?.startsWith("blob:"+location.origin+"/"))) return true;
    }
    if (file.allowDownload || file.confirmedUntil > Date.now()) return true;
    // Some posts omit the permission flag. Ask this player to display its own
    // menu and inspect its actual Download command before offering the file.
    const visible=node=>node?.getClientRects().length && getComputedStyle(node).visibility==="visible" && !node.closest('[aria-hidden="true"]');
    const menuRoots=()=>Array.from(document.querySelectorAll('[data-e2e="context-menu"]'));
    const populated=menu=>visible(menu) && (menu.innerText?.trim() ||
      Array.from(menu.querySelectorAll('[data-e2e^="right-click-menu-popover_"],[role="menuitem"],button')).some(visible));
    return new Promise(resolve=>{
      let request,openedMenu;
      const cancel=()=>finish(false,"player_changed");
      const observer=new MutationObserver(inspect);
      const timer=setTimeout(()=>finish(false,!request?"menu_busy":openedMenu?"download_command_missing":"menu_not_opened"),2000);
      function finish(allowed, reason) {
        if (file.cancelCheck!==cancel) return;
        file.cancelCheck=null; clearTimeout(timer); observer.disconnect();
        signal?.removeEventListener("abort",cancel);
        document.removeEventListener("contextmenu",onOtherMenu,true);
        const accepted=allowed && currentExport(file);
        file.confirmedUntil=accepted ? Date.now()+10*60*1000 : 0;
        if (!accepted) deny(allowed?"player_changed":reason);
        const remaining=openedMenu && file.page===location.href ? menuRoots().filter(populated) : [];
        if (remaining.length===1 && remaining[0]===openedMenu) {
          document.dispatchEvent(new KeyboardEvent("keydown",{key:"Escape",code:"Escape",bubbles:true}));
        }
        resolve(accepted);
      }
      function onOtherMenu(event) {
        // A menu opened for any other gesture cannot attest to this player.
        if (event!==request) { openedMenu=null; cancel(); }
      }
      function inspect() {
        if (file.cancelCheck!==cancel) return;
        if (!request) {
          // The site ignores even a real right-click while its previous menu
          // is unmounting. Wait for removal without adopting or closing it.
          const prior=menuRoots();
          if (prior.some(populated)) return finish(false,"menu_busy");
          if (prior.length) return;
          if (!currentExport(file)) return cancel();
          const rect=file.video.getBoundingClientRect();
          const left=Math.max(0,rect.left),right=Math.min(innerWidth,rect.right);
          const top=Math.max(0,rect.top),bottom=Math.min(innerHeight,rect.bottom);
          if (left>=right || top>=bottom) return cancel();
          request=new MouseEvent("contextmenu",{view:window,bubbles:true,cancelable:true,button:2,clientX:(left+right)/2,clientY:(top+bottom)/2});
          file.video.dispatchEvent(request);
          if (file.cancelCheck!==cancel) return;
        }
        const active=menuRoots().filter(populated);
        if (!active.length) return;
        const menu=active[0], owner=menu.closest(feedCardSelector);
        if (active.length!==1 || (owner && owner!==file.video.closest(feedCardSelector)) || (openedMenu && openedMenu!==menu)) {
          openedMenu=null;finish(false,"menu_busy");return;
        }
        openedMenu=menu;
        const command=menu.querySelector('[data-e2e="right-click-menu-popover_download-video"]');
        if (visible(command)) finish(!command.closest('[disabled],[aria-disabled="true"],[inert]') && getComputedStyle(command).pointerEvents!=="none","download_disabled");
      }
      file.cancelCheck=cancel;
      signal?.addEventListener("abort",cancel,{once:true});
      document.addEventListener("contextmenu",onOtherMenu,true);
      observer.observe(document.body,{subtree:true,childList:true,attributes:true,attributeFilter:["disabled","aria-disabled","aria-hidden","hidden","inert","class","style"]});
      inspect();
    });
  }
  async function permalinkPlayer(video, post, id) {
    const target=new URL(post);
    if(target.origin!==location.origin || target.protocol!=="https:")return {reason:"unsupported"};
    const controller=new AbortController(),timer=setTimeout(()=>controller.abort(),3500);
    let status;
    try {
      const fetchPage=typeof content!=="undefined" && typeof content.fetch==="function" ? content.fetch.bind(content) : fetch;
      const r=await fetchPage(target.href,{credentials:"omit",mode:"same-origin",redirect:"error",signal:controller.signal});
      status=r.status;
      if(!r.ok)return {reason:"http",status};
      if(r.url!==target.href || !/^text\/html\b/i.test(r.headers.get("content-type")||"") || !r.body)return {reason:"content_type",status};
      const reader=r.body.getReader(),decode=new TextDecoder();let text="",size=0;
      while(true){
        const {done,value}=await reader.read();if(done)break;
        size+=value.byteLength;if(size>6*1024*1024)return {reason:"too_large",status};
        text+=decode.decode(value,{stream:true});
      }
      const json=/<script\b[^>]{0,1000}\bid=["']__UNIVERSAL_DATA_FOR_REHYDRATION__["'][^>]*>([\s\S]*?)<\/script>/i.exec(text+decode.decode());
      if(!json)return {reason:"post_data_missing",status};
      // Read only that post's inert JSON. No remote markup is inserted or executed.
      // An anonymous HTML read can return a download address that the playing
      // tab's session cannot use. Read only playback candidates here. The
      // background still requires a successful response for an exact candidate.
      const player=IDMCore.tiktokPlayerSources(video,id,{baseURI:document.baseURI,getElementById:()=>({textContent:json[1]})});
      return {player,reason:player.sources?.length?"success":player.reason||"no_eligible_sources",status};
    } catch {return {reason:controller.signal.aborted?"timeout":"network",status};} finally {controller.abort();clearTimeout(timer);}
  }
  async function tiktokReview(video, post) {
    const id=IDMCore.tiktokPost(new URL(post)).id;
    let player=IDMCore.tiktokPlayerSources(video,id,document,true,post);
    const feed=IDMCore.tiktokFeed(new URL(location.href));
    const card=video.closest(feedCardSelector), section=playerSection(video);
    const src=video.currentSrc;
    const started=video.readyState>=2 && (!video.paused || video.currentTime>0) &&
      (IDMCore.tiktokMediaUrl(src) || src?.startsWith("blob:"+location.origin+"/"));
    const clickedPlayer=section && started ? {card,section,owner:section.parentElement,src} : null;
    let binding=null, clickedItem=null;
    const needsPostData = reason => ["wrong_video","post_details_missing","post_data_missing"].includes(reason);
    async function useRenderedItem(candidate) {
      const item=await readCardItem(id,!!candidate.section);
      if (!enabled || stopped || !video.isConnected || video.mediaKeys || encrypted.has(video) ||
          !sameRenderedPlayer(video,candidate) || tiktokPlayerPost(video)?.id!==id)
        throw Error(__xdL.t("The page changed. Click its video button again."));
      if (item?.id === id && item.restricted) player={reason:"restricted"};
      else if (item?.id === id && item.conflicting) player={reason:"conflicting_player"};
      else if (item?.id===id && typeof item.post==="string") {
        const exportUrl=typeof item.url==="string" && IDMCore.tiktokMediaUrl(item.url)===item.url ? item.url : null;
        // When TikTok's Download command cannot be confirmed, a post page can
        // still match this clip's playing file. A feed's address names no post,
        // so a feed keeps to the verified export.
        const published=!feed && started && Array.isArray(item.sources)
          ? item.sources.filter(url=>IDMCore.tiktokMediaUrl(url)===url) : [];
        const playback=IDMCore.tiktokPlaybackSources(IDMCore.tiktokMediaUrl(src),published,
          published.includes(item.primary) ? item.primary : null);
        const exact=IDMCore.tiktokPost(new URL(item.post)), address=IDMCore.tiktokPost(new URL(location.href),true);
        if ((exportUrl || playback.sources?.length) && exact?.url===item.post && exact.id===id && (!address?.url || address.url===exact.url)) {
          post=exact.url;
          player={...(playback.sources?.length ? playback : {}),
            ...(exportUrl ? {reason:candidate.section?"player_export":"feed_card",exportUrl} : {})};
          binding=candidate;
          clickedItem=item;
        }
      }
    }
    if (card && !IDMCore.tiktokDownloadUnavailable(player.reason)) await useRenderedItem({card,src});
    if (clickedPlayer && !binding && !IDMCore.tiktokDownloadUnavailable(player.reason))
      await useRenderedItem(clickedPlayer);
    let permalink;
    if (!feed && !binding && needsPostData(player.reason)) {
      const published=await permalinkPlayer(video,post,id);
      if (!enabled || stopped || clickedTikTokUrl(video)!==post) throw Error(__xdL.t("The page changed. Click its video button again."));
      if (published.player) player=published.player;
      permalink={reason:published.reason,status:published.status};
    }
    if (permalink) player.permalink=permalink;
    let offeredFile;
    const stillClicked=()=>binding ? tiktokPlayerPost(video)?.id===id && sameRenderedPlayer(video,binding) : clickedTikTokUrl(video)===post;
    if (player.exportUrl) {
      if (!stillClicked()) throw Error(__xdL.t("The page changed. Click its video button again."));
      tabExport?.cancelCheck?.();
      const file={video,id,post,url:player.exportUrl,page:location.href,src,binding,confirmedUntil:0};
      tabExport=file;
      const allowed=await verifyExport(file,undefined,clickedItem);
      if (tabExport!==file || !stillClicked()) throw Error(__xdL.t("The page changed. Click its video button again."));
      if (allowed) offeredFile={url:file.url,filename:"TikTok "+id+".mp4",verifiedPlayer:true};
      else {
        tabExport=null;
        // Do not offer the same unconfirmed export as a playing-file fallback.
        if (player.sources) player.sources=player.sources.filter(url=>url!==file.url);
        if (player.primary===file.url) delete player.primary;
        if (!player.sources?.length) player.reason=file.checkFailure || "player_changed";
        // The clicked clip's playing file remains. It is no longer an export.
        else delete player.reason;
      }
    }
    delete player.exportUrl;
    delete player.allowDownload;
    if (!offeredFile && IDMCore.tiktokDownloadUnavailable(player.reason) && tabExport?.id===id) {
      tabExport.cancelCheck?.();tabExport=null;
    }
    if (feed && !(binding && offeredFile)) {
      if (tabExport?.id===id) {tabExport.cancelCheck?.();tabExport=null;}
      // Report the stage the button reached even when the feed offers no file.
      // A post ID and a typed reason are enough. Neighboring URLs stay in the tab.
      return {tiktokPost:post,tiktokPlayer:{reason:player.reason || "no_match"}};
    }
    return {tiktokPost:post,tiktokPlayer:player,...(offeredFile?{offeredFile}:{})};
  }
  function pageDownload(video) {
    if (video.localName !== "video" || !video.currentSrc || video.mediaKeys || encrypted.has(video) ||
        video.controlsList?.contains("nodownload") || !video.isConnected) return null;
    const url = new URL(video.currentSrc, location.href);
    if (url.origin !== location.origin || !/^https?:$/.test(url.protocol) || url.username || url.password || url.hash) return null;
    const link = Array.from(document.querySelectorAll("a[download][href]")).slice(0,200)
      .find(a => a.href === url.href && a.getClientRects().length && getComputedStyle(a).visibility==="visible" &&
        !a.closest('[aria-disabled="true"],[aria-hidden="true"],[inert]'));
    if (!link) return null;
    const filename = link.download || url.pathname.split("/").pop();
    return filename && filename.length <= 200 && /^[^/\\<>:"|?*\u0000-\u001f]+\.mp4$/i.test(filename)
      ? { url:url.href, filename } : null;
  }
  const onYouTube=/(^|\.)youtube(-nocookie)?\.com$/.test(location.hostname);
  const shortEvents=["yt-navigate-finish","emptied","loadstart","loadeddata","playing"];
  const shortDelayMs=2000;
  let short=null;
  function shortId() {
    return onYouTube ? /^\/shorts\/([A-Za-z0-9_-]{11})\/?$/.exec(location.pathname)?.[1] : undefined;
  }
  function resetShort() {
    if(short)clearTimeout(short.timer);
    short=null;
  }
  function shortChanged(event) {
    if(short?.video===event.target && (event.type==="emptied" || event.type==="loadstart"))resetShort();
    schedule();
  }
  // Shorts reuses one document, and sometimes one player, across clips.
  // Unrelated page mutations must neither restart the wait nor reveal an old button.
  function trackShort(id,players) {
    const candidates=id && players.filter(({video})=>video.localName!=="iframe" && offered(video));
    const player=candidates && (candidates.find(({video})=>video.closest("ytd-reel-video-renderer[is-active]")) ||
      candidates.find(({video})=>!video.paused) || candidates[0]);
    const video=player?.video;
    if(!video) {resetShort();return;}
    if(short?.id===id && short.video===video && short.src===video.currentSrc)return;
    resetShort();
    const current=short={id,video,src:video.currentSrc,ready:false};
    current.timer=setTimeout(()=>{
      if(short!==current)return;
      current.ready=true;
      render();
    },shortDelayMs);
  }
  function shortReady(video) {
    return short?.ready && short.video===video && short.src===video.currentSrc &&
      video.readyState>=2 && !video.error && !video.mediaKeys && !encrypted.has(video);
  }
  // A click reviews this page's own address. YouTube, Bilibili and Twitch decorate their
  // other pages with muted preview players (carousel banners, hover previews), so there
  // only a video page's main player gets a button.
  function offered(video) {
    if(video.localName==="iframe")return embeddedPlayer(video);
    if(onYouTube)
      return (shortId() || /^\/(watch$|embed\/|live\/)/.test(location.pathname)) && !!video.closest("#movie_player, #shorts-player");
    if(/^(www\.)?bilibili\.com$/.test(location.hostname))
      return /^\/(video\/(BV[0-9A-Za-z]{10}|av\d+)|bangumi\/play\/(ep|ss)\d+)\/?$/.test(location.pathname) && !!video.closest(".bpx-player-container");
    if(/^(www\.|m\.)?twitch\.tv$/.test(location.hostname))
      return /^\/videos\/\d+\/?$/.test(location.pathname) && !!video.closest('[data-a-target="video-player"]');
    if(onTikTok) return !!tiktokPlayerPost(video);
    return true;
  }
  function schedule() { if(!enabled || timer)return; timer=setTimeout(()=>{timer=null;render();},150); }
  function placement(box,width,players,occupied) {
    const height=buttonHeight,gap=6,margin=4;
    const left=Math.max(margin,Math.min(box.right-width,innerWidth-width-margin));
    const top=Math.max(margin,Math.min(box.top,innerHeight-height-margin));
    const candidates=[{left,top:box.top-gap-height},{left,top:box.bottom+gap},
      {left:box.right+gap,top},{left:box.left-gap-width,top}];
    return candidates.map(p=>({...p,right:p.left+width,bottom:p.top+height})).find(p=>
      p.left>=margin && p.top>=margin && p.right<=innerWidth-margin && p.bottom<=innerHeight-margin &&
      [...players,...occupied].every(other=>p.right<=other.left || p.left>=other.right || p.bottom<=other.top || p.top>=other.bottom));
  }
  function render() {
    if(!enabled || !host)return;
    if(!host.isConnected) document.documentElement.append(host);
    const visible=new Set(),players=[],occupied=[];let width=0;
    const candidates=Array.from(document.querySelectorAll("video")).slice(0,100);
    for(const frame of Array.from(document.querySelectorAll("iframe[src]")).slice(0,100)) {
      if(embeddedPlayer(frame))candidates.push(frame);
    }
    for(const video of candidates) {
      const box=video.getBoundingClientRect(), css=getComputedStyle(video);
      if(box.width<180 || box.height<100 || box.bottom<=0 || box.top>=innerHeight || box.right<=0 || box.left>=innerWidth || css.visibility==="hidden" || css.display==="none")continue;
      players.push({video,box});
    }
    const clip=shortId();
    if(clip || short)trackShort(clip,players);
    for(const {video,box} of players) {
      // Previews stay in players above, so buttons never cover them either.
      if(clip && !shortReady(video))continue;
      if(visible.size>=8 || video.mediaKeys || encrypted.has(video) || !offered(video))continue;
      if(!width)width=measureWidth();
      const position=placement(box,width,players.map(p=>p.box),occupied);
      if(!position)continue;
      occupied.push(position);
      visible.add(video);
      let button=buttons.get(video);
      const postId=onTikTok ? tiktokPlayerPost(video)?.id : clip;
      if(button && buttonPosts.get(button)!==postId) {button.remove();button=null;}
      if(!button) {
        const created=createButton(),label=created.label;button=created.button;
        if(postId)buttonPosts.set(button,postId);
        button.title=__xdL.t("Choose video files and stream quality in Download Engine");
        button.setAttribute("aria-label",__xdL.t("Download video with Download Engine — review first"));
        let openStore = false;
        button.addEventListener("click",async event=>{
          if(!event.isTrusted || !enabled || button.disabled || buttons.get(video)!==button)return;
          if(onYouTube && (clip!==shortId() || (clip && !shortReady(video)))) {schedule();return;}
          if(onTikTok && postId!==tiktokPlayerPost(video)?.id) {
            show(button,label,"err");button.title=__xdL.t("The page changed. Click its video button again.");schedule();return;
          }
          event.preventDefault(); event.stopPropagation(); button.disabled=true; show(button,label,"busy"); button.title=__xdL.t("Opening video review in Download Engine");
          button.setAttribute("aria-busy","true");
          try {
            const message={action:"on_page_videos"};
            if (openStore) {
              window.location.assign("downloadengine://wake");
              message.waking=true;
              openStore=false;
            }
            if(onTikTok) {
              Object.assign(message,await tiktokReview(video,clickedTikTokUrl(video)));
            } else {
              const file = pageDownload(video);
              if (file) message.offeredFile = file;
            }
            const reply=await api.runtime.sendMessage(message);
            if (reply?.downloadUnavailable) {
              show(button,label,"unavailable");
              button.title=reply.message;
              return;
            }
            if (reply?.openStore) {
              openStore=true;
              show(button,label,"err");
              label.textContent=__xdL.t("Open Download Engine");
              button.title=reply.message;
              return;
            }
            if(!reply?.ok)throw Error(reply?.message||__xdL.t("Open the Download Engine extension and try again."));
            show(button,label,"ok"); button.title=__xdL.t("Review the video in Download Engine");
          }
          catch(error) {show(button,label,"err");button.title=error.message;}
          finally {button.disabled=false;button.setAttribute("aria-busy","false");}
        });
        shadow.append(button); buttons.set(video,button);
      }
      button.style.width=`${width}px`;
      button.style.left=`${position.left}px`;
      button.style.top=`${position.top}px`;
    }
    for(const [video,button] of buttons) if(!visible.has(video)) {button.remove();buttons.delete(video);}
  }
  async function refresh() {
    const current=++refreshId;
    try {
      const reply=await api.runtime.sendMessage({action:"video_button_state"});
      if(current!==refreshId)return;
      if(stopped || !reply?.ok || reply.enabled!==true) {cleanup();return;}
      if(enabled) {schedule();return;}
      enabled=true; host=document.createElement("div"); host.setAttribute("data-idm-ex-video-button","");
      style(host,"all:initial!important;position:fixed!important;top:0!important;left:0!important;width:0!important;height:0!important;z-index:2147483647!important;pointer-events:none!important;");
      shadow=host.attachShadow({mode:"closed"});
      const stylesheet=document.createElement("style");stylesheet.textContent=buttonCss;shadow.append(stylesheet);
      document.documentElement.append(host);
      observer=new MutationObserver(schedule); observer.observe(document.documentElement,{childList:true,subtree:true,attributes:true,attributeFilter:["src","type","class","style","is-active"]});
      document.addEventListener("scroll",schedule,true);window.addEventListener("resize",schedule);
      document.addEventListener("loadedmetadata",schedule,true); document.addEventListener("encrypted",onEncrypted,true);
      document.addEventListener("fullscreenchange",schedule);
      if(onYouTube) {
        for(const name of shortEvents)document.addEventListener(name,shortChanged,true);
        window.addEventListener("popstate",schedule);
      }
      if(typeof PerformanceObserver!=="undefined") {performanceObserver=new PerformanceObserver(schedule);performanceObserver.observe({type:"resource",buffered:true});}
      render();
    } catch { if(current===refreshId)cleanup(); }
  }
  api.storage.onChanged.addListener((changes,area)=>{if(area==="local" && (changes.videoButtonDisabledSites || changes.videoButtonPermissions))void refresh();});
  window.addEventListener("xd-language-changed",()=>{
    // Recreate only this extension's controls. Leave the page and playback alone.
    for(const button of buttons.values()) button.remove();
    buttons.clear(); buttonWidth=0; schedule();
  });
  window.addEventListener("pagehide",()=>{stopped=true;cleanup();});
  window.addEventListener("pageshow",()=>{stopped=false;void refresh();});
  // Keep confirmDownload for older relays already loaded in this tab.
  globalThis.__idmVideoButton={refresh,confirmDownload,confirmPostDownload:(post,url,signal)=>
    typeof post==="string" && confirmDownload(url,signal,post)};
  void refresh();
})();
