//! Browser media handoffs only create a bounded, expiring desktop review.
use crate::{
    browser_batch::{Destination, Link},
    categories::Category,
    model,
    store::Store,
};
use anyhow::{Context, Result, ensure};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    File,
    Hls,
    Dash,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Item {
    pub url: String,
    /// Alternate entry points for this same video, never additional downloads.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fallback_urls: Vec<String>,
    pub filename: String,
    pub label: String,
    pub kind: Kind,
    pub size: Option<u64>,
}

impl Item {
    pub fn is_generic_video_file(&self) -> bool {
        self.kind == Kind::File && self.filename.eq_ignore_ascii_case("video.mp4")
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct OfferedFile {
    pub url: String,
    pub filename: String,
    pub session: crate::browser_relay::Session,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub post: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub confirm_in_tab: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Receipt {
    New,
    Pending,
    Handled,
}

impl OfferedFile {
    pub(crate) fn validate(&self, page_url: &str) -> Result<reqwest::Url> {
        self.session.validate()?;
        let page = model::validate_url(page_url)?;
        let url = model::validate_url(&self.url)?;
        ensure!(
            self.session.page == page_url
                && self.url == url.as_str()
                && self.session.origins == [url.origin().ascii_serialization()]
                && url.fragment().is_none()
                && self.filename.len() <= 200
                && model::safe_filename(&self.filename) == self.filename
                && self.filename.to_ascii_lowercase().ends_with(".mp4"),
            "Invalid file offered by the browser tab"
        );
        if let Some(post) = &self.post {
            crate::tiktok::validate_offered_post(&page, post)?;
            crate::tiktok::media_url(&self.url)?;
            ensure!(
                page.scheme() == "https"
                    && url.port().is_none()
                    && self.filename
                        == format!("TikTok {}.mp4", post.rsplit('/').next().unwrap_or_default()),
                "Invalid TikTok download offer"
            );
        } else {
            ensure!(
                !self.confirm_in_tab
                    && page.origin() == url.origin()
                    && !matches!(
                        page.host_str(),
                        Some("www.tiktok.com" | "tiktok.com" | "m.tiktok.com")
                    ),
                "The download must belong to this website"
            );
        }
        Ok(url)
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Review {
    /// An exact site-offered export. Only the separate desktop approval consumes it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offered_file: Option<OfferedFile>,
    /// Canonical permalink supplied by a verified TikTok player button.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tiktok_post_fallback: Option<String>,
    /// The clicked post whose player was matched to one observed MP4.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tiktok_playing_post: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub browser_relay: Option<crate::browser_relay::Session>,
    /// Browser identity for anonymous HLS/DASH requests; never login headers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_agent: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub single_connection: bool,
    /// Set by site readers; preserved in the pending review until selection.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub public_only: bool,
    pub page_url: String,
    pub page_title: String,
    pub items: Vec<Item>,
    pub truncated: bool,
}

#[derive(Clone, Debug)]
pub struct Pending {
    pub id: String,
    pub review: Review,
    /// A stream was queued already. Only the separately checked files remain.
    pub remaining_files: bool,
    /// A failed queued lookup already tried this post. Show its tab offer directly.
    pub failed_transfer_queue: Option<String>,
}

/// The desktop's choice, attached to the original browser receipt until the
/// queue transaction commits. File indices refer to the unfiltered review.
pub enum ReviewChoice {
    Page(String),
    Stream {
        id: String,
        index: usize,
        files: Vec<usize>,
    },
}

fn clean_text(value: &str) -> String {
    value
        .chars()
        .filter(|c| {
            !c.is_control()
                && !matches!(c,
        '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
        .take(200)
        .collect::<String>()
        .trim()
        .to_owned()
}

/// A page or an advert can call any file a video. The end of the name decides what opens
/// it, so a file found this way always ends in an audio or video type.
fn media_filename(name: &str) -> String {
    let name = model::safe_filename(name);
    match Category::from_filename(&name) {
        Category::Music | Category::Video => name,
        _ => model::safe_filename(&format!("{name}.mp4")),
    }
}

fn dailymotion_stream_matches(page: &str, value: &str) -> bool {
    let Ok(page) = model::validate_url(page) else {
        return false;
    };
    let Ok(url) = model::validate_url(value) else {
        return false;
    };
    if page.scheme() != "https"
        || page.port().is_some()
        || !matches!(
            page.host_str(),
            Some("dailymotion.com" | "www.dailymotion.com")
        )
        || url.scheme() != "https"
        || url.port().is_some()
        || value.len() > 4096
    {
        return false;
    }
    let path = page.path().strip_suffix('/').unwrap_or(page.path());
    let Some(id) = path
        .strip_prefix("/video/")
        .or_else(|| path.strip_prefix("/embed/video/"))
    else {
        return false;
    };
    if id.contains('/') {
        return false;
    }
    let id = id.split('_').next().unwrap_or_default();
    if !(2..=31).contains(&id.len())
        || !id.starts_with('x')
        || !id
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
    {
        return false;
    }
    let host = url.host_str().unwrap_or_default();
    if matches!(
        host,
        "dmxleo.dailymotion.com" | "cdndirector.dailymotion.com"
    ) {
        return url.path() == format!("/cdn/manifest/video/{id}.m3u8");
    }
    if host != "dmcdn.net" && !host.ends_with(".dmcdn.net") {
        return false;
    }
    let Ok(asset) = u64::from_str_radix(&id[1..], 36) else {
        return false;
    };
    if asset == 0 || asset > 9_007_199_254_740_991 {
        return false;
    }
    // Mirror the extension's strict CDN identity check. Unknown layouts and
    // other videos must never be silently substituted for the selected video.
    let parts: Vec<_> = url.path().rsplit('/').take(6).collect();
    parts.len() == 6
        && parts[0] == "manifest.m3u8"
        && !parts[1].is_empty()
        && parts[1].bytes().all(|c| c.is_ascii_digit())
        && !parts[2].is_empty()
        && parts[2]
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
        && parts[3] == asset.to_string()
        && parts[4] == "fmp4"
        && matches!(parts[5], "video" | "cloud")
}

impl Review {
    pub fn is_single_tiktok_offer(&self) -> bool {
        self.offered_file.as_ref().is_some_and(|f| f.post.is_some())
            && self.items.is_empty()
            && self.tiktok_post_fallback.is_none()
            && self.tiktok_playing_post.is_none()
            && self.browser_relay.is_none()
            && self.user_agent.is_none()
            && !self.single_connection
            && !self.truncated
    }

    pub fn page_reader_applies(&self) -> bool {
        !self
            .tiktok_post_fallback
            .as_deref()
            .is_some_and(|post| crate::tiktok::different_post_under_modal(&self.page_url, post))
    }

    pub fn generic_file_list_post(&self) -> Option<&str> {
        let post = self.tiktok_post_fallback.as_deref()?;
        (self.items.is_empty()
            || self.items.iter().all(|item| item.kind == Kind::File)
                && self.items.iter().any(Item::is_generic_video_file))
        .then_some(post)
    }

    pub(crate) fn normalized(&self) -> Result<Self> {
        model::validate_browser_user_agent(self.user_agent.as_deref())?;
        if let Some(file) = &self.offered_file {
            ensure!(
                !self.public_only,
                "Public-only reviews cannot use a browser session"
            );
            file.validate(&self.page_url)?;
            if let Some(post) = self
                .tiktok_playing_post
                .as_ref()
                .or(self.tiktok_post_fallback.as_ref())
            {
                ensure!(
                    file.post.as_ref() == Some(post),
                    "The tab offered a different post"
                );
            }
        }
        if let Some(session) = &self.browser_relay {
            session.validate()?;
            ensure!(
                !self.public_only && session.page == self.page_url,
                "Invalid browser video transport context"
            );
        }
        ensure!(self.items.len() <= 1000, "Too many videos in this review");
        ensure!(self.page_title.len() <= 2048, "The page title is too long");
        let mut review = self.clone();
        let page = model::validate_url(&self.page_url)?;
        if self.offered_file.is_some() && crate::tiktok::is_browser_feed(&page) {
            ensure!(
                self.is_single_tiktok_offer(),
                "A TikTok feed offer must identify one file"
            );
        }
        if let Some(post) = self.tiktok_playing_post.as_deref() {
            crate::tiktok::validate_browser_post(&page, post)?;
            ensure!(
                page.scheme() == "https"
                    && !self.public_only
                    && self.single_connection
                    && !self.truncated
                    && self.tiktok_post_fallback.is_none()
                    && self.user_agent.is_none(),
                "Invalid TikTok player context"
            );
            let [file] = self.items.as_slice() else {
                anyhow::bail!("The TikTok player must identify exactly one file");
            };
            let media = crate::tiktok::media_url(&file.url)?;
            let session = self
                .browser_relay
                .as_ref()
                .context("Missing connection to the playing video")?;
            ensure!(
                file.kind == Kind::File
                    && file.fallback_urls.is_empty()
                    && media.port().is_none()
                    && !file.url.contains('#')
                    && session.origins == [media.origin().ascii_serialization()]
                    && file
                        .size
                        .is_some_and(|size| (1..=crate::hls::MAX_PART_BYTES).contains(&size))
                    && file.filename
                        == format!("TikTok {}.mp4", post.rsplit('/').next().unwrap_or_default()),
                "Invalid TikTok player file"
            );
        }
        if let Some(post) = self.tiktok_post_fallback.as_deref() {
            ensure!(
                !self.public_only && !self.single_connection,
                "Invalid TikTok post fallback context"
            );
            crate::tiktok::validate_browser_post(&page, post)?;
        }
        review.page_url = page.to_string();
        review.page_title = clean_text(&self.page_title);
        let mut seen = HashSet::new();
        for item in &mut review.items {
            item.url = model::validate_url(&item.url)?.to_string();
            ensure!(item.fallback_urls.len() <= 4, "Too many video alternatives");
            if !item.fallback_urls.is_empty() {
                ensure!(
                    item.kind == Kind::Hls
                        && dailymotion_stream_matches(&review.page_url, &item.url),
                    "Invalid video alternatives"
                );
                let mut alternatives = HashSet::from([item.url.clone()]);
                for url in &mut item.fallback_urls {
                    *url = model::validate_url(url)?.to_string();
                    ensure!(
                        dailymotion_stream_matches(&review.page_url, url)
                            && alternatives.insert(url.clone()),
                        "Invalid video alternatives"
                    );
                }
            }
            ensure!(
                seen.insert(item.url.clone()),
                "Duplicate video in this review"
            );
            ensure!(
                item.filename.len() <= 1024 && item.label.len() <= 2048,
                "Video details are too long"
            );
            ensure!(
                item.size
                    .is_none_or(|size| size > 0 && size <= 9_007_199_254_740_991),
                "Invalid video size"
            );
            ensure!(
                item.kind != Kind::File || !crate::hls::is_playlist_url(&item.url),
                "Video streams need a quality preview"
            );
            // A site reader may list files of any type.
            item.filename = if item.kind == Kind::File && !self.public_only {
                media_filename(&item.filename)
            } else {
                model::safe_filename(&item.filename)
            };
            item.label = clean_text(&item.label);
        }
        ensure!(
            serde_json::to_vec(&review)?.len() <= 850_000,
            "This video review is too large"
        );
        Ok(review)
    }
}

fn token(id: &str) -> Result<&str> {
    let token = id
        .strip_prefix("video:")
        .context("Invalid video review identifier")?;
    model::validate_job_id(token)?;
    Ok(token)
}

pub(crate) fn initialize(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS browser_video_reviews(
        request_id TEXT PRIMARY KEY, fingerprint BLOB NOT NULL CHECK(length(fingerprint)=32),
        data TEXT, job_ids TEXT, created INTEGER NOT NULL);",
    )?;
    Ok(())
}

pub(crate) fn upgrade(conn: &Connection) -> Result<()> {
    // Keep the JSON usable by an already-running desktop from before the host update.
    crate::store::add_column(
        conn,
        "browser_video_reviews",
        "tiktok_post_fallback",
        "TEXT",
    )?;
    crate::store::add_column(conn, "browser_video_reviews", "tiktok_playing_post", "TEXT")?;
    crate::store::add_column(conn, "browser_video_reviews", "offered_file", "TEXT")?;
    crate::store::add_column(conn, "browser_video_reviews", "transfer_job", "TEXT")?;
    crate::store::add_column(conn, "browser_video_reviews", "queued_tab_offer", "TEXT")?;
    conn.execute_batch(
        "CREATE TRIGGER IF NOT EXISTS clear_browser_video_fallback AFTER UPDATE OF data ON browser_video_reviews
         WHEN NEW.data IS NULL AND NEW.tiktok_post_fallback IS NOT NULL
         BEGIN UPDATE browser_video_reviews SET tiktok_post_fallback=NULL WHERE request_id=NEW.request_id; END;
         CREATE TRIGGER IF NOT EXISTS clear_browser_playing_post AFTER UPDATE OF data ON browser_video_reviews
         WHEN NEW.data IS NULL AND NEW.tiktok_playing_post IS NOT NULL
         BEGIN UPDATE browser_video_reviews SET tiktok_playing_post=NULL WHERE request_id=NEW.request_id; END;
         CREATE TRIGGER IF NOT EXISTS clear_browser_offered_file AFTER UPDATE OF data ON browser_video_reviews
         WHEN NEW.data IS NULL AND NEW.offered_file IS NOT NULL
         BEGIN UPDATE browser_video_reviews SET offered_file=NULL WHERE request_id=NEW.request_id; END;"
    )?;
    Ok(())
}

fn prune(conn: &Connection) -> Result<()> {
    let now = jiff::Timestamp::now().as_second();
    // Keep only a digest after review/expiry, so receipt retries need no URLs.
    conn.execute(
        "DELETE FROM browser_video_reviews WHERE created < ?1",
        [now - 86400],
    )?;
    conn.execute(
        "UPDATE browser_video_reviews SET data=NULL WHERE data IS NOT NULL AND created < ?1",
        [now - 1800],
    )?;
    conn.execute(
        "UPDATE browser_video_reviews SET queued_tab_offer=NULL WHERE queued_tab_offer IS NOT NULL
         AND (json_extract(queued_tab_offer,'$.session.expires') <= ?1 OR NOT EXISTS
          (SELECT 1 FROM jobs WHERE id=transfer_job AND json_extract(data,'$.status') <> 'complete'))",
        [now],
    )?;
    Ok(())
}

/// Move only the exact site's offer out of the ordinary review when its job is inserted.
/// A native-host retry or an older desktop must not replay the original handoff.
fn hold_tab_offer(conn: &Connection, id: &str, job: &model::Job) -> Result<bool> {
    token(id)?;
    let offered: Option<String> = conn.query_row(
        "SELECT offered_file FROM browser_video_reviews WHERE request_id=?1 AND data IS NOT NULL",
        [id], |r| r.get(0),
    ).optional()?.flatten();
    let Some(offered) = offered else {
        return Ok(false);
    };
    let file: OfferedFile = serde_json::from_str(&offered)?;
    if file.post.is_none() {
        return Ok(false);
    }
    file.validate(&file.session.page)?;
    let selected = job
        .hls
        .as_ref()
        .and_then(|h| h.tiktok.as_ref())
        .context("Missing TikTok selection")?;
    ensure!(
        !job.public_only
            && file.post.as_deref().and_then(|p| p.rsplit('/').next())
                == Some(selected.video_id.as_str()),
        "The tab offered a different post"
    );
    conn.execute(
        "UPDATE browser_video_reviews SET transfer_job=?2,queued_tab_offer=offered_file,data=NULL WHERE request_id=?1",
        params![id, job.id],
    )?;
    Ok(true)
}

impl ReviewChoice {
    /// Called inside the job insertion transaction. A failed save leaves the
    /// original review intact. A lost reply can only replay the same job.
    pub(crate) fn finish(&self, conn: &Connection, job: &model::Job) -> Result<Option<Review>> {
        let id = match self {
            Self::Page(id) | Self::Stream { id, .. } => id,
        };
        token(id)?;
        prune(conn)?;
        let (data, previous) = conn
            .query_row(
                "SELECT data,transfer_job FROM browser_video_reviews WHERE request_id=?1",
                [id],
                |r| {
                    Ok((
                        r.get::<_, Option<String>>(0)?,
                        r.get::<_, Option<String>>(1)?,
                    ))
                },
            )
            .optional()?
            .context("This video review is no longer available")?;
        if let Some(previous) = previous {
            ensure!(previous == job.id, "This video review was already used");
            return data
                .as_deref()
                .map(serde_json::from_str)
                .transpose()
                .map_err(Into::into);
        }
        let data =
            data.context("This video review expired. Find videos again from the browser.")?;
        let download = job.hls.as_ref().context("Missing video preview")?;
        let remaining = match self {
            Self::Page(_) => {
                if download.tiktok.is_some() && hold_tab_offer(conn, id, job)? {
                    return Ok(None);
                }
                None
            }
            Self::Stream { index, files, .. } => {
                let mut review = serde_json::from_str::<Review>(&data)?.normalized()?;
                let stream = review
                    .items
                    .get(*index)
                    .context("Invalid video selection")?;
                ensure!(
                    stream.kind != Kind::File
                        && (stream.url == job.url || stream.fallback_urls.contains(&job.url))
                        && job.source_page.as_deref() == Some(review.page_url.as_str())
                        && (!review.public_only || job.public_only)
                        && (download.browser_relay.is_none()
                            || download.browser_relay == review.browser_relay),
                    "The video preview changed"
                );
                if files.is_empty() {
                    None
                } else {
                    // Keep only checked direct files, never a second copy of
                    // the stream, its session, or any browser authorization.
                    ensure!(files.len() <= review.items.len(), "Invalid video selection");
                    let mut seen = HashSet::new();
                    let mut items = Vec::new();
                    for &i in files {
                        ensure!(seen.insert(i), "Duplicate video selection");
                        let item = review.items.get(i).context("Invalid video selection")?;
                        ensure!(item.kind == Kind::File, "Select video files to download");
                        items.push(item.clone());
                    }
                    review.items = items;
                    review.browser_relay = None;
                    review.user_agent = None;
                    review.truncated = false;
                    Some(review.normalized()?)
                }
            }
        };
        conn.execute(
            "UPDATE browser_video_reviews SET data=?2,transfer_job=?3,tiktok_post_fallback=NULL,
             tiktok_playing_post=NULL,offered_file=NULL WHERE request_id=?1",
            params![
                id,
                remaining.as_ref().map(serde_json::to_string).transpose()?,
                job.id
            ],
        )?;
        Ok(remaining)
    }
}

fn failed_transfer_offer(conn: &Connection, id: Option<&str>) -> Result<Option<Pending>> {
    let row = conn.query_row(
        "SELECT r.request_id,r.queued_tab_offer,json_extract(j.data,'$.name'),q.queue_id,
                json_extract(j.data,'$.hls.tiktok.video_id')
         FROM browser_video_reviews r JOIN jobs j ON j.id=r.transfer_job
         JOIN job_queues q ON q.job_id=j.id
         WHERE r.queued_tab_offer IS NOT NULL AND (?1 IS NULL OR r.request_id=?1)
           AND json_extract(j.data,'$.status')='failed' AND json_extract(j.data,'$.hls.tiktok_refresh_challenged')=1
           AND NOT coalesce(json_extract(j.data,'$.public_only'),0)
           AND json_extract(r.queued_tab_offer,'$.session.expires')>?2
         ORDER BY r.created,r.rowid LIMIT 1",
        params![id, jiff::Timestamp::now().as_second()],
        |r| Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get(2)?,r.get(3)?,r.get::<_,String>(4)?)),
    ).optional()?;
    let Some((id, offered, name, queue, selected)) = row else {
        return Ok(None);
    };
    token(&id)?;
    let file: OfferedFile = serde_json::from_str(&offered)?;
    ensure!(
        file.post.as_deref().and_then(|p| p.rsplit('/').next()) == Some(selected.as_str()),
        "The tab offered a different post"
    );
    let review = Review {
        page_url: file.session.page.clone(),
        page_title: name,
        offered_file: Some(file),
        items: Vec::new(),
        tiktok_post_fallback: None,
        tiktok_playing_post: None,
        browser_relay: None,
        user_agent: None,
        single_connection: false,
        public_only: false,
        truncated: false,
    };
    Ok(Some(Pending {
        id,
        remaining_files: false,
        review: review.normalized()?,
        failed_transfer_queue: Some(queue),
    }))
}

impl Store {
    pub fn request_browser_video_review(&self, id: &str, review: &Review) -> Result<bool> {
        Ok(self.record_browser_video_review(id, review)? != Receipt::Handled)
    }

    pub(crate) fn record_browser_video_review(
        &self,
        id: &str,
        request: &Review,
    ) -> Result<Receipt> {
        token(id)?;
        let mut review = request.normalized()?;
        let post = review.tiktok_post_fallback.take();
        let playing = review.tiktok_playing_post.take();
        let offered = review
            .offered_file
            .take()
            .map(|file| serde_json::to_string(&file))
            .transpose()?;
        let data = serde_json::to_string(&review)?;
        let fingerprint_for = |data: &str| {
            let mut digest = Sha256::new();
            digest.update(data.as_bytes());
            if let Some(post) = &post {
                digest.update([0]);
                digest.update(post.as_bytes());
            }
            if let Some(post) = &playing {
                digest.update(b"\0playing\0");
                digest.update(post.as_bytes());
            }
            if let Some(file) = &offered {
                digest.update(b"\0offered\0");
                digest.update(file.as_bytes());
            }
            digest.finalize()
        };
        let fingerprint = fingerprint_for(&data);
        let mut conn = self.connect()?;
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        prune(&tx)?;
        let existing: Option<(Vec<u8>, bool)> = tx.query_row(
            "SELECT fingerprint,data IS NOT NULL FROM browser_video_reviews WHERE request_id=?1",
            [id], |row| Ok((row.get(0)?,row.get(1)?))).optional()?;
        if let Some((previous, pending)) = existing {
            let mut expected = fingerprint;
            if previous != expected.as_slice() && !review.public_only {
                // Older hosts sanitized the original names without enforcing a
                // media suffix. Recreate those names only for receipt matching.
                for (item, original) in review.items.iter_mut().zip(&request.items) {
                    if item.kind == Kind::File {
                        item.filename = model::safe_filename(&original.filename);
                    }
                }
                expected = fingerprint_for(&serde_json::to_string(&review)?);
            }
            ensure!(
                previous == expected.as_slice(),
                "Video review identifier belongs to another selection"
            );
            tx.commit()?;
            return Ok(if pending {
                Receipt::Pending
            } else {
                Receipt::Handled
            });
        }
        let pending: i64 = tx.query_row(
            "SELECT count(*) FROM browser_video_reviews WHERE data IS NOT NULL",
            [],
            |row| row.get(0),
        )?;
        ensure!(
            pending < 10,
            "Review pending videos in Download Engine first"
        );
        crate::store::migrations::require_browser_scope(&tx)?;
        tx.execute("INSERT INTO browser_video_reviews(request_id,fingerprint,data,created,tiktok_post_fallback,tiktok_playing_post,offered_file) VALUES(?1,?2,?3,?4,?5,?6,?7)",
            params![id,&fingerprint[..],data,jiff::Timestamp::now().as_second(),post,playing,offered])?;
        tx.commit()?;
        Ok(Receipt::New)
    }

    pub fn next_browser_video_review(&self) -> Result<Option<Pending>> {
        let conn = self.connect()?;
        prune(&conn)?;
        let row = conn.query_row(
            "SELECT request_id,data,tiktok_post_fallback,tiktok_playing_post,offered_file,transfer_job IS NOT NULL FROM browser_video_reviews WHERE data IS NOT NULL ORDER BY created,rowid LIMIT 1", [],
            |row| Ok((row.get::<_,String>(0)?,row.get::<_,String>(1)?,row.get(2)?,row.get(3)?,row.get::<_,Option<String>>(4)?,row.get(5)?))).optional()?;
        if let Some((id, data, post, playing, offered, remaining_files)) = row {
            token(&id)?;
            let mut review: Review = serde_json::from_str(&data)?;
            review.tiktok_post_fallback = post;
            review.tiktok_playing_post = playing;
            review.offered_file = offered.as_deref().map(serde_json::from_str).transpose()?;
            Ok(Some(Pending {
                id,
                remaining_files,
                review: review.normalized()?,
                failed_transfer_queue: None,
            }))
        } else {
            failed_transfer_offer(&conn, None)
        }
    }

    pub fn dismiss_browser_video_review(&self, id: &str) -> Result<()> {
        token(id)?;
        self.connect()?.execute(
            "UPDATE browser_video_reviews SET data=NULL,queued_tab_offer=NULL WHERE request_id=?1",
            [id],
        )?;
        Ok(())
    }

    /// An idle connection can still belong to a pending review or a resumable
    /// job. Only acknowledge receipts this profile has actually finished.
    pub(crate) fn released_video_reviews(&self, ids: &[String]) -> Result<Vec<String>> {
        ensure!((1..=64).contains(&ids.len()), "Invalid video review count");
        let conn = self.connect()?;
        prune(&conn)?;
        let mut released = conn.prepare(
            "SELECT EXISTS(
                SELECT 1 FROM browser_video_reviews r
                WHERE request_id=?1 AND data IS NULL AND queued_tab_offer IS NULL
                  AND NOT EXISTS (
                    SELECT 1 FROM jobs j WHERE j.id=r.transfer_job
                      AND json_extract(j.data,'$.hls.browser_relay') IS NOT NULL
                      AND json_extract(j.data,'$.status') IS NOT 'complete'
                  )
                  AND NOT EXISTS (
                    SELECT 1 FROM json_each(r.job_ids) ids JOIN jobs j ON j.id=ids.value
                    WHERE json_extract(j.data,'$.status') IS NOT 'complete'
                      AND (json_extract(j.data,'$.tab_file') IS NOT NULL
                           OR json_extract(j.data,'$.tiktok_player') IS NOT NULL)
                  )
            )",
        )?;
        let mut result = Vec::new();
        for id in ids {
            token(id)?;
            if released.query_row([id], |row| row.get::<_, bool>(0))? {
                result.push(id.clone());
            }
        }
        Ok(result)
    }

    /// A stream review remains available until explicitly dismissed or queued.
    /// Still validate expiry, origin and selection against the stored receipt on each visit.
    pub fn preview_browser_video_stream(&self, id: &str, index: usize) -> Result<Item> {
        token(id)?;
        let mut conn = self.connect()?;
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        prune(&tx)?;
        let data: String = tx
            .query_row(
                "SELECT data FROM browser_video_reviews WHERE request_id=?1 AND data IS NOT NULL",
                [id],
                |row| row.get(0),
            )
            .optional()?
            .context("This video review expired. Find videos again from the browser.")?;
        let review: Review = serde_json::from_str(&data)?;
        let review = review.normalized()?;
        let item = review.items.get(index).context("Invalid video selection")?;
        ensure!(
            item.kind != Kind::File,
            "Select a video stream to choose its quality"
        );
        let item = item.clone();
        tx.commit()?;
        Ok(item)
    }

    /// Queue only the explicitly selected direct files and consume their review
    /// in the same transaction. HLS/DASH must use the desktop quality picker.
    pub fn add_browser_video_selection(
        &self,
        id: &str,
        indices: &[usize],
        queue: &str,
        destination: Destination,
    ) -> Result<Vec<String>> {
        self.queue_video_files(id, Some(indices), queue, destination)
    }

    pub fn approve_tab_download(
        &self,
        id: &str,
        queue: &str,
        destination: Destination,
    ) -> Result<Vec<String>> {
        self.queue_video_files(id, None, queue, destination)
    }

    fn queue_video_files(
        &self,
        id: &str,
        selection: Option<&[usize]>,
        queue: &str,
        destination: Destination,
    ) -> Result<Vec<String>> {
        let batch = format!("batch:{}", token(id)?);
        let mut conn = self.connect()?;
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        prune(&tx)?;
        let (data, receipt, playing, offered) = tx
            .query_row(
                "SELECT data,job_ids,tiktok_playing_post,offered_file FROM browser_video_reviews WHERE request_id=?1",
                [id],
                |row| Ok((row.get::<_,Option<String>>(0)?, row.get::<_,Option<String>>(1)?, row.get(2)?, row.get::<_,Option<String>>(3)?)),
            )
            .optional()?
            .context("This video review is no longer available")?;
        if let Some(receipt) = receipt {
            return Ok(serde_json::from_str(&receipt)?);
        }
        let review = if let Some(data) = data {
            let mut review: Review = serde_json::from_str(&data)?;
            review.tiktok_playing_post = playing;
            review.offered_file = offered.as_deref().map(serde_json::from_str).transpose()?;
            review.normalized()?
        } else {
            ensure!(selection.is_none(), "Choose the file offered by this tab");
            failed_transfer_offer(&tx, Some(id))?
                .context("This video review expired. Find videos again from the browser.")?
                .review
        };
        let offered = if selection.is_none() {
            let file = review
                .offered_file
                .as_ref()
                .context("This tab did not offer a download")?;
            file.session.allows(&file.validate(&review.page_url)?)?;
            Some(file)
        } else {
            None
        };
        let mut selected = HashSet::new();
        let links = if let Some(file) = offered {
            vec![Link {
                url: file.url.clone(),
                filename: Some(file.filename.clone()),
            }]
        } else {
            let indices = selection.unwrap_or_default();
            ensure!(
                !indices.is_empty() && indices.len() <= review.items.len(),
                "Select video files to download"
            );
            indices
                .iter()
                .map(|index| {
                    ensure!(selected.insert(*index), "Duplicate video selection");
                    let item = review
                        .items
                        .get(*index)
                        .context("Invalid video selection")?;
                    ensure!(
                        item.kind == Kind::File,
                        "Choose a quality before downloading a stream"
                    );
                    Ok(Link {
                        url: item.url.clone(),
                        filename: Some(item.filename.clone()),
                    })
                })
                .collect::<Result<Vec<_>>>()?
        };
        // Video servers often check that requests come from their own pages.
        let ids = self.enqueue_browser_batch_in(
            &tx,
            &batch,
            &links,
            if review.public_only {
                crate::browser_batch::BatchSource::Reader(&review.page_url)
            } else {
                crate::browser_batch::BatchSource::Video(&review.page_url)
            },
            queue,
            destination,
        )?;
        if review.single_connection || offered.is_some() {
            crate::store::migrations::require_version(&tx, 12)?;
            for job in &ids {
                tx.execute("UPDATE jobs SET data=json_set(data,'$.single_connection',json('true')) WHERE id=?1", [job])?;
            }
        }
        if let Some(file) = offered {
            crate::store::migrations::require_version(
                &tx,
                crate::store::migrations::TAB_FILE_VERSION,
            )?;
            tx.execute(
                "UPDATE jobs SET data=json_set(data,'$.tab_file',json(?1)) WHERE id=?2",
                params![serde_json::to_string(file)?, ids[0]],
            )?;
        } else if review.tiktok_playing_post.is_some() {
            let item = &review.items[0];
            let session = review
                .browser_relay
                .as_ref()
                .context("Missing connection to the playing video")?;
            session.allows(&crate::tiktok::media_url(&item.url)?)?;
            let expected = crate::capture::ExpectedFile::browser(
                item.size.context("Missing TikTok player file size")?,
                "video/mp4",
            )?;
            crate::store::migrations::require_version(
                &tx,
                crate::store::migrations::TIKTOK_PLAYER_VERSION,
            )?;
            tx.execute("UPDATE jobs SET data=json_set(data,'$.tiktok_player',json(?1),'$.expected_file',json(?2)) WHERE id=?3",
                params![serde_json::to_string(session)?,serde_json::to_string(&expected)?,ids[0]])?;
        }
        tx.execute(
            "UPDATE browser_video_reviews SET data=NULL,queued_tab_offer=NULL,job_ids=?2 WHERE request_id=?1",
            params![id, serde_json::to_string(&ids)?],
        )?;
        tx.commit()?;
        Ok(ids)
    }
}
