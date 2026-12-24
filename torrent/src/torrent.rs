//! One torrent from start to finish: fetching its details if it came from a magnet link,
//! checking what is already on disk, then running the swarm until it is paused or done.

use std::collections::{HashMap, HashSet, VecDeque};
use std::io;
use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use anyhow::{Context as _, Result, anyhow};
use librqbit_core::hash_id::Id20;
use librqbit_core::network::is_public_endpoint;
use librqbit_core::torrent_limits::{MAX_TRACKER_URL_BYTES, MAX_TRACKERS};
use librqbit_peer_protocol::Request;
use librqbit_tracker_comms::{TorrentStatsProvider, TrackerCommsStats, TrackerCommsStatsState};
use parking_lot::Mutex;
use serde::Serialize;
use tokio::sync::{Notify, mpsc};
use tokio::task::{JoinHandle, JoinSet};
use tokio::time::{Instant, MissedTickBehavior, timeout};
use tokio_util::sync::CancellationToken;
use url::Url;

use crate::admission::{Admission, Permit};
use crate::bitfield::Bitfield;
use crate::debug_log;
use crate::details::{
    MAP_CELLS, PeerDetails, PieceDetails, SourceDetails, SourceState, TorrentDetails, TrackerBoard,
    piece_map,
};
use crate::discovery::{Discovery, PeerCandidates, Search};
use crate::meta::{TorrentMeta, usable_tracker};
use crate::metadata;
use crate::peer::{BoxedStream, Hello, Out, PeerLink, read_handshake, run_connection};
use crate::picker::{Chunk, Picker};
use crate::rate::{Allowance, ByteLimiter};
use crate::reason;
use crate::resume;
use crate::storage::Storage;

const MAX_PEERS: usize = 50;
/// Peers we reach out to ourselves. The rest of `MAX_PEERS` stays free for peers that
/// connect to us.
const MAX_OUTGOING: usize = 40;
/// Most addresses from trackers are dead, and each takes seconds to give up on.
const MAX_CONNECTING: usize = 16;
const MAX_METADATA_ATTEMPTS: usize = 8;
const METADATA_TIMEOUT: Duration = Duration::from_secs(60);
/// How many peers we send to at once. More would split the upload too thinly to help.
const UPLOAD_SLOTS: usize = 4;
const RECHOKE_SECONDS: u32 = 10;
/// A peer that sent part of this many bad pieces is dropped.
const MAX_STRIKES: u32 = 3;
pub(crate) const MAX_KNOWN_PEERS: usize = 5000;
const FIRST_RETRY: Duration = Duration::from_secs(2);
/// Tries in a row that came to nothing before an address is mostly left alone. Trackers keep
/// handing out dead addresses, and security software reports each attempt to the user.
const QUICK_TRIES: u32 = 5;
/// A peer can come back, so a long torrent still looks in on it now and then.
const RETRY_AFTER_GIVING_UP: Duration = Duration::from_secs(3600);

fn hash_workers() -> usize {
    std::thread::available_parallelism().map_or(1, |count| count.get().clamp(1, 4))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Phase {
    /// Waiting for peers to send the details of a magnet link.
    Metadata,
    /// The details are here, and the user is choosing files.
    Ready,
    /// Looking at what is already on disk.
    Checking,
    Live,
    /// Done, and not uploading.
    Finished,
    Paused,
    Error(String),
}

impl Phase {
    fn name(&self) -> &'static str {
        match self {
            Phase::Metadata => "metadata",
            Phase::Ready => "ready",
            Phase::Checking => "initializing",
            Phase::Live => "live",
            Phase::Finished => "finished",
            Phase::Paused => "paused",
            Phase::Error(_) => "error",
        }
    }
}

#[derive(Default)]
pub struct Totals {
    pub uploaded: AtomicU64,
    pub downloaded: AtomicU64,
}

/// What all torrents in a session share.
#[derive(Clone)]
pub struct Context {
    pub peers: Arc<crate::transport::Peers>,
    pub peer_id: Id20,
    pub up: Arc<ByteLimiter>,
    pub down: Arc<ByteLimiter>,
    pub totals: Arc<Totals>,
    pub discovery: Option<Arc<Discovery>>,
    /// Sends no torrent data to anyone, at the cost of some peers giving us less in return.
    pub no_upload: Arc<AtomicBool>,
}

#[derive(Clone, Default)]
pub struct TorrentOptions {
    pub web_seeds: bool,
    pub output: PathBuf,
    pub directory: Option<Arc<crate::storage::Directory>>,
    /// The files to download, or None for all of them.
    pub only: Option<Vec<usize>>,
    pub peers: Vec<SocketAddr>,
    /// Whether to keep uploading once the download is done.
    pub seed: bool,
    /// A completed download may share verified pieces but never fetch or write data.
    pub seed_only: bool,
    pub file_name: Option<String>,
    pub listen_port: Option<u16>,
    /// Where to keep resume data. Without it, each start checks the files again.
    pub state_dir: Option<PathBuf>,
    /// For "Add and choose later": wait for `select` once a magnet link's files are known.
    pub choose_later: bool,
    /// Whether to connect to peers. Off, the torrent only uses connections given to it.
    pub connect_out: bool,
    /// Whether peer lists from strangers may name this computer. Only for local testing.
    pub allow_loopback: bool,
    pub allowance: Arc<Allowance>,
    /// Trackers the user added. They are only ever asked about a torrent known to be public.
    pub trackers: Vec<Url>,
    /// A magnet with nothing else to go on, which the person agreed to look up on the DHT.
    /// The search announces nothing, stops after `DHT_SEARCH_LIMIT`, and a private
    /// torrent stops as soon as its details arrive.
    pub dht_search: bool,
}

/// How long a DHT search for a magnet's details may go on without an answer.
pub const DHT_SEARCH_LIMIT: Duration = Duration::from_secs(10 * 60);

/// Details found by a DHT search may not lead a private torrent on.
fn check_searched_details(options: &TorrentOptions, meta: &TorrentMeta) -> Result<()> {
    if options.dht_search && meta.private {
        return Err(reason::PRIVATE_FROM_DHT.into());
    }
    Ok(())
}

/// Refused for private torrents, because asking another tracker would tell it the hash.
pub const PRIVATE_TRACKERS: &str =
    "This torrent is private, so it can only use the trackers it came with.";

#[derive(Serialize, Debug, Clone)]
pub struct TorrentStats {
    pub state: &'static str,
    pub error: Option<String>,
    /// Set for errors the app explains in the person's language. See `reason`.
    pub error_code: Option<&'static str>,
    pub finished: bool,
    pub progress_bytes: u64,
    pub total_bytes: u64,
    pub file_progress: Vec<u64>,
    pub downloaded_bytes: u64,
    pub uploaded_bytes: u64,
    pub download_bps: u64,
    pub upload_bps: u64,
    pub peers: usize,
}

/// Speeds in bytes a second, from totals sampled once a second and smoothed a little.
#[derive(Default)]
pub(crate) struct Rates {
    down: f64,
    up: f64,
    last_down: u64,
    last_up: u64,
}

impl Rates {
    pub(crate) fn sample(&mut self, down: u64, up: u64) {
        let down_now = down.saturating_sub(self.last_down) as f64;
        let up_now = up.saturating_sub(self.last_up) as f64;
        self.down = self.down * 0.5 + down_now * 0.5;
        self.up = self.up * 0.5 + up_now * 0.5;
        self.last_down = down;
        self.last_up = up;
    }

    pub(crate) fn per_second(&self) -> (u64, u64) {
        (self.down as u64, self.up as u64)
    }
}

pub(crate) enum Event {
    WebVerified(u32),
    PieceComplete(u32),
    Fatal(anyhow::Error),
    Ban(SocketAddr),
}

struct Incoming {
    stream: BoxedStream,
    addr: Option<SocketAddr>,
    hello: Option<Hello>,
    permit: Permit,
}

/// A torrent whose details are known.
pub(crate) struct TorrentCore {
    pub meta: Arc<TorrentMeta>,
    pub storage: Arc<Storage>,
    pub picker: Mutex<Picker>,
    pub context: Context,
    pub options: TorrentOptions,
    crashed_connections: AtomicU32,
    downloaded: AtomicU64,
    uploaded: AtomicU64,
    only: Mutex<Option<Vec<usize>>>,
    checked: AtomicBool,
    /// Set by "check again": the next check ignores saved progress and reads every piece.
    distrust_saved: AtomicBool,
    /// Pieces read so far in the current check of the files.
    checked_pieces: AtomicU32,
    live: Mutex<Option<Arc<Live>>>,
    rates: Mutex<Rates>,
}

impl TorrentCore {
    pub(crate) fn lease_write(self: &Arc<Self>, chunk: Chunk) -> Option<WriteLease> {
        self.picker.lock().begin_write(chunk).then(|| WriteLease {
            core: self.clone(),
            chunk,
        })
    }
    fn new(
        meta: Arc<TorrentMeta>,
        options: TorrentOptions,
        context: Context,
        files: &TorrentFiles,
    ) -> Result<Arc<Self>> {
        meta.require_complete_layers()?;
        let wanted = meta.wanted_pieces(if options.seed_only {
            None
        } else {
            files.only.as_deref()
        })?;
        let have = Bitfield::new(meta.lengths.total_pieces());
        let mut picker = Picker::new(
            meta.lengths,
            have,
            wanted,
            u64::from(librqbit_core::random::random_u32()) << 16 | 1,
        );
        if meta.hashes.v2.is_some() {
            picker.set_data_lengths(
                (0..meta.lengths.total_pieces())
                    .map(|p| meta.piece_data_length(p).expect("validated v2 layout"))
                    .collect(),
            );
        }
        anyhow::ensure!(
            options.seed_only || options.file_name.is_none(),
            "Renamed paths are only supported for read-only seeding"
        );
        let mut storage = if options.seed_only {
            Storage::for_seeding(
                meta.clone(),
                options.output.clone(),
                options.file_name.clone(),
                files.only.as_deref(),
            )?
        } else {
            Storage::new(meta.clone(), options.output.clone())
        };
        if let Some(directory) = &files.directory {
            storage.bind_directory(directory.clone());
        }
        let storage = Arc::new(storage);
        Ok(Arc::new(Self {
            meta,
            storage,
            picker: Mutex::new(picker),
            context,
            options,
            crashed_connections: AtomicU32::new(0),
            downloaded: AtomicU64::new(0),
            uploaded: AtomicU64::new(0),
            only: Mutex::new(files.only.clone()),
            checked: AtomicBool::new(false),
            distrust_saved: AtomicBool::new(false),
            checked_pieces: AtomicU32::new(0),
            live: Mutex::new(None),
            rates: Mutex::default(),
        }))
    }

    /// Forgets which pieces are done, here and on disk, so that the next start checks every
    /// file again. Only for a torrent whose swarm has stopped.
    fn forget_progress(&self) {
        self.picker.lock().forget_progress();
        self.checked.store(false, Ordering::Release);
        self.distrust_saved.store(true, Ordering::Release);
        if let Some(state_dir) = &self.options.state_dir
            && let Err(error) = resume::forget(state_dir, self.meta.hashes)
        {
            // The flag above still makes this run read every piece.
            debug_log!("could not remove saved progress: {error}");
        }
    }

    pub fn count_uploaded(&self, bytes: u64) {
        self.uploaded.fetch_add(bytes, Ordering::Relaxed);
        self.context
            .totals
            .uploaded
            .fetch_add(bytes, Ordering::Relaxed);
    }

    pub fn count_downloaded(&self, bytes: u64) {
        self.downloaded.fetch_add(bytes, Ordering::Relaxed);
        self.context
            .totals
            .downloaded
            .fetch_add(bytes, Ordering::Relaxed);
    }

    pub fn uploads_off(&self) -> bool {
        self.context.no_upload.load(Ordering::Relaxed)
    }

    pub fn request_for(&self, chunk: Chunk) -> Option<Request> {
        self.meta
            .chunk_request(chunk.piece, chunk.index.checked_mul(crate::v2::BLOCK)?)
    }

    fn live(&self) -> Option<Arc<Live>> {
        self.live.lock().clone()
    }

    /// Finished and total bytes of the wanted pieces.
    fn progress(&self, picker: &Picker) -> (u64, u64) {
        let wanted = || picker.wanted().iter_set();
        (
            self.meta
                .bytes_in(wanted().filter(|piece| picker.have().get(*piece))),
            self.meta.bytes_in(wanted()),
        )
    }

    /// Saves which pieces we have, for a quick start next time. This needs the file times
    /// to be final, so everything goes to disk and the files are closed first.
    fn save_progress(&self) {
        let Some(state_dir) = &self.options.state_dir else {
            return;
        };
        let have = self.picker.lock().have().clone();
        let result = self.storage.sync().and_then(|()| {
            self.storage.close();
            resume::save(state_dir, &self.meta, &self.storage, &have)
        });
        if let Err(error) = result {
            debug_log!("could not save resume data: {error}");
        }
    }
}

pub(crate) struct WriteLease {
    core: Arc<TorrentCore>,
    chunk: Chunk,
}
impl Drop for WriteLease {
    fn drop(&mut self) {
        self.core.picker.lock().end_write(self.chunk);
    }
}

/// Lets trackers see this torrent's progress.
struct CoreStats(Arc<TorrentCore>);

impl TorrentStatsProvider for CoreStats {
    fn get(&self) -> TrackerCommsStats {
        let core = &self.0;
        let ((have, total), finished) = {
            let picker = core.picker.lock();
            (core.progress(&picker), picker.is_finished())
        };
        TrackerCommsStats {
            uploaded_bytes: core.uploaded.load(Ordering::Relaxed),
            downloaded_bytes: have,
            total_bytes: total,
            torrent_state: if finished || have > 0 || total > 0 {
                TrackerCommsStatsState::Live
            } else {
                TrackerCommsStatsState::Initializing
            },
        }
    }
}

/// A magnet link whose size isn't known yet. Trackers read "nothing left" as a finished copy,
/// and may then keep the other finished copies, the only ones with the details, to themselves.
struct UnknownSize;

impl TorrentStatsProvider for UnknownSize {
    fn get(&self) -> TrackerCommsStats {
        TrackerCommsStats {
            total_bytes: u64::from(crate::v2::BLOCK),
            torrent_state: TrackerCommsStatsState::Initializing,
            ..Default::default()
        }
    }
}

/// One run of a torrent's swarm, from starting or resuming until pausing.
pub(crate) struct Live {
    pub core: Arc<TorrentCore>,
    pub cancel: CancellationToken,
    pub events: mpsc::UnboundedSender<Event>,
    incoming: mpsc::Sender<Incoming>,
    admission: Arc<Admission>,
    /// For peer exchange. It counts the new peers that peers tell us about.
    found: PeerCandidates,
    /// For trackers added while the swarm runs.
    search_found: PeerCandidates,
    links: Mutex<HashMap<u64, Arc<PeerLink>>>,
    next_key: AtomicU64,
    connecting: AtomicUsize,
}

impl Live {
    /// Adds a connected peer, unless it is already connected or is ourselves.
    #[cfg(test)]
    pub fn register(
        &self,
        peer_id: Id20,
        addr: Option<SocketAddr>,
        incoming: bool,
    ) -> Option<Arc<PeerLink>> {
        self.register_connection(peer_id, addr, incoming, Default::default())
    }

    pub fn register_connection(
        &self,
        peer_id: Id20,
        addr: Option<SocketAddr>,
        incoming: bool,
        connection: crate::details::ConnectionInfo,
    ) -> Option<Arc<PeerLink>> {
        if peer_id == self.core.context.peer_id {
            return None;
        }
        let mut links = self.links.lock();
        if links.values().any(|link| link.peer_id == peer_id) {
            return None;
        }
        let key = self.next_key.fetch_add(1, Ordering::Relaxed);
        let mut link = PeerLink::new(key, peer_id, addr, incoming);
        link.connection = connection;
        let link = Arc::new(link);
        links.insert(key, link.clone());
        Some(link)
    }

    fn sample_peer_rates(&self) {
        for link in self.links() {
            link.sample_rates();
        }
    }

    /// The fastest peers first.
    fn peer_details(&self) -> Vec<PeerDetails> {
        let mut peers: Vec<PeerDetails> = self.links().iter().map(|link| link.details()).collect();
        peers.sort_by(|left, right| {
            (right.download_bps, right.upload_bps, &left.address).cmp(&(
                left.download_bps,
                left.upload_bps,
                &right.address,
            ))
        });
        peers
    }

    pub fn forget(&self, key: u64) {
        self.links.lock().remove(&key);
    }

    fn links(&self) -> Vec<Arc<PeerLink>> {
        self.links.lock().values().cloned().collect()
    }

    pub fn nudge_all(&self) {
        for link in self.links() {
            link.nudge();
        }
    }

    pub fn discovered(&self, peers: impl Iterator<Item = SocketAddr>) {
        for peer in peers {
            self.found.try_send(peer);
        }
    }

    /// Tells the other peers asked for this chunk that it has arrived.
    pub fn chunk_finished(&self, chunk: Chunk, from: u64) {
        for link in self.links() {
            if link.key != from {
                link.chunk_finished_elsewhere(chunk);
            }
        }
    }

    /// Starts uploading to a peer at once when a slot is free. Otherwise it waits its turn.
    pub fn try_unchoke(&self, link: &PeerLink) {
        if self.core.uploads_off() {
            return;
        }
        let open = self
            .links()
            .iter()
            .filter(|link| !link.is_choking())
            .count();
        if open < UPLOAD_SLOTS {
            link.unchoke();
        }
    }

    /// Decides who gets an upload slot. Peers that give us the most keep their slots,
    /// because that rewards sharing. One slot rotates, so that new peers get a chance.
    fn rechoke(&self, seen: &mut HashMap<u64, u64>, seeding: bool, turn: u32) {
        if self.core.uploads_off() {
            self.choke_all();
            return;
        }
        let links = self.links();
        let mut interested: Vec<(u64, Arc<PeerLink>)> = links
            .iter()
            .filter(|link| link.is_interested())
            .map(|link| {
                let total = if seeding {
                    link.uploaded.load(Ordering::Relaxed)
                } else {
                    link.downloaded.load(Ordering::Relaxed)
                };
                let previous = seen.insert(link.key, total).unwrap_or(0);
                (total.saturating_sub(previous), link.clone())
            })
            .collect();
        interested.sort_by_key(|(gain, link)| (std::cmp::Reverse(*gain), link.key));
        let keep = UPLOAD_SLOTS.saturating_sub(1).min(interested.len());
        let rest = interested.len() - keep;
        let rotating = (rest > 0).then(|| keep + turn as usize % rest);
        for (position, (_, link)) in interested.iter().enumerate() {
            if position < keep || Some(position) == rotating {
                link.unchoke();
            } else {
                link.choke();
            }
        }
        for link in links.iter().filter(|link| !link.is_interested()) {
            link.choke();
        }
    }

    fn choke_all(&self) {
        for link in self.links() {
            link.choke();
        }
    }

    fn piece_passed(&self, piece: u32) {
        let added = self.core.picker.lock().piece_passed(piece);
        if added {
            for link in self.links() {
                link.push(Out::Have(piece));
                link.nudge();
            }
        }
    }

    fn piece_failed(&self, piece: u32) {
        let blamed = self.core.picker.lock().piece_failed(piece);
        debug_log!("piece {piece} failed its hash check");
        let links = self.links.lock();
        for key in blamed {
            if let Some(link) = links.get(&key)
                && link.add_strike(MAX_STRIKES)
            {
                link.kick();
                if let Some(addr) = link.addr {
                    let _ = self.events.send(Event::Ban(addr));
                }
            }
        }
        drop(links);
        self.nudge_all();
    }
}

#[derive(Default)]
struct PeerEntry {
    next_try: Option<Instant>,
    failures: u32,
    connected: bool,
}

/// Every peer heard of, and when each should be tried next.
#[derive(Default)]
struct PeerBook {
    peers: HashMap<SocketAddr, PeerEntry>,
    banned: HashSet<IpAddr>,
}

pub(crate) fn can_reach(addr: SocketAddr) -> bool {
    let ip = addr.ip().to_canonical();
    let reserved = match ip {
        // 0.x.x.x is not an address, and 240 and above are reserved or broadcast.
        IpAddr::V4(ip) => ip.octets()[0] == 0 || ip.octets()[0] >= 240,
        IpAddr::V6(ip) => ip.is_unspecified(),
    };
    addr.port() != 0 && !reserved && !ip.is_multicast()
}

impl PeerBook {
    fn start(
        options: &TorrentOptions,
        context: &Context,
    ) -> (Self, PeerCandidates, mpsc::Receiver<SocketAddr>) {
        let mut book = Self::default();
        for &peer in &options.peers {
            book.add(peer);
        }
        let (tx, rx) = PeerCandidates::channel(
            book.peers.keys().copied(),
            options.allow_loopback,
            context.peers.gate.clone(),
        );
        (book, tx, rx)
    }

    /// Adds a peer the user named.
    fn add(&mut self, addr: SocketAddr) {
        if can_reach(addr) && self.peers.len() < MAX_KNOWN_PEERS {
            self.peers.entry(addr).or_default();
        }
    }

    /// Adds a peer from a tracker, the DHT or another peer. Those are strangers, and they
    /// must not be able to make this computer connect to services on itself.
    fn add_found(&mut self, addr: SocketAddr, allow_loopback: bool) {
        if allow_loopback || is_public_endpoint(addr) {
            self.add(addr);
        }
    }

    #[cfg(test)]
    fn next_ready(&mut self, now: Instant) -> Option<SocketAddr> {
        self.next_ready_for(now, |_| Some(()))
            .map(|(addr, ())| addr)
    }

    fn next_ready_for<T>(
        &mut self,
        now: Instant,
        mut reserve: impl FnMut(SocketAddr) -> Option<T>,
    ) -> Option<(SocketAddr, T)> {
        let banned = &self.banned;
        self.peers.iter_mut().find_map(|(addr, entry)| {
            if !entry.connected
                && !banned.contains(&addr.ip())
                && entry.next_try.is_none_or(|next| next <= now)
            {
                let permit = reserve(*addr)?;
                entry.connected = true;
                Some((*addr, permit))
            } else {
                None
            }
        })
    }

    /// Waits longer each time a peer is no use, and only briefly after one that was.
    fn ended(&mut self, addr: SocketAddr, useful: bool, now: Instant) {
        if let Some(entry) = self.peers.get_mut(&addr) {
            entry.connected = false;
            entry.failures = if useful { 0 } else { entry.failures + 1 };
            let wait = if entry.failures < QUICK_TRIES {
                FIRST_RETRY.saturating_mul(1 << entry.failures)
            } else {
                RETRY_AFTER_GIVING_UP
            };
            entry.next_try = Some(now + wait);
        }
    }

    fn ban(&mut self, addr: SocketAddr) {
        self.banned.insert(addr.ip());
    }

    fn is_banned(&self, addr: SocketAddr) -> bool {
        self.banned.contains(&addr.ip())
    }
}

struct RunHandle {
    cancel: CancellationToken,
    task: JoinHandle<()>,
}

/// A tracker the user added, and the search asking it while the swarm runs.
struct AddedTracker {
    url: Url,
    search: Option<CancellationToken>,
}

#[derive(Default)]
struct TorrentFiles {
    only: Option<Vec<usize>>,
    directory: Option<Arc<crate::storage::Directory>>,
}

pub struct Torrent {
    hashes: crate::v2::InfoHashes,
    registry: OnceLock<std::sync::Weak<crate::session::Registry>>,
    context: Context,
    options: TorrentOptions,
    trackers: Vec<Url>,
    meta: OnceLock<Arc<TorrentMeta>>,
    core: OnceLock<Arc<TorrentCore>>,
    phase: Mutex<Phase>,
    /// The code of the error in `phase`, when it has one.
    error_code: Mutex<Option<&'static str>>,
    /// A paused torrent keeps its directory pinned. Removal takes this state even if
    /// a caller still holds the torrent to inspect its metadata or statistics.
    files: Mutex<Option<TorrentFiles>>,
    selected: Notify,
    run: tokio::sync::Mutex<Option<RunHandle>>,
    board: Arc<TrackerBoard>,
    added: Mutex<Vec<AddedTracker>>,
    dht_found: Arc<AtomicUsize>,
    pex_found: Arc<AtomicUsize>,
}

impl Torrent {
    pub fn from_meta(
        meta: Arc<TorrentMeta>,
        options: TorrentOptions,
        context: Context,
    ) -> Result<Arc<Self>> {
        meta.require_complete_layers()?;
        meta.wanted_pieces(options.only.as_deref())?;
        let torrent = Self::blank(meta.hashes, meta.trackers.clone(), options, context);
        let _ = torrent.meta.set(meta.clone());
        if meta.private {
            torrent.drop_added_trackers();
        }
        Ok(Arc::new(torrent))
    }

    pub fn from_magnet(
        hashes: impl Into<crate::v2::InfoHashes>,
        trackers: Vec<Url>,
        options: TorrentOptions,
        context: Context,
    ) -> Arc<Self> {
        Arc::new(Self::blank(hashes.into(), trackers, options, context))
    }

    fn blank(
        hashes: crate::v2::InfoHashes,
        trackers: Vec<Url>,
        mut options: TorrentOptions,
        context: Context,
    ) -> Self {
        let board = TrackerBoard::new(&trackers);
        let mut added = Vec::new();
        for url in &options.trackers {
            if trackers.contains(url)
                || added
                    .iter()
                    .any(|tracker: &AddedTracker| tracker.url == *url)
                || trackers.len() + added.len() >= MAX_TRACKERS
            {
                continue;
            }
            board.add(url.clone(), true);
            added.push(AddedTracker {
                url: url.clone(),
                search: None,
            });
        }
        Self {
            hashes,
            registry: OnceLock::new(),
            context,
            files: Mutex::new(Some(TorrentFiles {
                only: options.only.take(),
                directory: options.directory.take(),
            })),
            options,
            trackers,
            meta: OnceLock::new(),
            core: OnceLock::new(),
            phase: Mutex::new(Phase::Paused),
            error_code: Mutex::new(None),
            selected: Notify::new(),
            run: tokio::sync::Mutex::new(None),
            board,
            added: Mutex::new(added),
            dht_found: Arc::default(),
            pex_found: Arc::default(),
        }
    }

    /// A private torrent's hash must never reach a tracker it didn't come with.
    fn drop_added_trackers(&self) {
        for tracker in std::mem::take(&mut *self.added.lock()) {
            debug_log!("not using {} for a private torrent", tracker.url);
            if let Some(search) = tracker.search {
                search.cancel();
            }
            self.board.remove(&tracker.url);
        }
    }

    pub fn hashes(&self) -> crate::v2::InfoHashes {
        self.meta.get().map_or(self.hashes, |m| m.hashes)
    }
    pub fn key(&self) -> String {
        self.hashes.key()
    }

    pub(crate) fn set_registry(&self, registry: std::sync::Weak<crate::session::Registry>) {
        let _ = self.registry.set(registry);
    }
    fn install_metadata(&self, meta: Arc<TorrentMeta>) -> Result<()> {
        meta.require_complete_layers()?;
        let registry = self.registry.get().and_then(std::sync::Weak::upgrade);
        let guard = registry.as_ref().map(|r| r.lock());
        if let Some(others) = &guard {
            anyhow::ensure!(
                !others
                    .values()
                    .any(|other| !std::ptr::eq(self, other.as_ref())
                        && other.hashes().wire_overlaps(meta.hashes)),
                "This torrent was already added through another v1/v2 identity"
            );
        }
        // Keep the check and publication under the same registry lock: simultaneous
        // btih/btmh magnet resolutions must not start writers for the same content.
        let _ = self.meta.set(meta);
        Ok(())
    }

    /// The torrent's details, once they are known.
    pub fn meta(&self) -> Option<Arc<TorrentMeta>> {
        self.meta.get().cloned()
    }

    fn failed_phase(&self, error: anyhow::Error) -> Phase {
        *self.error_code.lock() = reason::code_of(&error);
        Phase::Error(format!("{error:#}"))
    }

    fn set_phase(&self, phase: Phase) {
        *self.phase.lock() = phase;
    }

    pub fn is_paused(&self) -> bool {
        *self.phase.lock() == Phase::Paused
    }

    /// Starts or resumes a managed torrent. A removed torrent stays stopped.
    pub async fn start(self: &Arc<Self>) {
        let mut run = self.run.lock().await;
        self.start_run(&mut run);
    }

    fn start_run(self: &Arc<Self>, run: &mut Option<RunHandle>) {
        if self.files.lock().is_none()
            || run
                .as_ref()
                .is_some_and(|handle| !handle.task.is_finished())
        {
            return;
        }
        // Nothing should see this torrent as paused while its task gets going.
        *self.error_code.lock() = None;
        if let Some(core) = self.core.get() {
            core.checked.store(false, Ordering::Release);
            core.checked_pieces.store(0, Ordering::Relaxed);
        }
        self.set_phase(if self.meta.get().is_some() {
            Phase::Checking
        } else {
            Phase::Metadata
        });
        let cancel = CancellationToken::new();
        let task = tokio::spawn(self.clone().lifetime(cancel.clone()));
        *run = Some(RunHandle { cancel, task });
    }

    /// Stops all traffic and waits until it has stopped. Everything is kept for resuming.
    pub async fn pause(&self) {
        let mut run = self.run.lock().await;
        self.stop_run(&mut run).await;
    }

    async fn stop_run(&self, run: &mut Option<RunHandle>) {
        if let Some(handle) = run.as_mut() {
            handle.cancel.cancel();
            // A cancelled caller or another stop must still be able to join this task.
            let _ = (&mut handle.task).await;
            *run = None;
        }
        let mut phase = self.phase.lock();
        if !matches!(*phase, Phase::Error(_) | Phase::Finished) {
            *phase = Phase::Paused;
        }
    }

    pub(crate) async fn remove(&self) {
        let mut run = self.run.lock().await;
        self.stop_run(&mut run).await;
        self.files.lock().take();
        if let Some(core) = self.core.get() {
            core.storage.release();
        }
    }

    /// Stops sending data to this torrent's peers straight away.
    pub(crate) fn stop_uploading(&self) {
        if let Some(live) = self.core.get().and_then(|core| core.live()) {
            live.choke_all();
        }
    }

    pub fn allowance(&self) -> &Allowance {
        &self.options.allowance
    }

    /// Chooses which files to download, at any time.
    pub fn select(&self, only: Option<Vec<usize>>) -> Result<()> {
        let mut files = self.files.lock();
        let files = files.as_mut().context("This torrent was removed")?;
        anyhow::ensure!(
            !self.options.seed_only,
            "Stop read-only sharing before changing its file selection"
        );
        if let Some(meta) = self.meta.get() {
            meta.wanted_pieces(only.as_deref())?;
        }
        if let Some(core) = self.core.get() {
            let wanted = core.meta.wanted_pieces(only.as_deref())?;
            core.picker.lock().set_wanted(wanted);
            core.storage
                .create_empty_files(only.as_deref())
                .context("Could not create the download files")?;
            *core.only.lock() = only.clone();
            if let Some(live) = core.live() {
                live.nudge_all();
            }
        }
        files.only = only;
        self.selected.notify_one();
        Ok(())
    }

    async fn lifetime(self: Arc<Self>, cancel: CancellationToken) {
        match self.run_stages(&cancel).await {
            Ok(()) => {}
            Err(error) => {
                self.set_phase(self.failed_phase(error));
            }
        }
    }

    async fn run_stages(self: &Arc<Self>, cancel: &CancellationToken) -> Result<()> {
        let meta = match self.meta.get() {
            Some(meta) => meta.clone(),
            None => {
                self.set_phase(Phase::Metadata);
                let Some(meta) = self.fetch_metadata(cancel).await? else {
                    return Ok(());
                };
                // Checked before anything is saved or started, so a private torrent found
                // this way leaves nothing behind that could lead it on later.
                check_searched_details(&self.options, &meta)?;
                self.install_metadata(meta.clone())?;
                if let Some(state_dir) = &self.options.state_dir
                    && let Err(error) = resume::save_info(state_dir, &meta)
                {
                    debug_log!("could not save the torrent's details: {error}");
                }
                meta
            }
        };
        let core = match self.core.get() {
            Some(core) => core.clone(),
            None => {
                if self.options.choose_later
                    && self
                        .files
                        .lock()
                        .as_ref()
                        .is_some_and(|files| files.only.is_none())
                {
                    self.set_phase(Phase::Ready);
                    tokio::select! {
                        _ = cancel.cancelled() => return Ok(()),
                        _ = self.selected.notified() => {}
                    }
                }
                let files = self.files.lock();
                let files = files.as_ref().context("This torrent was removed")?;
                let core =
                    TorrentCore::new(meta, self.options.clone(), self.context.clone(), files)?;
                self.core.get_or_init(|| core).clone()
            }
        };
        self.set_phase(Phase::Checking);
        match check_existing(&core, cancel).await {
            Ok(true) => core.checked.store(true, Ordering::Release),
            stopped => {
                core.storage.close();
                return stopped.map(|_| ());
            }
        }
        if let Some(phase) = run_swarm(self, core, cancel.clone()).await {
            self.set_phase(phase);
        }
        Ok(())
    }

    async fn fetch_metadata(&self, cancel: &CancellationToken) -> Result<Option<Arc<TorrentMeta>>> {
        // Ending this stage must also end the searches started for it.
        let cancel = cancel.child_token();
        let _stop_search = cancel.clone().drop_guard();
        let (mut book, found_tx, mut found) = PeerBook::start(&self.options, &self.context);
        // Trackers the user added wait until the details say the torrent is public.
        if let Some(discovery) = &self.context.discovery {
            for info_hash in self.hashes.wires() {
                discovery.start(Search {
                    info_hash,
                    trackers: self.trackers.clone(),
                    private: None,
                    stats: Box::new(UnknownSize),
                    found: found_tx.clone(),
                    cancel: cancel.clone(),
                    ask_dht: true,
                    search_only: self.options.dht_search,
                    board: self.board.clone(),
                    dht_found: Some(self.dht_found.clone()),
                });
            }
        }
        let allow_loopback = self.options.allow_loopback;
        let budget = metadata::Budget::default();
        let mut attempts: JoinSet<(SocketAddr, Result<metadata::Fetched>)> = JoinSet::new();
        let mut tick = tokio::time::interval(Duration::from_secs(1));
        // A DHT search alone gives up in the end. Other magnets wait for their trackers.
        let give_up = self
            .options
            .dht_search
            .then(|| Instant::now() + DHT_SEARCH_LIMIT);
        let gave_up = async {
            match give_up {
                Some(at) => tokio::time::sleep_until(at).await,
                None => std::future::pending().await,
            }
        };
        tokio::pin!(gave_up);
        loop {
            tokio::select! {
                _ = cancel.cancelled() => return Ok(None),
                _ = &mut gave_up => return Err(reason::DHT_SEARCH_TIMEOUT.into()),
                Some(peer) = found.recv() => book.add_found(peer, allow_loopback),
                Some(done) = attempts.join_next(), if !attempts.is_empty() => {
                    let Ok((addr, result)) = done else {
                        continue;
                    };
                    let meta = result.and_then(|info| {
                        let mut meta=TorrentMeta::from_hashes(self.hashes, info.bytes.clone(), self.trackers.clone())?;
                        if let Some(layers)=info.layers {crate::v2::install_layers(&mut meta,&layers)?;}
                        Ok(meta)
                    });
                    match meta {
                        Ok(meta) => return Ok(Some(Arc::new(meta))),
                        Err(error) => {
                            debug_log!("no metadata from {addr}: {error:#}");
                            book.ended(addr, false, Instant::now());
                        }
                    }
                }
                _ = tick.tick() => {}
            }
            while self.options.connect_out && attempts.len() < MAX_METADATA_ATTEMPTS {
                let Some((addr, ())) = book.next_ready_for(Instant::now(), |a| {
                    (!self.context.peers.gate.blocks(a.ip())).then_some(())
                }) else {
                    break;
                };
                let our_id = self.context.peer_id;
                let hashes = self.hashes;
                let budget = budget.clone();
                let transports = self.context.peers.clone();
                let named = self.options.peers.contains(&addr);
                attempts.spawn(async move {
                    let result = timeout(METADATA_TIMEOUT, async {
                        let mut last = anyhow!("No compatible torrent swarm");
                        for wire in hashes.wires() {
                            let result = async {
                                let (stream, _) = transports.connect(addr, wire, named).await?;
                                metadata::fetch_on(stream, hashes, wire, our_id, budget.clone())
                                    .await
                            }
                            .await;
                            match result {
                                Ok(info) => return Ok(info),
                                Err(error) => last = error,
                            }
                        }
                        Err(last)
                    })
                    .await
                    .unwrap_or_else(|_| Err(anyhow!("timed out")));
                    (addr, result)
                });
            }
        }
    }

    /// Hands a connection from the listener to this torrent, if it is running.
    pub(crate) fn offer(&self, stream: BoxedStream, addr: SocketAddr, hello: Hello) -> Result<()> {
        self.queue_stream(stream, Some(addr), Some(hello))
    }

    #[cfg(test)]
    pub(crate) fn live(&self) -> Arc<Live> {
        self.core.get().and_then(|core| core.live()).unwrap()
    }

    /// Connects this torrent to a peer over an existing stream. Both sides call this.
    #[cfg(test)]
    pub fn connect_stream(&self, stream: BoxedStream) -> Result<()> {
        self.queue_stream(stream, None, None)
    }

    fn queue_stream(
        &self,
        stream: BoxedStream,
        addr: Option<SocketAddr>,
        hello: Option<Hello>,
    ) -> Result<()> {
        let live = self
            .core
            .get()
            .and_then(|core| core.live())
            .context("this torrent is not running")?;
        anyhow::ensure!(!live.cancel.is_cancelled(), "this torrent is stopping");
        let permit = live
            .admission
            .try_acquire(addr)
            .context("peer connection limit reached")?;
        live.incoming
            .try_send(Incoming {
                stream,
                addr,
                hello,
                permit,
            })
            .map_err(|_| anyhow!("this torrent's connection queue is full or stopping"))
    }

    /// How many connections ended in a panic. Anything above zero is a bug.
    #[cfg(test)]
    pub fn crashed_connections(&self) -> u32 {
        self.core
            .get()
            .map_or(0, |core| core.crashed_connections.load(Ordering::Relaxed))
    }

    pub fn stats(&self) -> TorrentStats {
        let phase = self.phase.lock().clone();
        let error = match &phase {
            Phase::Error(message) => Some(message.clone()),
            _ => None,
        };
        let error_code = error.as_ref().and(*self.error_code.lock());
        let Some(core) = self.core.get() else {
            return TorrentStats {
                state: phase.name(),
                error,
                error_code,
                finished: false,
                progress_bytes: 0,
                total_bytes: 0,
                file_progress: Vec::new(),
                downloaded_bytes: 0,
                uploaded_bytes: 0,
                download_bps: 0,
                upload_bps: 0,
                peers: 0,
            };
        };
        let (progress_bytes, total_bytes, file_progress, finished) = {
            let picker = core.picker.lock();
            let (progress, total) = core.progress(&picker);
            (
                progress,
                total,
                core.meta.file_progress(picker.have()),
                picker.is_finished(),
            )
        };
        let (download_bps, upload_bps) = core.rates.lock().per_second();
        TorrentStats {
            state: phase.name(),
            error,
            error_code,
            // Pieces found on disk don't count as finished until checking is over.
            finished: finished && core.checked.load(Ordering::Acquire),
            progress_bytes,
            total_bytes,
            file_progress,
            downloaded_bytes: core.downloaded.load(Ordering::Relaxed),
            uploaded_bytes: core.uploaded.load(Ordering::Relaxed),
            download_bps,
            upload_bps,
            peers: core.live().map_or(0, |live| live.links.lock().len()),
        }
    }

    /// The pieces, peers and trackers, for the status window.
    pub fn details(&self) -> TorrentDetails {
        let private = self.meta.get().map(|meta| meta.private);
        let checking = *self.phase.lock() == Phase::Checking;
        let core = self.core.get();
        let pieces = core.map(|core| {
            let picker = core.picker.lock();
            let have = picker
                .wanted()
                .iter_set()
                .filter(|piece| picker.have().get(*piece))
                .count() as u32;
            PieceDetails {
                total: picker.have().len(),
                wanted: picker.wanted().count(),
                have,
                in_progress: picker.in_progress_count() as u32,
                checked: checking.then(|| core.checked_pieces.load(Ordering::Relaxed)),
                map: piece_map(&picker, MAP_CELLS),
            }
        });
        let live = core.and_then(|core| core.live());
        let discovery = self.context.discovery.as_ref();
        let trackers_on = discovery.is_some_and(|discovery| discovery.uses_trackers());
        let dht_on = discovery.is_some_and(|discovery| discovery.uses_dht());
        let source = |on: bool, running: bool, peers: &AtomicUsize| SourceDetails {
            state: match (on, private) {
                (false, _) => SourceState::Off,
                (true, Some(true)) => SourceState::Private,
                (true, Some(false)) if running => SourceState::On,
                _ => SourceState::Waiting,
            },
            peers: peers.load(Ordering::Relaxed),
        };
        TorrentDetails {
            private,
            pieces,
            peers: live
                .as_ref()
                .map(|live| live.peer_details())
                .unwrap_or_default(),
            trackers: self.board.snapshot(trackers_on, Instant::now()),
            dht: source(dht_on, live.is_some(), &self.dht_found),
            pex: source(true, live.is_some(), &self.pex_found),
        }
    }

    /// Reads and hashes every chosen piece again, ignoring saved progress. Only pieces that
    /// pass count, and the rest download again. The swarm stops for the check, and a torrent
    /// that was running starts again by itself.
    pub async fn recheck(self: &Arc<Self>) -> Result<()> {
        let mut run = self.run.lock().await;
        anyhow::ensure!(self.files.lock().is_some(), "This torrent was removed");
        anyhow::ensure!(
            !self.options.seed_only,
            "A torrent that is only shared can't be checked again"
        );
        let core = self
            .core
            .get()
            .cloned()
            .context("This torrent's files aren't chosen yet, so there is nothing to check")?;
        let phase = self.phase.lock().clone();
        if phase == Phase::Checking {
            return Ok(());
        }
        let running = !matches!(phase, Phase::Paused | Phase::Error(_));
        self.stop_run(&mut run).await;
        core.forget_progress();
        if running {
            self.start_run(&mut run);
        }
        Ok(())
    }

    /// Adds a tracker the user typed. While the swarm runs it is asked at once. The app keeps
    /// the list and passes it with `add`, so it survives a restart.
    pub fn add_tracker(&self, text: &str) -> Result<()> {
        let meta = self
            .meta
            .get()
            .context("This torrent's details haven't arrived yet. Try again when they have.")?;
        anyhow::ensure!(!meta.private, PRIVATE_TRACKERS);
        let url = parse_tracker(text)?;
        anyhow::ensure!(
            self.options.allow_loopback || !crate::discovery::stays_local(&url),
            "That tracker leads to this computer or its network, so it can't be used."
        );
        let mut added = self.added.lock();
        anyhow::ensure!(
            !meta.trackers.contains(&url) && !added.iter().any(|tracker| tracker.url == url),
            "This torrent already uses that tracker."
        );
        anyhow::ensure!(
            meta.trackers.len() + added.len() < MAX_TRACKERS,
            "This torrent already has {MAX_TRACKERS} trackers."
        );
        self.board.add(url.clone(), true);
        let search = self.ask_added_tracker(&url);
        added.push(AddedTracker { url, search });
        Ok(())
    }

    /// Stops using a tracker the user added. The torrent's own trackers stay.
    pub fn remove_tracker(&self, text: &str) -> Result<()> {
        let url = Url::parse(text.trim()).context("That isn't a tracker address.")?;
        let mut added = self.added.lock();
        let position = added
            .iter()
            .position(|tracker| tracker.url == url)
            .context("Only trackers you added can be removed.")?;
        if let Some(search) = added.remove(position).search {
            search.cancel();
        }
        self.board.remove(&url);
        Ok(())
    }

    /// Starts asking one added tracker, if the swarm is running.
    fn ask_added_tracker(&self, url: &Url) -> Option<CancellationToken> {
        let core = self.core.get()?;
        let live = core.live()?;
        let discovery = self.context.discovery.as_ref()?;
        let cancel = live.cancel.child_token();
        for info_hash in self.hashes().wires() {
            discovery.start(Search {
                info_hash,
                trackers: vec![url.clone()],
                private: Some(false),
                stats: Box::new(CoreStats(core.clone())),
                found: live.search_found.clone(),
                cancel: cancel.clone(),
                ask_dht: false,
                search_only: false,
                board: self.board.clone(),
                dht_found: None,
            });
        }
        Some(cancel)
    }

    /// Each added tracker gets its own search, so that removing one stops only that one.
    fn ask_added_trackers(&self) {
        let mut added = self.added.lock();
        for tracker in added.iter_mut() {
            tracker.search = self.ask_added_tracker(&tracker.url);
        }
    }
}

/// A tracker address the user typed, checked like the ones in torrent files.
fn parse_tracker(text: &str) -> Result<Url> {
    let text = text.trim();
    anyhow::ensure!(
        text.len() <= MAX_TRACKER_URL_BYTES,
        "That tracker address is too long."
    );
    let url = usable_tracker(text)
        .context("Enter a tracker address that starts with http://, https:// or udp://")?;
    anyhow::ensure!(
        url.host().is_some(),
        "That tracker address has no server name."
    );
    anyhow::ensure!(
        url.scheme() != "udp" || url.port().is_some(),
        "A udp:// tracker address needs a port, such as udp://tracker.example.org:6969"
    );
    Ok(url)
}

/// The swarm reserves this slot before spawning an outgoing attempt. Keep it through
/// transport and handshake fallbacks; release on a valid handshake or cancellation.
struct PendingConnection<'a> {
    counter: &'a AtomicUsize,
    pending: bool,
}

impl PendingConnection<'_> {
    fn finish(&mut self) {
        if self.pending {
            self.pending = false;
            self.counter.fetch_sub(1, Ordering::Relaxed);
        }
    }
}

impl Drop for PendingConnection<'_> {
    fn drop(&mut self) {
        self.finish();
    }
}

/// Finishes the handshake on a stream, then runs the connection. Returns whether the peer
/// was any use.
async fn serve_peer(
    live: Arc<Live>,
    mut stream: BoxedStream,
    addr: Option<SocketAddr>,
    hello: Option<Hello>,
    pending: Option<&mut PendingConnection<'_>>,
    connection: crate::details::ConnectionInfo,
    wire_hash: Id20,
) -> bool {
    let hashes = live.core.meta.hashes;
    let info_hash = hello.map_or(wire_hash, |h| h.hash);
    let our_id = live.core.context.peer_id;
    // Only the listener reads a handshake before handing a connection over.
    let incoming = hello.is_some();
    let handshake = async {
        crate::peer::send_handshake(&mut stream, info_hash, our_id, hashes.v2.is_some()).await?;
        match hello {
            Some(hello) => Ok(hello),
            None => {
                let (their_hash, mut hello) = read_handshake(&mut stream).await?;
                hello.connection = connection;
                anyhow::ensure!(
                    their_hash == info_hash
                        || hashes.v1 == Some(info_hash)
                            && hashes
                                .v2
                                .is_some_and(|h| h.truncate_for_dht() == their_hash),
                    "peer is on another torrent"
                );
                Ok(hello)
            }
        }
    };
    let shaken: Result<Hello> = tokio::select! {
        _ = live.cancel.cancelled() => return false,
        result = handshake => result,
    };
    match shaken {
        Ok(hello) => {
            if let Some(pending) = pending {
                pending.finish();
            }
            run_connection(live, stream, hello, addr, incoming).await
        }
        Err(error) => {
            debug_log!("handshake with {addr:?} failed: {error:#}");
            false
        }
    }
}

async fn connect_and_serve(live: Arc<Live>, addr: SocketAddr, _permit: Permit) -> bool {
    let cancel = live.cancel.clone();
    let hashes = live.core.meta.hashes;
    let mut pending = PendingConnection {
        counter: &live.connecting,
        pending: true,
    };
    for wire_hash in hashes.wires() {
        let connected = tokio::select! {
            _ = cancel.cancelled() => return false,
            connected = live.core.context.peers.connect(addr, wire_hash, live.core.options.peers.contains(&addr)) => connected,
        };
        match connected {
            Ok((stream, connection)) => {
                let useful = serve_peer(
                    live.clone(),
                    stream,
                    Some(addr),
                    None,
                    Some(&mut pending),
                    connection,
                    wire_hash,
                )
                .await;
                // A completed handshake has already selected a compatible swarm.
                // Only failed handshakes should try the other hybrid wire identity.
                if !pending.pending {
                    return useful;
                }
            }
            Err(error) => {
                debug_log!("could not connect to {addr}: {error:#}");
            }
        }
    }
    false
}

/// Works out what is already on disk. Returns false if it was stopped before the end.
async fn check_existing(core: &Arc<TorrentCore>, cancel: &CancellationToken) -> Result<bool> {
    let trust_saved = !core.distrust_saved.load(Ordering::Acquire);
    let saved = match &core.options.state_dir {
        Some(state_dir) if trust_saved => {
            let state_dir = state_dir.clone();
            let meta = core.meta.clone();
            let storage = core.storage.clone();
            tokio::task::spawn_blocking(move || resume::load(&state_dir, &meta, &storage)).await?
        }
        _ => None,
    };
    // A backup or a copy can preserve both length and mtime. The saved map
    // narrows what to read, but only a matching piece hash restores ownership.
    core.picker.lock().forget_progress();
    if (saved.is_some() || core.storage.any_file_exists()?)
        && !hash_files(core, saved, cancel).await?
    {
        return Ok(false);
    }
    // A check that ran to the end makes saved progress trustworthy again.
    core.distrust_saved.store(false, Ordering::Release);
    let only = core.only.lock().clone();
    core.storage
        .create_empty_files(only.as_deref())
        .context("Could not create the download files")?;
    if core.options.seed_only {
        anyhow::ensure!(
            core.picker.lock().have().count() > 0,
            "No complete, verified pieces are available to share"
        );
    }
    Ok(true)
}

async fn hash_files(
    core: &Arc<TorrentCore>,
    saved: Option<Bitfield>,
    cancel: &CancellationToken,
) -> Result<bool> {
    let pieces = core.meta.lengths.total_pieces();
    let saved = saved.map(Arc::new);
    let next = Arc::new(AtomicU32::new(0));
    let stop = Arc::new(AtomicBool::new(false));
    let mut workers: JoinSet<io::Result<()>> = JoinSet::new();
    for _ in 0..hash_workers() {
        let (core, next, stop) = (core.clone(), next.clone(), stop.clone());
        let saved = saved.clone();
        workers.spawn_blocking(move || {
            while !stop.load(Ordering::Relaxed) {
                let piece = next.fetch_add(1, Ordering::Relaxed);
                if piece >= pieces {
                    break;
                }
                if saved.as_ref().is_none_or(|map| map.get(piece))
                    && core.storage.piece_matches(piece)?
                {
                    core.picker.lock().piece_passed(piece);
                }
                core.checked_pieces.fetch_add(1, Ordering::Relaxed);
            }
            Ok(())
        });
    }
    // A blocking hash may still hold a file when a different worker fails.
    // Stop scheduling pieces and join every worker before the torrent can be removed.
    let mut outcome = Ok(true);
    while !workers.is_empty() {
        tokio::select! {
            _ = cancel.cancelled(), if matches!(outcome, Ok(true)) => {
                stop.store(true, Ordering::Relaxed);
                outcome = Ok(false);
            }
            Some(done) = workers.join_next() => {
                let checked = done.context("The file checker stopped unexpectedly")
                    .and_then(|result| result.context("Could not read the download files"));
                if let Err(error) = checked && outcome.is_ok() {
                    stop.store(true, Ordering::Relaxed);
                    outcome = Err(error);
                }
            }
        }
    }
    outcome
}

/// Runs the swarm until it is stopped. Returns the phase to move to, if a new one is due.
async fn run_swarm(
    torrent: &Torrent,
    core: Arc<TorrentCore>,
    cancel: CancellationToken,
) -> Option<Phase> {
    let (events_tx, mut events) = mpsc::unbounded_channel();
    let (incoming_tx, mut incoming) = mpsc::channel(MAX_PEERS);
    let (mut book, found_tx, mut found) = PeerBook::start(&core.options, &core.context);
    let live = Arc::new(Live {
        core: core.clone(),
        cancel: cancel.clone(),
        events: events_tx,
        incoming: incoming_tx,
        admission: Admission::new(MAX_PEERS),
        found: found_tx.counted(torrent.pex_found.clone()),
        search_found: found_tx.clone(),
        links: Mutex::default(),
        next_key: AtomicU64::new(0),
        connecting: AtomicUsize::new(0),
    });
    *core.live.lock() = Some(live.clone());
    // Callers may offer a socket as soon as they observe Live.
    torrent.set_phase(Phase::Live);

    let search_cancel = cancel.child_token();
    if let Some(discovery) = &core.context.discovery {
        for info_hash in core.meta.hashes.wires() {
            discovery.start(Search {
                info_hash,
                trackers: core.meta.trackers.clone(),
                private: Some(core.meta.private),
                stats: Box::new(CoreStats(core.clone())),
                found: found_tx.clone(),
                cancel: search_cancel.clone(),
                ask_dht: true,
                search_only: false,
                board: torrent.board.clone(),
                dht_found: Some(torrent.dht_found.clone()),
            });
        }
    }
    // The details of a magnet link only now say whether the torrent is private.
    if core.meta.private {
        torrent.drop_added_trackers();
    } else {
        torrent.ask_added_trackers();
    }

    let mut peers: JoinSet<(Option<SocketAddr>, bool)> = JoinSet::new();
    let mut hashing: JoinSet<(u32, io::Result<bool>)> = JoinSet::new();
    let mut waiting: VecDeque<u32> = VecDeque::new();
    let mut tick = tokio::time::interval(Duration::from_secs(1));
    tick.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let mut seconds = 0u32;
    let mut uploaded_seen = HashMap::new();
    let mut finish_noted = core.picker.lock().is_finished();
    let mut web_seed = Some(tokio::spawn(crate::webseed::run(live.clone())));
    if finish_noted {
        // Everything was on disk already, so this start is also the finish.
        save_in_background(&core).await;
    }
    let mut outcome = None;

    loop {
        if finish_noted && !core.options.seed {
            outcome = Some(Phase::Finished);
            break;
        }
        tokio::select! {
            biased;
            _ = cancel.cancelled() => break,
            done = async { web_seed.as_mut().unwrap().await }, if web_seed.is_some() => {
                web_seed = None;
                if let Err(error)=done {
                    outcome=Some(Phase::Error(format!("The web seed worker failed: {error}")));
                    break;
                }
            },
            Some(event) = events.recv() => match event {
                Event::PieceComplete(piece) => waiting.push_back(piece),
                Event::WebVerified(piece) => live.piece_passed(piece),
                Event::Fatal(error) => {
                    outcome = Some(torrent.failed_phase(error));
                    break;
                }
                Event::Ban(addr) => book.ban(addr),
            },
            Some(done) = hashing.join_next(), if !hashing.is_empty() => {
                if let Some(message) = apply_hash(&live, done) {
                    outcome = Some(Phase::Error(message));
                    break;
                }
            }
            Some(done) = peers.join_next(), if !peers.is_empty() => {
                peer_ended(&core, &mut book, done);
            }
            _ = tick.tick() => {
                seconds = seconds.wrapping_add(1);
                update_rates(&core);
                live.sample_peer_rates();
                if seconds.is_multiple_of(RECHOKE_SECONDS) {
                    let seeding = core.picker.lock().is_finished();
                    live.rechoke(&mut uploaded_seen, seeding, seconds / RECHOKE_SECONDS);
                }
            }
            Some(peer) = found.recv() => book.add_found(peer, core.options.allow_loopback),
            Some(Incoming { stream, addr, hello, permit }) = incoming.recv() => {
                if !addr.is_some_and(|addr| book.is_banned(addr)) {
                    let live=live.clone();
                    peers.spawn(tracked(addr, async move {
                        let _permit = permit;
                        let hash = live.core.meta.info_hash;
                        serve_peer(live, stream, addr, hello, None, Default::default(), hash).await
                    }));
                }
            }
        }
        if core.picker.lock().is_finished() && !finish_noted {
            finish_noted = true;
            save_in_background(&core).await;
        }
        while hashing.len() < hash_workers() {
            let Some(piece) = waiting.pop_front() else {
                break;
            };
            let storage = core.storage.clone();
            hashing.spawn_blocking(move || (piece, storage.piece_matches(piece)));
        }
        // A finished torrent waits for peers to come to it.
        if core.options.connect_out && !core.picker.lock().is_finished() {
            let now = Instant::now();
            while may_connect(peers.len(), live.connecting.load(Ordering::Relaxed)) {
                let Some((addr, permit)) = book.next_ready_for(now, |addr| {
                    if core.context.peers.gate.blocks(addr.ip()) {
                        return None;
                    }
                    live.admission.try_acquire(Some(addr))
                }) else {
                    break;
                };
                live.connecting.fetch_add(1, Ordering::Relaxed);
                peers.spawn(tracked(
                    Some(addr),
                    connect_and_serve(live.clone(), addr, permit),
                ));
            }
        }
    }

    // Stop everything, then settle what was under way, so nothing moves after this returns.
    cancel.cancel();
    search_cancel.cancel();
    *core.live.lock() = None;
    // Close queued sockets promptly, including reservations racing with shutdown.
    incoming.close();
    while incoming.recv().await.is_some() {}
    while let Some(done) = peers.join_next().await {
        peer_ended(&core, &mut book, done);
    }
    if let Some(worker) = web_seed
        && let Err(error) = worker.await
    {
        outcome = Some(Phase::Error(format!("The web seed worker failed: {error}")));
    }
    while let Ok(event) = events.try_recv() {
        match event {
            Event::PieceComplete(piece) => waiting.push_back(piece),
            Event::WebVerified(piece) => live.piece_passed(piece),
            Event::Fatal(error) => outcome = Some(torrent.failed_phase(error)),
            Event::Ban(_) => {}
        }
    }
    while let Some(done) = hashing.join_next().await {
        apply_hash(&live, done);
    }
    for piece in waiting {
        let storage = core.storage.clone();
        let done = tokio::task::spawn_blocking(move || (piece, storage.piece_matches(piece))).await;
        apply_hash(&live, done);
    }
    update_rates(&core);
    save_in_background(&core).await;
    core.storage.close();
    outcome
}

fn may_connect(connections: usize, connecting: usize) -> bool {
    connections < MAX_OUTGOING && connecting < MAX_CONNECTING
}

fn peer_ended(
    core: &TorrentCore,
    book: &mut PeerBook,
    done: Result<(Option<SocketAddr>, bool), tokio::task::JoinError>,
) {
    match done {
        Ok((Some(addr), useful)) => book.ended(addr, useful, Instant::now()),
        Ok((None, _)) => {}
        Err(error) => {
            core.crashed_connections.fetch_add(1, Ordering::Relaxed);
            debug_log!("a peer connection crashed: {error}");
        }
    }
}

/// Pushing files to disk can take seconds, and must not hold up the other torrents.
async fn save_in_background(core: &Arc<TorrentCore>) {
    let core = core.clone();
    let _ = tokio::task::spawn_blocking(move || core.save_progress()).await;
}

async fn tracked(
    addr: Option<SocketAddr>,
    work: impl Future<Output = bool>,
) -> (Option<SocketAddr>, bool) {
    (addr, work.await)
}

fn apply_hash(
    live: &Live,
    done: Result<(u32, io::Result<bool>), tokio::task::JoinError>,
) -> Option<String> {
    match done {
        Ok((piece, Ok(true))) => live.piece_passed(piece),
        Ok((piece, Ok(false))) => live.piece_failed(piece),
        Ok((piece, Err(error))) => {
            live.piece_failed(piece);
            return Some(format!("Could not read the download files: {error}"));
        }
        Err(error) => return Some(format!("A hash check failed: {error}")),
    }
    None
}

fn update_rates(core: &TorrentCore) {
    core.rates.lock().sample(
        core.downloaded.load(Ordering::Relaxed),
        core.uploaded.load(Ordering::Relaxed),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::{TempFolder, context, meta_of, options_for, single_file_torrent};

    fn address(text: &str) -> SocketAddr {
        text.parse().unwrap()
    }

    #[test]
    fn a_magnet_of_unknown_size_is_not_announced_as_finished() {
        let stats = UnknownSize.get();
        assert!(stats.get_left_to_download_bytes() > 0);
        assert!(!stats.is_completed());
    }

    #[tokio::test]
    async fn a_block_held_back_by_a_speed_limit_is_returned_when_its_peer_goes() {
        use librqbit_peer_protocol::{Message, Piece};
        let folder = TempFolder::new();
        let data = crate::testkit::sample_bytes(4 * 16384, 7);
        let meta = meta_of(&single_file_torrent("a", &data, 16384));
        let torrent = Torrent::from_meta(meta, options_for(folder.path()), context(1)).unwrap();
        torrent.start().await;
        crate::testkit::wait_until(&torrent, "live", crate::testkit::is_live).await;
        torrent.allowance().allow(Some(0));
        let mut peer = crate::testkit::FakePeer::join(&torrent, 9).await;
        peer.send(Message::Bitfield(buffers::ByteBuf(&[0xf0])))
            .await;
        peer.send(Message::Unchoke).await;
        let request = peer.next_request().await.unwrap();
        let start = (request.index * 16384 + request.begin) as usize;
        let block = &data[start..start + request.length as usize];
        peer.send(Message::Piece(Piece::from_data(
            request.index,
            request.begin,
            block,
        )))
        .await;
        let core = torrent.core.get().unwrap().clone();
        let chunk = Chunk {
            piece: request.index,
            index: request.begin / 16384,
        };
        // Give the block time to arrive. It then waits, because nothing may be received yet.
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert_eq!(core.picker.lock().copies_out(chunk), 1);
        for link in core.live().unwrap().links() {
            link.kick();
        }
        crate::testkit::wait_until(&torrent, "peer gone", |stats| stats.peers == 0).await;
        assert_eq!(
            core.picker.lock().copies_out(chunk),
            0,
            "another peer can be asked for it"
        );
        torrent.pause().await;
    }

    #[tokio::test]
    async fn incoming_peer_ids_cannot_bypass_the_source_ip_limit() {
        let folder = TempFolder::new();
        let meta = meta_of(&single_file_torrent("a", &[1u8; 100], 16384));
        let torrent = Torrent::from_meta(meta, options_for(folder.path()), context(1)).unwrap();
        torrent.start().await;
        crate::testkit::wait_until(&torrent, "live", crate::testkit::is_live).await;
        let mut held = Vec::new();
        for index in 0..8u8 {
            let (server, mut client) = tokio::io::duplex(4096);
            let _ = torrent.offer(
                Box::new(server),
                SocketAddr::from(([1, 2, 3, 4], 6000 + u16::from(index))),
                Hello {
                    hash: torrent.hashes().wire(),
                    connection: Default::default(),
                    peer_id: Id20::new([index + 10; 20]),
                    supports_extended: false,
                },
            );
            if read_handshake(&mut client).await.is_ok() {
                held.push(client);
            }
        }
        torrent.pause().await;
        assert_eq!(
            held.len(),
            4,
            "changing peer IDs or ports must not buy more slots"
        );
    }

    #[tokio::test]
    async fn incoming_sockets_are_bounded_before_the_swarm_can_dequeue_them() {
        let folder = TempFolder::new();
        let meta = meta_of(&single_file_torrent("a", &[1u8; 100], 16384));
        let torrent = Torrent::from_meta(meta, options_for(folder.path()), context(1)).unwrap();
        torrent.start().await;
        crate::testkit::wait_until(&torrent, "live", crate::testkit::is_live).await;
        let mut held = Vec::new();
        // This current-thread test does not yield until every socket has been offered.
        for index in 0..100u8 {
            let (server, client) = tokio::io::duplex(4096);
            if torrent
                .offer(
                    Box::new(server),
                    SocketAddr::from(([1, 2, 3, index + 1], 6881)),
                    Hello {
                        hash: torrent.hashes().wire(),
                        connection: Default::default(),
                        peer_id: Id20::new([index + 10; 20]),
                        supports_extended: false,
                    },
                )
                .is_ok()
            {
                held.push(client);
            }
        }
        let accepted = held.len();
        torrent.pause().await;
        assert_eq!(accepted, 50);
        for mut client in held {
            assert!(read_handshake(&mut client).await.is_err());
        }
        // A fresh run must not inherit reservations or queued sockets from the old run.
        torrent.start().await;
        crate::testkit::wait_until(&torrent, "resumed", crate::testkit::is_live).await;
        let (server, mut client) = tokio::io::duplex(4096);
        torrent
            .offer(
                Box::new(server),
                address("1.2.3.1:6881"),
                Hello {
                    hash: torrent.hashes().wire(),
                    connection: Default::default(),
                    peer_id: Id20::new([10; 20]),
                    supports_extended: false,
                },
            )
            .unwrap();
        assert!(read_handshake(&mut client).await.is_ok());
        torrent.pause().await;
    }

    #[tokio::test]
    async fn disconnected_sources_recover_capacity_and_other_sources_are_admitted() {
        let folder = TempFolder::new();
        let meta = meta_of(&single_file_torrent("a", &[1u8; 100], 16384));
        let torrent = Torrent::from_meta(meta, options_for(folder.path()), context(1)).unwrap();
        torrent.start().await;
        crate::testkit::wait_until(&torrent, "live", crate::testkit::is_live).await;
        let mut held = Vec::new();
        for index in 0..5u8 {
            let (server, mut client) = tokio::io::duplex(4096);
            let ip = if index < 4 {
                [1, 2, 3, 4]
            } else {
                [1, 2, 3, 5]
            };
            torrent
                .offer(
                    Box::new(server),
                    SocketAddr::from((ip, 6000 + u16::from(index))),
                    Hello {
                        hash: torrent.hashes().wire(),
                        connection: Default::default(),
                        peer_id: Id20::new([index + 10; 20]),
                        supports_extended: false,
                    },
                )
                .unwrap();
            read_handshake(&mut client).await.unwrap();
            held.push(client);
        }
        drop(held.remove(0));
        crate::testkit::wait_until(&torrent, "closed peer", |stats| stats.peers == 4).await;
        let (server, mut client) = tokio::io::duplex(4096);
        torrent
            .offer(
                Box::new(server),
                address("[::ffff:1.2.3.4]:9999"),
                Hello {
                    hash: torrent.hashes().wire(),
                    connection: Default::default(),
                    peer_id: Id20::new([100; 20]),
                    supports_extended: false,
                },
            )
            .unwrap();
        read_handshake(&mut client).await.unwrap();
        torrent.pause().await;
    }

    #[tokio::test]
    async fn pause_cancels_a_handshake_blocked_on_its_socket() {
        let folder = TempFolder::new();
        let meta = meta_of(&single_file_torrent("a", &[1u8; 100], 16384));
        let torrent = Torrent::from_meta(meta, options_for(folder.path()), context(1)).unwrap();
        torrent.start().await;
        crate::testkit::wait_until(&torrent, "live", crate::testkit::is_live).await;
        let (server, _client) = tokio::io::duplex(1);
        torrent.connect_stream(Box::new(server)).unwrap();
        tokio::task::yield_now().await;
        timeout(Duration::from_secs(2), torrent.pause())
            .await
            .unwrap();
        assert_eq!(torrent.stats().peers, 0);
    }

    #[test]
    fn outgoing_selection_skips_sources_with_no_capacity_without_marking_them_connected() {
        let admission = Admission::new(MAX_PEERS);
        let held: Vec<_> = (1..=4)
            .map(|port| {
                admission
                    .try_acquire(Some(([1, 2, 3, 4], port).into()))
                    .unwrap()
            })
            .collect();
        let mut book = PeerBook::default();
        let blocked = address("1.2.3.4:6881");
        let other = address("1.2.3.5:6881");
        book.add(blocked);
        book.add(other);
        let (addr, _permit) = book
            .next_ready_for(Instant::now(), |addr| admission.try_acquire(Some(addr)))
            .unwrap();
        assert_eq!(addr, other);
        assert!(!book.peers[&blocked].connected);
        drop(held);
        assert_eq!(book.next_ready(Instant::now()), Some(blocked));
    }

    #[test]
    fn test_useless_addresses_are_not_kept() {
        let mut book = PeerBook::default();
        let bad = [
            "1.2.3.4:0",
            "0.0.0.0:80",
            "0.196.171.30:48137",
            "224.0.0.1:80",
            "246.69.85.169:27338",
            "255.255.255.255:80",
            "[::]:80",
            "[ff02::1]:80",
            "[::ffff:0.1.2.3]:80",
        ];
        for address_text in bad {
            book.add(address(address_text));
        }
        assert!(book.peers.is_empty(), "{:?}", book.peers.keys());
        book.add(address("1.2.3.4:6881"));
        assert_eq!(book.peers.len(), 1);
    }

    #[test]
    fn test_strangers_cannot_point_us_at_this_computer() {
        let mut book = PeerBook::default();
        for local in [
            "127.0.0.1:80",
            "127.9.9.9:80",
            "[::1]:80",
            "[::ffff:127.0.0.1]:80",
            "10.0.0.1:80",
            "172.16.0.1:80",
            "192.168.1.1:80",
            "169.254.169.254:80",
            "100.64.0.1:80",
            "198.18.0.1:80",
            "[fc00::1]:80",
            "[fe80::1]:80",
            "[::ffff:192.168.1.1]:80",
        ] {
            book.add_found(address(local), false);
        }
        assert!(book.peers.is_empty(), "{:?}", book.peers.keys());
        book.add_found(address("1.2.3.4:6881"), false);
        book.add_found(address("127.0.0.1:80"), true);
        assert_eq!(book.peers.len(), 2);
    }

    #[test]
    fn test_the_user_may_name_a_peer_on_this_computer() {
        let mut book = PeerBook::default();
        book.add(address("127.0.0.1:6881"));
        assert_eq!(book.peers.len(), 1);
    }

    #[test]
    fn test_connection_attempts_leave_room_for_others() {
        assert!(may_connect(0, 0));
        assert!(!may_connect(0, MAX_CONNECTING), "too many under way");
        assert!(may_connect(MAX_OUTGOING - 1, MAX_CONNECTING - 1));
        assert!(
            !may_connect(MAX_OUTGOING, 0),
            "the rest is for incoming peers"
        );
        const { assert!(MAX_OUTGOING < MAX_PEERS) };
    }

    #[test]
    fn test_the_book_has_a_size_limit() {
        let mut book = PeerBook::default();
        for port in 1..=u16::MAX {
            for host in 1..=2u8 {
                book.add(SocketAddr::from(([10, 0, 0, host], port)));
            }
        }
        assert_eq!(book.peers.len(), MAX_KNOWN_PEERS);
    }

    #[test]
    fn test_a_peer_in_use_is_not_offered_twice() {
        let mut book = PeerBook::default();
        book.add(address("1.2.3.4:6881"));
        let now = Instant::now();
        assert!(book.next_ready(now).is_some());
        assert!(book.next_ready(now).is_none());
    }

    #[test]
    fn test_each_failure_waits_longer_up_to_a_limit() {
        let mut book = PeerBook::default();
        let peer = address("1.2.3.4:6881");
        book.add(peer);
        let mut now = Instant::now();
        let mut last_wait = Duration::ZERO;
        for _ in 1..QUICK_TRIES {
            assert_eq!(book.next_ready(now), Some(peer));
            book.ended(peer, false, now);
            let next = book.peers[&peer].next_try.unwrap();
            let wait = next - now;
            assert!(wait > last_wait, "{wait:?}");
            assert!(book.next_ready(now).is_none());
            last_wait = wait;
            now = next;
        }
        assert!(last_wait < Duration::from_secs(60), "{last_wait:?}");
    }

    #[test]
    fn test_a_dead_address_is_mostly_left_alone_after_a_few_tries() {
        let mut book = PeerBook::default();
        let peer = address("1.2.3.4:6881");
        book.add(peer);
        let mut now = Instant::now();
        let start = now;
        let mut tries = 0;
        while now < start + Duration::from_secs(4 * 3600) {
            assert_eq!(book.next_ready(now), Some(peer));
            book.ended(peer, false, now);
            tries += 1;
            now = book.peers[&peer].next_try.unwrap();
        }
        assert_eq!(
            tries,
            QUICK_TRIES + 3,
            "one try an hour after the first few"
        );
    }

    #[test]
    fn test_a_useful_peer_is_tried_again_soon() {
        let mut book = PeerBook::default();
        let peer = address("1.2.3.4:6881");
        book.add(peer);
        let now = Instant::now();
        book.next_ready(now);
        book.ended(peer, false, now);
        book.next_ready(book.peers[&peer].next_try.unwrap());
        book.ended(peer, true, now);
        assert_eq!(book.peers[&peer].next_try, Some(now + FIRST_RETRY));
    }

    #[test]
    fn test_a_banned_address_is_never_tried_on_any_port() {
        let mut book = PeerBook::default();
        book.add(address("1.2.3.4:6881"));
        book.add(address("1.2.3.4:6882"));
        book.ban(address("1.2.3.4:1"));
        assert!(book.is_banned(address("1.2.3.4:9999")));
        assert!(book.next_ready(Instant::now()).is_none());
    }

    fn live_for_tests(folder: &TempFolder) -> Arc<Live> {
        let meta = meta_of(&single_file_torrent("a", &[1u8; 100], 16384));
        let core = TorrentCore::new(
            meta,
            options_for(folder.path()),
            context(1),
            &TorrentFiles::default(),
        )
        .unwrap();
        let (events, _) = mpsc::unbounded_channel();
        let (found, _) = PeerCandidates::channel(std::iter::empty(), false, Arc::default());
        let (incoming, _) = mpsc::channel(MAX_PEERS);
        Arc::new(Live {
            core,
            cancel: CancellationToken::new(),
            events,
            incoming,
            admission: Admission::new(MAX_PEERS),
            search_found: found.clone(),
            found,
            links: Mutex::default(),
            next_key: AtomicU64::new(0),
            connecting: AtomicUsize::new(0),
        })
    }

    #[tokio::test]
    async fn pending_connection_limit_covers_failed_handshakes_and_cancellation() {
        let folder = TempFolder::new();
        let live = live_for_tests(&folder);
        live.connecting.store(MAX_CONNECTING, Ordering::Relaxed);
        let mut pending = PendingConnection {
            counter: &live.connecting,
            pending: true,
        };
        let (client, mut remote) = tokio::io::duplex(4096);
        let server = async {
            read_handshake(&mut remote).await.unwrap();
            assert!(!may_connect(0, live.connecting.load(Ordering::Relaxed)));
            crate::peer::send_handshake(&mut remote, Id20::new([9; 20]), Id20::new([2; 20]), false)
                .await
                .unwrap();
        };
        let (useful, ()) = tokio::join!(
            serve_peer(
                live.clone(),
                Box::new(client),
                None,
                None,
                Some(&mut pending),
                Default::default(),
                live.core.meta.info_hash
            ),
            server,
        );
        assert!(!useful);
        assert!(
            !may_connect(0, live.connecting.load(Ordering::Relaxed)),
            "a failed v1 handshake must keep its slot for the v2 fallback"
        );
        live.cancel.cancel();
        let (client, _remote) = tokio::io::duplex(4096);
        assert!(
            !serve_peer(
                live.clone(),
                Box::new(client),
                None,
                None,
                Some(&mut pending),
                Default::default(),
                live.core.meta.info_hash
            )
            .await
        );
        drop(pending);
        assert_eq!(live.connecting.load(Ordering::Relaxed), MAX_CONNECTING - 1);
        assert!(may_connect(0, live.connecting.load(Ordering::Relaxed)));
    }

    #[tokio::test]
    async fn pending_connection_slot_releases_before_established_peer_finishes() {
        use tokio::io::AsyncReadExt;
        let folder = TempFolder::new();
        let live = live_for_tests(&folder);
        live.connecting.store(MAX_CONNECTING, Ordering::Relaxed);
        let mut pending = PendingConnection {
            counter: &live.connecting,
            pending: true,
        };
        let (client, mut remote) = tokio::io::duplex(4096);
        let server = async {
            let (hash, _) = read_handshake(&mut remote).await.unwrap();
            assert!(!may_connect(0, live.connecting.load(Ordering::Relaxed)));
            crate::peer::send_handshake(&mut remote, hash, Id20::new([2; 20]), false)
                .await
                .unwrap();
            // A post-handshake frame proves the connection is now established.
            let mut byte = [0u8; 1];
            remote.read_exact(&mut byte).await.unwrap();
            assert_eq!(live.connecting.load(Ordering::Relaxed), MAX_CONNECTING - 1);
            assert!(may_connect(0, live.connecting.load(Ordering::Relaxed)));
            live.cancel.cancel();
        };
        let _ = tokio::join!(
            serve_peer(
                live.clone(),
                Box::new(client),
                None,
                None,
                Some(&mut pending),
                Default::default(),
                live.core.meta.info_hash
            ),
            server,
        );
        drop(pending);
        assert_eq!(
            live.connecting.load(Ordering::Relaxed),
            MAX_CONNECTING - 1,
            "shutdown must not release the same slot twice"
        );
    }

    #[test]
    fn test_we_do_not_connect_to_ourselves_or_twice_to_one_peer() {
        let folder = TempFolder::new();
        let live = live_for_tests(&folder);
        assert!(live.register(Id20::new([1; 20]), None, false).is_none());
        assert!(live.register(Id20::new([2; 20]), None, false).is_some());
        assert!(live.register(Id20::new([2; 20]), None, false).is_none());
    }

    #[test]
    fn test_the_best_peers_keep_upload_slots_and_one_slot_rotates() {
        let folder = TempFolder::new();
        let live = live_for_tests(&folder);
        let links: Vec<Arc<PeerLink>> = (0..7u8)
            .map(|index| {
                let link = live
                    .register(Id20::new([index + 10; 20]), None, false)
                    .unwrap();
                link.mark_interested();
                // Peer 6 gives the most, and peer 0 the least.
                link.downloaded
                    .store(u64::from(index) * 1000 + 1, Ordering::Relaxed);
                link
            })
            .collect();
        let unchoked = |links: &[Arc<PeerLink>]| -> Vec<usize> {
            (0..links.len())
                .filter(|index| !links[*index].is_choking())
                .collect()
        };

        let mut seen = HashMap::new();
        live.rechoke(&mut seen, false, 0);
        let first = unchoked(&links);
        assert_eq!(first.len(), UPLOAD_SLOTS);
        assert!(first.ends_with(&[4, 5, 6]), "{first:?}");

        // The same gains again, on a later turn, must move the rotating slot.
        for (index, link) in links.iter().enumerate() {
            link.downloaded
                .fetch_add(index as u64 * 1000 + 1, Ordering::Relaxed);
        }
        live.rechoke(&mut seen, false, 1);
        let second = unchoked(&links);
        assert_eq!(second.len(), UPLOAD_SLOTS);
        assert!(second.ends_with(&[4, 5, 6]), "{second:?}");
        assert_ne!(first[0], second[0]);
    }

    #[tokio::test(start_paused = true)]
    async fn a_dht_search_gives_up_after_ten_minutes_with_a_reason() {
        let options = TorrentOptions {
            dht_search: true,
            connect_out: false,
            ..Default::default()
        };
        let torrent = Torrent::from_magnet(Id20::new([7; 20]), Vec::new(), options, context(1));
        torrent.start().await;
        tokio::time::sleep(DHT_SEARCH_LIMIT - Duration::from_secs(1)).await;
        assert_eq!(torrent.stats().state, "metadata");
        assert_eq!(torrent.stats().error_code, None);
        tokio::time::sleep(Duration::from_secs(2)).await;
        for _ in 0..100 {
            if torrent.stats().state == "error" {
                break;
            }
            tokio::task::yield_now().await;
        }
        let stats = torrent.stats();
        assert_eq!(stats.state, "error");
        assert_eq!(stats.error_code, Some("dht_search_timeout"));
        // Starting again clears the reason along with the error.
        torrent.start().await;
        assert_eq!(torrent.stats().error_code, None);
        torrent.pause().await;
    }

    #[tokio::test(start_paused = true)]
    async fn a_magnet_with_trackers_waits_for_them_without_a_time_limit() {
        let options = TorrentOptions {
            connect_out: false,
            ..Default::default()
        };
        let torrent = Torrent::from_magnet(Id20::new([8; 20]), Vec::new(), options, context(1));
        torrent.start().await;
        tokio::time::sleep(DHT_SEARCH_LIMIT * 3).await;
        assert_eq!(torrent.stats().state, "metadata");
        torrent.pause().await;
    }

    #[test]
    fn details_found_by_a_dht_search_may_not_lead_a_private_torrent_on() {
        let data = [3u8; 40_000];
        let files: &[(&[&str], &[u8], bool)] = &[(&["a.bin"], &data, false)];
        let private = meta_of(&crate::testkit::multi_file_torrent_with(
            "pack", files, 16384, None, true,
        ));
        let public = meta_of(&crate::testkit::multi_file_torrent_with(
            "pack", files, 16384, None, false,
        ));
        let searched = TorrentOptions {
            dht_search: true,
            ..Default::default()
        };
        let error = check_searched_details(&searched, &private).unwrap_err();
        assert_eq!(reason::code_of(&error), Some("private_from_dht"));
        assert!(check_searched_details(&searched, &public).is_ok());
        // A private torrent from its own tracker or file goes on as always.
        assert!(check_searched_details(&TorrentOptions::default(), &private).is_ok());
    }

    #[test]
    fn test_a_peer_gets_a_free_slot_at_once_but_not_a_fifth() {
        let folder = TempFolder::new();
        let live = live_for_tests(&folder);
        let links: Vec<Arc<PeerLink>> = (0..5u8)
            .map(|index| {
                live.register(Id20::new([index + 10; 20]), None, false)
                    .unwrap()
            })
            .collect();
        for link in &links {
            live.try_unchoke(link);
        }
        let open = links.iter().filter(|link| !link.is_choking()).count();
        assert_eq!(open, UPLOAD_SLOTS);
    }
}
