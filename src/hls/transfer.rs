mod parallel;
use super::{
    CompletedPart, Format, MAX_PART_BYTES, Playlist,
    network::Network,
    parser::{self, Parsed},
};
use crate::{
    bandwidth::Limiter,
    download_file, engine,
    model::Job,
    quota::Reached,
    store::Store,
    synchronization::FinishedFile,
    transfer_activity::{MediaSnapshot, SegmentState},
};
use anyhow::{Context, Result, ensure};
use sha2::{Digest, Sha256};
use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use tokio::io::{AsyncReadExt, AsyncSeekExt};
use tokio_util::sync::CancellationToken;

fn part_path(root: &Path, index: usize) -> PathBuf {
    root.join(format!("hls-{index}.part"))
}

pub(crate) async fn transfer(
    store: &Store,
    job: &mut Job,
    root: &Path,
    cancel: &CancellationToken,
    limiter: &Limiter,
) -> Result<Option<FinishedFile>> {
    let download = job.hls.as_ref().context("Missing HLS download")?;
    download.validate()?;
    let merger = if download.playlist.needs_merge() {
        Some(super::merge::Helper::checked(cancel).await?)
    } else {
        None
    };
    // Once every reviewed part has a receipt, assembly checks its size and SHA-256
    // while copying it. This also covers streams waiting for their local remux.
    if !download.all_parts_saved() && !download_missing(store, job, root, cancel, limiter).await? {
        return Ok(None);
    }
    let download = job.hls.as_ref().unwrap();
    let part_count = download.playlist.parts.len();
    job.downloaded = download.saved_bytes();
    job.total = Some(job.downloaded);
    store.save(job)?;
    if let Some(merger) = merger {
        return super::merge::finish(store, job, root, cancel, merger).await;
    }
    engine::finalize_sources(
        store,
        job,
        cancel,
        (0..part_count).map(|i| part_path(root, i)).collect(),
    )
    .await
}

async fn download_missing(
    store: &Store,
    job: &mut Job,
    root: &Path,
    cancel: &CancellationToken,
    limiter: &Limiter,
) -> Result<bool> {
    let route = crate::proxy::Route::load(store)?;
    let download = job.hls.as_ref().unwrap();
    if download.youtube.is_some() {
        // Re-resolve from the stable watch URL before every start/resume. The
        // resolver verifies encoding versions before retaining completed parts.
        let refreshed = crate::youtube::refresh(download, cancel, route.clone()).await?;
        job.hls.as_mut().unwrap().playlist = refreshed;
        store.save(job)?;
    } else if download.bilibili.is_some() {
        // Bilibili's signed stream links expire; re-read them from the saved page.
        // The resolver checks the media is unchanged before keeping completed parts.
        let refreshed = crate::bilibili::refresh(download, cancel, route.clone()).await?;
        job.hls.as_mut().unwrap().playlist = refreshed;
        store.save(job)?;
    }
    // TikTok's video servers need the page's fresh visitor cookies; they stay in memory.
    let mut site = None;
    let download = job.hls.as_ref().unwrap();
    if download.tiktok.is_some() {
        let (refreshed, headers) =
            match crate::tiktok::refresh(download, cancel, route.clone()).await {
                Ok(refreshed) => refreshed,
                Err(error) => {
                    job.hls.as_mut().unwrap().tiktok_refresh_challenged =
                        error.is::<crate::tiktok::BrowserCheck>();
                    return Err(error);
                }
            };
        job.hls.as_mut().unwrap().playlist = refreshed;
        store.save(job)?;
        site = Some(headers);
    }
    let download = job.hls.as_ref().unwrap();
    // These playlists were just rebuilt from the site's own reply; there is no
    // manifest or playlist URL to re-read.
    let site_built = download.bilibili.is_some() || download.tiktok.is_some();
    let playlist = download.playlist.clone();
    // Bilibili's video servers expect its own page as the Referer (saved downloads
    // from older versions have no source page); browser-found streams send theirs.
    let page = if download.bilibili.is_some() {
        Some(playlist.source.clone())
    } else {
        job.source_page.clone()
    };
    let mut network = Network::via(&playlist.source, route)
        .await?
        .with_page(page.as_deref())
        .with_user_agent(download.user_agent.as_deref())?
        .with_public_only(job.public_only || playlist.public_only)?
        .with_browser_relay(download.browser_relay.as_ref())?;
    if let Some(site) = site {
        network = network.with_site(site);
    }
    // Recheck encryption, segment order and the complete finite playlist before
    // reusing any bytes. A changed playlist needs a fresh user preview. Site
    // playlists have no manifest URL; the refresh above already rebuilt and checked them.
    if site_built {
        // Rebuilt and checked by the site refresh above.
    } else if playlist.dash.is_some() {
        let (url, text) = network.playlist(&playlist.url, cancel).await?;
        crate::dash::parse(&playlist.source, &url, &text)?
            .dash
            .context("Missing DASH manifest")?
            .recheck(&playlist, &mut network, cancel)
            .await?;
    } else {
        recheck(&mut network, &playlist, cancel).await?;
        if let Some(audio) = &playlist.audio {
            recheck(&mut network, &audio.playlist(&playlist.source), cancel).await?;
        }
    }
    let parts: Vec<_> = playlist
        .parts
        .iter()
        .map(|p| (p.clone(), playlist.format))
        .chain(
            playlist
                .audio
                .iter()
                .flat_map(|a| a.parts.iter().map(|p| (p.clone(), a.format))),
        )
        .collect();
    let previous_downloaded = job.downloaded;
    job.downloaded = download.saved_bytes();
    store
        .activity
        .set(&job.id, crate::transfer_activity::Phase::CheckingSaved);
    job.total = None;
    let mut replayed = 0;
    let mut buffer = vec![0; 256 * 1024];
    for (index, (part, _)) in parts.iter().enumerate() {
        let Some(completed) = job.hls.as_ref().unwrap().saved_part(index) else {
            continue;
        };
        let mut file = download_file::read_saved_part(&part_path(root, index), index).await?;
        ensure!(
            file.metadata().await?.len() == completed.size,
            "Saved HLS segment changed. Restart this download."
        );
        let mut hash = Sha256::new();
        loop {
            if cancel.is_cancelled() {
                return Ok(false);
            }
            let count = file.read(&mut buffer).await?;
            if count == 0 {
                break;
            }
            hash.update(&buffer[..count]);
        }
        ensure!(
            format!("{:x}", hash.finalize()) == completed.sha256,
            "Saved HLS segment changed. Restart this download."
        );
        verify_remote_part(
            &network,
            part,
            completed,
            &job.id,
            &mut replayed,
            limiter,
            cancel,
        )
        .await?;
    }
    store.save(job)?;
    let verified = job.downloaded;
    match parallel::run(network, store, job, root, cancel, limiter, parts).await {
        // Give a partially used window a chance to reset. Stop repeated replay
        // when the last attempt also left unfinished data and no new receipt.
        Err(error)
            if matches!(error.downcast_ref(), Some(Reached::Window))
                && previous_downloaded > verified
                && (replayed > 0 || job.downloaded > verified)
                && job.hls.as_ref().unwrap().saved_bytes() == verified =>
        {
            Err(Reached::MediaReplay.into())
        }
        result => result,
    }
}

async fn verify_remote_part(
    network: &Network,
    part: &super::Part,
    saved: &CompletedPart,
    id: &str,
    replayed: &mut u64,
    limiter: &Limiter,
    cancel: &CancellationToken,
) -> Result<()> {
    limiter.check_quota().await?;
    let mut response = network
        .get_revalidating(
            &part.url,
            part.range.as_ref(),
            saved.validator.as_ref(),
            cancel,
        )
        .await?;
    // If-None-Match allows weak comparisons. Only a matching strong tag at the
    // original effective URL proves that the bytes are identical.
    if let Some(previous) = &saved.validator
        && super::PartValidator::from_response(&response).as_ref() == Some(previous)
        && (response.status() == reqwest::StatusCode::NOT_MODIFIED
            || response
                .content_length()
                .is_none_or(|size| size == saved.size))
    {
        return Ok(());
    }
    if response.status() == reqwest::StatusCode::NOT_MODIFIED {
        response = network.get(&part.url, part.range.as_ref(), cancel).await?;
    }
    const CHANGED: &str =
        "A saved video segment changed on the server. Restart this download to use one version.";
    ensure!(
        response
            .content_length()
            .is_none_or(|size| size == saved.size),
        CHANGED
    );
    // Legacy receipts and origins without strong tags require a byte comparison.
    // Leave room for at least one missing byte before replay can make progress.
    limiter
        .check_quota_capacity(*replayed + saved.size + 1, Reached::MediaReplay)
        .await?;
    let mut received = 0;
    let mut hash = Sha256::new();
    loop {
        if received < saved.size {
            limiter.check_quota().await?;
        }
        let chunk = tokio::select! {
            _ = cancel.cancelled() => anyhow::bail!("Video download cancelled"),
            result = engine::network_wait(response.chunk()) => result?,
        };
        let Some(chunk) = chunk else { break };
        limiter.record_payload(chunk.len()).await?;
        received += chunk.len() as u64;
        ensure!(received <= saved.size, CHANGED);
        let mut remaining = chunk.len();
        while remaining > 0 {
            remaining -= limiter
                .acquire(id, remaining, cancel)
                .await
                .context("Video download cancelled")?;
        }
        hash.update(&chunk);
    }
    ensure!(
        received == saved.size && format!("{:x}", hash.finalize()) == saved.sha256,
        CHANGED
    );
    *replayed += received;
    Ok(())
}

async fn recheck(
    network: &mut Network,
    playlist: &Playlist,
    cancel: &CancellationToken,
) -> Result<()> {
    let (url, text) = network.playlist(&playlist.url, cancel).await?;
    let Parsed::Media(current) = parser::parse(&url, &text)? else {
        anyhow::bail!("HLS playlist changed. Preview the video again.");
    };
    ensure!(
        current.url == playlist.url
            && current.parts == playlist.parts
            && current.duration_ms == playlist.duration_ms
            && current.sequence == playlist.sequence
            && (current.format == playlist.format
                || (playlist.format == Format::PackedAac
                    && current.format == Format::TransportStream)),
        "HLS playlist changed. Preview the video again before downloading."
    );
    Ok(())
}

/// Catch HTML/login responses and unsupported packed audio before publishing a
/// video extension. This is container validation, not a codec/security verdict.
async fn validate_media(
    path: &Path,
    format: Format,
    init: bool,
    first: bool,
    cancel: &CancellationToken,
) -> Result<()> {
    let mut file = download_file::read_part(path).await?;
    let size = file.metadata().await?.len();
    match format {
        Format::Progressive => {
            // Later parts are arbitrary slices of the file; the first must open an MP4.
            if first {
                let mut header = [0; 8];
                ensure!(
                    size >= 8
                        && file.read_exact(&mut header).await.is_ok()
                        && &header[4..8] == b"ftyp",
                    "The video server did not return an MP4 file"
                );
            }
        }
        Format::PackedAac => {
            super::aac::validate(path, cancel).await?;
        }
        Format::TransportStream => {
            ensure!(
                size >= 188 && size % 188 == 0,
                "HLS segment is not MPEG-TS. Packed audio and other containers are not supported."
            );
            let mut buffer = vec![0; 188 * 256];
            let mut remaining = size;
            loop {
                ensure!(!cancel.is_cancelled(), "HLS download cancelled");
                let count = remaining.min(buffer.len() as u64) as usize;
                if count == 0 {
                    break;
                }
                file.read_exact(&mut buffer[..count]).await?;
                remaining -= count as u64;
                ensure!(
                    buffer[..count].chunks(188).all(|packet| packet[0] == 0x47),
                    "Invalid MPEG-TS segment"
                );
            }
        }
        Format::FragmentedMp4 => {
            if init {
                ensure!(
                    size <= 8 * 1024 * 1024,
                    "MP4 initialization segment exceeds 8 MiB"
                );
                let mut bytes = Vec::with_capacity(size as usize);
                file.read_to_end(&mut bytes).await?;
                super::mp4::clear_initialization(&bytes)?;
                file.rewind().await?;
            }
            let mut offset = 0;
            let mut types = Vec::new();
            while offset < size {
                ensure!(!cancel.is_cancelled(), "HLS download cancelled");
                ensure!(
                    size - offset >= 8 && types.len() < 10_000,
                    "Invalid fragmented MP4 segment"
                );
                let mut header = [0; 8];
                file.read_exact(&mut header).await?;
                let length = u32::from_be_bytes(header[..4].try_into().unwrap()) as u64;
                let (length, header_length) = if length == 1 {
                    (file.read_u64().await?, 16)
                } else if length == 0 {
                    (size - offset, 8)
                } else {
                    (length, 8)
                };
                ensure!(
                    length >= header_length && length <= size - offset,
                    "Invalid MP4 box length"
                );
                types.push(header[4..8].to_vec());
                offset += length;
                file.seek(std::io::SeekFrom::Start(offset)).await?;
            }
            let has = |name: &[u8]| types.iter().any(|kind| kind == name);
            ensure!(
                if init {
                    has(b"ftyp") && has(b"moov")
                } else {
                    has(b"moof") && has(b"mdat") && !has(b"moov")
                },
                "HLS did not return the expected fragmented MP4 container"
            );
        }
    }
    Ok(())
}
