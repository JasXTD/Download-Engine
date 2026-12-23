//! One HTTP transfer pipeline for direct links and resolved hosting links.
use super::*;
use crate::{network_scope::BrowserScope, proxy::Route};
mod fallback;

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
        let client = route
            .configure(client_builder())?
            .redirect(reqwest::redirect::Policy::none())
            .build()?;
        Ok(Self {
            route,
            client,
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

#[derive(Clone)]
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
    async fn get(
        &self,
        url: &str,
        range: Option<(u64, u64)>,
        etag: Option<&str>,
    ) -> Result<Response> {
        match self {
            Self::PlayingFile {
                session,
                url: matched,
                size,
                cancel,
            } => {
                ensure!(url == matched.as_str(), "The reviewed playing file changed");
                // Always read the complete file. The normal single-file path
                // rechecks an interrupted prefix before reusing any local bytes.
                crate::browser_relay::playing_file(session, matched, *size, cancel).await
            }
            Self::WeTransfer(source) => source.get(range, etag).await,
            Self::Provider { client, url, .. } => {
                let mut request = client
                    .get(url)?
                    .same_origin()
                    .header(header::ACCEPT_ENCODING, "identity");
                if let Some((start, end)) = range {
                    request = request.header(header::RANGE, format!("bytes={start}-{end}"));
                }
                if let Some(etag) = etag {
                    request = request.header(header::IF_RANGE, etag);
                }
                request.send().await
            }
            Self::Direct(client) | Self::Discovered { client, .. } => {
                let mut request = client.get(url)?.header(header::ACCEPT_ENCODING, "identity");
                if matches!(
                    self,
                    Self::Discovered {
                        automatic: true,
                        ..
                    }
                ) {
                    request = request.same_origin();
                }
                if let Some((start, end)) = range {
                    request = request.header(header::RANGE, format!("bytes={start}-{end}"));
                }
                if let Some(etag) = etag {
                    request = request.header(header::IF_RANGE, etag);
                }
                request.send().await
            }
        }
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
            Self::PlayingFile { .. } | Self::Direct(_) => None,
            Self::Provider { .. } => None,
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
    pub(super) async fn range(&self, plan: &Plan, start: u64, end: u64) -> Result<Response> {
        let response = self
            .get(&plan.final_url, Some((start, end)), Some(&plan.etag))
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
            range(&response)? == (start, end, plan.size),
            "Server returned an unexpected byte range"
        );
        ensure!(
            strong_etag(&response).as_deref() == Some(plan.etag.as_str()),
            "The remote file changed during download. Restart to get the new version."
        );
        ensure!(
            self.identity(&response) == plan.final_url,
            "The range request redirected to a different file"
        );
        Ok(response)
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
    let Some((source, probe)) = fallback::prepare(source, store, job, cancel).await? else {
        return Ok(None);
    };
    check_file_response(&probe)?;
    synchronization::check_response(job, &probe)?;
    if let Some(expected) = &job.expected_file {
        expected.check(&probe)?;
    }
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
            ensure!(
                job.plan.as_ref().is_none_or(|plan| plan.size == size
                    && plan.etag == etag
                    && plan.final_url == final_url),
                "The remote file changed. Use Restart to download the new version."
            );
            job.remote = Some(source.remote(&probe));
            if job.plan.is_none() {
                source.resolve_name(job, probe.headers());
                let count = if size >= MIN_SEGMENT * 4 {
                    (connection_limit as u64).min(size / MIN_SEGMENT)
                } else {
                    1
                };
                let mut segments = Vec::new();
                for i in 0..count {
                    let chunk = size / count;
                    let start = chunk * i;
                    let end = if i + 1 == count {
                        size - 1
                    } else {
                        chunk * (i + 1) - 1
                    };
                    segments.push(Segment { start, end });
                }
                job.plan = Some(Plan {
                    size,
                    etag,
                    final_url,
                    segments,
                });
                job.total = Some(size);
                store.save(job)?;
            }
            drop(probe);
            if !segmented::run(
                &segmented::Source::Http(source),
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
            return finalize(store, job, root, cancel, true).await;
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
        probe
    } else {
        drop(probe);
        tokio::select! {
            _=cancel.cancelled()=>return Ok(None),
            result=fallback::request(&source, job, None)=>result?
        }
    };
    check_file_response(&response)?;
    fallback::check_selected_response(&source, job, &response)?;
    ensure!(
        response.status() == reqwest::StatusCode::OK,
        "Server returned HTTP {}",
        response.status().as_u16()
    );
    identity(&response)?;
    synchronization::check_response(job, &response)?;
    if let Some(expected) = &job.expected_file {
        expected.check(&response)?;
    }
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
        ensure!(
            previous.final_url == remote.final_url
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
    finalize(store, job, root, cancel, false).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::proxy::{LoginChange, Mode, Settings};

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
