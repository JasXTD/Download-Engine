/* Default-on video buttons within granted website access, with per-site opt-outs.
   Bind a click to the current top document before opening desktop review. */
(function(root) {
  "use strict";
  const __xdL = globalThis.IDMI18n || {t: text => text, f: (text, ...values) => text.replace(/\{(\d+)\}/g, (_, n) => String(values[n]))};
  const ID = "idm-ex-video-button";
  const FILES = ["i18n-catalog.js","i18n.js","core.js","video-button.js"];
  function site(url) {
    const parsed = new URL(IDMCore.normalizeUrl(url));
    return `${parsed.protocol}//${parsed.hostname}/*`;
  }
  // Chrome copies this read-only function into the page world. The item passed
  // to the rendered card changes on feed scroll; the initial HTML does not.
  // Return only that card's public download and playback fields. No page
  // messaging or hooks.
  function readRenderedCard(id, playing = false) {
    if (location.origin !== "https://www.tiktok.com" || !/^\d{1,25}$/.test(id)) return null;
    const players = document.querySelectorAll('[id^="xgwrapper-"][id$="-'+id+'"] video');
    if (players.length !== 1) return null;
    const video = players[0], card = video.closest('article[data-e2e="recommend-list-item-container"]');
    const rect = video.getBoundingClientRect();
    if (!video.isConnected || video.mediaKeys || video.controlsList?.contains("nodownload") ||
        rect.width < 180 || rect.height < 100 || rect.bottom <= 0 || rect.top >= innerHeight ||
        rect.right <= 0 || rect.left >= innerWidth) return null;
    // Explore's dialog can retain the first post after scrolling. The player
    // and its Close control share a component that receives the current item.
    const browse = playing && video.closest('[data-e2e="browse-video"]');
    let owner;
    if (browse) {
      const dialog=browse.closest('[role="dialog"][aria-modal="true"]');
      const close=dialog?.querySelector('[data-e2e="browse-close"]');
      if (!close) return null;
      owner=browse;
      while (owner!==dialog && !owner.contains(close)) owner=owner.parentElement;
    } else {
      owner=playing ? video.closest('section[data-e2e="feed-video"]')?.parentElement : card;
      if (!owner || !card?.contains(owner)) return null;
    }
    const prop = Object.keys(owner).find(name => name.startsWith("__reactProps$"));
    if (!prop) return null;
    const childrenOf = props => Array.isArray(props?.children) ? props.children.slice(0,16) : [props?.children];
    const children = childrenOf(Object.getOwnPropertyDescriptor(owner, prop)?.value);
    // On the scrolling feed one presentational child wraps the player's item.
    // Check that single level as well, still within the selected player's owner.
    const nodes = playing ? children.flatMap(node => [node,...childrenOf(node?.props)]) : children;
    const src=video.currentSrc;
    const settings=[];
    let found=null, conflicting=false, matchesPlayback=typeof src==="string" && !!src;
    for (const node of nodes) {
      const item = node?.props?.item;
      if (item?.id !== id) continue;
      if (item.privateItem || item.secret || item.imagePost || item.video?.isDRM || item.video?.isDrm ||
          item.videoControl?.preventDownload || [false, 0].includes(item.videoControl?.allowDownload)) return {id, restricted:true};
      const author = typeof item.author === "string" ? item.author : item.author?.uniqueId;
      const url = typeof item.video?.downloadAddr === "string" ? item.video.downloadAddr : "";
      if (typeof author !== "string" || !/^[\w.]{1,64}$/.test(author) || url.length > 4096) continue;
      // This post's own playback addresses, as a freshly opened post publishes
      // them. A post page uses them to match its playing file when TikTok's
      // Download command cannot be confirmed. Other posts' addresses stay here.
      const playback=[item.video?.playAddr];
      const rates=item.video?.bitrateInfo;
      if (Array.isArray(rates)) for (const rate of rates.slice(0,16)) {
        const urls=rate?.PlayAddr?.UrlList;
        if (Array.isArray(urls)) playback.push(...urls.slice(0,4));
      }
      const sources=[...new Set(playback.filter(value=>typeof value==="string" && value && value.length<=4096))];
      if (!url && !sources.length) continue;
      if (url) {
        // Send primitive settings and the match result. The isolated reader
        // applies the same rule used for a freshly opened post.
        const setting=item.videoControl?.allowDownload;
        settings.push(typeof setting==="boolean" || setting===0 || setting===1 ? setting : null);
        if (matchesPlayback && !src.startsWith("blob:"+location.origin+"/") && src!==url && !playback.includes(src)) matchesPlayback=false;
      }
      if (found && (found.author!==author || found.url!==url)) conflicting=true;
      else found={id,author,url,sources,primary:sources.includes(playback[0]) ? playback[0] : null};
    }
    if (conflicting) return {id,conflicting:true};
    return found ? {...found,settings,matchesPlayback} : null;
  }
  class Manager {
    constructor({api, pageLinks, trace = () => {}}) { this.api=api; this.pageLinks=pageLinks; this.trace=trace; this.tail=Promise.resolve(); this.last=new Map(); }
    async disabledSites() { const {videoButtonDisabledSites} = await this.api.storage.local.get("videoButtonDisabledSites"); return Array.isArray(videoButtonDisabledSites) ? [...new Set(videoButtonDisabledSites.filter(v=>{try{return typeof v==="string" && v===site(v);}catch{return false;}}))] : []; }
    async active(url) {
      const pattern=site(url);
      return !(await this.disabledSites()).includes(pattern) && await this.api.permissions.contains({origins:[pattern]});
    }
    async cardItem(sender, id, playing = false) {
      if (sender.frameId !== 0 || !Number.isInteger(sender.tab?.id) || sender.tab.incognito || !sender.documentId ||
          (sender.documentLifecycle && sender.documentLifecycle !== "active") || typeof id !== "string" ||
          !/^\d{1,25}$/.test(id) || new URL(sender.url).origin !== "https://www.tiktok.com") return null;
      const tab = await this.api.tabs.get(sender.tab.id), page = new URL(tab.url);
      if (tab.incognito || page.origin !== "https://www.tiktok.com" ||
          !(IDMCore.tiktokFeed(page) || IDMCore.tiktokPost(page,true)?.id === id) || !await this.active(page.href)) return null;
      const [read] = await this.api.scripting.executeScript({target:{tabId:tab.id,documentIds:[sender.documentId]},
        world:"MAIN", func:readRenderedCard, args:[id, playing]});
      const item = read?.result;
      if (read?.frameId !== 0 || read.documentId !== sender.documentId || item?.id !== id) return null;
      const traceCard=reason=>this.trace("tiktok_card",{site:page.hostname,tab:tab.id,reason});
      if (item.restricted === true) { traceCard("restricted"); return {id, restricted:true}; }
      if (item.conflicting === true) { traceCard("conflicting_player"); return {id,conflicting:true}; }
      const url = IDMCore.tiktokMediaUrl(item.url);
      // 1 play address and 16 qualities with 4 addresses each.
      const sources = Array.isArray(item.sources)
        ? [...new Set(item.sources.slice(0,65).map(IDMCore.tiktokMediaUrl).filter(Boolean))] : [];
      if ((item.url ? !url : !sources.length) || typeof item.author !== "string" || !/^[\w.]{1,64}$/.test(item.author)) return null;
      const allowed=!!url && IDMCore.tiktokDownloadAllowed(item.settings,item.matchesPlayback);
      const primary=IDMCore.tiktokMediaUrl(item.primary);
      traceCard(!url ? "download_address_missing" : allowed ? "setting_allows_download" : "needs_download_command");
      return {id, ...(url ? {url} : {}), post:"https://www.tiktok.com/@"+item.author+"/video/"+id,
        ...(allowed ? {allowDownload:true} : {}),
        ...(sources.length ? {sources, ...(sources.includes(primary) ? {primary} : {})} : {})};
    }
    async pageStatus(sender) {
      const enabled=sender.frameId===0 && Number.isInteger(sender.tab?.id) && !sender.tab.incognito && await this.active(sender.url);
      return {ok:true,enabled};
    }
    closed(tabId) {
      this.last.delete(tabId);
    }
    async current() {
      const tab=(await this.api.tabs.query({active:true,currentWindow:true}))[0];
      if (!tab || tab.incognito || !Number.isInteger(tab.id)) throw Error(__xdL.t("Open a regular web page to configure its video button."));
      return {tab,pattern:site(tab.url)};
    }
    async status() {
      const {pattern}=await this.current();
      return {ok:true,pattern,enabled:!(await this.disabledSites()).includes(pattern),permitted:await this.api.permissions.contains({origins:[pattern]})};
    }
    async syncNow(inject=false) {
        const disabled=await this.disabledSites();
        const {origins=[]}=await this.api.permissions.getAll();
        const matches=[...new Set(origins.flatMap(pattern=>pattern==='<all_urls>'?['https://*/*','http://*/*']:/^(https?|\*):\/\//.test(pattern)?[pattern]:[]))].filter(pattern=>!disabled.includes(pattern)).sort();
        // Notify already-injected pages when access changes, including revocation.
        // The background rechecks browser permissions before they render or hand off.
        await this.api.storage.local.set({videoButtonPermissions:matches});
        const registered=await this.api.scripting.getRegisteredContentScripts({ids:[ID]});
        if(registered.length) await this.api.scripting.unregisterContentScripts({ids:[ID]});
        if(matches.length) await this.api.scripting.registerContentScripts([{id:ID,matches,excludeMatches:disabled,js:FILES,runAt:"document_idle",allFrames:false,persistAcrossSessions:true}]);
        if(inject && matches.length) {
          // Register future pages and update already-open players without a reload.
          const tabs=[];
          for(const tab of await this.api.tabs.query({})) {
            if(tab.incognito || !Number.isInteger(tab.id) || !/^https?:\/\//.test(tab.url||""))continue;
            try { site(tab.url); } catch { continue; } // Skip unsupported/credential-bearing URLs.
            if(await this.active(tab.url)) tabs.push(tab);
          }
          const results=await Promise.allSettled(tabs.map(tab=>this.api.scripting.executeScript({target:{tabId:tab.id,frameIds:[0]},files:FILES})));
          // Tabs can close or become browser-restricted between query and injection.
          for(const result of results) if(result.status==="rejected") console.warn(__xdL.t("Video button could not update an open tab:"),result.reason);
        }
    }
    schedule(run) { this.tail=this.tail.catch(()=>{}).then(run); return this.tail; }
    sync(inject=false) { return this.schedule(()=>this.syncNow(inject)); }
    configure(enabled,pattern) { return this.schedule(()=>this.configureNow(enabled,pattern)); }
    async configureNow(enabled,pattern) {
      if(typeof enabled!=="boolean") throw Error(__xdL.t("Invalid video button setting."));
      const current=await this.current();
      if(current.pattern!==pattern) throw Error(__xdL.t("The page changed. Reopen the extension and try again."));
      if(enabled && !await this.api.permissions.contains({origins:[pattern]})) throw Error(__xdL.t("Allow this site's access to show its video button."));
      const disabled=await this.disabledSites();
      if(!enabled && !disabled.includes(pattern)) {
        if(disabled.length>=1000) throw Error(__xdL.t("The saved video-button site limit has been reached."));
        disabled.push(pattern);
      }
      await this.api.storage.local.set({videoButtonDisabledSites:enabled?disabled.filter(v=>v!==pattern):disabled});
      await this.syncNow();
      if(enabled) await this.api.scripting.executeScript({target:{tabId:current.tab.id,frameIds:[0]},files:FILES});
      return {ok:true,message:enabled?__xdL.t("Video buttons are on for this site. Click a button to review available videos."):__xdL.t("Video buttons are off for this site.")};
    }
    async open(sender, tiktokPost, beforeScan, tiktokPlayer, offeredFile) {
      if(sender.frameId!==0 || !Number.isInteger(sender.tab?.id) || sender.tab.incognito) throw Error(__xdL.t("Video buttons are available in regular top-level pages only."));
      this.trace("button_clicked", { site: IDMCore.diagnosticSite(sender.url), tab: sender.tab.id });
      if(!await this.active(sender.url)) throw Error(__xdL.t("Video buttons are disabled for this site or website access is missing."));
      const current=await this.api.tabs.get(sender.tab.id);
      // Chromium keeps the original sender URL after history.pushState (YouTube).
      // The collector verifies the active document ID before any native handoff.
      // Older browsers without document IDs retain the strict URL check.
      const documentId=typeof sender.documentId==="string" && sender.documentId ? sender.documentId : null;
      const tabUrl=new URL(current.url);
      if(current.incognito || tabUrl.origin!==new URL(sender.url).origin ||
         (sender.documentLifecycle && sender.documentLifecycle!=="active") ||
         (!documentId && IDMCore.normalizeUrl(current.url)!==IDMCore.normalizeUrl(sender.url))) throw Error(__xdL.t("The page changed. Click its video button again."));
      const feed=IDMCore.tiktokFeed(tabUrl);
      const reason=tiktokPlayer?.reason, unavailable=IDMCore.tiktokDownloadUnavailable(reason);
      const clicked=IDMCore.tiktokHost(tabUrl.hostname) && typeof tiktokPost==="string"
        ? IDMCore.tiktokPost(new URL(tiktokPost)) : null;
      if (!offeredFile && IDMCore.tiktokHost(tabUrl.hostname) && typeof tiktokPost==="string" &&
          (unavailable || (feed && reason))) {
        if (!clicked || (!feed && IDMCore.tiktokPost(tabUrl,true)?.id!==clicked.id))
          throw Error(__xdL.t("The page changed. Click its video button again."));
        this.trace("tiktok_match",{site:tabUrl.hostname,tab:current.id,matches:0,reason});
        if (!unavailable) return {ok:false,message:__xdL.t("No supported video found")};
        return {ok:false,downloadUnavailable:true,message:reason==="conflicting_player"
          ? __xdL.t("No supported video found") : __xdL.t("TikTok did not offer a download for this clip in this tab.")};
      }
      // A feed keeps one document URL across clips. Suppress a double click
      // on the same review without suppressing the next verified clip.
      const clipId=feed && documentId && clicked && clicked.url===tiktokPost && offeredFile?.verifiedPlayer===true ? clicked.id : null;
      const last=this.last.get(current.id), now=Date.now();
      const differentClip=clipId && last?.clipId && last.documentId===documentId && last.clipId!==clipId;
      if(last && (last.pending || (now-last.time<1500 && !differentClip)))
        throw Error(__xdL.t("A video review is already opening."));
      const review={time:now,documentId,clipId,pending:true};
      this.last.set(current.id,review);
      try {
        if (beforeScan) {
          const unavailable = await beforeScan();
          if (unavailable) return unavailable;
        }
        return await this.pageLinks.scan(current,"videos",documentId,tiktokPost,tiktokPlayer,offeredFile);
      } finally {
        review.pending=false;
      }
    }
  }
  root.IDMVideoButtons={Manager,site};
})(globalThis);
