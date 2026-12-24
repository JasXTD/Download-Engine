use super::{Endpoint, client};
use crate::{
    auth, bandwidth::Limiter, download_file, engine, model::Job, retry, store::Store,
    synchronization::FinishedFile,
};
use anyhow::{Context, Result, ensure};
use std::{
    path::Path,
    time::{Duration, Instant},
};
use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt};
use tokio_util::sync::CancellationToken;

pub(crate) async fn transfer(
    store: &Store,
    job: &mut Job,
    root: &Path,
    cancel: &CancellationToken,
    limiter: &Limiter,
) -> Result<Option<FinishedFile>> {
    transfer_with(store, job, root, cancel, limiter, client::connector()?).await
}
pub(super) async fn transfer_with(
    store: &Store,
    job: &mut Job,
    root: &Path,
    cancel: &CancellationToken,
    limiter: &Limiter,
    tls: tokio_native_tls::TlsConnector,
) -> Result<Option<FinishedFile>> {
    let state = job.ftp.as_ref().context("Missing FTP state")?;
    state.validate(&job.url)?;
    let endpoint = Endpoint::new(&job.url, state.security)?;
    let credentials = auth::ftp_credentials(job)?;
    let mut control =
        client::Client::connect(endpoint, credentials.as_ref(), job.public_only, tls, cancel)
            .await?;
    drop(credentials);
    let metadata = control.metadata(cancel).await?;
    if let Some(previous) = &state.metadata {
        ensure!(
            previous == &metadata,
            "The remote FTP file changed. Use Restart to download the new version."
        );
    }
    let path = root.join("ftp.part");
    let mut file = download_file::read_write_part(&path, true).await?;
    let saved = file.metadata().await?.len();
    ensure!(
        saved == 0 || state.metadata.is_some(),
        "FTP partial data has no saved identity. Use Restart."
    );
    ensure!(
        saved <= i64::MAX as u64 && metadata.size.is_none_or(|size| saved <= size),
        "FTP partial data exceeds the remote file. Use Restart."
    );
    job.downloaded = saved;
    job.total = metadata.size;
    job.server_name_pending = false;
    job.ftp.as_mut().unwrap().metadata = Some(metadata.clone());
    store.save(job)?;
    if let Some(total) = job.total {
        crate::disk_space::check_transfer(job, root, total, false)?;
    }
    // SIZE/MDTM are not strong validators. An expected publisher checksum makes
    // REST safe because final publication requires that exact SHA-256. Otherwise
    // compare the entire saved prefix during this same RETR before appending.
    let requested = if job.integrity.expected.is_some() {
        saved
    } else {
        0
    };
    let (data, mut received) = control.prepare_retrieval(requested, cancel).await?;
    let verifying_prefix = received < saved;
    if verifying_prefix {
        // Without SIZE, the saved prefix may already contain the entire file.
        let required = saved - received + u64::from(metadata.size.is_some_and(|size| size > saved));
        limiter
            .check_quota_capacity(required, crate::quota::Reached::FtpPrefix)
            .await?;
    }
    let mut data = control.retrieve(data, cancel).await?;
    store.activity.set(
        &job.id,
        if verifying_prefix {
            crate::transfer_activity::Phase::CheckingSaved
        } else {
            crate::transfer_activity::Phase::Downloading
        },
    );
    file.seek(std::io::SeekFrom::Start(received)).await?;
    let mut buffer = vec![0; 64 * 1024];
    let mut previous = vec![0; 64 * 1024];
    let mut checkpoint = Instant::now();
    let outcome: Result<bool> = async {
        loop {
            if metadata.size != Some(received)
                && let Err(error) = limiter.check_quota().await
            {
                if metadata.size.is_none() && crate::quota::reached(&error) {
                    // A single-byte read distinguishes EOF without replaying a buffer.
                    let extra = client::read(&mut data, &mut buffer[..1], cancel).await?;
                    if extra == 0 {
                        break;
                    }
                    limiter.record_payload(extra).await?;
                    // Another byte proves that replaying this prefix alone cannot finish.
                    if job.integrity.expected.is_none() || verifying_prefix {
                        limiter
                            .check_quota_capacity(job.downloaded + 1, crate::quota::Reached::FtpPrefix)
                            .await?;
                    }
                }
                return Err(error);
            }
            // Recheck the quota between replaying saved bytes and appending new
            // ones, even when the server sends both in a single TCP packet.
            let replaying = received < saved;
            let read_limit = if replaying {
                (saved - received).min(buffer.len() as u64) as usize
            } else {
                buffer.len()
            };
            let count = client::read(&mut data, &mut buffer[..read_limit], cancel).await?;
            if count == 0 {
                break;
            }
            limiter.record_payload(count).await?;
            let end = received.checked_add(count as u64).context("FTP file size overflow")?;
            ensure!(
                end <= i64::MAX as u64 && metadata.size.is_none_or(|size| end <= size),
                "FTP server sent more bytes than declared"
            );
            let mut pending = &buffer[..count];
            while !pending.is_empty() {
                let Some(n) = limiter.acquire(&job.id, pending.len(), cancel).await else {
                    return Ok(false);
                };
                if replaying {
                    file.read_exact(&mut previous[..n]).await?;
                    ensure!(
                        previous[..n] == pending[..n],
                        "FTP saved bytes do not match the remote file. Use Restart; nothing was appended."
                    );
                } else {
                    file.write_all(&pending[..n]).await?;
                    job.downloaded += n as u64;
                    store.activity.set(&job.id, crate::transfer_activity::Phase::Downloading);
                }
                received += n as u64;
                pending = &pending[n..];
                if checkpoint.elapsed() >= Duration::from_millis(500) {
                    store.save(job)?;
                    checkpoint = Instant::now();
                }
            }
        }
        if metadata.size.is_some_and(|size| received != size) || received < saved {
            return Err(retry::incomplete("FTP transfer ended before all expected bytes arrived."));
        }
        drop(data);
        control.finish(cancel).await?;
        ensure!(
            control.metadata(cancel).await? == metadata,
            "FTP file changed during transfer. Use Restart."
        );
        Ok(true)
    }.await;
    // A failed write shows up only here; `sync_all` alone would hide it.
    file.flush().await?;
    file.sync_all().await?;
    drop(file);
    // Other transfers can consume a shared allowance during verification.
    // Stop retrying if this attempt spent quota without extending the file.
    if verifying_prefix
        && received > 0
        && received <= saved
        && outcome.as_ref().is_err_and(crate::quota::reached)
    {
        return Err(crate::quota::Reached::FtpPrefix.into());
    }
    if !outcome? {
        return Ok(None);
    }
    job.total = Some(job.downloaded);
    engine::finalize_sources(store, job, cancel, vec![path]).await
}
