//! Adaptive byte-range workers. Workers always flush and release ownership
//! before their saved range can be split, resumed, or published.
use super::*;
use crate::model::{MAX_SEGMENTS, RangePrefix};
mod prefix;
use prefix::Prefix;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicU64, Ordering},
};
use tokio::task::JoinSet;

/// Range scheduling and disk ownership are shared; providers validate their
/// own wire format. MEGA parts stay encrypted until its file MAC is checked.
pub(crate) enum Source {
    Http(http::Source),
    Mega(crate::mega::Source),
}

async fn part_len(path: &Path, segment: &Segment) -> Result<u64> {
    match tokio::fs::metadata(path).await {
        Ok(meta) => {
            ensure!(meta.is_file(), "A partial download path is not a file");
            ensure!(
                meta.len() <= segment.byte_len(),
                "A partial file is larger than its expected range. Restart this download."
            );
            Ok(meta.len())
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(0),
        Err(e) => Err(e.into()),
    }
}
async fn bytes_on_disk(root: &Path, plan: &Plan) -> Result<u64> {
    plan.byte_order()?;
    let mut bytes = 0;
    for (index, segment) in plan.segments.iter().enumerate() {
        bytes += part_len(&part_path(root, index), segment).await?;
    }
    Ok(bytes)
}

struct SegmentWorker {
    downloaded: Arc<AtomicU64>,
    cancel: Option<CancellationToken>,
    prefix: Option<Arc<Mutex<Prefix>>>,
}

fn receipts(workers: &[SegmentWorker]) -> Vec<Option<RangePrefix>> {
    workers
        .iter()
        .map(|worker| {
            worker
                .prefix
                .as_ref()
                .and_then(|prefix| prefix.lock().unwrap().receipt())
        })
        .collect()
}

/// The donor has stopped and flushed before this is called. Only its unwritten
/// tail changes ownership; existing files never move, shrink, or change index.
async fn split_tail(
    store: &Store,
    job: &mut Job,
    root: &Path,
    index: usize,
    workers: &mut Vec<SegmentWorker>,
) -> Result<()> {
    let mut updated = job.clone();
    let plan = updated.plan.as_mut().context("Missing range plan")?;
    let segment = &mut plan.segments[index];
    let saved = part_len(&part_path(root, index), segment).await?;
    workers[index].downloaded.store(saved, Ordering::Relaxed);
    let remaining = segment.byte_len() - saved;
    if remaining < 2 * MIN_SEGMENT {
        return Ok(());
    }
    let tail = Segment {
        start: segment.start + saved + remaining / 2,
        end: segment.end,
    };
    segment.end = tail.start - 1;
    match tokio::fs::symlink_metadata(part_path(root, plan.segments.len())).await {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
        Ok(_) => bail!("Unexpected partial file. Restart this download."),
    }
    plan.segments.push(tail);
    plan.byte_order()?;
    // Commit ownership before replacement workers write. A failed save leaves
    // the original in-memory layout and all existing partial files intact.
    store.save(&updated)?;
    job.plan = updated.plan;
    workers.push(SegmentWorker {
        downloaded: Arc::new(AtomicU64::new(0)),
        cancel: None,
        prefix: workers[index].prefix.as_ref().map(|_| Default::default()),
    });
    Ok(())
}

use crate::transfer_activity::{Activity, SegmentSnapshot, SegmentState};

fn sync_activity_segments(store: &Store, job_id: &str, plan: &Plan, workers: &[SegmentWorker]) {
    debug_assert_eq!(plan.segments.len(), workers.len());
    let segments = plan
        .segments
        .iter()
        .zip(workers)
        .enumerate()
        .map(|(index, (segment, worker))| {
            let downloaded = worker.downloaded.load(Ordering::Relaxed);
            let state = if downloaded >= segment.byte_len() {
                SegmentState::Completed
            } else if worker.cancel.is_some() {
                SegmentState::ReceivingData
            } else {
                SegmentState::Waiting
            };
            SegmentSnapshot {
                index,
                start: segment.start,
                end: segment.end,
                downloaded,
                state,
            }
        })
        .collect();
    store.activity.set_segments(job_id, segments);
}

#[allow(clippy::too_many_arguments)]
pub(crate) async fn run(
    client: Source,
    store: &Store,
    job: &mut Job,
    cancel: &CancellationToken,
    root: &Path,
    limiter: &Limiter,
    connection_limit: usize,
) -> Result<bool> {
    store.activity.set(&job.id, Phase::CheckingSaved);
    let plan = job.plan.as_ref().context("Missing range plan")?;
    let record_ranges = matches!(client, Source::Http(_)) && job.provider.is_none();
    plan.byte_order()?;
    let mut workers = Vec::with_capacity(plan.segments.len());
    let mut downloaded = 0;
    for (index, segment) in plan.segments.iter().enumerate() {
        let path = part_path(root, index);
        let mut len = part_len(&path, segment).await?;
        let prefix = if record_ranges {
            let saved = job.range_prefixes.get(index).and_then(Option::as_ref);
            let Some(prefix) = Prefix::restore(&path, len, saved, cancel).await? else {
                return Ok(false);
            };
            len = prefix.len;
            Some(Arc::new(Mutex::new(prefix)))
        } else {
            None
        };
        downloaded += len;
        workers.push(SegmentWorker {
            downloaded: Arc::new(AtomicU64::new(len)),
            cancel: None,
            prefix,
        });
    }
    job.downloaded = downloaded;
    if record_ranges {
        job.range_prefixes = receipts(&workers);
    }
    crate::disk_space::check_transfer(job, root, plan.size, plan.segments.len() > 1)?;
    sync_activity_segments(store, &job.id, plan, &workers);
    store.save(job)?;
    let mut group = WorkerGroup::new(job, cancel);
    let transfer = Arc::new(Transfer {
        client,
        root: root.to_owned(),
        size: plan.size,
        final_url: plan.final_url.clone(),
        etag: plan.etag.clone(),
        progress: group.progress.clone(),
        limiter: limiter.clone(),
        job_id: job.id.clone(),
        activity: store.activity.clone(),
    });
    let mut tasks = JoinSet::new();
    let mut splitting = None;
    store.activity.set(&job.id, Phase::Downloading);
    loop {
        // Resume can leave many incomplete parts. Fill idle slots first and
        // never exceed the transfer's snapshotted connection policy.
        let plan = job.plan.as_ref().expect("Range plan retained");
        if !group.cancel.is_cancelled() {
            for (index, worker) in workers.iter_mut().enumerate() {
                if tasks.len() == connection_limit {
                    break;
                }
                let segment = &plan.segments[index];
                let done = worker.downloaded.load(Ordering::Relaxed);
                if worker.cancel.is_some() || done == segment.byte_len() {
                    continue;
                }
                let token = group.cancel.child_token();
                worker.cancel = Some(token.clone());
                let future = download_segment(
                    transfer.clone(),
                    index,
                    segment.clone(),
                    done,
                    worker.prefix.clone(),
                    worker.downloaded.clone(),
                    token,
                );
                tasks.spawn(async move { (index, future.await) });
            }
            if tasks.len() < connection_limit && splitting.is_none() && workers.len() < MAX_SEGMENTS
            {
                let donor = workers
                    .iter()
                    .enumerate()
                    .filter(|(_, worker)| worker.cancel.is_some())
                    .map(|(index, worker)| {
                        let segment = &plan.segments[index];
                        let left = segment
                            .byte_len()
                            .saturating_sub(worker.downloaded.load(Ordering::Relaxed));
                        (index, left)
                    })
                    .filter(|(_, left)| *left >= 2 * MIN_SEGMENT)
                    .max_by_key(|(_, left)| *left);
                if let Some((index, _)) = donor {
                    splitting = Some(index);
                    workers[index]
                        .cancel
                        .as_ref()
                        .expect("Running donor")
                        .cancel();
                }
            }
        }
        if tasks.is_empty() {
            break;
        }
        tokio::select! {
            _ = group.tick.tick() => {
                group.checkpoint(store, job, |job| {
                    if record_ranges {
                        job.range_prefixes = receipts(&workers);
                    }
                }).await;
            }
            result = tasks.join_next() => {
                match result {
                    Some(Ok((index, result))) => {
                        workers[index].cancel = None;
                        if let Err(error) = result {
                            group.fail(error);
                        }
                        if splitting == Some(index) {
                            splitting = None;
                            if !group.cancel.is_cancelled() {
                                match split_tail(store, job, root, index, &mut workers).await {
                                    Ok(()) => {
                                        if let Some(plan) = &job.plan {
                                            sync_activity_segments(store, &job.id, plan, &workers);
                                        }
                                    }
                                    Err(error) => group.fail(error),
                                }
                            }
                        }
                    }
                    Some(Err(error)) => group.fail(error.into()),
                    None => {}
                }
            }
        }
        // Drain cooperatively even on failure, so no writes outlive the paused
        // or retry state. Dropping the join set early would abort its workers.
    }
    let plan = job.plan.as_ref().expect("Range plan retained");
    if record_ranges {
        job.range_prefixes = receipts(&workers);
    }
    job.downloaded = bytes_on_disk(root, plan).await?;
    if cancel.is_cancelled() || !group.finish()? {
        return Ok(false);
    }
    ensure!(
        job.downloaded == plan.size,
        "Some download segments are incomplete"
    );
    if record_ranges {
        let mut digests = Vec::with_capacity(workers.len());
        for index in plan.byte_order()? {
            let range = &plan.segments[index];
            let prefix = job.range_prefixes[index]
                .as_ref()
                .filter(|prefix| prefix.len == range.byte_len())
                .context(
                    "Missing verified bytes for a completed HTTP range. Resume the download.",
                )?;
            digests.push(prefix.sha256.clone());
        }
        job.received_range_sha256 = digests;
        job.range_prefixes.clear();
    }
    Ok(true)
}

/// Shared by all workers. Only the bounds of a segment change when its tail is split.
struct Transfer {
    client: Source,
    root: PathBuf,
    size: u64,
    final_url: String,
    etag: String,
    progress: Arc<AtomicU64>,
    limiter: Limiter,
    job_id: String,
    activity: Activity,
}

impl Transfer {
    async fn response(&self, start: u64, end: u64) -> Result<Response> {
        match &self.client {
            Source::Mega(source) => source.range(start, end, self.size).await,
            Source::Http(source) => {
                source
                    .range(&self.final_url, &self.etag, self.size, start, end)
                    .await
            }
        }
    }
}

async fn download_segment(
    transfer: Arc<Transfer>,
    index: usize,
    segment: Segment,
    done: u64,
    prefix: Option<Arc<Mutex<Prefix>>>,
    segment_progress: Arc<AtomicU64>,
    cancel: CancellationToken,
) -> Result<()> {
    let Transfer {
        job_id,
        activity,
        limiter,
        progress,
        ..
    } = transfer.as_ref();
    let path = part_path(&transfer.root, index);
    let start = segment.start + done;
    limiter.check_quota().await?;
    activity.update_segment(job_id, index, done, SegmentState::SendingGet);
    let mut response = tokio::select! {
        _=cancel.cancelled()=>return Ok(()),
        result=transfer.response(start, segment.end)=>result?
    };
    let length = segment.byte_len();
    let expected = length - done;
    if let Some(len) = response.content_length() {
        ensure!(
            len == expected,
            "Range length does not match Content-Length"
        );
    }
    let file = download_file::append_part(&path).await?;
    ensure!(
        file.metadata().await?.len() == done,
        "The partial file changed while the download was starting"
    );
    activity.update_segment(job_id, index, done, SegmentState::ReceivingData);
    let mut file = download_file::buffered(file);
    let mut activity_update = std::time::Instant::now();
    let mut hash = prefix.as_ref().map(|saved| saved.lock().unwrap().clone());
    ensure!(
        hash.as_ref().is_none_or(|hash| hash.len == done),
        "Cached HTTP range changed during scheduling. Resume the download."
    );
    let mut checkpoint_at = done;
    let outcome = async {
        let mut received = 0;
        loop {
            let chunk =
                match BodyRead::next(&mut response, limiter, &cancel, received, Some(expected))
                    .await?
                {
                    BodyRead::Chunk(chunk) => chunk,
                    BodyRead::Eof => break,
                    BodyRead::Cancelled => return Ok(false),
                };
            received += chunk.len() as u64;
            ensure!(
                received <= expected,
                "Server sent too many bytes for a segment"
            );
            let mut remaining = chunk.as_ref();
            while !remaining.is_empty() {
                let Some(n) = limiter.acquire(job_id, remaining.len(), &cancel).await else {
                    return Ok(false);
                };
                #[cfg(test)]
                super::storage_tests::before_write(&path, n)?;
                file.write_all(&remaining[..n]).await?;
                if let (Some(hash), Some(saved)) = (&mut hash, &prefix) {
                    hash.update(&remaining[..n]);
                    // Only flushed bytes are eligible for a crash checkpoint.
                    // Hold the very last bytes until the HTTP body ends cleanly.
                    if hash.len - checkpoint_at >= 4 * 1024 * 1024 && hash.len < length {
                        file.flush().await?;
                        *saved.lock().unwrap() = hash.clone();
                        checkpoint_at = hash.len;
                    }
                }
                remaining = &remaining[n..];
                progress.fetch_add(n as u64, Ordering::Relaxed);
                let current = segment_progress.fetch_add(n as u64, Ordering::Relaxed) + n as u64;
                if activity_update.elapsed() >= Duration::from_millis(100) {
                    activity.update_segment(job_id, index, current, SegmentState::ReceivingData);
                    activity_update = std::time::Instant::now();
                }
            }
        }
        if received != expected {
            return Err(retry::incomplete(
                "A segment ended before all bytes arrived.",
            ));
        }
        activity.update_segment(job_id, index, done + received, SegmentState::Completed);
        Ok(true)
    }
    .await;
    // Finish buffered I/O even on errors before releasing ownership of the
    // range; Tokio may still have a write pending after write_all returns.
    download_file::flush_and_sync(&mut file).await?;
    if let (Some(hash), Some(saved)) = (hash, prefix) {
        if hash.len == length && !matches!(outcome, Ok(true)) {
            // A failed or cancelled EOF check must not make the next run skip this range.
            let retained = saved.lock().unwrap().len;
            file.get_ref().set_len(retained).await?;
            file.get_ref().sync_all().await?;
            progress.fetch_sub(length - retained, Ordering::Relaxed);
            segment_progress.store(retained, Ordering::Relaxed);
        } else {
            *saved.lock().unwrap() = hash;
        }
    }
    outcome.map(|_| ())
}
