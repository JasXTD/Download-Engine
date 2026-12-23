mod finalization;
pub(crate) mod http;
pub(crate) mod segmented;

use crate::transfer_activity::Phase;
use crate::{
    auth::{self, DownloadClient},
    bandwidth::Limiter,
    download_file,
    model::{Job, Plan, Segment, Status},
    retry,
    store::Store,
    synchronization::{self, FinishedFile, RemoteFile},
};
use anyhow::{Context, Result, bail, ensure};
use reqwest::{Client, Response, header};
use std::{
    path::{Path, PathBuf},
    time::Duration,
};
use tokio::io::AsyncReadExt;
use tokio::io::AsyncWriteExt;
use tokio_util::sync::CancellationToken;

const MIN_SEGMENT: u64 = 2 * 1024 * 1024;
pub fn client() -> Result<Client> {
    client_with_scope(None)
}
pub(crate) fn client_builder() -> reqwest::ClientBuilder {
    Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .retry(reqwest::retry::never())
        .user_agent(concat!("DownloadEngine/", env!("CARGO_PKG_VERSION")))
        .referer(false)
}
pub(crate) fn client_with_scope(scope: Option<String>) -> Result<Client> {
    client_from_builder(client_builder(), scope)
}
fn client_from_builder(builder: reqwest::ClientBuilder, scope: Option<String>) -> Result<Client> {
    Ok(builder
        .redirect(reqwest::redirect::Policy::custom(move |attempt| {
            let url = attempt.url();
            if attempt.previous().len() >= 10 {
                return attempt.error("Too many redirects");
            }
            if !matches!(url.scheme(), "http" | "https")
                || !url.username().is_empty()
                || url.password().is_some()
            {
                return attempt.error("Unsupported redirect URL");
            }
            if attempt
                .previous()
                .last()
                .is_some_and(|u| u.scheme() == "https")
                && url.scheme() == "http"
            {
                return attempt.error("Refusing an HTTPS to HTTP redirect");
            }
            if scope.as_ref().is_some_and(|origin| url.origin().ascii_serialization() != *origin) {
                return attempt.error("Authenticated downloads cannot redirect to another server. Use a direct link for the intended server.");
            }
            attempt.follow()
        }))
        .build()?)
}
// Bound only time spent awaiting the network. Reqwest's body read timeout also
// runs between polls, which would mistake a low speed cap for a stalled server.
pub(crate) async fn network_wait<T>(
    future: impl std::future::Future<Output = std::result::Result<T, reqwest::Error>>,
) -> Result<T> {
    tokio::time::timeout(Duration::from_secs(30), future)
        .await
        .map_err(|_| retry::incomplete("The server connection timed out."))?
        .map_err(retry::network)
}
fn byte_range_spec(value: &str) -> Result<&str> {
    let (unit, spec) = value.split_once(' ').context("Missing byte range")?;
    ensure!(unit.eq_ignore_ascii_case("bytes"), "Missing byte range");
    Ok(spec)
}
pub fn parse_content_range(value: &str) -> Result<(u64, u64, u64)> {
    let text = byte_range_spec(value)?;
    let (range, total) = text.split_once('/').context("Invalid content range")?;
    let (start, end) = range.split_once('-').context("Invalid content range")?;
    let (start, end, total): (u64, u64, u64) = (start.parse()?, end.parse()?, total.parse()?);
    ensure!(
        start <= end && end < total && total <= i64::MAX as u64,
        "Invalid content range bounds"
    );
    Ok((start, end, total))
}
pub(crate) fn range(response: &Response) -> Result<(u64, u64, u64)> {
    parse_content_range(
        response
            .headers()
            .get(header::CONTENT_RANGE)
            .context("Server omitted Content-Range")?
            .to_str()?,
    )
}

fn probe_size(response: &Response) -> Result<Option<u64>> {
    let value = response
        .headers()
        .get(header::CONTENT_RANGE)
        .context("Server omitted Content-Range")?
        .to_str()?;
    // HTTP permits an unknown complete length. It cannot define a resumable
    // plan, but the ordinary full-response path can still download it safely.
    if let Some(bounds) = value.strip_suffix("/*") {
        ensure!(
            byte_range_spec(bounds)? == "0-0",
            "Server returned the wrong probe range"
        );
        return Ok(None);
    }
    let (start, end, size) = parse_content_range(value)?;
    ensure!(
        start == 0 && end == 0,
        "Server returned the wrong probe range"
    );
    Ok(Some(size))
}
pub(crate) fn identity(response: &Response) -> Result<()> {
    if let Some(encoding) = response.headers().get(header::CONTENT_ENCODING) {
        ensure!(
            encoding.to_str()?.eq_ignore_ascii_case("identity"),
            "Server compressed a byte-range response; safe resume is unavailable"
        );
    }
    Ok(())
}
pub(crate) fn strong_etag(response: &Response) -> Option<String> {
    let value = response.headers().get(header::ETAG)?.to_str().ok()?;
    (value.starts_with('"') && value.ends_with('"') && value.len() >= 2).then(|| value.to_owned())
}

// Every file response uses the same checks, including a second GET after an
// unresumable probe and each range worker. Error MIME types describe the error
// body, so authentication and retry classification must take precedence.
fn check_file_response(response: &Response) -> Result<()> {
    auth::check_response(response)?;
    retry::response(response)?;
    if response.status().is_success() {
        ensure!(
            !response
                .headers()
                .get(header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok())
                .is_some_and(|v| {
                    let mime = v.to_ascii_lowercase();
                    mime.contains("mpegurl") || mime.contains("dash+xml")
                }),
            "Use Download video to choose a quality before adding this stream"
        );
    }
    Ok(())
}

pub(crate) fn part_path(root: &Path, index: usize) -> PathBuf {
    root.join(format!("segment-{index}.part"))
}
/// Only one scheduler owns a job. Cancellation is cooperative: in-flight file
/// writes finish before the paused state is committed or another worker starts.
pub async fn run(
    store: Store,
    mut job: Job,
    cancel: CancellationToken,
    limiter: Limiter,
) -> Result<()> {
    use crate::diagnostics::{self, Details, Event, Level, VideoStage};
    let _activity = store.activity.begin(&job.id);
    let diagnostic_job = uuid::Uuid::parse_str(&job.id).ok();
    let video_stage = job
        .requires_browser_tab()
        .then_some(VideoStage::PlayingFile);
    diagnostics::record(
        Level::Info,
        Event::DownloadStarted,
        Details {
            video_stage,
            job: diagnostic_job,
            attempt: Some(job.retry.attempts),
            ..Default::default()
        },
    );
    let limiter = limiter.with_store(&store)?;
    job.retry.next_at = None;
    job.quota_waiting = false;
    job.disk_wait = None;
    if let Some(download) = &mut job.hls {
        download.tiktok_refresh_challenged = false;
    }
    let outcome = transfer(&store, &mut job, &cancel, &limiter).await;
    let failure = outcome
        .as_ref()
        .err()
        .map(crate::diagnostics::Failure::error);
    let mut completed_guard = None;
    match outcome {
        Ok(Some(file)) => {
            job.received_sha256 = None;
            job.received_range_sha256.clear();
            job.range_prefixes.clear();
            job.status = Status::Complete;
            job.retry = retry::State::default();
            job.saved_path = Some(file.path);
            completed_guard = file.guard;
            job.error = None;
        }
        Ok(None) => {
            job.status = Status::Paused;
            job.error = None;
        }
        Err(error) => {
            if cancel.is_cancelled() {
                job.status = Status::Paused;
                job.error = None;
            } else if let Some(wait) = crate::disk_space::Wait::from_error(&store, &job, &error) {
                let resumable = job.supports_resume()
                    || job
                        .provider
                        .as_ref()
                        .is_some_and(|provider| provider.media.is_some())
                    || job.downloaded == 0;
                job.status = if resumable {
                    Status::Queued
                } else {
                    Status::Paused
                };
                let details = wait.describe(&store, &job);
                job.error = Some(if resumable {
                    details
                } else {
                    format!(
                        "{details} {}",
                        crate::i18n::tr("Resume manually to restart this stream.")
                    )
                });
                job.disk_wait = Some(wait);
            } else if let Some(hold) = error.downcast_ref::<crate::quota::Reached>() {
                use crate::quota::Reached;
                job.quota_waiting = true;
                let (status, message) = match hold {
                    Reached::Window if job.supports_resume() || job.downloaded == 0 =>
                        (Status::Queued, error.to_string()),
                    Reached::Window => (Status::Paused, "Data quota reached. This server cannot safely resume the file. Raise or disable the quota, then resume to restart this download.".into()),
                    Reached::FtpPrefix | Reached::MediaSegment | Reached::MediaReplay => (Status::Paused, error.to_string()),
                };
                job.status = status;
                job.error = Some(message);
            } else {
                retry::failed(&mut job, &error, jiff::Timestamp::now().as_millisecond());
            }
        }
    }
    synchronization::finished(&mut job);
    let credentials_retired = job.status == Status::Complete && job.authentication.is_some();
    if let Err(error) = auth::save_finished(&store, &mut job) {
        diagnostics::record(
            Level::Error,
            Event::DownloadStateSaveFailed,
            Details {
                job: diagnostic_job,
                failure: Some(crate::diagnostics::Failure::error(&error)),
                ..Default::default()
            },
        );
        return Err(error);
    }
    let event = match job.status {
        Status::Complete => Event::DownloadCompleted,
        _ if job.disk_wait.is_some() => Event::DownloadDiskHeld,
        _ if job.quota_waiting => Event::DownloadQuotaHeld,
        Status::Paused => Event::DownloadPaused,
        _ if job.retry.next_at.is_some() => Event::DownloadRetryScheduled,
        _ => Event::DownloadFailed,
    };
    diagnostics::record(
        if event == Event::DownloadFailed {
            Level::Error
        } else if failure.is_some() {
            Level::Warn
        } else {
            Level::Info
        },
        event,
        Details {
            video_stage,
            job: diagnostic_job,
            bytes: Some(job.downloaded),
            attempt: Some(job.retry.attempts),
            failure,
            ..Default::default()
        },
    );
    drop(completed_guard);
    if job.status == Status::Complete {
        // Completion is durable before partial files are removed.
        let paths = store.paths.clone();
        let _ =
            tokio::task::spawn_blocking(move || download_file::discard_partial_files(&paths, &job))
                .await;
    }
    if credentials_retired {
        auth::cleanup_pending(&store)
            .context("Download completed, but saved credential cleanup is pending")?;
    }
    Ok(())
}
async fn transfer(
    store: &Store,
    job: &mut Job,
    cancel: &CancellationToken,
    limiter: &Limiter,
) -> Result<Option<FinishedFile>> {
    #[cfg(windows)]
    {
        let folder = job.directory.clone();
        let torrent = job.torrent.is_some();
        tokio::task::spawn_blocking(move || download_file::check_destination(&folder, torrent))
            .await??;
    }
    if !job.can_finalize_offline() {
        limiter.check_quota().await?;
    }
    if job.torrent.is_some() {
        return crate::torrent::transfer(store, job, cancel, limiter).await;
    }
    if let Some(file) = synchronization::check(store, job, cancel).await? {
        return Ok(Some(file));
    }
    let root = store.paths.parts(&job.id)?;
    tokio::fs::create_dir_all(&job.directory)
        .await
        .context("Cannot create the download folder")?;
    if let Some(file) = finalization::recover(store, job, &root, cancel).await? {
        return Ok(Some(file));
    }
    if crate::mega::is_url(&job.url) {
        // A previous publication intent may only have collided with an existing
        // name. With no matching recovery anchor, verify again before retrying.
        job.saved_path = None;
    }
    job.integrity.actual = None;
    let _cache_guards =
        download_file::prepare_parts(&store.paths.data.join("parts"), &root).await?;
    if job.has_http_checkpoint() {
        return finalize(store, job, &root, cancel, job.plan.is_some()).await;
    }
    if job.provider.is_some() {
        return match crate::provider::resolve(store, job, cancel).await? {
            crate::provider::Source::File(source) => {
                http::transfer(*source, store, job, &root, cancel, limiter).await
            }
            crate::provider::Source::Media(resolved) => {
                let (plan, keys) = *resolved;
                crate::provider::media::download(store, job, &root, plan, keys, cancel, limiter)
                    .await
            }
        };
    }
    if job.hls.is_some() {
        return crate::hls::transfer(store, job, &root, cancel, limiter).await;
    }
    if job.ftp.is_some() {
        return crate::ftp::transfer(store, job, &root, cancel, limiter).await;
    }
    if crate::mega::is_url(&job.url) {
        let network = http::FileHostClient::for_job(store, job)?;
        return crate::mega::transfer(store, job, &root, cancel, limiter, network).await;
    }
    if crate::wetransfer::is_url(&job.url) {
        let network = http::FileHostClient::for_job(store, job)?;
        return crate::wetransfer::transfer(store, job, &root, cancel, limiter, network).await;
    }
    ensure!(
        !crate::hls::is_playlist_url(&job.url) && !crate::hls::is_site_video(&job.url),
        "Use Download video to choose a quality before adding this stream"
    );
    let source = if let Some(session) = job
        .tiktok_player
        .as_ref()
        .or(job.tab_file.as_ref().map(|f| &f.session))
    {
        ensure!(
            store.proxy_settings()?.mode == crate::proxy::Mode::System,
            "Playing video downloads use the browser connection. Choose System proxy to use that connection."
        );
        http::Source::PlayingFile {
            session: session.clone(),
            url: crate::model::validate_url(&job.url)?,
            size: if job.tab_file.is_some() {
                None
            } else {
                Some(
                    job.expected_file
                        .as_ref()
                        .context("Missing playing video size")?
                        .size,
                )
            },
            cancel: cancel.clone(),
        }
    } else {
        http::Source::Direct(DownloadClient::for_job(store, job)?)
    };
    http::transfer(source, store, job, &root, cancel, limiter).await
}
async fn single(
    mut response: Response,
    remote: RemoteFile,
    store: &Store,
    job: &mut Job,
    root: &Path,
    cancel: &CancellationToken,
    limiter: &Limiter,
) -> Result<bool> {
    use sha2::{Digest, Sha256};
    let path = root.join("whole.part");
    let resuming = job.remote.is_some() || job.downloaded != 0;
    let length = response.content_length();
    let previous_size = if resuming { job.total } else { None };
    ensure!(
        previous_size
            .zip(length)
            .is_none_or(|(old, new)| old == new),
        "The remote file size changed. Your partial download was kept. Use Restart to download the new version."
    );
    let file = if resuming {
        download_file::read_write_part(&path, true).await?
    } else {
        download_file::fresh(&path).await?
    };
    let saved = file.metadata().await?.len();
    let mut file = download_file::buffered(file);
    let total = length
        .or(previous_size)
        .or_else(|| job.provider.as_ref()?.plan.as_ref().map(|p| p.size));
    ensure!(
        total.is_none_or(|size| saved <= size),
        "The saved prefix exceeds the remote file. Use Restart."
    );
    job.total = total;
    job.downloaded = saved;
    if saved == 0 {
        job.remote = Some(remote.clone());
    }
    store.save(job)?;
    if let Some(total) = job.total {
        crate::disk_space::check_transfer(job, root, total, false)?;
    }
    store.activity.set(
        &job.id,
        if saved == 0 {
            Phase::Downloading
        } else {
            Phase::CheckingSaved
        },
    );
    let mut checkpoint = std::time::Instant::now();
    let mut received = Sha256::new();
    let mut position = 0u64;
    let mut comparison = vec![0; saved.min(64 * 1024) as usize];
    let outcome = async {
        loop {
            if job.total.is_some_and(|size| size != position) {
                limiter.check_quota().await?;
            }
            let chunk = tokio::select! {
                _=cancel.cancelled()=>return Ok(false),
                next=network_wait(response.chunk())=>next?
            };
            let Some(chunk) = chunk else {
                break;
            };
            if chunk.is_empty() {
                continue;
            }
            limiter
                .record_response_payload(chunk.len(), job.total)
                .await?;
            if let Some(size) = job.total {
                ensure!(
                    position + chunk.len() as u64 <= size,
                    "Server sent more bytes than declared"
                );
            }
            let mut remaining = chunk.as_ref();
            while !remaining.is_empty() {
                let verifying = position < saved;
                let wanted = if verifying {
                    (saved - position).min(comparison.len() as u64).min(remaining.len() as u64) as usize
                } else { remaining.len() };
                let Some(n) = limiter.acquire(&job.id, wanted, cancel).await else {
                    return Ok(false);
                };
                if verifying {
                    file.get_mut().read_exact(&mut comparison[..n]).await?;
                    ensure!(comparison[..n] == remaining[..n],
                        "The remote file differs from the saved bytes. Your partial download was kept. Use Restart.");
                } else {
                    #[cfg(test)]
                    storage_tests::before_write(&path, n)?;
                    file.write_all(&remaining[..n]).await?;
                    job.downloaded += n as u64;
                }
                position += n as u64;
                if verifying && position == saved {
                    job.remote = Some(remote.clone());
                    store.activity.set(&job.id, Phase::Downloading);
                }
                remaining = &remaining[n..];
                if !verifying && checkpoint.elapsed() >= Duration::from_millis(500) {
                    store.checkpoint(job).await?;
                    checkpoint = std::time::Instant::now();
                }
            }
            received.update(&chunk);
        }
        ensure!(position >= saved, "The remote file ended inside the saved prefix. Your partial download was kept. Use Restart.");
        if let Some(size) = job.total
            && position != size
        {
            return Err(retry::incomplete(
                "Download ended before all bytes arrived.",
            ));
        }
        job.total = Some(job.downloaded);
        Ok(true)
    }
    .await;
    // Quota holds, like manual pauses, must release ownership only after I/O.
    download_file::flush_and_sync(&mut file).await?;
    let complete = outcome?;
    if complete {
        // finish() saves the checkpoint before it opens or copies the source.
        job.received_sha256 = Some(format!("{:x}", received.finalize()));
    }
    Ok(complete)
}
async fn finalize(
    store: &Store,
    job: &mut Job,
    root: &Path,
    cancel: &CancellationToken,
    segmented: bool,
) -> Result<Option<FinishedFile>> {
    let sources: Vec<PathBuf> = if segmented {
        job.plan
            .as_ref()
            .context("Missing segment plan")?
            .byte_order()?
            .into_iter()
            .map(|i| part_path(root, i))
            .collect()
    } else {
        vec![root.join("whole.part")]
    };
    finalize_sources(store, job, cancel, sources).await
}
pub(crate) async fn finalize_sources(
    store: &Store,
    job: &mut Job,
    cancel: &CancellationToken,
    sources: Vec<PathBuf>,
) -> Result<Option<FinishedFile>> {
    finalization::finish(store, job, cancel, sources, None).await
}
/// Bind publication to bytes already authenticated by a provider's file MAC.
pub(crate) async fn finalize_verified_source(
    store: &Store,
    job: &mut Job,
    cancel: &CancellationToken,
    source: PathBuf,
    sha256: &str,
) -> Result<Option<FinishedFile>> {
    finalization::finish(store, job, cancel, vec![source], Some(sha256)).await
}
pub(crate) async fn publish_without_overwrite(
    store: &Store,
    job: &mut Job,
    source: &Path,
    verified: &std::fs::File,
) -> Result<PathBuf> {
    store.activity.set(&job.id, Phase::Saving);
    let name = job.name.clone();
    let directory = job.directory.clone();
    #[cfg(unix)]
    let (parent, mut link) = {
        let parent = download_file::guard_download_parent(&directory.join(&name))?;
        let link =
            crate::unix_files::VerifiedLink::new(verified, source, finalization::claim_path(job))?;
        (parent, link)
    };
    #[cfg(windows)]
    let _ = verified; // Its sharing mode pins the staging file through publication.
    for index in 0..10000 {
        let candidate = crate::model::destination_filename(&name, index);
        let path = directory.join(candidate.as_ref());
        // Write intent before publishing. If the process stops immediately
        // after publication, the staging and destination identities prove success.
        job.saved_path = Some(path.clone());
        store.save(job)?;
        #[cfg(unix)]
        let published = link.publish(
            &parent,
            path.file_name().context("Missing download filename")?,
        );
        #[cfg(windows)]
        let published = tokio::fs::hard_link(source, &path).await;
        match published {
            Ok(()) => return Ok(path),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e).context("Cannot publish the file safely. Choose a local folder on a filesystem that supports hard links (such as NTFS)."),
        }
    }
    bail!("Too many files have this name")
}

#[cfg(test)]
mod storage_tests;

#[cfg(test)]
mod finalization_tests;

#[cfg(test)]
mod timeout_tests {
    use super::*;
    #[tokio::test(start_paused = true)]
    async fn network_timeout_excludes_deliberate_pacing_but_still_retries_stalls() {
        let limiter = Limiter::new(&crate::bandwidth::Limits {
            global: Some(1024),
            ..Default::default()
        })
        .unwrap();
        let cancel = CancellationToken::new();
        network_wait(async { Ok::<_, reqwest::Error>(()) })
            .await
            .unwrap();
        let mut bytes = 40 * 1024;
        while bytes > 0 {
            bytes -= limiter.acquire("a", bytes, &cancel).await.unwrap();
        }
        network_wait(async { Ok::<_, reqwest::Error>(()) })
            .await
            .unwrap();
        let error = network_wait(std::future::pending::<
            std::result::Result<(), reqwest::Error>,
        >())
        .await
        .unwrap_err();
        let mut job = Job::new(
            "https://example.com/a",
            None,
            std::env::temp_dir(),
            uuid::Uuid::new_v4().to_string(),
        )
        .unwrap();
        retry::failed(&mut job, &error, 0);
        assert_eq!(job.status, Status::Queued);
        assert_eq!(job.retry.attempts, 1);
    }
    #[tokio::test]
    async fn real_response_can_be_held_longer_than_network_timeout_between_chunks() {
        use tokio::{net::TcpListener, sync::oneshot};
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/file", listener.local_addr().unwrap());
        let (release, wait) = oneshot::channel::<()>();
        let server = tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut header = Vec::new();
            let mut byte = [0];
            while !header.ends_with(b"\r\n\r\n") {
                stream.read_exact(&mut byte).await.unwrap();
                header.push(byte[0]);
            }
            stream
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\na")
                .await
                .unwrap();
            wait.await.unwrap();
            stream.write_all(b"b").await.unwrap();
        });
        let mut response = network_wait(client().unwrap().get(url).send())
            .await
            .unwrap();
        assert_eq!(
            network_wait(response.chunk())
                .await
                .unwrap()
                .unwrap()
                .as_ref(),
            b"a"
        );
        tokio::time::pause();
        tokio::time::advance(Duration::from_secs(40)).await;
        tokio::time::resume();
        release.send(()).unwrap();
        assert_eq!(
            network_wait(response.chunk())
                .await
                .unwrap()
                .unwrap()
                .as_ref(),
            b"b"
        );
        assert!(network_wait(response.chunk()).await.unwrap().is_none());
        server.await.unwrap();
    }
}
