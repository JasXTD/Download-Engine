//! Torrent downloads. The engine is a separate program, `de-torrent.exe`, because everything
//! it reads comes from strangers. Nothing here starts it unless the user turned torrents on,
//! and it only runs while a torrent needs it. `torrent/README.md` describes its side.
mod details;
mod helper;
pub mod limits;
mod publish;
pub(crate) mod receipts;
pub(crate) mod seeding;
mod settings;
mod staging;

pub use de_torrent::details::{
    PeerDetails as Peer, PieceDetails as Pieces, SourceDetails as Source, SourceState,
    TorrentDetails, TrackerDetails as Tracker, TrackerState,
};
pub use details::{
    ADD_WHILE_RUNNING, PRIVATE_TRACKERS_TEXT, RECHECK_LATER, Request, check_tracker,
};
pub use helper::{HelperError, Host, RequestOutcome};
pub use seeding::SharingTotals;
pub use settings::{OFF_MESSAGE, PROXY_MESSAGE, PreparedPeerFilter, Settings};

pub(crate) use publish::{delete_saved, discard, published_identity};
pub(crate) use settings::initialize;

use crate::{
    bandwidth::Limiter,
    model::{Job, Status},
    store::Store,
    synchronization::FinishedFile,
    transfer_activity::{Phase, TorrentSnapshot},
};
use anyhow::{Context, Result, bail, ensure};
use de_torrent::v2::InfoHashes;
use helper::Lease;
use reqwest::Url;
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    path::{Component, Path, PathBuf},
    time::Duration,
};
use tokio::time::{Instant, MissedTickBehavior};
use tokio_util::sync::CancellationToken;

const MAX_LINK: usize = 16384;

const INVALID_LINK: &str = "That magnet link isn't valid. Copy the whole link and try again.";
const STATS_EVERY: Duration = Duration::from_millis(500);
const SAVE_EVERY: Duration = Duration::from_secs(1);
/// How long a speed-limited torrent waits before asking whether more bytes arrived.
const LIMIT_POLL: Duration = Duration::from_millis(50);
/// How far ahead of what it has paid for a limited torrent may run. Enough to keep data
/// flowing between payments, and little enough that the limit stays honest.
const MIN_WINDOW: u64 = 64 * 1024;
const MAX_WINDOW: u64 = 16 * 1024 * 1024;
const MAX_GRANT: u64 = 64 * 1024;

pub fn is_magnet(value: &str) -> bool {
    value
        .trim()
        .get(..7)
        .is_some_and(|scheme| scheme.eq_ignore_ascii_case("magnet:"))
}

fn is_hash(value: &str) -> bool {
    matches!(value.len(), 40 | 64)
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn magnet_hashes(link: &str) -> Result<InfoHashes> {
    ensure!(link.len() <= MAX_LINK && is_magnet(link), INVALID_LINK);
    InfoHashes::parse_magnet(link).context(INVALID_LINK)
}

/// Canonical full identity: SHA-1 for v1/hybrid, full SHA-256 for v2-only magnets.
pub fn info_hash(link: &str) -> Result<String> {
    Ok(magnet_hashes(link)?.key())
}

/// Router setup as the helper reports it: only addresses and a port, never the router's
/// own text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum RouterStatus {
    Looking,
    Working {
        gateway: std::net::Ipv4Addr,
        port: u16,
    },
    NoRouter,
    Taken {
        port: u16,
        other: Option<std::net::Ipv4Addr>,
    },
    PermanentOnly,
    Shared {
        external: std::net::Ipv4Addr,
    },
    Refused,
    Unavailable,
    Failed,
}

/// A router report the app doesn't understand counts as none, rather than failing the
/// torrent it came with.
fn lenient_router<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> std::result::Result<Option<RouterStatus>, D::Error> {
    let value = Option::<Value>::deserialize(deserializer)?;
    Ok(value.and_then(|value| serde_json::from_value(value).ok()))
}

/// Why a magnet with no tracker can't go on, when the Add download window explains it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MagnetStop {
    /// Only a DHT search could find it, and that needs the person's yes for this magnet.
    NeedsConsent,
    /// Only a DHT search could find it, and the DHT is off in Preferences.
    DhtOff,
    /// A DHT search found its details, and they say the torrent is private.
    Private,
    /// A DHT search ran out of time.
    NothingFound,
}
impl MagnetStop {
    pub fn of(error: &anyhow::Error) -> Option<Self> {
        match error.downcast_ref::<HelperError>()?.code.as_deref()? {
            "needs_dht_consent" => Some(Self::NeedsConsent),
            "dht_off" => Some(Self::DhtOff),
            "private_from_dht" => Some(Self::Private),
            "dht_search_timeout" => Some(Self::NothingFound),
            _ => None,
        }
    }
    /// What a download that stopped for this reason says, in the app's own words. The window
    /// translates it like any label, and the engine's English is never shown.
    pub fn download_error(self) -> &'static str {
        match self {
            Self::NeedsConsent => {
                "This magnet link has no tracker, and the DHT wasn't searched for it. Open its .torrent file instead."
            }
            Self::DhtOff => {
                "This magnet link has no tracker, and finding peers without a tracker (DHT) is off in Preferences. Open its .torrent file instead."
            }
            Self::Private => {
                "This is a private torrent. It may only use its own site's tracker, so the search stopped. Open the .torrent file from that site."
            }
            Self::NothingFound => {
                "No one shared this torrent's file list. The DHT search stopped after 10 minutes. Try again later, or open the .torrent file."
            }
        }
    }
}

/// A download that stopped for one of the reasons above keeps the app's words for it, so its
/// error shows in the person's language. Every other error is left as it is.
fn explained(error: anyhow::Error) -> anyhow::Error {
    let Some(stop) = MagnetStop::of(&error) else {
        return error;
    };
    let code = error
        .downcast_ref::<HelperError>()
        .and_then(|error| error.code.clone());
    HelperError::new(code.as_deref(), stop.download_error()).into()
}

fn magnet_name(link: &str) -> Option<String> {
    Url::parse(link.trim())
        .ok()?
        .query_pairs()
        .find_map(|(key, value)| (key == "dn").then(|| value.into_owned()))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    /// Added with "choose later": the file list still has to come from other people.
    Details,
    /// The file list is here, and nothing downloads until someone chooses from it.
    Choosing,
    Chosen,
}

/// The part of a torrent that lives in the job. The file list has its own table, because
/// it can be huge and jobs are saved every second.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct State {
    pub info_hash: String,
    pub stage: Stage,
}
impl State {
    pub(crate) fn validate(&self, url: &str) -> Result<()> {
        ensure!(
            is_hash(&self.info_hash) && info_hash(url)? == self.info_hash,
            "Invalid saved torrent download state"
        );
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct File {
    /// The file's number in the torrent.
    pub index: usize,
    /// The name as the torrent has it. For showing, never for a path.
    pub path: String,
    /// Where it goes inside the torrent's folder.
    pub saved_as: PathBuf,
    pub len: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Files {
    pub list: Vec<File>,
    pub chosen: Vec<usize>,
}
impl Files {
    fn chosen_files(&self) -> impl Iterator<Item = &File> {
        let chosen: std::collections::HashSet<_> = self.chosen.iter().copied().collect();
        self.list
            .iter()
            .filter(move |file| chosen.contains(&file.index))
    }
    pub fn chosen_size(&self) -> u64 {
        self.chosen_files().map(|file| file.len).sum()
    }
    fn validate(&self) -> Result<()> {
        for file in &self.list {
            check_relative(&file.saved_as)?;
        }
        ensure!(
            !self.chosen.is_empty(),
            "Select at least one file to download"
        );
        let listed: std::collections::HashSet<_> =
            self.list.iter().map(|file| file.index).collect();
        ensure!(
            self.chosen.iter().all(|index| listed.contains(index)),
            "This torrent has no such file"
        );
        Ok(())
    }
}

/// The exact selected files of a published torrent. Consumers must still guard
/// these paths while operating on them; this never enumerates unrelated files.
pub fn completed_files(store: &Store, job: &Job) -> Result<Vec<(PathBuf, u64)>> {
    ensure!(
        job.status == crate::model::Status::Complete && job.torrent.is_some(),
        "Only completed torrents have saved files"
    );
    let root = job
        .saved_path
        .as_ref()
        .context("The saved torrent location is unavailable")?;
    let files = store.torrent_files(&job.id)?;
    files.validate()?;
    let lone = publish::lone_file(&files).is_some();
    Ok(files
        .chosen_files()
        .map(|file| {
            (
                if lone {
                    root.clone()
                } else {
                    root.join(&file.saved_as)
                },
                file.len,
            )
        })
        .collect())
}

/// Verify published files directly from the cached metainfo, including when torrents are off.
pub fn verify_saved(
    store: &Store,
    job: &Job,
    cancel: &CancellationToken,
) -> Result<de_torrent::storage::Verification> {
    let current = || -> Result<Job> {
        let current = store
            .get(&job.id)?
            .context("This torrent has been removed from history")?;
        ensure!(
            current.status == Status::Complete
                && current.torrent.is_some()
                && current.saved_path == job.saved_path
                && current.url == job.url,
            "The saved torrent changed during verification"
        );
        Ok(current)
    };
    let current_job = current()?;
    let saved = current_job
        .saved_path
        .as_deref()
        .context("The saved torrent location is unavailable")?;
    let files = store.torrent_files(&job.id)?;
    files.validate()?;
    let report = verify_contents(store, &job.url, saved, &files, cancel)?;
    current()?;
    ensure!(
        store.torrent_files(&job.id)? == files,
        "The saved torrent selection changed during verification"
    );
    Ok(report)
}

fn verify_contents(
    store: &Store,
    magnet: &str,
    saved: &Path,
    files: &Files,
    cancel: &CancellationToken,
) -> Result<de_torrent::storage::Verification> {
    let (root, single_name) = if publish::lone_file(files).is_some() {
        (
            saved.parent().context("Missing download folder")?,
            Some(
                saved
                    .file_name()
                    .and_then(|s| s.to_str())
                    .context("Invalid saved torrent filename")?
                    .to_owned(),
            ),
        )
    } else {
        (saved, None)
    };
    let selected: Vec<_> = files
        .chosen_files()
        .map(|f| (f.index, f.saved_as.clone(), f.len))
        .collect();
    de_torrent::storage::verify_saved(
        &store.paths.data.join("torrents"),
        InfoHashes::parse_magnet(magnet)?,
        root,
        single_name,
        &selected,
        cancel,
    )
}

/// The helper reads names from strangers. Its answers are checked here too, because these
/// paths are later used to move and delete files.
fn check_relative(path: &Path) -> Result<()> {
    let valid = path.components().count() > 0
        && path.components().all(|part| match part {
            Component::Normal(name) => {
                let name = name.to_string_lossy();
                !name.contains(['\\', ':', '*', '?', '"', '<', '>', '|', '\0', '\r', '\n'])
                    && !name.ends_with(['.', ' '])
            }
            _ => false,
        });
    ensure!(valid, "This torrent has an unsafe file path");
    Ok(())
}

/// What a torrent holds, before it becomes a download.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Details {
    pub info_hash: String,
    pub name: String,
    pub magnet: String,
    pub files: Vec<File>,
}
impl Details {
    fn parse(value: Value) -> Result<Self> {
        #[derive(Deserialize)]
        struct Entry {
            index: usize,
            path: String,
            saved_as: PathBuf,
            len: u64,
            #[serde(rename = "virtual")]
            hidden: bool,
        }
        #[derive(Deserialize)]
        struct Reply {
            info_hash: String,
            name: String,
            magnet: String,
            files: Vec<Entry>,
        }
        let reply: Reply = serde_json::from_value(value).context("Invalid torrent details")?;
        ensure!(
            is_hash(&reply.info_hash) && info_hash(&reply.magnet)? == reply.info_hash,
            "Invalid torrent details"
        );
        let files = reply
            .files
            .into_iter()
            .filter(|file| !file.hidden)
            .map(|file| {
                check_relative(&file.saved_as)?;
                Ok(File {
                    index: file.index,
                    path: file.path,
                    saved_as: file.saved_as,
                    len: file.len,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        ensure!(!files.is_empty(), "This torrent has no files");
        Ok(Self {
            info_hash: reply.info_hash,
            name: crate::model::safe_filename(&reply.name),
            magnet: reply.magnet,
            files,
        })
    }
}

fn check_allowed(store: &Store) -> Result<()> {
    ensure!(store.torrent_settings()?.enabled, OFF_MESSAGE);
    ensure!(!store.proxy_blocks_torrents()?, PROXY_MESSAGE);
    Ok(())
}

impl Store {
    /// Reads a .torrent file the user chose. Nothing connects to anyone for this.
    pub fn read_torrent_file(&self, path: &Path) -> Result<Details> {
        check_allowed(self)?;
        let path = path.to_str().context("This file path can't be used")?;
        let lease = self.torrents.lease(self)?;
        let reply = lease.call_blocking(json!({"cmd": "import", "torrent": path}));
        Details::parse(reply.map_err(|error| {
            // Only what the helper said about the file, not that the helper itself stopped.
            if error.is::<HelperError>() && error.to_string().contains("torrent") {
                anyhow::anyhow!("That torrent file is damaged. Download the .torrent file again.")
            } else {
                error
            }
        })?)
    }

    /// Asks other people for a magnet link's file list, until they answer or `cancel` fires.
    /// `dht_search` is the person's yes, given in the Add download window for this link, to
    /// looking it up on the DHT when nothing else could find it.
    pub fn fetch_torrent_details(
        &self,
        link: &str,
        cancel: &CancellationToken,
        dht_search: bool,
    ) -> Result<Option<Details>> {
        if cancel.is_cancelled() {
            return Ok(None);
        }
        info_hash(link)?;
        check_allowed(self)?;
        let lease = self.torrents.lease(self)?;
        let name = format!("preview-{}", uuid::Uuid::new_v4());
        lease.call_blocking(json!({
            "cmd": "add",
            "name": name,
            "magnet": link.trim(),
            // Nothing is written while choosing, and this folder never gets made.
            "output": self.paths.data.join("torrents").join(&name),
            "choose_later": true,
            "peers": self.torrents.test_peers(),
            "dht_search": dht_search,
        }))?;
        let details = (|| -> Result<Option<Details>> {
            while !cancel.is_cancelled() {
                let stats =
                    Stats::parse(lease.call_blocking(json!({"cmd": "stats", "name": name}))?)?;
                self.torrents.set_router(stats.router);
                if stats.state == "ready" {
                    let files = lease.call_blocking(json!({"cmd": "files", "name": name}))?;
                    return Details::parse(files).map(Some);
                }
                std::thread::sleep(Duration::from_millis(200));
            }
            Ok(None)
        })();
        let removed = lease.call_blocking(json!({"cmd": "remove", "name": name}));
        let details = details?;
        removed?;
        Ok(details)
    }

    fn new_torrent_job(
        &self,
        link: &str,
        name: &str,
        folder: Option<&Path>,
        request_id: String,
        stage: Stage,
    ) -> Result<Job> {
        let hashes = magnet_hashes(link)?;
        for hash in hashes
            .v1
            .map(|h| h.as_string())
            .into_iter()
            .chain(hashes.v2.map(|h| h.as_string()))
        {
            if let Some(existing) = self.torrent_job(&hash)? {
                bail!("Already in your list: {}", existing.name);
            }
        }
        let directory = match folder {
            Some(folder) => {
                crate::categories::validate_folder(folder)?;
                folder.to_owned()
            }
            None => self
                .download_folders()?
                .destination(&self.paths.downloads, name),
        };
        #[cfg(windows)]
        crate::download_file::check_destination(&directory, true)?;
        Job::new_torrent(link, name, directory, request_id, stage)
    }

    fn enqueue_torrent(
        &self,
        job: Job,
        files: Option<&Files>,
        queue: &str,
        dht_search: bool,
    ) -> Result<Job> {
        let mut conn = self.connect()?;
        let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let job =
            crate::queue_store::enqueue_batch_in(&tx, std::slice::from_ref(&job), queue)?.remove(0);
        if let Some(files) = files {
            save_files(&tx, &job.id, files)?;
        }
        if dht_search {
            // The yes belongs to this download and its hash only, never to another magnet.
            let state = job.torrent.as_ref().context("Missing torrent state")?;
            tx.execute(
                "INSERT OR REPLACE INTO torrent_dht_consent(job_id,info_hash) VALUES(?1,?2)",
                params![job.id, state.info_hash],
            )?;
        }
        // Commit the new format and its compatibility guard together. An older open
        // connection must not rewrite a torrent as an ordinary download.
        settings::protect_profile(&tx)?;
        if InfoHashes::parse_magnet(&job.url)?.v2.is_some() {
            crate::store::migrations::require_version(&tx, 11)?;
        }
        tx.commit()?;
        Ok(job)
    }

    /// Adds a torrent whose files were chosen in the Add download window.
    pub fn add_torrent(
        &self,
        details: &Details,
        chosen: Vec<usize>,
        folder: Option<&Path>,
        queue: &str,
        request_id: String,
    ) -> Result<Job> {
        ensure!(self.torrent_settings()?.enabled, OFF_MESSAGE);
        let files = Files {
            list: details.files.clone(),
            chosen,
        };
        files.validate()?;
        let mut job = self.new_torrent_job(
            &details.magnet,
            &details.name,
            folder,
            request_id,
            Stage::Chosen,
        )?;
        job.total = Some(files.chosen_size());
        self.enqueue_torrent(job, Some(&files), queue, false)
    }

    /// Adds a magnet link whose file list hasn't arrived. The download starts when someone
    /// has chosen from the list. `dht_search` keeps the person's yes to a DHT search for
    /// this magnet, so that it goes on after a restart.
    pub fn add_magnet_for_later(
        &self,
        link: &str,
        folder: Option<&Path>,
        queue: &str,
        request_id: String,
        dht_search: bool,
    ) -> Result<Job> {
        ensure!(self.torrent_settings()?.enabled, OFF_MESSAGE);
        let hash = info_hash(link)?;
        let name = magnet_name(link).unwrap_or(hash);
        let job = self.new_torrent_job(link, &name, folder, request_id, Stage::Details)?;
        self.enqueue_torrent(job, None, queue, dht_search)
    }

    /// Whether the person said yes to a DHT search for this download's own magnet.
    pub fn torrent_dht_consent(&self, job: &Job) -> Result<bool> {
        let Some(state) = &job.torrent else {
            return Ok(false);
        };
        let saved: Option<String> = self
            .connect()?
            .query_row(
                "SELECT info_hash FROM torrent_dht_consent WHERE job_id=?1",
                [&job.id],
                |row| row.get(0),
            )
            .optional()?;
        Ok(saved.as_deref() == Some(state.info_hash.as_str()))
    }

    /// The download for this torrent, if there is one.
    pub fn torrent_job(&self, info_hash: &str) -> Result<Option<Job>> {
        let matches = |hashes: InfoHashes| {
            hashes.v1.is_some_and(|v| v.as_string() == info_hash)
                || hashes.v2.is_some_and(|v| v.as_string() == info_hash)
        };
        Ok(self.list()?.into_iter().find(|job| {
            job.torrent.as_ref().is_some_and(|state| {
                state.info_hash == info_hash
                    || InfoHashes::parse_magnet(&job.url).is_ok_and(|h| {
                        matches(h)
                            || de_torrent::cached_hashes(&self.paths.data.join("torrents"), h)
                                .is_some_and(matches)
                    })
            })
        }))
    }

    pub fn torrent_files(&self, job: &str) -> Result<Files> {
        let Some(files) = load_files(&self.connect()?, job)? else {
            return Ok(Files::default());
        };
        files.validate()?;
        Ok(files)
    }

    /// Records the chosen files. A running download picks them up from the scheduler.
    pub(crate) fn choose_torrent_files(&self, id: &str, chosen: Vec<usize>) -> Result<Files> {
        // Serialize with publish::finish's final selection check. Its durable claim
        // covers the gap before Complete is saved, including after a restart.
        let mut conn = self.connect()?;
        let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let job = Self::get_in(&tx, id)?.context("Download not found")?;
        ensure!(
            job.status != Status::Complete
                && self.activity.get(id) != Some(Phase::Saving)
                && staging::Stage::load(&tx, &job)?.is_none_or(|stage| stage.published.is_none()),
            "This torrent's files are already saved. Add the torrent again to get the others."
        );
        let mut files = known_files(&tx, id)?;
        files.chosen = chosen;
        files.validate()?;
        save_files(&tx, id, &files)?;
        tx.commit()?;
        Ok(files)
    }

    /// The saved list, which has no chosen files yet while someone is choosing.
    pub fn torrent_file_list(&self, id: &str) -> Result<Files> {
        known_files(&self.connect()?, id)
    }
}

fn known_files(conn: &rusqlite::Connection, job: &str) -> Result<Files> {
    load_files(conn, job)?.context("This torrent's file list isn't known yet")
}

fn load_files(conn: &rusqlite::Connection, job: &str) -> Result<Option<Files>> {
    let data: Option<String> = conn
        .query_row(
            "SELECT data FROM torrent_files WHERE job_id=?1",
            [job],
            |row| row.get(0),
        )
        .optional()?;
    data.map(|json| serde_json::from_str(&json).context("Invalid saved torrent files"))
        .transpose()
}

fn save_files(conn: &rusqlite::Connection, job: &str, files: &Files) -> Result<()> {
    conn.execute(
        "INSERT INTO torrent_files(job_id,data) VALUES(?1,?2)
        ON CONFLICT(job_id) DO UPDATE SET data=excluded.data",
        params![job, serde_json::to_string(files)?],
    )?;
    Ok(())
}

#[derive(Debug, Default, Deserialize)]
struct Stats {
    state: String,
    error: Option<String>,
    #[serde(default)]
    error_code: Option<String>,
    finished: bool,
    progress_bytes: u64,
    total_bytes: u64,
    file_progress: Vec<u64>,
    downloaded_bytes: u64,
    uploaded_bytes: u64,
    download_bps: u64,
    upload_bps: u64,
    peers: usize,
    #[serde(default, deserialize_with = "lenient_router")]
    router: Option<RouterStatus>,
}
impl Stats {
    fn parse(value: Value) -> Result<Self> {
        let stats: Self = serde_json::from_value(value).context("Invalid torrent status")?;
        if let Some(error) = &stats.error {
            return Err(HelperError::new(stats.error_code.as_deref(), error).into());
        }
        Ok(stats)
    }

    // A helper reports cumulative traffic in both directions. Only advance the
    // counter after the quota meter has accepted the additional bytes.
    async fn record_traffic(&self, limiter: &Limiter, counted: &mut u64) -> Result<()> {
        let traffic = self
            .downloaded_bytes
            .checked_add(self.uploaded_bytes)
            .context("Invalid torrent status")?;
        if traffic > *counted {
            limiter
                .record_payload(usize::try_from(traffic - *counted)?)
                .await?;
            *counted = traffic;
        }
        Ok(())
    }
    fn phase(&self) -> Phase {
        match self.state.as_str() {
            "metadata" => Phase::TorrentDetails,
            "initializing" => Phase::CheckingSaved,
            "live" if self.peers == 0 => Phase::LookingForPeers,
            "live" => Phase::Downloading,
            _ => Phase::Saving,
        }
    }
}

enum Outcome {
    Stopped,
    /// The file list arrived, and someone has to choose from it.
    NeedsChoice,
    Finished,
}

/// Runs one torrent from the scheduler, in the same way as any other download.
pub(crate) async fn transfer(
    store: &Store,
    job: &mut Job,
    cancel: &CancellationToken,
    limiter: &Limiter,
) -> Result<Option<FinishedFile>> {
    let stage = job.torrent.as_ref().context("Missing torrent state")?.stage;
    if stage == Stage::Choosing {
        return Ok(None);
    }
    check_allowed(store)?;
    if let Some(file) = publish::recover(store, job, cancel).await? {
        forget_progress(store, job)?;
        return Ok(Some(file));
    }
    job.saved_path = None; // A missing or unrelated destination is not our published file.
    // A choice an earlier run left behind is older than the saved list, which is read next.
    store.torrents.take_selection(&job.id);
    let (stage_store, stage_job, stage_cancel) = (store.clone(), job.clone(), cancel.clone());
    let prepared = tokio::task::spawn_blocking(move || -> Result<_> {
        let files = stage_store.torrent_files(&stage_job.id)?;
        if !files.chosen.is_empty() {
            crate::disk_space::check(
                &stage_job.directory,
                crate::disk_space::Location::Destination,
                files.chosen_size().saturating_sub(stage_job.downloaded),
            )?;
        }
        let chosen = files.chosen;
        let stage = staging::Stage::prepare(&stage_store, &stage_job, &chosen, &stage_cancel)?;
        Ok(stage.map(|(stage, guard)| (stage, guard, chosen)))
    })
    .await??;
    let Some((staging, guard, mut chosen)) = prepared else {
        return Ok(None);
    };
    let trackers = store.torrent_added_trackers(&job.id)?;
    let lease = store.torrents.lease(store)?;
    let mut add = json!({
        "cmd": "add_staged",
        "name": job.id,
        "magnet": job.url,
        "output": staging.path,
        "output_identity": staging.identity,
        "peers": store.torrents.test_peers(),
        "trackers": trackers,
    });
    match stage {
        Stage::Chosen => add["only"] = json!(chosen),
        _ => add["choose_later"] = json!(true),
    }
    if store.torrent_dht_consent(job)? {
        add["dht_search"] = json!(true);
    }
    lease.call(add).await.map_err(explained)?;
    let id = job.id.clone();
    let mut uploads = UploadTally::default();
    let outcome = tokio::select! {
        outcome = follow(store, job, &lease, limiter, cancel, &mut uploads, &mut chosen) => outcome,
        error = share_speed_limits(&id, &lease, limiter, cancel) => Err(error),
    };
    // What went out while downloading counts toward the share ratio.
    let counted = uploads.save(store, &id);
    details::abandon(store, &id);
    // Whatever happened, the engine must let go of the files before anyone touches them.
    let removed = lease
        .call(json!({"cmd": "remove", "name": id}))
        .await
        .map(|_| ());
    drop(lease);
    drop(guard);
    let outcome = outcome.map_err(explained)?;
    counted?;
    match outcome {
        Outcome::Stopped | Outcome::NeedsChoice => Ok(None),
        Outcome::Finished => {
            removed?;
            let finished = publish::finish(store, job, &staging, &chosen, cancel).await?;
            forget_progress(store, job)?;
            Ok(Some(finished))
        }
    }
}

/// Removes what the engine remembers about a torrent.
pub(crate) fn forget(store: &Store, job: &Job) -> Result<()> {
    let hashes = forget_progress(store, job)?;
    let folder = store.paths.data.join("torrents");
    for hash in hashes {
        for suffix in ["info", "layers", "webseeds.json"] {
            if let Err(error) = std::fs::remove_file(folder.join(format!("{hash}.{suffix}")))
                && error.kind() != std::io::ErrorKind::NotFound
            {
                return Err(error).context("Cannot remove the torrent's saved details");
            }
        }
    }
    Ok(())
}

/// Return the identities we cleared so full removal can reuse the same verified metadata.
fn forget_progress(store: &Store, job: &Job) -> Result<std::collections::BTreeSet<String>> {
    let mut keys = std::collections::BTreeSet::new();
    let Some(state) = &job.torrent else {
        return Ok(keys);
    };
    ensure!(is_hash(&state.info_hash), "Invalid saved torrent identity");
    keys.insert(state.info_hash.clone());
    let hashes = InfoHashes::parse_magnet(&job.url)?;
    let folder = store.paths.data.join("torrents");
    let cached = de_torrent::cached_hashes(&folder, hashes);
    for hashes in [Some(hashes), cached].into_iter().flatten() {
        keys.extend(hashes.v1.map(|h| h.as_string()));
        keys.extend(hashes.v2.map(|h| h.as_string()));
    }
    for hash in &keys {
        let path = folder.join(format!("{hash}.resume.json"));
        if let Err(error) = std::fs::remove_file(path)
            && error.kind() != std::io::ErrorKind::NotFound
        {
            return Err(error.into());
        }
    }
    Ok(keys)
}

/// Uploads made while downloading, saved to the torrent's sharing totals now and then.
#[derive(Default)]
struct UploadTally {
    seen: u64,
    saved: u64,
}
impl UploadTally {
    const SAVE_EVERY: Duration = Duration::from_secs(60);

    fn save(&mut self, store: &Store, id: &str) -> Result<()> {
        store.add_torrent_uploaded(id, self.seen.saturating_sub(self.saved))?;
        self.saved = self.seen;
        Ok(())
    }
}

/// Follows a running torrent until it stops, needs a choice or has every file in `chosen`.
/// That list always matches what the engine was last told, so it is also what was checked.
async fn follow(
    store: &Store,
    job: &mut Job,
    lease: &Lease,
    limiter: &Limiter,
    cancel: &CancellationToken,
    uploads: &mut UploadTally,
    chosen: &mut Vec<usize>,
) -> Result<Outcome> {
    let mut tick = tokio::time::interval(STATS_EVERY);
    tick.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let mut counted = 0u64;
    let mut saved = Instant::now();
    let mut uploads_saved = Instant::now();
    loop {
        tokio::select! {
            _ = cancel.cancelled() => return Ok(Outcome::Stopped),
            _ = tick.tick() => {}
        }
        limiter.check_quota().await?;
        if let Some(selection) = store.torrents.take_selection(&job.id) {
            select(lease, &job.id, selection, chosen).await?;
        }
        let stats = lease.transfer_stats(&job.id, limiter, &mut counted).await?;
        uploads.seen = uploads.seen.max(stats.uploaded_bytes);
        if uploads_saved.elapsed() >= UploadTally::SAVE_EVERY {
            uploads.save(store, &job.id)?;
            uploads_saved = Instant::now();
        }
        // The engine stops once it has every file on its list. A longer list starts it again.
        if stats.state == "finished" && !stats.finished {
            lease.call(json!({"cmd": "resume", "name": job.id})).await?;
            continue;
        }
        store.activity.set(&job.id, stats.phase());
        store.activity.set_torrent(
            &job.id,
            TorrentSnapshot {
                peers: stats.peers,
                download_speed: stats.download_bps,
                upload_speed: stats.upload_bps,
                uploaded: stats.uploaded_bytes,
                file_progress: stats.file_progress.as_slice().into(),
                sharing: None,
            },
        );
        details::serve(store, lease, &job.id).await?;
        if stats.state == "ready" {
            let details =
                Details::parse(lease.call(json!({"cmd": "files", "name": job.id})).await?)?;
            let files = Files {
                list: details.files,
                chosen: Vec::new(),
            };
            save_files(&store.connect()?, &job.id, &files)?;
            job.name = details.name;
            job.total = Some(files.list.iter().map(|file| file.len).sum());
            job.torrent.as_mut().context("Missing torrent state")?.stage = Stage::Choosing;
            return Ok(Outcome::NeedsChoice);
        }
        if stats.total_bytes > 0 {
            job.total = Some(stats.total_bytes);
            job.downloaded = stats.progress_bytes;
        }
        if stats.finished {
            let wanted = store.torrent_files(&job.id)?.chosen;
            if wanted == *chosen {
                return Ok(Outcome::Finished);
            }
            // The choice changed as the last piece arrived.
            select(lease, &job.id, wanted, chosen).await?;
        }
        if saved.elapsed() >= SAVE_EVERY {
            store.checkpoint(job).await?;
            saved = Instant::now();
        }
    }
}

async fn select(
    lease: &Lease,
    id: &str,
    selection: Vec<usize>,
    chosen: &mut Vec<usize>,
) -> Result<()> {
    lease
        .call(json!({"cmd": "select", "name": id, "only": selection}))
        .await?;
    *chosen = selection;
    Ok(())
}

/// Holds a torrent to the same speed limits as every other download. Bytes are paid for
/// after they arrive, so a torrent with no peers doesn't use up what other downloads could.
/// Only ends if the helper does.
async fn share_speed_limits(
    id: &str,
    lease: &Lease,
    limiter: &Limiter,
    cancel: &CancellationToken,
) -> anyhow::Error {
    // A limit already in place holds from the first byte.
    let mut paid = limiter.rate_for(id).map(|_| 0);
    loop {
        let Some(rate) = limiter.rate_for(id) else {
            if paid.take().is_some()
                && let Err(error) = lease.allow(id, None).await
            {
                return error;
            }
            tokio::time::sleep(Duration::from_secs(1)).await;
            continue;
        };
        let window = (rate / 5).clamp(MIN_WINDOW, MAX_WINDOW);
        let until = paid.map(|bytes| bytes + window);
        let received = match lease.allow(id, until).await {
            Ok(received) => received,
            Err(error) => return error,
        };
        // A limit that was just set starts from here, and asks nothing for the past.
        let settled = *paid.get_or_insert(received);
        let mut owed = received.saturating_sub(settled);
        if owed == 0 {
            tokio::time::sleep(LIMIT_POLL).await;
        }
        while owed > 0 {
            let Some(granted) = limiter
                .acquire(id, owed.min(MAX_GRANT) as usize, cancel)
                .await
            else {
                std::future::pending::<()>().await;
                unreachable!();
            };
            owed -= granted as u64;
            paid = paid.map(|bytes| bytes + granted as u64);
        }
    }
}

/// How much room a folder's drive has. A folder that doesn't exist yet uses the nearest
/// one above it, because that's where it will be made.
pub fn free_space(folder: &Path) -> Option<u64> {
    crate::disk_space::available(folder).ok()
}

/// Whether a torrent has its file list and waits for someone to choose from it.
pub fn waiting_for_choice(job: &Job) -> bool {
    job.status == Status::Paused
        && job
            .torrent
            .as_ref()
            .is_some_and(|state| state.stage == Stage::Choosing)
}

#[cfg(test)]
pub(crate) fn completed_folder_fixture() -> (tempfile::TempDir, Store, Job) {
    let temp = tempfile::tempdir().unwrap();
    let store = Store::open(crate::paths::AppPaths {
        data: temp.path().join("data"),
        downloads: temp.path().join("downloads"),
    })
    .unwrap();
    store
        .save_torrent_settings(&Settings {
            enabled: true,
            dht: false,
            ..Default::default()
        })
        .unwrap();
    let hash = "0123456789012345678901234567890123456789";
    let details = Details {
        info_hash: hash.into(),
        magnet: format!("magnet:?xt=urn:btih:{hash}"),
        name: "Harmless pack".into(),
        files: ["a.bin", "skipped.bin", "nested/c.bin"]
            .iter()
            .enumerate()
            .map(|(index, name)| File {
                index,
                path: (*name).into(),
                saved_as: (*name).into(),
                len: 8,
            })
            .collect(),
    };
    let mut job = store
        .add_torrent(
            &details,
            vec![0, 2],
            None,
            crate::queue::MAIN_QUEUE,
            uuid::Uuid::new_v4().to_string(),
        )
        .unwrap();
    let root = job.directory.join(&job.name);
    std::fs::create_dir_all(root.join("nested")).unwrap();
    std::fs::write(root.join("a.bin"), b"harmless").unwrap();
    std::fs::write(root.join("nested/c.bin"), b"sample!!").unwrap();
    job.saved_path = Some(root);
    job.status = crate::model::Status::Complete;
    job.downloaded = 16;
    store.save(&job).unwrap();
    (temp, store, job)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEX: &str = "c12fe1c06bba254a9dc9f519b335aa7c1367a88a";

    #[test]
    fn v2_identity_consent_and_downgrade_guard_survive_reopen() {
        let (_temp, store) = profile();
        let hash = "ab".repeat(32);
        let link = format!("magnet:?xt=urn:btmh:1220{hash}");
        let job = store
            .add_magnet_for_later(&link, None, "main", "v2-test".into(), true)
            .unwrap();
        assert_eq!(job.torrent.as_ref().unwrap().info_hash, hash);
        job.torrent.as_ref().unwrap().validate(&link).unwrap();
        assert!(store.torrent_dht_consent(&job).unwrap());
        let version: i64 = store
            .connect()
            .unwrap()
            .query_row(
                "SELECT min_writer_version FROM profile_format WHERE id=1",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(version, 11);
        let reopened = Store::open(store.paths.clone()).unwrap();
        assert!(reopened.torrent_dht_consent(&job).unwrap());
        assert_eq!(reopened.torrent_job(&hash).unwrap().unwrap().id, job.id);
    }

    #[test]
    fn v1_consent_survives_the_full_hash_schema_migration() {
        let (_temp, store) = profile();
        let job = store
            .add_magnet_for_later(
                &format!("magnet:?xt=urn:btih:{HEX}"),
                None,
                "main",
                "old-consent".into(),
                true,
            )
            .unwrap();
        {
            let conn = store.connect().unwrap();
            conn.execute_batch("DROP TABLE torrent_dht_consent;
                CREATE TABLE torrent_dht_consent(job_id TEXT PRIMARY KEY REFERENCES jobs(id) ON DELETE CASCADE,
                info_hash TEXT NOT NULL CHECK(length(info_hash)=40));").unwrap();
            conn.execute(
                "INSERT INTO torrent_dht_consent VALUES(?1,?2)",
                params![job.id, HEX],
            )
            .unwrap();
        }
        let reopened = Store::open(store.paths.clone()).unwrap();
        assert!(reopened.torrent_dht_consent(&job).unwrap());
        let v2 = reopened
            .add_magnet_for_later(
                &format!("magnet:?xt=urn:btmh:1220{}", "ab".repeat(32)),
                None,
                "main",
                "new-consent".into(),
                true,
            )
            .unwrap();
        assert!(reopened.torrent_dht_consent(&v2).unwrap());
        assert!(reopened.torrent_dht_consent(&job).unwrap());
    }

    #[test]
    fn hybrid_and_v2_aliases_do_not_create_duplicate_downloads() {
        let (_temp, store) = profile();
        let v2 = "ac".repeat(32);
        let hybrid = format!("magnet:?xt=urn:btih:{HEX}&xt=urn:btmh:1220{v2}");
        let job = store
            .add_magnet_for_later(&hybrid, None, "main", "hybrid".into(), false)
            .unwrap();
        assert_eq!(job.torrent.as_ref().unwrap().info_hash, HEX);
        assert!(
            store
                .add_magnet_for_later(
                    &format!("magnet:?xt=urn:btmh:1220{v2}"),
                    None,
                    "main",
                    "duplicate".into(),
                    false
                )
                .is_err()
        );
        let (_temp, store) = profile();
        store
            .add_magnet_for_later(
                &format!("magnet:?xt=urn:btmh:1220{v2}"),
                None,
                "main",
                "v2-first".into(),
                false,
            )
            .unwrap();
        assert!(
            store
                .add_magnet_for_later(&hybrid, None, "main", "hybrid-later".into(), false)
                .is_err()
        );
    }

    #[test]
    fn forgetting_hybrid_removes_both_cache_identities_only() {
        let (_temp, store) = profile();
        let v2 = "ac".repeat(32);
        let hybrid = format!("magnet:?xt=urn:btih:{HEX}&xt=urn:btmh:1220{v2}");
        let job = store
            .add_magnet_for_later(&hybrid, None, "main", "hybrid".into(), false)
            .unwrap();
        let folder = store.paths.data.join("torrents");
        std::fs::create_dir_all(&folder).unwrap();
        for hash in [HEX, v2.as_str()] {
            for suffix in ["info", "layers", "resume.json", "webseeds.json"] {
                std::fs::write(folder.join(format!("{hash}.{suffix}")), b"test").unwrap();
            }
        }
        std::fs::write(folder.join("unrelated.info"), b"keep").unwrap();
        forget(&store, &job).unwrap();
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1);
        assert_eq!(
            std::fs::read(folder.join("unrelated.info")).unwrap(),
            b"keep"
        );
    }

    fn profile() -> (tempfile::TempDir, Store) {
        let temp = tempfile::tempdir().unwrap();
        let store = Store::open(crate::paths::AppPaths {
            data: temp.path().join("data"),
            downloads: temp.path().join("downloads"),
        })
        .unwrap();
        store.set_queue_running("main", false).unwrap();
        store
            .save_torrent_settings(&Settings {
                enabled: true,
                dht: false,
                ..Default::default()
            })
            .unwrap();
        (temp, store)
    }

    #[test]
    fn restart_and_cleanup_require_the_registered_staging_directory() {
        let (temp, store) = profile();
        let job = store
            .add_magnet_for_later(
                &format!("magnet:?xt=urn:btih:{HEX}"),
                Some(temp.path()),
                "main",
                "staging-test".into(),
                false,
            )
            .unwrap();
        let cancel = CancellationToken::new();
        let legacy = temp.path().join(format!(".idm-ex-{}.torrent", job.id));
        std::fs::create_dir(&legacy).unwrap();
        std::fs::write(legacy.join("keep"), b"unclaimed").unwrap();
        let prepare = |store: &Store| staging::Stage::prepare(store, &job, &[], &cancel);
        let (stage, guard) = prepare(&store).unwrap().unwrap();
        assert_ne!(stage.path, legacy);
        let version: i64 = store
            .connect()
            .unwrap()
            .query_row(
                "SELECT min_writer_version FROM profile_format WHERE id=1",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(version, crate::store::migrations::PRIVATE_STAGE_VERSION);
        drop(guard);
        let reopened = Store::open(store.paths.clone()).unwrap();
        let (resumed, guard) = prepare(&reopened).unwrap().unwrap();
        assert_eq!(resumed.identity, stage.identity);
        drop(guard);
        std::fs::rename(&stage.path, temp.path().join("original")).unwrap();
        std::fs::create_dir(&stage.path).unwrap();
        assert!(prepare(&reopened).is_err());
        assert!(publish::discard(&reopened, &job).is_err());
        assert!(
            stage.path.is_dir(),
            "even an empty replacement must survive"
        );
        assert_eq!(std::fs::read(legacy.join("keep")).unwrap(), b"unclaimed");
    }

    fn folder_details(store: &Store) -> Details {
        let hash = cache_test_info(store, b"d5:filesld6:lengthi3e4:pathl3:sub4:pageeed6:lengthi3e4:pathl5:imageeee4:name10:collection12:piece lengthi16384e6:pieces20:", b"onetwo");
        Details {
            magnet: format!("magnet:?xt=urn:btih:{hash}"),
            info_hash: hash,
            name: "collection".into(),
            files: ["sub/page", "image"]
                .into_iter()
                .enumerate()
                .map(|(index, name)| File {
                    index,
                    path: name.into(),
                    saved_as: name.into(),
                    len: 3,
                })
                .collect(),
        }
    }

    #[tokio::test]
    async fn folder_publication_and_deletion_require_the_recorded_tree() {
        let (temp, store) = profile();
        let cancel = CancellationToken::new();
        let details = folder_details(&store);
        let mut job = store
            .add_torrent(
                &details,
                vec![0, 1],
                Some(temp.path()),
                "main",
                "folder-publication".into(),
            )
            .unwrap();
        let (stage, guard) =
            staging::Stage::prepare(&store, &job, &[0, 1], &CancellationToken::new())
                .unwrap()
                .unwrap();
        std::fs::create_dir(stage.path.join("sub")).unwrap();
        std::fs::write(stage.path.join("sub/page"), b"one").unwrap();
        std::fs::write(stage.path.join("image"), b"two").unwrap();
        drop(guard);
        let extra = stage.path.join("sub/notes");
        std::fs::write(&extra, b"keep").unwrap();
        assert!(
            publish::finish(&store, &mut job, &stage, &[0, 1], &cancel)
                .await
                .is_err()
        );
        assert_eq!(std::fs::read(&extra).unwrap(), b"keep");
        std::fs::remove_file(&extra).unwrap();
        std::fs::create_dir(&extra).unwrap();
        assert!(
            publish::finish(&store, &mut job, &stage, &[0, 1], &cancel)
                .await
                .is_err()
        );
        std::fs::remove_dir(&extra).unwrap();
        // The second file was chosen after the engine's last check, so its bytes prove nothing.
        let error = publish::finish(&store, &mut job, &stage, &[0], &cancel)
            .await
            .err()
            .unwrap();
        assert!(error.to_string().contains("selection changed"), "{error:#}");
        assert!(stage.path.is_dir() && job.saved_path.is_none());
        let path = publish::finish(&store, &mut job, &stage, &[0, 1], &cancel)
            .await
            .unwrap()
            .path;
        let missing = temp.path().join("set-aside-image");
        std::fs::rename(path.join("image"), &missing).unwrap();
        crate::engine::run(
            store.clone(),
            job.clone(),
            cancel.clone(),
            Limiter::default(),
        )
        .await
        .unwrap();
        let failed = store.get(&job.id).unwrap().unwrap();
        assert_eq!(failed.status, Status::Failed, "{:?}", failed.error);
        assert!(
            failed
                .error
                .as_deref()
                .unwrap()
                .contains("incomplete or changed")
        );
        assert_eq!(failed.saved_path.as_ref(), Some(&path));
        assert_eq!(std::fs::read(path.join("sub/page")).unwrap(), b"one");
        std::fs::rename(missing, path.join("image")).unwrap();
        assert!(
            publish::recover(&store, &failed, &cancel)
                .await
                .unwrap()
                .is_some()
        );
        let moved = temp.path().join("original-folder");
        std::fs::rename(&path, &moved).unwrap();
        std::fs::create_dir(&path).unwrap();
        std::fs::write(path.join("image"), b"new").unwrap();
        assert!(publish::delete_saved(&store, &job, &path).is_err());
        assert_eq!(std::fs::read(path.join("image")).unwrap(), b"new");
        #[cfg(unix)]
        {
            let original = moved.join("sub");
            let elsewhere = temp.path().join("elsewhere");
            std::fs::create_dir(&elsewhere).unwrap();
            std::fs::write(elsewhere.join("page"), b"new").unwrap();
            std::fs::rename(&original, moved.join("moved-sub")).unwrap();
            std::os::unix::fs::symlink(&elsewhere, &original).unwrap();
            assert!(publish::delete_saved(&store, &job, &moved).is_err());
            assert_eq!(std::fs::read(elsewhere.join("page")).unwrap(), b"new");
            std::fs::remove_file(&original).unwrap();
            std::fs::rename(moved.join("moved-sub"), original).unwrap();
        }
        publish::delete_saved(&store, &job, &moved).unwrap();
        assert!(!moved.exists());
    }

    #[cfg(windows)]
    #[test]
    fn registered_staging_without_a_private_receipt_is_replaced_once() {
        let (temp, store) = profile();
        let job = store
            .add_magnet_for_later(
                &format!("magnet:?xt=urn:btih:{HEX}"),
                Some(temp.path()),
                "main",
                "old-stage".into(),
                false,
            )
            .unwrap();
        let cancel = CancellationToken::new();
        let prepare = || {
            staging::Stage::prepare(&store, &job, &[], &cancel)
                .unwrap()
                .unwrap()
        };
        let (old, guard) = prepare();
        drop(guard);
        std::fs::write(old.path.join("unlisted"), b"original").unwrap();
        store
            .connect()
            .unwrap()
            .execute(
                "DELETE FROM torrent_private_staging WHERE job_id=?1",
                [&job.id],
            )
            .unwrap();
        let (new, guard) = prepare();
        assert_ne!(new.identity, old.identity);
        assert!(!new.path.join("unlisted").exists());
        drop(guard);
        assert_eq!(prepare().0.identity, new.identity);
        assert_eq!(
            std::fs::read(old.path.join("unlisted")).unwrap(),
            b"original"
        );
    }

    fn cache_test_info(store: &Store, prefix: &[u8], payload: &[u8]) -> String {
        use sha1::{Digest, Sha1};
        let mut info = prefix.to_vec();
        info.extend_from_slice(&Sha1::digest(payload));
        info.push(b'e');
        let hash = format!("{:x}", Sha1::digest(&info));
        let dir = store.paths.data.join("torrents");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(format!("{hash}.info")), info).unwrap();
        hash
    }

    #[tokio::test]
    async fn interrupted_partial_torrent_checks_bytes_shared_with_a_skipped_file() {
        let (temp, store) = profile();
        let cancel = CancellationToken::new();
        let mut job = store
            .add_torrent(
                &folder_details(&store),
                vec![0],
                Some(temp.path()),
                "main",
                "partial".into(),
            )
            .unwrap();
        let (stage, guard) = staging::Stage::prepare(&store, &job, &[0], &cancel)
            .unwrap()
            .unwrap();
        std::fs::create_dir(stage.path.join("sub")).unwrap();
        std::fs::write(stage.path.join("sub/page"), b"one").unwrap();
        std::fs::write(stage.path.join("image"), b"two").unwrap();
        drop(guard);
        let path = publish::finish(&store, &mut job, &stage, &[0], &cancel)
            .await
            .unwrap()
            .path;
        let reopened = Store::open(store.paths.clone()).unwrap();
        let job = reopened.get(&job.id).unwrap().unwrap();
        assert!(!path.join("image").exists());
        // Publication committed, but the crash lost the in-memory Saving phase
        // and the worker never got to write Complete.
        assert_ne!(job.status, Status::Complete);
        assert!(reopened.choose_torrent_files(&job.id, vec![0, 1]).is_err());
        assert_eq!(reopened.torrent_files(&job.id).unwrap().chosen, [0]);
        assert!(
            publish::recover(&reopened, &job, &cancel)
                .await
                .unwrap()
                .is_some()
        );

        let page = path.join("sub/page");
        let modified = page.metadata().unwrap().modified().unwrap();
        std::fs::write(&page, b"bad").unwrap();
        std::fs::File::options()
            .write(true)
            .open(&page)
            .unwrap()
            .set_modified(modified)
            .unwrap();
        let changed = publish::recover(&reopened, &job, &cancel).await;
        assert!(changed.is_err());
        assert_eq!(std::fs::read(&page).unwrap(), b"bad");
        std::fs::write(&page, b"one").unwrap();
        let mut conn = reopened.connect().unwrap();
        let tx = conn.transaction().unwrap();
        let mut legacy = receipts::load(&tx, &job.id).unwrap().unwrap();
        legacy
            .values_mut()
            .for_each(|r| r.shared_piece_sha256 = None);
        receipts::save(&tx, &job.id, &legacy).unwrap();
        tx.commit().unwrap();
        assert!(publish::recover(&reopened, &job, &cancel).await.is_err());
        assert_eq!(std::fs::read(&page).unwrap(), b"one");
    }

    #[tokio::test]
    async fn recovery_accepts_only_the_download_that_was_published() {
        let (temp, store) = profile();
        let cancel = CancellationToken::new();
        let hash = cache_test_info(
            &store,
            b"d6:lengthi3e4:name7:one.bin12:piece lengthi16384e6:pieces20:",
            b"abc",
        );
        let details = Details {
            magnet: format!("magnet:?xt=urn:btih:{hash}"),
            info_hash: hash,
            name: "one.bin".into(),
            files: vec![File {
                index: 0,
                path: "one.bin".into(),
                saved_as: "one.bin".into(),
                len: 3,
            }],
        };
        let mut job = store
            .add_torrent(
                &details,
                vec![0],
                Some(temp.path()),
                "main",
                "publication-test".into(),
            )
            .unwrap();
        let legacy = temp.path().join(format!(".idm-ex-{}.torrent", job.id));
        std::fs::write(&legacy, b"unrelated").unwrap();
        let (stage, guard) = staging::Stage::prepare(&store, &job, &[0], &CancellationToken::new())
            .unwrap()
            .unwrap();
        std::fs::write(stage.path.join("one.bin"), b"abc").unwrap();
        drop(guard);
        let published = publish::finish(&store, &mut job, &stage, &[0], &cancel)
            .await
            .unwrap();
        let path = published.path;
        assert_eq!(std::fs::read(&path).unwrap(), b"abc");
        assert_eq!(std::fs::read(legacy).unwrap(), b"unrelated");
        assert!(!stage.path.exists());
        let recovered = store.get(&job.id).unwrap().unwrap();
        let paused = CancellationToken::new();
        paused.cancel();
        crate::engine::run(store.clone(), recovered.clone(), paused, Limiter::default())
            .await
            .unwrap();
        let recovered = store.get(&job.id).unwrap().unwrap();
        assert_eq!(recovered.status, Status::Paused);
        assert_eq!(recovered.saved_path.as_ref(), Some(&path));
        assert_eq!(
            publish::recover(&store, &recovered, &cancel)
                .await
                .unwrap()
                .unwrap()
                .path,
            path
        );
        for changed in [b"x".as_slice(), b"xyz"] {
            std::fs::write(&path, changed).unwrap();
            crate::engine::run(
                store.clone(),
                recovered.clone(),
                cancel.clone(),
                Limiter::default(),
            )
            .await
            .unwrap();
            let failed = store.get(&job.id).unwrap().unwrap();
            assert_eq!(failed.status, Status::Failed, "{:?}", failed.error);
            assert!(
                failed
                    .error
                    .as_deref()
                    .unwrap()
                    .contains("incomplete or changed")
            );
            assert_eq!(failed.saved_path.as_ref(), Some(&path));
            assert_eq!(std::fs::read(&path).unwrap(), changed);
        }
        std::fs::rename(&path, temp.path().join("original.bin")).unwrap();
        std::fs::write(&path, b"xyz").unwrap();
        assert!(
            publish::recover(&store, &recovered, &cancel)
                .await
                .unwrap()
                .is_none()
        );
        assert_eq!(std::fs::read(&path).unwrap(), b"xyz");
    }

    fn stats_reply() -> Value {
        json!({
            "state": "live", "error": null, "finished": false, "progress_bytes": 0,
            "total_bytes": 0, "file_progress": [], "downloaded_bytes": 0,
            "uploaded_bytes": 0, "download_bps": 0, "upload_bps": 0, "peers": 0,
        })
    }

    #[test]
    fn failed_stats_keep_the_message_and_only_valid_helper_codes() {
        for (code, expected) in [("disk_full", Some("disk_full")), ("bad code!", None)] {
            let mut reply = stats_reply();
            reply["error"] = json!("Out of space");
            reply["error_code"] = json!(code);
            let error = Stats::parse(reply)
                .unwrap_err()
                .downcast::<HelperError>()
                .unwrap();
            assert_eq!(error.message, "Out of space");
            assert_eq!(error.code.as_deref(), expected);
        }
    }

    #[tokio::test]
    async fn traffic_reports_charge_only_new_bytes_in_both_directions() {
        let (_temp, store) = profile();
        let limiter = Limiter::default().with_store(&store).unwrap();
        limiter
            .set_quota_limits(crate::quota::Limits {
                daily: Some(crate::quota::MIN_LIMIT),
                hourly: None,
            })
            .await
            .unwrap();
        let mut counted = 0;
        let mut stats = Stats::default();
        for (downloaded, uploaded, expected) in [(10, 5, 15), (10, 5, 15), (8, 2, 15), (10, 12, 22)]
        {
            stats.downloaded_bytes = downloaded;
            stats.uploaded_bytes = uploaded;
            stats.record_traffic(&limiter, &mut counted).await.unwrap();
            assert_eq!(store.quota_status().unwrap().daily_used, expected);
        }
        stats.downloaded_bytes = u64::MAX;
        assert!(stats.record_traffic(&limiter, &mut counted).await.is_err());
        assert_eq!(counted, 22);
        assert_eq!(store.quota_status().unwrap().daily_used, 22);
    }

    #[test]
    fn router_reports_are_read_and_odd_ones_count_as_none() {
        let router = |report: Value| {
            let mut reply = stats_reply();
            reply["router"] = report;
            Stats::parse(reply).unwrap().router
        };
        assert_eq!(
            router(json!({"state": "working", "gateway": "192.168.1.1", "port": 6881})),
            Some(RouterStatus::Working {
                gateway: [192, 168, 1, 1].into(),
                port: 6881
            })
        );
        assert_eq!(
            router(json!({"state": "taken", "port": 6881, "other": null})),
            Some(RouterStatus::Taken {
                port: 6881,
                other: None
            })
        );
        // Unknown states and anything that isn't an address are dropped, not shown.
        assert_eq!(router(json!({"state": "dancing"})), None);
        assert_eq!(
            router(json!({"state": "working", "gateway": "<b>router</b>", "port": 6881})),
            None
        );
        assert_eq!(
            router(json!({"state": "working", "gateway": "192.168.1.1", "port": 70000})),
            None
        );
        assert_eq!(router(Value::Null), None);
    }

    #[test]
    fn a_yes_to_a_dht_search_belongs_to_one_download_and_its_own_hash() {
        let (_temp, store) = profile();
        let other_hash = "0123456789012345678901234567890123456789";
        let asked = store
            .add_magnet_for_later(
                &format!("magnet:?xt=urn:btih:{HEX}"),
                None,
                "main",
                "asked".into(),
                true,
            )
            .unwrap();
        let other = store
            .add_magnet_for_later(
                &format!("magnet:?xt=urn:btih:{other_hash}"),
                None,
                "main",
                "other".into(),
                false,
            )
            .unwrap();
        assert!(store.torrent_dht_consent(&asked).unwrap());
        assert!(!store.torrent_dht_consent(&other).unwrap());
        // A yes saved under another hash is no yes for this download.
        store
            .connect()
            .unwrap()
            .execute(
                "UPDATE torrent_dht_consent SET info_hash=?1 WHERE job_id=?2",
                params![other_hash, asked.id],
            )
            .unwrap();
        assert!(!store.torrent_dht_consent(&asked).unwrap());
        // The database keeps only a well-formed hash.
        assert!(
            store
                .connect()
                .unwrap()
                .execute(
                    "UPDATE torrent_dht_consent SET info_hash='short' WHERE job_id=?1",
                    [&asked.id],
                )
                .is_err()
        );
    }

    #[test]
    fn a_download_stopped_for_a_dht_reason_keeps_words_every_language_has() {
        use crate::i18n::{self, Language};
        for (code, stop) in [
            ("needs_dht_consent", MagnetStop::NeedsConsent),
            ("dht_off", MagnetStop::DhtOff),
            ("private_from_dht", MagnetStop::Private),
            ("dht_search_timeout", MagnetStop::NothingFound),
        ] {
            let error = explained(HelperError::new(Some(code), "The engine's English").into());
            // What the download keeps, as `retry::failed` writes it, and the reason still reads.
            assert_eq!(format!("{error:#}"), stop.download_error());
            assert_eq!(MagnetStop::of(&error), Some(stop));
            for language in Language::ALL {
                if matches!(language, Language::System | Language::English) {
                    continue;
                }
                let _scope = i18n::scope(language);
                assert_ne!(
                    i18n::tr(stop.download_error()),
                    stop.download_error(),
                    "{language:?} has no words for {code}"
                );
            }
        }
        for other in [
            anyhow::Error::from(HelperError::new(None, "The torrent helper failed")),
            anyhow::Error::from(HelperError::new(Some("something_new"), "Something new")),
            anyhow::anyhow!("Disk full"),
        ] {
            let before = format!("{other:#}");
            assert_eq!(format!("{:#}", explained(other)), before);
        }
    }

    #[test]
    fn saving_a_torrent_blocks_an_already_open_older_writer() {
        let (_temp, store) = profile();
        let old = store.connect().unwrap();
        for name in ["xdownloader_writer_version", "xdownloader_data_version"] {
            old.create_scalar_function(
                name,
                0,
                rusqlite::functions::FunctionFlags::SQLITE_UTF8
                    | rusqlite::functions::FunctionFlags::SQLITE_DETERMINISTIC
                    | rusqlite::functions::FunctionFlags::SQLITE_INNOCUOUS,
                |_| Ok(4i64),
            )
            .unwrap();
        }
        // Merely opening Preferences and turning torrents on must not prevent downgrades.
        old.execute("UPDATE jobs SET data=data", []).unwrap();
        let job = store
            .add_magnet_for_later(
                &format!("magnet:?xt=urn:btih:{HEX}"),
                None,
                "main",
                "torrent-compatibility".into(),
                false,
            )
            .unwrap();
        let error = old
            .execute("UPDATE jobs SET data=data WHERE id=?1", [&job.id])
            .expect_err("a pre-torrent writer must not rewrite torrent jobs");
        assert!(error.to_string().contains("newer XDownloader writer"));
        let versions: (i64, i64) = old
            .query_row(
                "SELECT data_version,min_writer_version FROM profile_format",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(versions, (6, 6));
        let reopened = Store::open(store.paths.clone()).unwrap();
        assert_eq!(reopened.get(&job.id).unwrap().unwrap().torrent, job.torrent);
        assert!(!reopened.torrents.is_running());
    }

    #[test]
    fn a_failed_torrent_add_does_not_upgrade_the_profile() {
        let (_temp, store) = profile();
        let version = || {
            store
                .connect()
                .unwrap()
                .query_row(
                    "SELECT data_version,min_writer_version FROM profile_format",
                    [],
                    |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)),
                )
                .unwrap()
        };
        let before = version();
        assert!(
            store
                .add_magnet_for_later(
                    &format!("magnet:?xt=urn:btih:{HEX}"),
                    None,
                    "missing-queue",
                    "bad-add".into(),
                    true,
                )
                .is_err()
        );
        assert_eq!(version(), before);
        assert!(store.list().unwrap().is_empty());
    }

    #[test]
    fn reopening_a_development_profile_protects_existing_torrents() {
        let (_temp, store) = profile();
        let job = store
            .new_torrent_job(
                &format!("magnet:?xt=urn:btih:{HEX}"),
                "sample",
                None,
                "development-torrent".into(),
                Stage::Details,
            )
            .unwrap();
        // Reproduce the pre-release branch's insertion, without its missing guard.
        crate::queue_store::enqueue_batch_in(&store.connect().unwrap(), &[job], "main").unwrap();
        let reopened = Store::open(store.paths.clone()).unwrap();
        let version: i64 = reopened
            .connect()
            .unwrap()
            .query_row("SELECT min_writer_version FROM profile_format", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(version, 6);
        assert_eq!(reopened.list().unwrap().len(), 1);
    }

    #[test]
    fn magnet_links_are_recognized_in_any_case() {
        assert!(is_magnet("magnet:?xt=urn:btih:abc"));
        assert!(is_magnet("  MAGNET:?xt=urn:btih:abc"));
        assert!(!is_magnet("https://example.com/magnet:"));
        assert!(!is_magnet("mag"));
        assert!(!is_magnet("€€€€€€€€"));
    }

    #[test]
    fn hashes_read_as_hex_or_base32() {
        assert_eq!(
            info_hash(&format!("magnet:?xt=urn:btih:{HEX}")).unwrap(),
            HEX
        );
        assert_eq!(
            info_hash(&format!(
                "magnet:?dn=a&xt=urn:btih:{}",
                HEX.to_ascii_uppercase()
            ))
            .unwrap(),
            HEX
        );
        assert_eq!(
            info_hash("magnet:?xt=urn:btih:YEX6DQDLXISUVHOJ6UM3GNNKPQJWPKEK").unwrap(),
            HEX
        );
    }

    #[test]
    fn bad_magnet_links_are_refused() {
        for link in [
            "magnet:",
            "magnet:?dn=only-a-name",
            "magnet:?xt=urn:btih:",
            "magnet:?xt=urn:btih:4f3a9c1e",
            "magnet:?xt=urn:btih:zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz",
            "magnet:?xt=urn:btih:11111111111111111111111111111111",
            "magnet:?xt=urn:sha1:c12fe1c06bba254a9dc9f519b335aa7c1367a88a",
            "https://example.com/?xt=urn:btih:c12fe1c06bba254a9dc9f519b335aa7c1367a88a",
        ] {
            assert!(info_hash(link).is_err(), "{link}");
        }
        assert!(
            info_hash(&format!(
                "magnet:?xt=urn:btih:{HEX}&x={}",
                "a".repeat(20000)
            ))
            .is_err()
        );
    }

    #[test]
    fn paths_from_the_helper_stay_inside_the_folder() {
        for bad in [
            "",
            "..",
            "a/../../b",
            "C:\\evil.dll",
            "C:evil.dll",
            "\\\\server\\share\\a",
            "/rooted",
            "a.txt:stream",
            "ends-with-dot.",
            "ends-with-space ",
            "wild*card",
        ] {
            assert!(check_relative(Path::new(bad)).is_err(), "{bad}");
        }
        for good in ["a.bin", "sub/b.bin", "sub/deeper/c d.bin"] {
            assert!(check_relative(Path::new(good)).is_ok(), "{good}");
        }
    }

    fn details_reply(saved_as: &str) -> Value {
        json!({
            "info_hash": HEX,
            "name": "Pack: one",
            "magnet": format!("magnet:?xt=urn:btih:{HEX}"),
            "files": [
                {"index": 0, "path": "a.bin", "saved_as": saved_as, "len": 5, "virtual": false},
                {"index": 1, "path": ".pad/1", "saved_as": ".pad/1", "len": 3, "virtual": true},
            ],
        })
    }

    #[test]
    fn details_hide_padding_and_clean_the_name() {
        let details = Details::parse(details_reply("a.bin")).unwrap();
        assert_eq!(details.files.len(), 1);
        assert_eq!(details.name, "Pack_ one");
    }

    #[test]
    fn details_with_an_unsafe_path_are_refused() {
        assert!(Details::parse(details_reply("../../outside.dll")).is_err());
    }

    #[test]
    fn details_must_keep_the_full_magnet_identity() {
        let mut reply = details_reply("a.bin");
        reply["magnet"] = format!("magnet:?xt=urn:btmh:1220{}", "ac".repeat(32)).into();
        assert!(Details::parse(reply.clone()).is_err());
        reply["info_hash"] = "ac".repeat(32).into();
        assert_eq!(Details::parse(reply).unwrap().info_hash.len(), 64);
    }

    #[test]
    fn saved_file_list_distinguishes_unknown_pending_selected_and_invalid() {
        let (_temp, store) = profile();
        let job = store
            .add_magnet_for_later(
                &format!("magnet:?xt=urn:btih:{HEX}"),
                None,
                "main",
                "pending".into(),
                false,
            )
            .unwrap();
        let id = &job.id;
        assert_eq!(store.torrent_files(id).unwrap(), Files::default());
        assert!(
            store
                .torrent_file_list(id)
                .unwrap_err()
                .to_string()
                .contains("isn't known")
        );

        let pending = Files {
            list: Details::parse(details_reply("a.bin")).unwrap().files,
            chosen: vec![],
        };
        let conn = store.connect().unwrap();
        save_files(&conn, id, &pending).unwrap();
        assert_eq!(store.torrent_file_list(id).unwrap(), pending);
        assert!(store.torrent_files(id).is_err());
        let selected = store.choose_torrent_files(id, vec![0]).unwrap();
        assert_eq!(store.torrent_files(id).unwrap(), selected);
        assert_eq!(store.torrent_file_list(id).unwrap(), selected);

        conn.execute("UPDATE torrent_files SET data='bad' WHERE job_id=?1", [id])
            .unwrap();
        for result in [store.torrent_files(id), store.torrent_file_list(id)] {
            assert_eq!(
                result.unwrap_err().to_string(),
                "Invalid saved torrent files"
            );
        }
    }

    #[test]
    fn chosen_files_must_exist() {
        let list = vec![File {
            index: 2,
            path: "a".into(),
            saved_as: "a".into(),
            len: 7,
        }];
        let valid = Files {
            list: list.clone(),
            chosen: vec![2],
        };
        assert!(valid.validate().is_ok());
        assert_eq!(valid.chosen_size(), 7);
        for chosen in [vec![], vec![3]] {
            let files = Files {
                list: list.clone(),
                chosen,
            };
            assert!(files.validate().is_err());
        }
    }
}
