use super::*;
use http_body_util::{BodyExt, Full, Limited};
use hyper::{
    Method, Request, Response, StatusCode,
    body::{Bytes, Incoming},
    header,
    service::service_fn,
};
use hyper_util::rt::{TokioIo, TokioTimer};
use std::convert::Infallible;
use tokio::{sync::Semaphore, task::JoinSet};

type Res = Response<Full<Bytes>>;
const MAX_BODY: usize = native::MAX_FRAME + 128;
fn response(status: StatusCode, body: impl Into<Bytes>) -> Res {
    Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, "application/octet-stream")
        .header(header::CACHE_CONTROL, "no-store")
        .header("x-content-type-options", "nosniff")
        .body(Full::new(body.into()))
        .expect("constant HTTP headers")
}
fn field<'a>(headers: &'a hyper::HeaderMap, key: &str) -> Option<&'a str> {
    let mut values = headers.get_all(key).iter();
    let value = values.next()?.to_str().ok()?;
    values.next().is_none().then_some(value)
}
async fn handle(req: Request<Incoming>, port: u16, store: Store, state: Shared) -> Result<Res> {
    let (parts, body) = req.into_parts();
    let h = &parts.headers;
    ensure!(
        parts.uri.scheme().is_none()
            && parts.uri.authority().is_none()
            && parts.uri.query().is_none()
            && field(h, "host") == Some(format!("127.0.0.1:{port}").as_str()),
        "Invalid browser host"
    );
    let path = parts.uri.path();
    ensure!(
        matches!(path, "/de/v1/challenge" | "/de/v1/message"),
        "Invalid browser path"
    );
    // Extensions with host permission can also make privileged requests without Origin.
    // A website cannot set our custom headers without a successful CORS preflight.
    if parts.method == Method::OPTIONS {
        let origin = field(h, "origin")
            .filter(|s| valid_origin(s))
            .context("Extension origin required")?;
        ensure!(
            field(h, "access-control-request-method") == Some("POST"),
            "Unsupported preflight"
        );
        let mut r = response(StatusCode::NO_CONTENT, Bytes::new());
        let rh = r.headers_mut();
        rh.insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, origin.parse()?);
        rh.insert(header::ACCESS_CONTROL_ALLOW_METHODS, "POST".parse()?);
        rh.insert(
            header::ACCESS_CONTROL_ALLOW_HEADERS,
            "content-type, x-de-extension, x-de-client, x-de-ticket".parse()?,
        );
        rh.insert("access-control-allow-private-network", "true".parse()?);
        return Ok(r);
    }
    ensure!(parts.method == Method::POST, "POST required");
    let origin = field(h, "x-de-extension")
        .filter(|s| valid_origin(s))
        .context("Extension identity required")?
        .to_owned();
    ensure!(
        !h.contains_key(header::ORIGIN) || field(h, "origin") == Some(origin.as_str()),
        "Extension origin mismatch"
    );
    let client = Uuid::parse_str(field(h, "x-de-client").context("Missing client")?)?;
    let mut r = if path == "/de/v1/challenge" {
        ensure!(
            body.size_hint().upper() == Some(0),
            "Challenge body not permitted"
        );
        let ticket = state
            .lock()
            .map_err(|_| anyhow::anyhow!("Unavailable"))?
            .challenge(client, &origin)?;
        response(StatusCode::OK, ticket.to_string())
    } else {
        ensure!(
            field(h, "content-type") == Some("application/octet-stream"),
            "Invalid browser content type"
        );
        let ticket = Uuid::parse_str(field(h, "x-de-ticket").context("Missing ticket")?)?;
        let key = Zeroizing::new(
            state
                .lock()
                .map_err(|_| anyhow::anyhow!("Unavailable"))?
                .consume(client, &origin, ticket)?,
        );
        let bytes = Limited::new(body, MAX_BODY)
            .collect()
            .await
            .map_err(|_| anyhow::anyhow!("Invalid browser body"))?
            .to_bytes();
        let plain = unseal(&key, ticket, &bytes)?;
        let op = serde_json::from_slice(&plain)?;
        // Return an authenticated failure, without exposing URLs, cookies, codes or filesystem paths.
        let envelope = match dispatch(store, state, client, origin.clone(), op).await {
            Ok(value) => json!({"ok":true,"value":value}),
            Err(_) => json!({"ok":false}),
        };
        response(StatusCode::OK, seal(&key, ticket, &envelope)?)
    };
    if h.contains_key(header::ORIGIN) {
        r.headers_mut()
            .insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, origin.parse()?);
    }
    Ok(r)
}
use hyper::body::Body;
pub(super) fn start(
    listener: TcpListener,
    store: Store,
    state: Shared,
    cancel: CancellationToken,
) -> Result<std::thread::JoinHandle<()>> {
    let port = listener.local_addr()?.port();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let listener = {
        let _entered = runtime.enter();
        tokio::net::TcpListener::from_std(listener)?
    };
    let thread = std::thread::Builder::new().name("store-browser".into()).spawn(move || runtime.block_on(async move {
        let slots=Arc::new(Semaphore::new(32)); let mut clients=JoinSet::new();
        let mut prune=tokio::time::interval(Duration::from_secs(10));
        loop {
            tokio::select! {
                _=cancel.cancelled()=>break,
                _=prune.tick()=>{if let Ok(mut s)=state.lock(){s.prune()}},
                _=clients.join_next(), if !clients.is_empty()=>{},
                result=listener.accept()=>{
                    let Ok((stream,peer))=result else {break};
                    if peer.ip()!=Ipv4Addr::LOCALHOST {continue}
                    let Ok(slot)=slots.clone().try_acquire_owned() else {continue};
                    let (store,state)=(store.clone(),state.clone());
                    clients.spawn(async move {
                        let _slot=slot;
                        let svc=service_fn(move |r| {let (store,state)=(store.clone(),state.clone());
                            async move{Ok::<_,Infallible>(handle(r,port,store,state).await.unwrap_or_else(|_| response(StatusCode::FORBIDDEN,Bytes::new())))}
                        });
                        let mut b=hyper::server::conn::http1::Builder::new();
                        b.timer(TokioTimer::new()).header_read_timeout(Duration::from_secs(5)).max_headers(32).max_buf_size(16384).keep_alive(false);
                        let _=tokio::time::timeout(Duration::from_secs(20),b.serve_connection(TokioIo::new(stream),svc)).await;
                    });
                }
            }
        }
        clients.abort_all();
    }))?;
    Ok(thread)
}
