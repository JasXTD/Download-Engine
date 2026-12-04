//! Browser media handoffs only create a bounded, expiring desktop review.
use crate::{
    browser_batch::{Destination, Link},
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
pub struct Review {
    /// Canonical permalink supplied by a verified TikTok player button.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tiktok_post_fallback: Option<String>,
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
    pub fn page_reader_applies(&self) -> bool {
        !self
            .tiktok_post_fallback
            .as_deref()
            .is_some_and(|post| crate::tiktok::different_post_under_modal(&self.page_url, post))
    }

    pub fn generic_file_list_post(&self) -> Option<&str> {
        let post = self.tiktok_post_fallback.as_deref()?;
        (self.items.iter().all(|item| item.kind == Kind::File)
            && self.items.iter().any(Item::is_generic_video_file))
        .then_some(post)
    }

    pub(crate) fn normalized(&self) -> Result<Self> {
        model::validate_browser_user_agent(self.user_agent.as_deref())?;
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
            item.filename = model::safe_filename(&item.filename);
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
    conn.execute_batch(
        "CREATE TRIGGER IF NOT EXISTS clear_browser_video_fallback AFTER UPDATE OF data ON browser_video_reviews
         WHEN NEW.data IS NULL AND NEW.tiktok_post_fallback IS NOT NULL
         BEGIN UPDATE browser_video_reviews SET tiktok_post_fallback=NULL WHERE request_id=NEW.request_id; END;"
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
    Ok(())
}

impl Store {
    pub fn request_browser_video_review(&self, id: &str, review: &Review) -> Result<bool> {
        token(id)?;
        let mut review = review.normalized()?;
        let post = review.tiktok_post_fallback.take();
        let data = serde_json::to_string(&review)?;
        let mut digest = Sha256::new();
        digest.update(data.as_bytes());
        if let Some(post) = &post {
            digest.update([0]);
            digest.update(post.as_bytes());
        }
        let fingerprint = digest.finalize();
        let mut conn = self.connect()?;
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        prune(&tx)?;
        let existing: Option<(Vec<u8>, bool)> = tx.query_row(
            "SELECT fingerprint,data IS NOT NULL FROM browser_video_reviews WHERE request_id=?1",
            [id], |row| Ok((row.get(0)?,row.get(1)?))).optional()?;
        if let Some((previous, pending)) = existing {
            ensure!(
                previous.as_slice() == &fingerprint[..],
                "Video review identifier belongs to another selection"
            );
            tx.commit()?;
            return Ok(pending);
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
        tx.execute("INSERT INTO browser_video_reviews(request_id,fingerprint,data,created,tiktok_post_fallback) VALUES(?1,?2,?3,?4,?5)",
            params![id,&fingerprint[..],data,jiff::Timestamp::now().as_second(),post])?;
        tx.commit()?;
        Ok(true)
    }

    pub fn next_browser_video_review(&self) -> Result<Option<Pending>> {
        let conn = self.connect()?;
        prune(&conn)?;
        let row: Option<(String,String,Option<String>)> = conn.query_row(
            "SELECT request_id,data,tiktok_post_fallback FROM browser_video_reviews WHERE data IS NOT NULL ORDER BY created,rowid LIMIT 1", [],
            |row| Ok((row.get(0)?,row.get(1)?,row.get(2)?))).optional()?;
        row.map(|(id, data, post)| {
            token(&id)?;
            let mut review: Review = serde_json::from_str(&data)?;
            review.tiktok_post_fallback = post;
            Ok(Pending {
                id,
                review: review.normalized()?,
            })
        })
        .transpose()
    }

    pub fn dismiss_browser_video_review(&self, id: &str) -> Result<()> {
        token(id)?;
        self.connect()?.execute(
            "UPDATE browser_video_reviews SET data=NULL WHERE request_id=?1",
            [id],
        )?;
        Ok(())
    }

    pub fn take_browser_video_stream(&self, id: &str, index: usize) -> Result<Item> {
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
        tx.execute(
            "UPDATE browser_video_reviews SET data=NULL WHERE request_id=?1",
            [id],
        )?;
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
        let batch = format!("batch:{}", token(id)?);
        let mut conn = self.connect()?;
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        prune(&tx)?;
        let (data, receipt): (Option<String>, Option<String>) = tx
            .query_row(
                "SELECT data,job_ids FROM browser_video_reviews WHERE request_id=?1",
                [id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?
            .context("This video review is no longer available")?;
        if let Some(receipt) = receipt {
            return Ok(serde_json::from_str(&receipt)?);
        }
        let review: Review = serde_json::from_str(
            &data.context("This video review expired. Find videos again from the browser.")?,
        )?;
        let review = review.normalized()?;
        let mut selected = HashSet::new();
        ensure!(
            !indices.is_empty() && indices.len() <= review.items.len(),
            "Select video files to download"
        );
        let links = indices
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
            .collect::<Result<Vec<_>>>()?;
        // Video servers often check that requests come from their own pages.
        let ids = self.enqueue_browser_batch_in(
            &tx,
            &batch,
            &links,
            Some((&review.page_url, review.public_only)),
            queue,
            destination,
        )?;
        if review.single_connection {
            tx.execute("UPDATE profile_format SET data_version=MAX(data_version,12),min_writer_version=MAX(min_writer_version,12) WHERE id=1", [])?;
            for job in &ids {
                tx.execute("UPDATE jobs SET data=json_set(data,'$.single_connection',json('true')) WHERE id=?1", [job])?;
            }
        }
        tx.execute(
            "UPDATE browser_video_reviews SET data=NULL,job_ids=?2 WHERE request_id=?1",
            params![id, serde_json::to_string(&ids)?],
        )?;
        tx.commit()?;
        Ok(ids)
    }
}
