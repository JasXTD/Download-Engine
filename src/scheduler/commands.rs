//! Queue commands and fair, bounded dispatch selection.
use super::*;

impl Command {
    /// Transfer edits must wait for worker cleanup and cannot race a link check.
    pub(super) fn transfer_edit_id(&self) -> Option<&str> {
        match self {
            Self::Pause(id)
            | Self::Resume(id)
            | Self::StartImmediately(id)
            | Self::Restart(id)
            | Self::SelectDiscoveredFile { id, .. }
            | Self::Remove(id)
            | Self::DeleteFile { id, .. }
            | Self::RenameFile { id, .. }
            | Self::MoveFile { id, .. }
            | Self::MoveFileToChosenFolder { id, .. }
            | Self::MoveJob(id, _)
            | Self::ReorderJob(id, _) => Some(id),
            _ => None,
        }
    }

    /// File operations also exclude history, authentication and torrent controls.
    pub(super) fn job_id(&self) -> Option<&str> {
        match self {
            Self::ClearHistory { id, .. }
            | Self::ChooseTorrentFiles { id, .. }
            | Self::KeepTorrentFiles { id, .. }
            | Self::TorrentRequest { id, .. }
            | Self::StartSharing(id)
            | Self::StopSharing(id) => Some(id),
            Self::Authentication(update) => Some(&update.job),
            _ => self.transfer_edit_id(),
        }
    }

    pub(super) fn is_relocation(&self) -> bool {
        matches!(
            self,
            Self::RenameFile { .. } | Self::MoveFile { .. } | Self::MoveFileToChosenFolder { .. }
        )
    }

    pub(super) fn removes_job(&self) -> bool {
        matches!(self, Self::Remove(_) | Self::DeleteFile { .. })
    }
}

pub(super) fn apply(
    store: &Store,
    active: &mut HashMap<String, Active>,
    command: Command,
) -> Result<()> {
    if let Some(id) = command.job_id() {
        anyhow::ensure!(
            !crate::file_relocation::is_pending(store, id)?,
            "A file operation needs recovery before changing this download"
        );
    }
    match &command {
        Command::ClearHistory { id, queue } => {
            // Recheck at execution as well as confirmation. A restart or move
            // queued before this command must not discard its new progress.
            if !active.contains_key(id)
                && let Some(job) = store.get(id)?
                && job.status == Status::Complete
                && store.job_queue(id)?.as_deref() == Some(queue.as_str())
            {
                // History clearing never removes files. The engine owns completed
                // transfer cleanup; a temporary-looking name may be a saved file.
                crate::torrent::forget(store, &job)?;
                store.remove(id)?;
            }
            return Ok(());
        }
        Command::StartQueue(id) => {
            store.set_queue_running(id, true)?;
            return reconcile_workers(store, active);
        }
        Command::PauseQueue(id) => {
            store.set_queue_running(id, false)?;
            return reconcile_workers(store, active);
        }
        Command::SetQueueLimit(id, limit) => {
            store.set_queue_limit(id, *limit)?;
            return reconcile_workers(store, active);
        }
        Command::ScheduleQueue(id, at) => {
            store.schedule_queue(id, *at, jiff::Timestamp::now().as_second())?;
            return reconcile_workers(store, active);
        }
        Command::ScheduleRecurringQueue(id, schedule) => {
            store.schedule_recurring_queue(id, schedule, jiff::Timestamp::now().as_second())?;
            return reconcile_workers(store, active);
        }
        Command::EnableSchedule(id) => {
            store.enable_recurring_schedule(id, jiff::Timestamp::now().as_second())?;
            return reconcile_workers(store, active);
        }
        Command::ClearSchedule(id) => {
            store.clear_schedule(id)?;
            return reconcile_workers(store, active);
        }
        Command::MoveJob(id, queue) => {
            anyhow::ensure!(
                !active.contains_key(id),
                "Pause the download before moving it"
            );
            store.finish_queue_pause(id)?;
            store.cancel_immediate(id)?;
            return store.move_job(id, queue);
        }
        Command::ReorderJob(id, earlier) => {
            anyhow::ensure!(
                !active.contains_key(id),
                "Pause the download before reordering it"
            );
            return store.reorder_job(id, *earlier);
        }
        Command::TorrentSettings => {
            let settings = store.torrent_settings()?;
            store.torrents.configure(&settings);
            if !settings.enabled || store.proxy_blocks_torrents()? {
                for job in store.list()? {
                    if job.torrent.is_some()
                        && matches!(job.status, Status::Queued | Status::Downloading)
                    {
                        apply(store, active, Command::Pause(job.id))?;
                    }
                }
            }
            return Ok(());
        }
        Command::ChooseTorrentFiles { id, chosen } | Command::KeepTorrentFiles { id, chosen } => {
            // Choose files starts the download. A status window's ticks never do.
            let start = matches!(command, Command::ChooseTorrentFiles { .. });
            let files = store.choose_torrent_files(id, chosen.clone())?;
            if active.contains_key(id) {
                store.torrents.select(id, files.chosen);
                return Ok(());
            }
            let mut job = store.get(id)?.context("Download not found")?;
            let state = job.torrent.as_mut().context("This is not a torrent")?;
            state.stage = crate::torrent::Stage::Chosen;
            job.total = Some(files.chosen_size());
            if job.disk_wait.take().is_some() {
                job.error = None;
            }
            if start && job.status == Status::Paused {
                job.status = Status::Queued;
                job.error = None;
                return store.save_for_start(&job);
            }
            return store.save(&job);
        }
        _ => {}
    }
    if matches!(command, Command::PauseAll) {
        for job in store.list()? {
            // A queue-cancelled worker may already have saved Paused while its
            // automatic resume marker is still pending. Clear that ownership
            // through the same individual-pause path before the next tick.
            if matches!(
                job.status,
                Status::Queued | Status::Downloading | Status::Paused
            ) {
                apply(store, active, Command::Pause(job.id))?;
            }
        }
        return Ok(());
    }
    let Some(id) = command.transfer_edit_id() else {
        return Ok(());
    };
    // A user pause overrides any pending queue pause, including while cancellation finishes.
    if matches!(command, Command::Pause(_)) {
        store.mark_queue_pause(id, false)?;
        store.cancel_immediate(id)?;
    } else if !active.contains_key(id) {
        store.finish_queue_pause(id)?;
    }
    if let Some(worker) = active.get_mut(id) {
        if matches!(command, Command::Pause(_)) {
            worker.user_paused = true;
            worker.token.cancel();
            return Ok(());
        }
        anyhow::bail!("Pause the download before changing it");
    }
    let Some(mut job) = store.get(id)? else {
        return Ok(());
    };
    match command {
        Command::SelectDiscoveredFile {
            discovery,
            selection,
            ..
        } => {
            crate::link_fallback::select(&mut job, discovery, selection)?;
            store.save_for_start(&job)?;
        }
        Command::StartImmediately(_) => store.start_immediately(&job.id)?,
        Command::Pause(_) => {
            if job.status == Status::Queued {
                job.status = Status::Paused;
                job.quota_waiting = false;
                job.disk_wait = None;
                job.retry.next_at = None;
                job.error = None;
                store.save(&job)?;
            }
        }
        Command::Resume(_) => {
            if matches!(job.status, Status::Paused | Status::Failed) {
                job.status = Status::Queued;
                job.quota_waiting = false;
                job.disk_wait = None;
                job.retry = retry::State::default();
                job.error = None;
                store.save_for_start(&job)?;
            }
        }
        Command::Restart(_) => {
            anyhow::ensure!(
                job.status != Status::Complete,
                "Completed downloads cannot be restarted; add the URL again"
            );
            job.retry = retry::State::default();
            job.quota_waiting = false;
            job.plan = None;
            if let Some(provider) = &mut job.provider {
                provider.plan = None;
                provider.media = None;
            }
            job.link_fallback = None;
            if let Some(ftp) = &mut job.ftp {
                ftp.reset();
            }
            if let Some(hls) = &mut job.hls {
                hls.completed.clear();
                hls.completed_ahead.clear();
            }
            crate::synchronization::restarting(&mut job);
            // The playing file's size and MIME are part of the user's browser
            // selection, not a validator from the discarded transfer.
            if job.tiktok_player.is_none() {
                job.expected_file = None;
            }
            job.integrity.actual = None;
            job.downloaded = 0;
            job.total = None;
            job.error = None;
            job.saved_path = None;
            job.status = Status::Queued;
            job.validate_persisted()?;
            crate::download_file::discard_partial_files(&store.paths, &job)?;
            crate::torrent::discard(store, &job)?;
            store.save_for_start(&job)?;
        }
        Command::Remove(_) => {
            crate::download_file::discard_partial_files(&store.paths, &job)?;
            crate::torrent::discard(store, &job)?;
            store.remove(&job.id)?;
        }
        Command::DeleteFile { path, .. } => {
            anyhow::ensure!(
                job.status == Status::Complete,
                "Only completed files can be deleted"
            );
            anyhow::ensure!(
                job.saved_path.as_ref() == Some(&path),
                "The saved file location changed. Open Delete file again to review it."
            );
            crate::download_file::discard_partial_files(&store.paths, &job)?;
            if job.torrent.is_some() {
                crate::torrent::delete_saved(store, &job, &path)
            } else {
                crate::download_file::delete_completed(&path)
            }
            .with_context(|| format!("Cannot delete {}", job.name))?;
            crate::torrent::forget(store, &job)?;
            store
                .remove(&job.id)
                .context("File deleted, but its history entry could not be removed")?;
        }
        command if command.is_relocation() => {
            relocate_command(store, command, &CancellationToken::new())?
        }
        _ => {}
    }
    Ok(())
}

fn saved_file(job: &Job, verb: &str) -> Result<std::path::PathBuf> {
    anyhow::ensure!(
        job.status == Status::Complete,
        "Only finished downloads can be {verb}"
    );
    job.saved_path
        .clone()
        .context("This download has no saved file")
}

pub(super) fn relocate_command(
    store: &Store,
    command: Command,
    cancel: &CancellationToken,
) -> Result<()> {
    let id = command
        .job_id()
        .context("Missing file operation download")?;
    let job = store.get(id)?.context("Download not found")?;
    match command {
        Command::RenameFile { name, .. } => {
            anyhow::ensure!(
                !name.is_empty() && crate::model::safe_filename(&name) == name,
                "Choose a file name without \\ / : * ? \" < > |, control characters, a trailing dot or space, or a reserved name such as CON"
            );
            let from = saved_file(&job, "renamed")?;
            let to = from.with_file_name(&name);
            anyhow::ensure!(to != from, "The file already has this name");
            crate::file_relocation::relocate(store, &job, to, name, job.directory.clone(), cancel)
        }
        command @ (Command::MoveFile { .. } | Command::MoveFileToChosenFolder { .. }) => {
            let from = saved_file(&job, "moved")?;
            let folder = match command {
                Command::MoveFile { folder, .. } => movable_folder(store, &folder)?,
                Command::MoveFileToChosenFolder { folder, .. } => {
                    anyhow::ensure!(
                        folder.is_absolute() && folder.is_dir(),
                        "Choose an existing destination folder"
                    );
                    crate::download_file::validate_path(&folder)?;
                    crate::download_file::guard_parents(&folder.join("check"))?;
                    folder
                }
                _ => unreachable!(),
            };
            let to = folder.join(from.file_name().context("Missing file name")?);
            anyhow::ensure!(to != from, "The file is already in this folder");
            crate::file_relocation::relocate(store, &job, to, job.name.clone(), folder, cancel)
        }
        _ => anyhow::bail!("Expected a file move or rename"),
    }
}

/// Scripts move files only into the download folder, a category folder, or a
/// folder inside one. Missing folders inside them are created.
fn movable_folder(store: &Store, folder: &std::path::Path) -> Result<std::path::PathBuf> {
    let _existing = store.guard_script_folder(folder)?;
    std::fs::create_dir_all(folder).context("Cannot create the destination folder")?;
    crate::download_file::guard_parents(&folder.join("check"))?;
    Ok(folder.to_owned())
}

// Cancel extra workers in queue order. A cancelled token may belong to an
// individual pause, so never overwrite its ownership with a queue marker.
fn reconcile_workers(store: &Store, active: &HashMap<String, Active>) -> Result<()> {
    if active.is_empty() {
        return Ok(());
    }
    let immediate = store.immediate_downloads()?;
    let limited = |id: &str| {
        active
            .get(id)
            .is_some_and(|worker| !worker.token.is_cancelled())
            && !immediate.iter().any(|now| now == id)
    };
    for queue in store.queues()? {
        let mut keep = if queue.running { queue.max_active } else { 0 };
        for (id, marked) in store.queue_order(&queue.id, limited)? {
            // A no-op UPDATE still claims SQLite's writer. Persist changes to pause
            // ownership before cancelling a worker, including after a limit change.
            let should_mark = keep == 0 || queue.automatic();
            if marked != should_mark {
                store.mark_queue_pause(&id, should_mark)?;
            }
            if keep > 0 {
                keep -= 1;
            } else {
                active[&id].token.cancel();
            }
        }
    }
    Ok(())
}

#[cfg(test)]
pub(super) fn ready_jobs(
    store: &Store,
    active: &HashMap<String, Active>,
    turn: &mut usize,
) -> Result<Vec<(String, Job)>> {
    ready_jobs_at(store, active, turn, jiff::Timestamp::now().as_millisecond())
}

#[cfg(test)]
pub(super) fn ready_jobs_at(
    store: &Store,
    active: &HashMap<String, Active>,
    turn: &mut usize,
    now: i64,
) -> Result<Vec<(String, Job)>> {
    select_jobs(store, active, turn, now, true)
}

pub(super) fn select_jobs(
    store: &Store,
    active: &HashMap<String, Active>,
    turn: &mut usize,
    now: i64,
    check_disk: bool,
) -> Result<Vec<(String, Job)>> {
    store.apply_queue_schedules(now / 1000)?;
    reconcile_workers(store, active)?;
    for id in store.queue_paused_jobs()? {
        if !active.contains_key(&id) {
            store.finish_queue_pause(&id)?;
        }
    }
    let quota_blocked = store.quota_status_at(now / 1000)?.blocked();
    if quota_blocked && !store.has_queued_offline_candidate()? {
        return Ok(Vec::new());
    }
    let eligible = |job: &Job| {
        job.status == Status::Queued
            && job.retry.ready(now)
            && (!quota_blocked || job.can_finalize_offline())
            && job
                .disk_wait
                .as_ref()
                .is_none_or(|wait| check_disk && wait.ready(store, job, now))
    };
    let mut queues = store.queues()?;
    let mut ready = Vec::new();
    let immediate = store.immediate_downloads()?;
    let slots = MAX_ACTIVE.saturating_sub(active.len());
    for id in &immediate {
        if ready.len() == slots {
            break;
        }
        if !active.contains_key(id)
            && let Some(job) = store.get(id)?
            && eligible(&job)
        {
            let queue = store
                .job_queue(id)?
                .context("Download queue no longer exists")?;
            store.mark_queue_pause(id, false)?;
            ready.push((queue, job));
        }
    }
    if queues.is_empty() {
        return Ok(ready);
    }
    let queue_count = queues.len();
    let offset = *turn % queue_count;
    queues.rotate_left(offset);
    let mut candidates = Vec::new();
    for (index, queue) in queues.into_iter().enumerate().filter(|(_, q)| q.running) {
        let count = active
            .values()
            .filter(|worker| worker.queue == queue.id)
            .count();
        let chosen = ready.iter().filter(|(id, _)| id == &queue.id).count();
        let queue_slots = queue.max_active.saturating_sub(count + chosen);
        let jobs = store
            .queued_jobs(&queue.id)?
            .into_iter()
            .filter(|j| eligible(j) && !active.contains_key(&j.id) && !immediate.contains(&j.id))
            .take(queue_slots)
            .collect::<Vec<_>>();
        candidates.push((
            queue.automatic(),
            queue.id,
            jobs.into_iter(),
            (offset + index + 1) % queue_count,
        ));
    }
    // Give every running queue a turn before choosing its next file.
    loop {
        let mut added = false;
        for (automatic, queue, jobs, next_turn) in &mut candidates {
            if ready.len() >= slots {
                return Ok(ready);
            }
            if let Some(job) = jobs.next() {
                // Set before publishing Downloading, so startup can recover even
                // if the process exits between dispatch and worker cancellation.
                store.mark_queue_pause(&job.id, *automatic)?;
                ready.push((queue.clone(), job));
                // Advance only on dispatch, so full-capacity timer ticks cannot
                // keep giving the same queue the next available slot.
                *turn = *next_turn;
                added = true;
            }
        }
        if !added {
            return Ok(ready);
        }
    }
}
