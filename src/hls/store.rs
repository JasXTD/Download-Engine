use super::{Download, Playlist};
use crate::{
    browser_video::{Review, ReviewChoice},
    model::{Job, validate_url},
    store::Store,
};
use anyhow::{Context, Result, ensure};
use rusqlite::{Connection, OptionalExtension, params};
use std::path::Path;

/// The same preview can arrive from a pasted URL or a pending browser review.
pub enum VideoPreview<'a> {
    Stream(&'a super::Inspection, &'a Playlist),
    YouTube(&'a Playlist, &'a crate::youtube::Selection),
    Bilibili(&'a Playlist, &'a crate::bilibili::Selection),
    TikTok(&'a Playlist, &'a crate::tiktok::Selection),
}

pub(crate) fn initialize(conn: &Connection) -> Result<()> {
    conn.execute_batch("CREATE TABLE IF NOT EXISTS hls_previews(request_id TEXT PRIMARY KEY,url TEXT,name TEXT,created INTEGER NOT NULL,source_page TEXT);")?;
    Ok(())
}
impl Store {
    pub fn enqueue_hls(
        &self,
        playlist: &Playlist,
        name: &str,
        folder: Option<&Path>,
        queue: &str,
        request_id: &str,
    ) -> Result<Job> {
        self.enqueue_found_hls(playlist, None, name, folder, queue, request_id)
    }
    /// A stream the browser found on `page`, whose origin is sent as the Referer.
    pub fn enqueue_found_hls(
        &self,
        playlist: &Playlist,
        page: Option<&str>,
        name: &str,
        folder: Option<&Path>,
        queue: &str,
        request_id: &str,
    ) -> Result<Job> {
        self.enqueue_video(
            &Download::new(playlist.clone()),
            page,
            name,
            folder,
            queue,
            request_id,
        )
    }
    /// Save the identity used by the quality preview along with its playlist.
    pub fn enqueue_inspected_hls(
        &self,
        inspection: &super::Inspection,
        playlist: &Playlist,
        name: &str,
        folder: Option<&Path>,
        queue: &str,
        request_id: &str,
    ) -> Result<Job> {
        self.enqueue_video_preview(
            VideoPreview::Stream(inspection, playlist),
            name,
            folder,
            queue,
            request_id,
            None,
        )
        .map(|(job, _)| job)
    }
    pub fn enqueue_youtube(
        &self,
        preview: &crate::youtube::Preview,
        name: &str,
        folder: Option<&Path>,
        queue: &str,
        request_id: &str,
    ) -> Result<Job> {
        self.enqueue_video_preview(
            VideoPreview::YouTube(&preview.playlist, &preview.selection),
            name,
            folder,
            queue,
            request_id,
            None,
        )
        .map(|(job, _)| job)
    }
    pub fn enqueue_bilibili(
        &self,
        preview: &crate::bilibili::Preview,
        name: &str,
        folder: Option<&Path>,
        queue: &str,
        request_id: &str,
    ) -> Result<Job> {
        self.enqueue_video_preview(
            VideoPreview::Bilibili(&preview.playlist, &preview.selection),
            name,
            folder,
            queue,
            request_id,
            None,
        )
        .map(|(job, _)| job)
    }
    pub fn enqueue_tiktok(
        &self,
        preview: &crate::tiktok::Preview,
        name: &str,
        folder: Option<&Path>,
        queue: &str,
        request_id: &str,
    ) -> Result<Job> {
        self.enqueue_tiktok_with_tab_offer(preview, name, folder, queue, request_id, None)
    }
    pub fn enqueue_tiktok_with_tab_offer(
        &self,
        preview: &crate::tiktok::Preview,
        name: &str,
        folder: Option<&Path>,
        queue: &str,
        request_id: &str,
        review_id: Option<&str>,
    ) -> Result<Job> {
        self.enqueue_video_preview(
            VideoPreview::TikTok(&preview.playlist, &preview.selection),
            name,
            folder,
            queue,
            request_id,
            review_id.map(|id| ReviewChoice::Page(id.to_owned())),
        )
        .map(|(job, _)| job)
    }

    /// Save the job and retire its stream together. A mixed review can leave
    /// checked files for a separate confirmation, never an implicit download.
    pub fn enqueue_video_preview(
        &self,
        preview: VideoPreview<'_>,
        name: &str,
        folder: Option<&Path>,
        queue: &str,
        request_id: &str,
        review: Option<ReviewChoice>,
    ) -> Result<(Job, Option<Review>)> {
        let (download, page) = match preview {
            VideoPreview::Stream(inspection, playlist) => {
                ensure!(
                    inspection.source == playlist.source,
                    "The video preview changed"
                );
                let mut download = Download::new(playlist.clone());
                download.user_agent.clone_from(&inspection.user_agent);
                download.browser_relay.clone_from(&inspection.browser_relay);
                download.playlist.public_only |= inspection.public_only;
                (download, inspection.page.as_deref())
            }
            VideoPreview::YouTube(playlist, selection) => {
                let mut download = Download::new(playlist.clone());
                download.version = 5;
                download.youtube = Some(selection.clone());
                (download, None)
            }
            VideoPreview::Bilibili(playlist, selection) => {
                let mut download = Download::new(playlist.clone());
                download.version = 6;
                download.bilibili = Some(selection.clone());
                (download, None)
            }
            VideoPreview::TikTok(playlist, selection) => {
                let mut download = Download::new(playlist.clone());
                download.version = 7;
                download.tiktok = Some(selection.clone());
                (download, None)
            }
        };
        let job = self.video_job(&download, page, name, folder, request_id)?;
        let mut conn = self.connect()?;
        let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let job = crate::queue_store::enqueue_batch_in(&tx, &[job], queue)?.remove(0);
        let remaining = match review {
            Some(choice) => choice.finish(&tx, &job)?,
            None => None,
        };
        tx.commit()?;
        Ok((job, remaining))
    }
    fn enqueue_video(
        &self,
        download: &Download,
        page: Option<&str>,
        name: &str,
        folder: Option<&Path>,
        queue: &str,
        request_id: &str,
    ) -> Result<Job> {
        let job = self.video_job(download, page, name, folder, request_id)?;
        Ok(self.enqueue_batch(&[job], queue)?.remove(0))
    }
    fn video_job(
        &self,
        download: &Download,
        page: Option<&str>,
        name: &str,
        folder: Option<&Path>,
        request_id: &str,
    ) -> Result<Job> {
        download.validate()?;
        let playlist = &download.playlist;
        let video_folder = self
            .download_folders()?
            .category_folder(&self.paths.downloads, crate::categories::Category::Video);
        let mut job = self.new_download(
            &playlist.source,
            Some(name),
            Some(folder.unwrap_or(&video_folder)),
            request_id.into(),
        )?;
        ensure!(
            job.name
                .to_ascii_lowercase()
                .ends_with(&format!(".{}", playlist.output_extension())),
            "Keep the video filename extension shown in the preview"
        );
        job.hls = Some(download.clone());
        job.browser_handoff = page.map(|_| Default::default());
        job.public_only = playlist.public_only;
        job.source_page = page
            .map(|page| validate_url(page).map(|page| page.to_string()))
            .transpose()?;
        job.server_name_pending = false;
        Ok(job)
    }
    /// Browser handoffs only open the desktop preview. They cannot create a
    /// runnable HLS job, choose a filesystem path, or supply segment URLs.
    pub fn request_hls_preview(
        &self,
        request_id: &str,
        url: &str,
        name: Option<&str>,
    ) -> Result<()> {
        self.request_hls_page_preview(request_id, url, name, None)
    }
    pub(crate) fn request_hls_page_preview(
        &self,
        request_id: &str,
        url: &str,
        name: Option<&str>,
        page: Option<&str>,
    ) -> Result<()> {
        let token = request_id
            .strip_prefix("hls:")
            .context("Invalid HLS preview identifier")?;
        crate::model::validate_job_id(token)?;
        let url = validate_url(url)?.to_string();
        let page = page
            .map(validate_url)
            .transpose()?
            .map(|url| url.origin().ascii_serialization());
        ensure!(
            name.is_none_or(|v| v.len() <= 1024),
            "HLS title is too long"
        );
        let mut conn = self.connect()?;
        let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let now = jiff::Timestamp::now().as_second();
        tx.execute("DELETE FROM hls_previews WHERE created < ?1", [now - 86400])?;
        let existing: Option<Option<String>> = tx
            .query_row(
                "SELECT url FROM hls_previews WHERE request_id=?1",
                [request_id],
                |row| row.get(0),
            )
            .optional()?;
        if let Some(existing) = existing {
            ensure!(
                existing.is_none_or(|previous| previous == url),
                "HLS preview identifier belongs to another URL"
            );
            return Ok(());
        }
        let pending: i64 = tx.query_row(
            "SELECT count(*) FROM hls_previews WHERE url IS NOT NULL",
            [],
            |row| row.get(0),
        )?;
        ensure!(
            pending < 10,
            "Review pending HLS videos in Download Engine first"
        );
        crate::store::migrations::require_browser_scope(&tx)?;
        tx.execute(
            "INSERT INTO hls_previews(request_id,url,name,created,source_page) VALUES(?1,?2,?3,?4,?5)",
            params![request_id, url, name, now, page],
        )?;
        tx.commit()?;
        Ok(())
    }
    pub fn next_hls_preview(&self) -> Result<Option<(String, String)>> {
        Ok(self.next_hls_page_preview()?.map(|(id, url, _)| (id, url)))
    }
    pub fn next_hls_page_preview(&self) -> Result<Option<(String, String, Option<String>)>> {
        Ok(self.connect()?.query_row("SELECT request_id,url,source_page FROM hls_previews WHERE url IS NOT NULL AND created >= ?1 ORDER BY created,rowid LIMIT 1",[jiff::Timestamp::now().as_second()-86400],|row| Ok((row.get(0)?,row.get(1)?,row.get(2)?))).optional()?)
    }
    pub fn acknowledge_hls_preview(&self, request_id: &str) -> Result<()> {
        self.connect()?.execute(
            "UPDATE hls_previews SET url=NULL,name=NULL,source_page=NULL WHERE request_id=?1",
            [request_id],
        )?;
        Ok(())
    }
}
