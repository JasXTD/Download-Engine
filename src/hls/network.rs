use super::{MAX_PLAYLIST_BYTES, Range};
use crate::{
    engine,
    model::validate_url,
    network_scope::{NetworkScope, network_scope},
    retry,
    website_grabber::pinned_resolution,
};
use anyhow::{Context, Result, ensure};
use reqwest::{Client, Response, Url, header};
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
    time::Duration,
};
use tokio::sync::Mutex;
use tokio_util::sync::CancellationToken;

#[derive(Debug)]
pub(super) struct AccessDenied(pub u16);
impl std::fmt::Display for AccessDenied {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "The video server rejected the desktop request (HTTP {}). Reload the video page, start playback, and find videos again. A link that plays in the browser may still reject downloads outside it.",
            self.0
        )
    }
}
impl std::error::Error for AccessDenied {}

#[derive(Clone)]
pub(crate) struct Network {
    root: Url,
    clients: Arc<Mutex<HashMap<String, Client>>>,
    browser_origins: Arc<Mutex<HashSet<String>>>,
    route: crate::proxy::Route,
    site: Option<SiteHeaders>,
    /// The browser page the stream was found on, sent as an origin-only Referer.
    page: Option<String>,
    user_agent: Option<header::HeaderValue>,
    public_only: bool,
    browser_relay: Option<crate::browser_relay::Session>,
    browser_active: Arc<std::sync::atomic::AtomicBool>,
}

/// Headers a site's own video servers require (for example a Referer and the
/// visitor cookies of the page that listed the video). They are only sent to
/// that site's domain and its subdomains, never kept on disk.
#[derive(Clone)]
pub(crate) struct SiteHeaders {
    pub domain: &'static str,
    pub headers: header::HeaderMap,
}
impl SiteHeaders {
    pub(crate) fn applies(&self, url: &Url) -> bool {
        url.scheme() == "https"
            && url.host_str().is_some_and(|host| {
                host == self.domain
                    || host
                        .strip_suffix(self.domain)
                        .is_some_and(|prefix| prefix.ends_with('.'))
            })
    }
}
impl Network {
    #[cfg(test)]
    pub async fn new(source: &str) -> Result<Self> {
        Self::via(source, crate::proxy::Route::direct()).await
    }
    pub async fn via(source: &str, route: crate::proxy::Route) -> Result<Self> {
        Ok(Self {
            root: validate_url(source)?,
            clients: Arc::new(Mutex::new(HashMap::new())),
            browser_origins: Arc::new(Mutex::new(HashSet::new())),
            route,
            site: None,
            page: None,
            user_agent: None,
            public_only: false,
            browser_relay: None,
            browser_active: Arc::default(),
        })
    }
    pub(crate) fn with_site(mut self, site: SiteHeaders) -> Self {
        self.site = Some(site);
        self.browser_relay = None;
        self.browser_active = Arc::default();
        self
    }
    pub(crate) fn with_page(mut self, page: Option<&str>) -> Self {
        self.page = page.map(str::to_owned);
        self.clients = Arc::new(Mutex::new(HashMap::new()));
        self.browser_relay = None;
        self.browser_active = Arc::default();
        self.browser_origins = Arc::new(Mutex::new(HashSet::new()));
        self
    }
    pub(crate) fn with_user_agent(mut self, value: Option<&str>) -> Result<Self> {
        crate::model::validate_browser_user_agent(value)?;
        self.user_agent = value.map(header::HeaderValue::from_str).transpose()?;
        self.browser_origins = Arc::new(Mutex::new(HashSet::new()));
        Ok(self)
    }
    pub(crate) fn with_public_only(mut self, public_only: bool) -> Result<Self> {
        if public_only && self.page.is_some() {
            self.route.require_public_pinning()?;
        }
        self.public_only = public_only;
        if public_only {
            self.browser_relay = None;
            self.browser_active = Arc::default();
        }
        self.clients = Arc::new(Mutex::new(HashMap::new()));
        self.browser_origins = Arc::new(Mutex::new(HashSet::new()));
        Ok(self)
    }
    pub(crate) fn public_only(&self) -> bool {
        self.public_only
    }
    pub(crate) fn browser_relay(&self) -> Option<&crate::browser_relay::Session> {
        self.browser_relay.as_ref()
    }
    pub(crate) fn with_browser_relay(
        mut self,
        session: Option<&crate::browser_relay::Session>,
    ) -> Result<Self> {
        if let Some(session) = session {
            session.validate()?;
            ensure!(
                self.page.as_deref() == Some(session.page.as_str()),
                "Browser video page changed"
            );
            // Explicit Direct and Custom routes retain their exact routing
            // policy. Only the default System route may use the user's browser.
            if !self.public_only
                && self.route.settings.mode == crate::proxy::Mode::System
                && self.site.is_none()
            {
                self.browser_relay = Some(session.clone());
            }
        }
        Ok(self)
    }
    async fn client(&self, url: &Url) -> Result<Client> {
        let origin = url.origin().ascii_serialization();
        // Share checked/pinned clients across workers. The lock only covers
        // client creation, never response headers or bodies.
        let mut clients = self.clients.lock().await;
        if let Some(client) = clients.get(&origin) {
            return Ok(client.clone());
        }
        ensure!(clients.len() < 64, "Video stream uses too many servers");
        // A legacy browser preview can lack a page. Its system route must also
        // be checked per destination if a proxy might handle the connection.
        if self.public_only
            && (self.page.is_some() || self.route.settings.mode == crate::proxy::Mode::Direct)
        {
            let client = crate::network_scope::public_client(url, &self.route).await?;
            clients.insert(origin, client.clone());
            return Ok(client);
        }
        if self.public_only || (self.site.is_none() && self.page.is_some()) {
            let client = crate::network_scope::BrowserScope::new(self.page.as_deref())
                .client(url, &self.route)
                .await?;
            clients.insert(origin, client.clone());
            return Ok(client);
        }
        let same_origin = url.origin() == self.root.origin();
        // Only explicitly entered local origins may address local resources.
        // CDN origins must resolve entirely to public IPs, and are pinned before
        // sending a request. An explicitly configured proxy owns its DNS resolution.
        // Browser/server credentials are never inherited.
        let mut builder = self
            .route
            .configure(engine::client_builder())?
            .redirect(reqwest::redirect::Policy::none());
        let host = url
            .host_str()
            .context("Video stream URL has no host")?
            .trim_matches(['[', ']']);
        if let Ok(ip) = host.parse::<std::net::IpAddr>() {
            let scope = network_scope(ip)?;
            ensure!(
                same_origin || scope == NetworkScope::Public,
                "Video stream cannot request a different local or special-use server"
            );
        } else if let Some((host, addresses)) = pinned_resolution(url).await? {
            for address in &addresses {
                ensure!(
                    same_origin || network_scope(address.ip())? == NetworkScope::Public,
                    "Video stream cannot request a different local or special-use server"
                );
            }
            builder = builder.resolve_to_addrs(&host, &addresses);
        }
        let client = builder.build()?;
        clients.insert(origin, client.clone());
        Ok(client)
    }
    pub async fn get(
        &self,
        value: &str,
        range: Option<&Range>,
        cancel: &CancellationToken,
    ) -> Result<Response> {
        self.get_revalidating(value, range, None, cancel).await
    }

    pub(super) async fn get_revalidating(
        &self,
        value: &str,
        range: Option<&Range>,
        validator: Option<&super::PartValidator>,
        cancel: &CancellationToken,
    ) -> Result<Response> {
        let mut url = validate_url(value)?;
        for redirects in 0..=5 {
            ensure!(
                self.root.scheme() != "https" || url.scheme() == "https",
                "Video stream cannot downgrade HTTPS to HTTP"
            );
            let client = tokio::select! { _=cancel.cancelled()=>anyhow::bail!("Video stream preview or download cancelled"), result=self.client(&url)=>result? };
            let mut request = client
                .get(url.clone())
                .header(header::ACCEPT_ENCODING, "identity");
            let conditional =
                validator.filter(|v| v.resource == super::PartValidator::resource(&url));
            if let Some(v) = conditional {
                request = request.header(header::IF_NONE_MATCH, &v.etag);
            }
            if let Some(user_agent) = &self.user_agent {
                request = request.header(header::USER_AGENT, user_agent.clone());
            }
            let mut browser_origin = None;
            if let Some(referer) = self
                .page
                .as_deref()
                .and_then(|page| crate::model::page_referer(page, &url))
            {
                if self.user_agent.is_some() {
                    browser_origin = Some(header::HeaderValue::from_str(
                        referer.trim_end_matches('/'),
                    )?);
                }
                request = request.header(header::REFERER, referer);
            }
            if let Some(site) = self.site.as_ref().filter(|site| site.applies(&url)) {
                request = request.headers(site.headers.clone());
            }
            if let Some(range) = range {
                request = request.header(
                    header::RANGE,
                    format!("bytes={}-{}", range.start, range.start + range.length - 1),
                );
            }
            let response = if self
                .browser_active
                .load(std::sync::atomic::Ordering::Relaxed)
                && let Some(session) = &self.browser_relay
            {
                crate::browser_relay::get(session, &url, range, cancel).await?
            } else {
                let response = self
                    .send_browser_request(&client, request.build()?, browser_origin, cancel)
                    .await?;
                if conditional.is_some() && response.status() == reqwest::StatusCode::NOT_MODIFIED {
                    return Ok(response);
                }
                if response.status() == reqwest::StatusCode::FORBIDDEN
                    && let Some(session) = &self.browser_relay
                {
                    crate::diagnostics::record(
                        crate::diagnostics::Level::Info,
                        crate::diagnostics::Event::VideoBrowserFallback,
                        Default::default(),
                    );
                    let response = crate::browser_relay::get(session, &url, range, cancel).await?;
                    self.browser_active
                        .store(true, std::sync::atomic::Ordering::Relaxed);
                    response
                } else {
                    response
                }
            };
            if matches!(response.status().as_u16(), 301 | 302 | 303 | 307 | 308) {
                ensure!(redirects < 5, "Too many video stream redirects");
                let location = response
                    .headers()
                    .get(header::LOCATION)
                    .context("Video stream redirect has no destination")?
                    .to_str()?;
                let next = validate_url(url.join(location)?.as_str())?;
                ensure!(
                    url.scheme() != "https" || next.scheme() == "https",
                    "Video stream cannot downgrade HTTPS to HTTP"
                );
                url = next;
                continue;
            }
            if matches!(response.status().as_u16(), 401 | 403) {
                return Err(AccessDenied(response.status().as_u16()).into());
            }
            crate::auth::check_response(&response)?;
            retry::response(&response)?;
            engine::identity(&response)?;
            if let Some(range) = range {
                ensure!(
                    response.status() == reqwest::StatusCode::PARTIAL_CONTENT,
                    "Video stream server ignored the requested byte range"
                );
                let (start, end, _) = engine::range(&response)?;
                ensure!(
                    start == range.start
                        && end == range.start + range.length - 1
                        && response.content_length().is_none_or(|n| n == range.length),
                    "Video stream server returned the wrong byte range"
                );
            } else {
                ensure!(
                    response.status() == reqwest::StatusCode::OK,
                    "Unexpected video stream HTTP status"
                );
            }
            return Ok(response);
        }
        unreachable!("redirect limit checked before following")
    }
    async fn send_browser_request(
        &self,
        client: &Client,
        request: reqwest::Request,
        browser_origin: Option<header::HeaderValue>,
        cancel: &CancellationToken,
    ) -> Result<Response> {
        // Keep successful requests unchanged. Some media servers require Origin,
        // while an iframe player's origin can differ from the reviewed page.
        // Try the other header choice once on 403, never on 401 or other errors.
        // A site's explicit header contract takes precedence over this fallback.
        let browser_origin =
            browser_origin.filter(|_| !request.headers().contains_key(header::ORIGIN));
        let destination = request.url().origin().ascii_serialization();
        let mut use_origin =
            browser_origin.is_some() && self.browser_origins.lock().await.contains(&destination);
        for attempt in 0..=1 {
            ensure!(
                !cancel.is_cancelled(),
                "Video stream preview or download cancelled"
            );
            let mut next = request
                .try_clone()
                .context("Cannot retry video GET request")?;
            if use_origin && let Some(origin) = &browser_origin {
                next.headers_mut().insert(header::ORIGIN, origin.clone());
            }
            let response = tokio::select! {
                biased;
                _=cancel.cancelled()=>anyhow::bail!("Video stream preview or download cancelled"),
                result=self.route.execute(client, next, None)=>result?
            };
            if response.status() == reqwest::StatusCode::FORBIDDEN
                && attempt == 0
                && browser_origin.is_some()
            {
                use_origin = !use_origin;
                crate::diagnostics::record(
                    crate::diagnostics::Level::Info,
                    crate::diagnostics::Event::VideoHeadersRetried,
                    crate::diagnostics::Details {
                        attempt: Some(2),
                        ..Default::default()
                    },
                );
                continue;
            }
            if response.status().is_success() && browser_origin.is_some() {
                // Only remember successes, in memory, for the same destination
                // origin. The checked client cache bounds this set to 64 entries.
                let mut origins = self.browser_origins.lock().await;
                if use_origin {
                    origins.insert(destination);
                } else {
                    origins.remove(&destination);
                }
            }
            return Ok(response);
        }
        unreachable!("only the first forbidden response can retry")
    }
    pub async fn playlist(
        &mut self,
        url: &str,
        cancel: &CancellationToken,
    ) -> Result<(String, String)> {
        const TOO_LARGE: &str = "Video stream playlist exceeds 8 MiB";
        let read = async {
            let mut response = self.get(url, None, cancel).await?;
            ensure!(
                response
                    .content_length()
                    .is_none_or(|size| size <= MAX_PLAYLIST_BYTES as u64),
                TOO_LARGE
            );
            let final_url = response.url().to_string();
            let mut bytes = Vec::new();
            loop {
                let chunk = tokio::select! { _=cancel.cancelled()=>anyhow::bail!("Video stream preview cancelled"), result=engine::network_wait(response.chunk())=>result? };
                let Some(chunk) = chunk else {
                    break;
                };
                ensure!(chunk.len() <= MAX_PLAYLIST_BYTES - bytes.len(), TOO_LARGE);
                bytes.extend_from_slice(&chunk);
                // Only HLS gets the larger budget. Shared URLs may return DASH
                // or an error document regardless of their path or MIME type.
                ensure!(
                    bytes.len() <= crate::dash::MAX_MANIFEST_BYTES || bytes.starts_with(b"#EXTM3U"),
                    "Non-HLS video manifest exceeds 1 MiB"
                );
            }
            Ok((
                final_url,
                String::from_utf8(bytes).context("Video stream playlist is not UTF-8")?,
            ))
        };
        tokio::time::timeout(Duration::from_secs(30), read)
            .await
            .context("Video stream playlist timed out")?
    }
    pub(crate) async fn index(
        &mut self,
        url: &str,
        range: &Range,
        cancel: &CancellationToken,
    ) -> Result<(Vec<u8>, Response)> {
        ensure!(
            range.length > 0
                && range.length <= crate::dash::MAX_INDEX_BYTES
                && range
                    .start
                    .checked_add(range.length)
                    .is_some_and(|end| end <= i64::MAX as u64),
            "Invalid DASH index byte range"
        );
        let read = async {
            let mut response = self.get(url, Some(range), cancel).await?;
            let mut bytes = Vec::new();
            loop {
                let chunk = tokio::select! { _=cancel.cancelled()=>anyhow::bail!("DASH index preview cancelled"), result=engine::network_wait(response.chunk())=>result? };
                let Some(chunk) = chunk else { break };
                ensure!(
                    bytes.len() + chunk.len() <= range.length as usize,
                    "DASH index response exceeds its requested range"
                );
                bytes.extend_from_slice(&chunk);
            }
            ensure!(
                bytes.len() as u64 == range.length,
                "DASH index response is incomplete"
            );
            Ok((bytes, response))
        };
        tokio::time::timeout(Duration::from_secs(30), read)
            .await
            .context("DASH index request timed out")?
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    #[tokio::test]
    async fn browser_relay_never_overrides_explicit_routes_or_site_credentials() {
        let session = crate::browser_relay::Session {
            port: 1,
            token: uuid::Uuid::new_v4(),
            expires: jiff::Timestamp::now().as_second() + 60,
            page: "https://example.com/watch".into(),
            origins: vec!["https://cdn.example.com".into()],
        };
        for mode in [
            crate::proxy::Mode::Direct,
            crate::proxy::Mode::Custom,
            crate::proxy::Mode::System,
        ] {
            let route = crate::proxy::Route {
                settings: crate::proxy::Settings {
                    mode,
                    ..Default::default()
                },
                login: None,
            };
            let network = Network::via("https://cdn.example.com/index.m3u8", route)
                .await
                .unwrap()
                .with_page(Some(&session.page))
                .with_browser_relay(Some(&session))
                .unwrap();
            assert_eq!(
                network.browser_relay().is_some(),
                mode == crate::proxy::Mode::System
            );
            assert!(
                network
                    .clone()
                    .with_page(Some("https://example.com/other"))
                    .browser_relay()
                    .is_none()
            );
            assert!(
                network
                    .with_site(SiteHeaders {
                        domain: "cdn.example.com",
                        headers: header::HeaderMap::new()
                    })
                    .browser_relay()
                    .is_none()
            );
        }
        let strict = Network::new("https://cdn.example.com/index.m3u8")
            .await
            .unwrap()
            .with_page(Some(&session.page))
            .with_public_only(true)
            .unwrap()
            .with_browser_relay(Some(&session))
            .unwrap();
        assert!(strict.browser_relay().is_none());
        let debug = format!("{session:?}");
        assert!(!debug.contains(&session.token.to_string()) && !debug.contains(&session.page));
    }

    #[tokio::test]
    async fn origin_fallback_reuses_success_recovers_without_origin_and_cancels() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let requests = Arc::new(std::sync::Mutex::new(Vec::new()));
        let captured = requests.clone();
        let cancel = CancellationToken::new();
        let server_cancel = cancel.clone();
        let expected_origin = format!("\r\norigin: {base}\r\n");
        let server = tokio::spawn(async move {
            loop {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut bytes = Vec::new();
                while !bytes.ends_with(b"\r\n\r\n") {
                    bytes.push(socket.read_u8().await.unwrap());
                    assert!(bytes.len() < 8192);
                }
                let request = String::from_utf8(bytes).unwrap().to_ascii_lowercase();
                let origin = request.contains(&expected_origin);
                let path = request.split_whitespace().nth(1).unwrap();
                captured.lock().unwrap().push((path.to_owned(), origin));
                if path == "/cancel" && origin {
                    server_cancel.cancel();
                    std::future::pending::<()>().await;
                }
                let status = match path {
                    "/required" | "/cancel" if origin => 200,
                    "/plain" if !origin => 200,
                    _ => 403,
                };
                socket.write_all(format!("HTTP/1.1 {status} fixture\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").as_bytes()).await.unwrap();
            }
        });
        let network = Network::new(&base)
            .await
            .unwrap()
            .with_page(Some(&format!("{base}/private?secret=value")))
            .with_user_agent(Some("Offline test browser"))
            .unwrap();
        for path in ["/required", "/required", "/plain", "/plain"] {
            assert_eq!(
                network
                    .get(&format!("{base}{path}"), None, &cancel)
                    .await
                    .unwrap()
                    .status(),
                200
            );
        }
        assert_eq!(
            *requests.lock().unwrap(),
            [
                ("/required".into(), false),
                ("/required".into(), true),
                ("/required".into(), true),
                ("/plain".into(), true),
                ("/plain".into(), false),
                ("/plain".into(), false),
            ]
        );
        // Explicit site headers are never replaced or negotiated.
        let client = network.client(&Url::parse(&base).unwrap()).await.unwrap();
        let request = client
            .get(format!("{base}/explicit"))
            .header(header::ORIGIN, "http://site.example.test")
            .build()
            .unwrap();
        let response = network
            .send_browser_request(
                &client,
                request,
                Some(header::HeaderValue::from_static(
                    "http://browser.example.test",
                )),
                &cancel,
            )
            .await
            .unwrap();
        assert_eq!(response.status(), 403);
        assert_eq!(requests.lock().unwrap().len(), 7);
        let error = tokio::time::timeout(
            Duration::from_secs(3),
            network.get(&format!("{base}/cancel"), None, &cancel),
        )
        .await
        .unwrap()
        .unwrap_err();
        assert!(error.to_string().contains("cancelled"));
        assert_eq!(
            &requests.lock().unwrap()[7..],
            [("/cancel".into(), false), ("/cancel".into(), true)]
        );
        server.abort();
        let _ = server.await;
    }

    #[tokio::test]
    async fn reader_security_redirects_and_parts_reject_local_destinations() {
        let target = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        target.set_nonblocking(true).unwrap();
        let private = format!("http://{}/private", target.local_addr().unwrap());
        let source = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = source.local_addr().unwrap();
        let url = format!(
            "http://reader-fixture.invalid:{}/master.m3u8",
            address.port()
        );
        let network = Network::new(&url)
            .await
            .unwrap()
            .with_public_only(true)
            .unwrap();
        // Model an already checked public source using a loopback transport.
        // Only this source origin is replaced; redirect/part checks stay real.
        let client = engine::client_builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .resolve("reader-fixture.invalid", address)
            .build()
            .unwrap();
        network.clients.lock().await.insert(
            Url::parse(&url).unwrap().origin().ascii_serialization(),
            client,
        );
        let destination = private.clone();
        let server = tokio::spawn(async move {
            let (mut socket, _) = source.accept().await.unwrap();
            let mut bytes = Vec::new();
            while !bytes.ends_with(b"\r\n\r\n") {
                bytes.push(socket.read_u8().await.unwrap());
            }
            socket.write_all(format!("HTTP/1.1 302 Found\r\nLocation: {destination}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").as_bytes()).await.unwrap();
        });
        let cancel = CancellationToken::new();
        let error = network.get(&url, None, &cancel).await.unwrap_err();
        assert!(error.to_string().contains("public internet"), "{error:#}");
        server.await.unwrap();
        let error = network
            .get(
                &private,
                Some(&Range {
                    start: 0,
                    length: 10,
                }),
                &cancel,
            )
            .await
            .unwrap_err();
        assert!(error.to_string().contains("public internet"), "{error:#}");
        assert_eq!(
            target.accept().unwrap_err().kind(),
            std::io::ErrorKind::WouldBlock
        );
    }
}
