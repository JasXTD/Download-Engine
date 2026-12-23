//! Shared progress and failure handling for range and media workers.
use crate::{model::Job, retry, store::Store};
use anyhow::Result;
use std::{
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};
use tokio::{
    task::JoinSet,
    time::{Interval, MissedTickBehavior},
};
use tokio_util::sync::CancellationToken;

pub(crate) struct WorkerGroup<T> {
    pub(crate) cancel: CancellationToken,
    pub(crate) progress: Arc<AtomicU64>,
    pub(crate) tasks: JoinSet<T>,
    tick: Interval,
    error: Option<anyhow::Error>,
}

impl<T: 'static> WorkerGroup<T> {
    pub(crate) fn new(job: &Job, cancel: &CancellationToken) -> Self {
        let mut tick = tokio::time::interval(Duration::from_millis(500));
        tick.set_missed_tick_behavior(MissedTickBehavior::Skip);
        Self {
            cancel: cancel.child_token(),
            progress: Arc::new(AtomicU64::new(job.downloaded)),
            tasks: JoinSet::new(),
            tick,
            error: None,
        }
    }

    /// Stop scheduling after a failure. Keep joining workers so writes finish and
    /// a later permanent error can still take precedence over a retryable one.
    pub(crate) fn fail(&mut self, error: anyhow::Error) {
        retry::merge_error(&mut self.error, error);
        self.cancel.cancel();
    }

    /// Keep saving progress while waiting for a slot. Even after cancellation,
    /// drain every worker so no buffered write outlives the paused or retry state.
    pub(crate) async fn join_next(
        &mut self,
        store: &Store,
        job: &mut Job,
        update: impl Fn(&mut Job),
    ) -> Option<T> {
        while !self.tasks.is_empty() {
            tokio::select! {
                _ = self.tick.tick() => self.checkpoint(store, job, &update).await,
                result = self.tasks.join_next() => match result? {
                    Ok(value) => return Some(value),
                    Err(error) => self.fail(error.into()),
                },
            }
        }
        None
    }

    async fn checkpoint(&mut self, store: &Store, job: &mut Job, update: impl FnOnce(&mut Job)) {
        let downloaded = self.progress.load(Ordering::Relaxed);
        if downloaded == job.downloaded {
            return;
        }
        job.downloaded = downloaded;
        update(job);
        if let Err(error) = store.checkpoint(job).await {
            self.fail(error);
        }
        // Avoid catch-up writes after a slow commit. The caller saves terminal state.
        self.tick.reset();
    }

    pub(crate) fn finish(self) -> Result<bool> {
        if let Some(error) = self.error {
            return Err(error);
        }
        Ok(!self.cancel.is_cancelled())
    }
}
