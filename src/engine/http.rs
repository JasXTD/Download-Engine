//! One HTTP transfer pipeline for direct links and resolved hosting links.
use super::*;
use crate::{network_scope::BrowserScope, proxy::Route};
use hyper::body::Bytes;
mod fallback;

/// Only a transfer bound to a verified plan can send If-Range.
#[derive(Clone, Copy)]
pub(crate) enum FileRequest<'a> {
    Full,
    Probe,
    Range { start: u64, end: u64, etag: &'a str },
}

impl FileRequest<'_> {
    pub(crate) fn apply(self, request: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        match self {
            Self::Full => request,
            Self::Probe => request.header(header::RANGE, "bytes=0-0"),
            Self::Range { start, end, etag } => request
                .header(header::RANGE, format!("bytes={start}-{end}"))
                .header(header::IF_RANGE, etag),
        }
    }
}

/// Cancellation must never look like a clean EOF, even at the expected length.
pub(crate) enum BodyRead {
    Chunk(Bytes),
    Eof,
    Cancelled,
}

impl BodyRead {
    pub(crate) async fn next(
        response: &mut Response,
        limiter: &Limiter,
        cancel: &CancellationToken,
        received: u64,
        expected: Option<u64>,
    ) -> Result<Self> {
        loop {
            // Allow the final EOF read at the quota boundary. With an unknown
            // length, record_response_payload checks the quota after the read.
            if expected.is_some_and(|size| received != size) {
                limiter.check_quota().await?;
            }
            let chunk = tokio::select! {
                _ = cancel.cancelled() => return Ok(Self::Cancelled),
                result = network_wait(response.chunk()) => result?,
            };
            let Some(chunk) = chunk else {
                return Ok(Self::Eof);
            };
            if !chunk.is_empty() {
                limiter
                    .record_response_payload(chunk.len(), expected)
                    .await?;
                return Ok(Self::Chunk(chunk));
            }
        }
    }
}

/// Range requests always have an exact length. A media response may only
/// have an upper bound until the server finishes sending it.
pub(crate) enum PartLength {
    Range(u64),
    Hls(Option<u64>),
}

pub(crate) struct PartReader {
    length: PartLength,
    chunk: Bytes,
    offset: usize,
    // A whole chunk is charged before the limiter grants individual writes.
    pub(crate) received: u64,
    eof: bool,
}

impl PartReader {
    pub(crate) fn new(length: PartLength) -> Self {
        Self {
            length,
            chunk: Bytes::new(),
            offset: 0,
            received: 0,
            eof: false,
        }
    }

    /// Return one bandwidth grant from a validated chunk. Only a clean EOF
    /// marks the part complete. The worker flushes its file on every exit.
    pub(crate) async fn next(
        &mut self,
        response: &mut Response,
        id: &str,
        limiter: &Limiter,
        cancel: &CancellationToken,
    ) -> Result<Option<&[u8]>> {
        if self.offset == self.chunk.len() {
            // Release the previous buffer before waiting on the network.
            self.chunk = Bytes::new();
            self.offset = 0;
            let expected = match self.length {
                PartLength::Range(size) => Some(size),
                PartLength::Hls(size) => size,
            };
            let chunk =
                match BodyRead::next(response, limiter, cancel, self.received, expected).await? {
                    BodyRead::Chunk(chunk) => chunk,
                    BodyRead::Cancelled => return Ok(None),
                    BodyRead::Eof => {
                        self.eof = true;
                        return Ok(None);
                    }
                };
            self.received += chunk.len() as u64;
            match self.length {
                PartLength::Range(size) => ensure!(
                    self.received <= size,
                    "Server sent too many bytes for a segment"
                ),
                PartLength::Hls(size) => ensure!(
                    self.received <= size.unwrap_or(crate::hls::MAX_PART_BYTES),
                    "HLS segment is larger than declared or exceeds 256 MiB"
                ),
            }
            self.chunk = chunk;
        }
        let start = self.offset;
        let Some(n) = limiter.acquire(id, self.chunk.len() - start, cancel).await else {
            return Ok(None);
        };
        self.offset += n;
        Ok(Some(&self.chunk[start..self.offset]))
    }

    /// The smallest size this part can have once the quota has refused more of it. Without
    /// a declared length that only happens after another byte arrived, and `received`
    /// does not count the refused chunk.
    pub(crate) fn least_size(&self) -> u64 {
        match self.length {
            PartLength::Range(size) | PartLength::Hls(Some(size)) => size,
            PartLength::Hls(None) => self.received + 1,
        }
    }

    /// Cancellation can leave unwritten bytes even when the network count is exact.
    pub(crate) fn finish(&self) -> Result<bool> {
        if !self.eof {
            return Ok(false);
        }
        match self.length {
            PartLength::Range(size) if self.received != size => Err(retry::incomplete(
                "A segment ended before all bytes arrived.",
            )),
            PartLength::Hls(Some(size)) if self.received != size => Err(retry::incomplete(
                "HLS segment ended before all bytes arrived.",
            )),
            PartLength::Hls(_) if self.received == 0 => bail!("HLS segment is empty"),
            _ => Ok(true),
        }
    }
}

/// MEGA and WeTransfer check each destination themselves. Never automatically
/// follow redirects or attach the user's download credentials to their requests.
#[derive(Clone)]
pub(crate) struct FileHostClient {
    route: Route,
    client: Client,
    public_only: bool,
    browser_scope: Option<BrowserScope>,
    // Per-instance transport substitution for the loopback provider tests.
    #[cfg(test)]
    pub(crate) fixture: Option<reqwest::Url>,
}

impl FileHostClient {
    pub(super) fn for_job(store: &Store, job: &Job) -> Result<Self> {
        let mut network = Self::via(Route::load(store)?, job.public_only)?;
        network.browser_scope = job.browser_scope();
        Ok(network)
    }

    pub(crate) fn via(route: Route, public_only: bool) -> Result<Self> {
        Ok(Self {
            client: route.download_client()?,
            route,
            public_only,
            browser_scope: None,
            #[cfg(test)]
            fixture: None,
        })
    }

    pub(crate) async fn client(&self, url: &reqwest::Url) -> Result<Client> {
        if self.public_only {
            crate::network_scope::public_client(url, &self.route).await
        } else if let Some(scope) = &self.browser_scope {
            scope.client(url, &self.route).await
        } else {
            Ok(self.client.clone())
        }
    }

    pub(crate) async fn send(&self, request: reqwest::RequestBuilder) -> Result<Response> {
        // Execute with the same destination-scoped client that built the request.
        let (client, request) = request
            .header(header::ACCEPT_ENCODING, "identity")
            .build_split();
        let request = request.map_err(retry::network)?;
        #[cfg(test)]
        let request = {
            let mut request = request;
            if let Some(base) = &self.fixture {
                let mut wire = base.clone();
                wire.set_path(request.url().path());
                wire.set_query(request.url().query());
                *request.url_mut() = wire;
            }
            request
        };
        self.route.execute(&client, request, None).await
    }
}

pub(crate) enum Source {
    Direct(DownloadClient),
    PlayingFile {
        session: crate::browser_relay::Session,
        url: reqwest::Url,
        /// Site-offered files learn their size from the approved full response.
        size: Option<u64>,
        cancel: CancellationToken,
    },
    Provider {
        client: DownloadClient,
        url: String,
        identity: String,
    },
    Discovered {
        client: DownloadClient,
        url: String,
        name: String,
        automatic: bool,
    },
    WeTransfer(crate::wetransfer::Source),
}
impl Source {
    fn initial_url<'a>(&'a self, original: &'a str) -> &'a str {
        match self {
            Self::Discovered { url, .. } | Self::Provider { url, .. } => url,
            _ => original,
        }
    }
    async fn get(&self, url: &str, kind: FileRequest<'_>) -> Result<Response> {
        let request = match self {
            Self::PlayingFile {
                session,
                url: matched,
                size,
                cancel,
            } => {
                ensure!(url == matched.as_str(), "The reviewed playing file changed");
                // Always read the complete file. The normal single-file path
                // rechecks an interrupted prefix before reusing any local bytes.
                return crate::browser_relay::playing_file(session, matched, *size, cancel).await;
            }
            Self::WeTransfer(source) => return source.get(kind).await,
            // A provider's persisted identity is not its temporary download URL.
            Self::Provider { client, url, .. } => client.get(url)?.same_origin(),
            Self::Discovered {
                client,
                automatic: true,
                ..
            } => client.get(url)?.same_origin(),
            Self::Direct(client) | Self::Discovered { client, .. } => client.get(url)?,
        };
        request.file_request(kind).send().await
    }
    fn identity<'a>(&'a self, response: &'a Response) -> &'a str {
        match self {
            Self::PlayingFile { .. } | Self::Direct(_) | Self::Discovered { .. } => {
                response.url().as_str()
            }
            Self::WeTransfer(source) => &source.identity,
            Self::Provider { identity, .. } => identity,
        }
    }
    fn remote(&self, response: &Response) -> RemoteFile {
        let mut remote = RemoteFile::from_response(response);
        remote.final_url = self.identity(response).to_owned();
        remote
    }
    fn resolve_name(&self, job: &mut Job, headers: &header::HeaderMap) {
        let name = match self {
            Self::WeTransfer(source) => Some(&source.name),
            Self::Discovered { name, .. } => Some(name),
            Self::PlayingFile { .. } | Self::Direct(_) | Self::Provider { .. } => None,
        };
        if let Some(name) = name
            && job.server_name_pending
            && job.plan.is_none()
            && job.downloaded == 0
            && job.saved_path.is_none()
        {
            job.name = name.clone();
        }
        crate::server_filename::resolve(job, headers);
    }
    pub(super) async fn range(
        &self,
        final_url: &str,
        etag: &str,
        size: u64,
        start: u64,
        end: u64,
    ) -> Result<Response> {
        let response = self
            .get(final_url, FileRequest::Range { start, end, etag })
            .await?;
        check_file_response(&response)?;
        ensure!(
            !fallback::selected_html(self, &response),
            "The discovered file link returned a webpage during download. Restart to check the hosting page again."
        );
        ensure!(
            response.status() == reqwest::StatusCode::PARTIAL_CONTENT,
            "Server changed the file or ignored a range. Restart to download it safely."
        );
        identity(&response)?;
        ensure!(
            range(&response)? == (start, end, size),
            "Server returned an unexpected byte range"
        );
        ensure!(
            strong_etag(&response).as_deref() == Some(etag),
            "The remote file changed during download. Restart to get the new version."
        );
        ensure!(
            self.identity(&response) == final_url,
            "The range request redirected to a different file"
        );
        Ok(response)
    }
}

fn check_expected_file(job: &Job, response: &Response) -> Result<()> {
    synchronization::check_response(job, response)?;
    if let Some(expected) = &job.expected_file {
        expected.check(response)?;
    }
    Ok(())
}

// A direct download probes its original URL on every attempt. Keep the
// separate identity rules for providers, discovered links and update checks.
fn redirect_client<'a>(source: &'a Source, job: &Job) -> Option<&'a DownloadClient> {
    match source {
        Source::Direct(client) if job.link_fallback.is_none() && job.synchronization.is_none() => {
            Some(client)
        }
        _ => None,
    }
}

pub(crate) async fn transfer(
    source: Source,
    store: &Store,
    job: &mut Job,
    root: &Path,
    cancel: &CancellationToken,
    limiter: &Limiter,
) -> Result<Option<FinishedFile>> {
    let connections = store.connection_settings()?;
    let Some((source, mut probe)) = fallback::prepare(source, store, job, cancel).await? else {
        return Ok(None);
    };
    check_expected_file(job, &probe)?;
    if probe.status() == reqwest::StatusCode::PARTIAL_CONTENT {
        identity(&probe)?;
        if let (Some(size), Some(etag)) = (probe_size(&probe)?, strong_etag(&probe)) {
            if let Some(expected) = job.provider.as_ref().and_then(|p| p.plan.as_ref()) {
                ensure!(
                    size == expected.size,
                    "Provider source size differs from its trusted plan"
                );
            }
            let final_url = source.identity(&probe).to_owned();
            let connection_limit = if job.single_connection {
                1
            } else {
                connections.limit(&job.url, probe.url().as_str())?
            };
            let remote = source.remote(&probe);
            if let Some(plan) = &job.plan {
                const CHANGED: &str =
                    "The remote file changed. Use Restart to download the new version.";
                ensure!(plan.size == size && plan.etag == etag, CHANGED);
                if plan.final_url != final_url {
                    let client = redirect_client(&source, job).context(CHANGED)?;
                    let mut renewed = plan.clone();
                    renewed.final_url = final_url;
                    store.activity.set(&job.id, Phase::CheckingSaved);
                    let prefixes = tokio::select! {
                        biased;
                        _ = cancel.cancelled() => return Ok(None),
                        result = crate::link_recovery::verify_redirect(
                            client, &mut probe, &job.id, root, &renewed, cancel, limiter
                        ) => result?,
                    };
                    job.plan = Some(renewed);
                    job.range_prefixes = prefixes;
                }
                job.remote = Some(remote);
            } else {
                job.remote = Some(remote);
                source.resolve_name(job, probe.headers());
                let count = if size >= MIN_SEGMENT * 4 {
                    (connection_limit as u64).min(size / MIN_SEGMENT) as usize
                } else {
                    1
                };
                job.plan = Some(Plan::new(size, etag, final_url, count)?);
                job.total = Some(size);
                store.save(job)?;
            }
            drop(probe);
            if !segmented::run(
                segmented::Source::Http(source),
                store,
                job,
                cancel,
                root,
                limiter,
                connection_limit,
            )
            .await?
            {
                return Ok(None);
            }
            return finalize(store, job, root, cancel).await;
        }
    } else if !probe.status().is_success()
        && probe.status() != reqwest::StatusCode::RANGE_NOT_SATISFIABLE
    {
        bail!("Server returned HTTP {}", probe.status().as_u16());
    }
    ensure!(
        job.plan.is_none(),
        "The server no longer supports safe resume. Use Restart to start over."
    );
    // Without a strong validator we never append unverified bytes from another request.
    let response = if probe.status() == reqwest::StatusCode::OK {
        identity(&probe)?;
        probe
    } else {
        drop(probe);
        let response = tokio::select! {
            _=cancel.cancelled()=>return Ok(None),
            result=fallback::request(&source, job, FileRequest::Full)=>result?
        };
        identity(&response)?;
        check_expected_file(job, &response)?;
        response
    };
    source.resolve_name(job, response.headers());
    if let Some(expected) = job.provider.as_ref().and_then(|p| p.plan.as_ref()) {
        ensure!(
            response
                .content_length()
                .is_none_or(|size| size == expected.size),
            "Provider source size differs from its trusted plan"
        );
    }
    let remote = source.remote(&response);
    if let Some(previous) = &job.remote {
        // single() replays the entire saved prefix before adopting the new
        // address or writing more data. Require a known size and strong tag.
        let renewed = redirect_client(&source, job).is_some()
            && previous.etag.is_some()
            && job
                .total
                .is_some_and(|size| Some(size) == response.content_length());
        ensure!(
            (previous.final_url == remote.final_url || renewed)
                && previous
                    .etag
                    .as_ref()
                    .is_none_or(|tag| Some(tag) == remote.etag.as_ref()),
            "The remote file changed. Your partial download was kept. Use Restart to download the new version."
        );
    }
    if !single(response, remote, store, job, root, cancel, limiter).await? {
        return Ok(None);
    }
    finalize(store, job, root, cancel).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::proxy::{LoginChange, Mode, Settings};

    #[tokio::test(start_paused = true)]
    async fn cancelled_part_with_a_pending_write_is_not_complete() -> Result<()> {
        let limiter = Limiter::new(&crate::bandwidth::Limits {
            global: Some(1024),
            ..Default::default()
        })?;
        for length in [PartLength::Range(4096), PartLength::Hls(Some(4096))] {
            let mut response =
                Response::from(hyper::Response::new(reqwest::Body::from(vec![1; 4096])));
            let cancel = CancellationToken::new();
            let mut reader = PartReader::new(length);
            let first = reader
                .next(&mut response, "part", &limiter, &cancel)
                .await?
                .unwrap();
            assert!((1..4096).contains(&first.len()));
            assert_eq!(reader.received, 4096);
            cancel.cancel();
            assert!(
                reader
                    .next(&mut response, "part", &limiter, &cancel)
                    .await?
                    .is_none()
            );
            assert!(!reader.finish()?);
        }
        Ok(())
    }

    #[tokio::test]
    async fn part_length_errors_prevent_writes_or_completion() -> Result<()> {
        let limiter = Limiter::default();
        let cancel = CancellationToken::new();
        for length in [PartLength::Range(2), PartLength::Hls(Some(2))] {
            let mut response = Response::from(hyper::Response::new(reqwest::Body::from("abc")));
            let mut reader = PartReader::new(length);
            assert!(
                reader
                    .next(&mut response, "part", &limiter, &cancel)
                    .await
                    .is_err()
            );
        }
        for length in [
            PartLength::Range(2),
            PartLength::Hls(Some(2)),
            PartLength::Hls(None),
        ] {
            let mut response = Response::from(hyper::Response::new(reqwest::Body::from("")));
            let mut reader = PartReader::new(length);
            assert!(
                reader
                    .next(&mut response, "part", &limiter, &cancel)
                    .await?
                    .is_none()
            );
            assert!(reader.finish().is_err());
        }
        Ok(())
    }

    #[tokio::test]
    async fn a_part_that_reaches_the_quota_exactly_is_still_larger_than_the_window() -> Result<()> {
        use crate::quota::{Limits, MIN_LIMIT, Reached};
        let temp = tempfile::tempdir()?;
        let store = Store::open(crate::paths::AppPaths {
            data: temp.path().join("data"),
            downloads: temp.path().join("downloads"),
        })?;
        let limiter = Limiter::default().with_store(&store)?;
        limiter
            .set_quota_limits(Limits {
                hourly: Some(MIN_LIMIT),
                daily: None,
            })
            .await?;
        let cancel = CancellationToken::new();
        let body =
            |size| Response::from(hyper::Response::new(reqwest::Body::from(vec![1_u8; size])));
        // The first chunk uses the whole allowance. The next one shows that there is more.
        let mut reader = PartReader::new(PartLength::Hls(None));
        let mut whole = body(MIN_LIMIT as usize);
        assert!(
            reader
                .next(&mut whole, "part", &limiter, &cancel)
                .await?
                .is_some()
        );
        let error = reader
            .next(&mut body(1), "part", &limiter, &cancel)
            .await
            .unwrap_err();
        assert!(matches!(error.downcast_ref(), Some(Reached::Window)));
        assert_eq!(reader.received, MIN_LIMIT);
        limiter
            .check_quota_capacity(reader.received, Reached::MediaSegment)
            .await?;
        let error = limiter
            .check_quota_capacity(reader.least_size(), Reached::MediaSegment)
            .await
            .unwrap_err();
        assert!(matches!(error.downcast_ref(), Some(Reached::MediaSegment)));
        Ok(())
    }

    #[tokio::test]
    async fn file_host_requests_keep_the_job_scope_for_each_destination() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let store = Store::open(crate::paths::AppPaths {
            data: temp.path().join("data"),
            downloads: temp.path().join("downloads"),
        })?;
        store.save_proxy_settings(
            &store.proxy_settings()?,
            Settings {
                mode: Mode::Direct,
                ..Default::default()
            },
            LoginChange::Remove,
        )?;
        let mut job = store.new_download(
            "https://we.tl/t-fixture123",
            None,
            None,
            uuid::Uuid::new_v4().to_string(),
        )?;
        let local = reqwest::Url::parse("http://127.0.0.1:8000/file")?;
        let other = reqwest::Url::parse("http://127.0.0.1:8001/file")?;
        // Choosing a client checks these literal addresses without sending a request.
        job.source_page = Some("http://127.0.0.1:8000/page".into());
        let browser = FileHostClient::for_job(&store, &job)?;
        browser.client(&local).await?;
        assert!(browser.client(&other).await.is_err());
        job.public_only = true;
        let public = FileHostClient::for_job(&store, &job)?;
        assert!(public.client(&local).await.is_err());
        Ok(())
    }
}
