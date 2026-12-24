//! One connection to one peer. Everything a peer sends comes from a stranger, so every
//! number is checked before use, and every queue has a limit.
//!
//! Reading and writing run side by side. If they took turns, two peers each busy sending
//! to the other could wait on each other forever. Other parts of the engine reach a peer
//! through its `PeerLink`, and only ever add to a queue, so nothing can get stuck on a slow
//! peer.

use std::collections::{HashMap, HashSet, VecDeque};
use std::io;
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::time::Duration;

use anyhow::{Context as _, Result, anyhow, bail, ensure};
use buffers::ByteBuf;
use bytes::{Bytes, BytesMut};
use librqbit_core::constants::CHUNK_SIZE;
use librqbit_core::hash_id::Id20;
use librqbit_peer_protocol::extended::handshake::ExtendedHandshake;
use librqbit_peer_protocol::extended::ut_metadata::{UtMetadata, UtMetadataData};
use librqbit_peer_protocol::extended::{ExtendedMessage, PeerExtendedMessageIds};
use librqbit_peer_protocol::{Handshake, MAX_MSG_LEN, Message, MessageDeserializeError, Request};
use parking_lot::Mutex;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, ReadHalf, WriteHalf};
use tokio::sync::Notify;
use tokio::time::{Instant, MissedTickBehavior, timeout};
use tokio_util::sync::CancellationToken;

use crate::bitfield::Bitfield;
use crate::debug_log;
use crate::details::{MAX_CLIENT_CHARS, PeerDetails, clean_text};
use crate::picker::{Chunk, Written};
use crate::torrent::{Event, Live, Rates};

const HANDSHAKE_LEN: usize = 68;
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(15);
const WRITE_TIMEOUT: Duration = Duration::from_secs(60);
const KEEP_ALIVE: Duration = Duration::from_secs(90);
/// Peers should send something at least every two minutes.
const IDLE_TIMEOUT: Duration = Duration::from_secs(180);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
/// A peer that lets requests time out this many times in a row is dropped.
const MAX_TIMEOUTS: u32 = 3;
const TICK: Duration = Duration::from_secs(2);
const READ_BUFFER: usize = 64 * 1024;
/// Control messages are grouped into one write up to about this size.
const WRITE_BATCH: usize = 16 * 1024;
const PIECE_HEADER: usize = 13;
pub const CLIENT_NAME: &str = "Download Engine";

/// How many requests to keep open with a peer. It follows the peer's speed, so that a fast
/// peer never sits idle waiting for the next request.
const MIN_QUEUE: usize = 32;
const MAX_QUEUE: usize = 256;
/// How many blocks a peer may have waiting from us.
const MAX_UPLOAD_QUEUE: usize = 512;
const MAX_PENDING_METADATA: usize = 16;
/// A peer with this many messages waiting gets no more requests until it has read some.
/// One that reads nothing could otherwise make us queue new requests without end.
const MAX_WAITING: usize = 1024;
/// Blocks nobody asked for could fill the disk, so a peer gets few chances.
const MAX_UNSOLICITED: u32 = 64;
const MAX_RELEASED: usize = 1024;
const MAX_PEX_PEERS: usize = 50;
/// Peers may send their list once a minute. Half of that forgives an early timer, and
/// keeps one peer from filling the address book that trackers and the DHT share.
const MIN_PEX_GAP: Duration = Duration::from_secs(30);
/// How long a request may stay open while the peer still sends other blocks. The smallest
/// queue takes a slow peer longer than `REQUEST_TIMEOUT` to work through.
const SLOW_REQUEST_TIMEOUT: Duration = Duration::from_secs(120);

/// TCP/uTP streams, optionally wrapped in MSE; in-memory pipes in Windows tests.
pub trait PeerStream: AsyncRead + AsyncWrite + Send + Unpin + 'static {}
impl<T: AsyncRead + AsyncWrite + Send + Unpin + 'static> PeerStream for T {}
pub type BoxedStream = Box<dyn PeerStream>;

#[derive(Clone, Copy, Debug)]
pub struct Hello {
    pub hash: Id20,
    pub connection: crate::details::ConnectionInfo,
    pub peer_id: Id20,
    pub supports_extended: bool,
}

/// `v2` offers a peer the version 2 swarm of the same torrent.
pub(crate) async fn send_handshake(
    stream: &mut (impl AsyncWrite + Unpin),
    info_hash: Id20,
    our_id: Id20,
    v2: bool,
) -> Result<()> {
    let mut buffer = [0u8; HANDSHAKE_LEN];
    let mut handshake = Handshake::new(info_hash, our_id);
    if v2 {
        handshake.reserved |= 0x10;
    }
    let len = handshake.serialize_unchecked_len(&mut buffer);
    timeout(HANDSHAKE_TIMEOUT, stream.write_all(&buffer[..len]))
        .await
        .context("timed out sending the handshake")??;
    Ok(())
}

/// Reads a peer's handshake, and returns which torrent it is for.
pub async fn read_handshake(stream: &mut (impl AsyncRead + Unpin)) -> Result<(Id20, Hello)> {
    let mut buffer = [0u8; HANDSHAKE_LEN];
    timeout(HANDSHAKE_TIMEOUT, stream.read_exact(&mut buffer))
        .await
        .context("timed out waiting for the handshake")??;
    let (handshake, _) = Handshake::deserialize(&buffer).map_err(|error| anyhow!("{error}"))?;
    let hello = Hello {
        hash: handshake.info_hash,
        connection: Default::default(),
        peer_id: handshake.peer_id,
        supports_extended: handshake.supports_extended(),
    };
    Ok((handshake.info_hash, hello))
}

/// The length of the first message in `buffer`, once all of it has arrived. The size comes
/// from the peer, so it is checked before any memory is set aside for it.
pub(crate) fn frame_len(buffer: &[u8], max: usize) -> Result<Option<usize>> {
    let Some(prefix) = buffer.first_chunk::<4>() else {
        return Ok(None);
    };
    let total = u32::from_be_bytes(*prefix) as usize + 4;
    ensure!(total <= max, "peer announced a message of {total} bytes");
    Ok((buffer.len() >= total).then_some(total))
}

pub(crate) enum Out {
    Hashes(Bytes),
    Reject(Request),
    KeepAlive,
    Choke,
    Unchoke,
    Interested,
    NotInterested,
    Have(u32),
    Bitfield(Vec<u8>),
    Request(Request),
    Cancel(Request),
    ExtendedHandshake,
    MetadataPiece(u32),
    MetadataReject(u32),
}

#[derive(Default)]
struct Outbox {
    control: VecDeque<Out>,
    uploads: VecDeque<Request>,
    pending_metadata: usize,
}

/// What the rest of the engine can do with a connected peer.
pub(crate) struct PeerLink {
    v2: AtomicBool,
    pub connection: crate::details::ConnectionInfo,
    pub key: u64,
    pub peer_id: Id20,
    pub addr: Option<SocketAddr>,
    /// The peer connected to us.
    pub incoming: bool,
    outbox: Mutex<Outbox>,
    writer_wake: Notify,
    reader_wake: Notify,
    finished_chunks: Mutex<Vec<Chunk>>,
    extended_ids: Mutex<PeerExtendedMessageIds>,
    choking: AtomicBool,
    interested: AtomicBool,
    pub downloaded: AtomicU64,
    pub uploaded: AtomicU64,
    strikes: AtomicU32,
    kicked: CancellationToken,
    // What the status window shows. The reader keeps these up to date.
    client: Mutex<Option<String>>,
    has_pieces: AtomicU32,
    peer_choking: AtomicBool,
    am_interested: AtomicBool,
    rates: Mutex<Rates>,
}

impl PeerLink {
    pub fn new(key: u64, peer_id: Id20, addr: Option<SocketAddr>, incoming: bool) -> Self {
        Self {
            v2: AtomicBool::new(false),
            connection: Default::default(),
            key,
            peer_id,
            addr,
            incoming,
            outbox: Mutex::default(),
            writer_wake: Notify::new(),
            reader_wake: Notify::new(),
            finished_chunks: Mutex::default(),
            extended_ids: Mutex::default(),
            choking: AtomicBool::new(true),
            interested: AtomicBool::new(false),
            downloaded: AtomicU64::new(0),
            uploaded: AtomicU64::new(0),
            strikes: AtomicU32::new(0),
            kicked: CancellationToken::new(),
            client: Mutex::default(),
            has_pieces: AtomicU32::new(0),
            peer_choking: AtomicBool::new(true),
            am_interested: AtomicBool::new(false),
            rates: Mutex::default(),
        }
    }

    /// Takes this second's sample of the transfer speeds.
    pub fn sample_rates(&self) {
        self.rates.lock().sample(
            self.downloaded.load(Ordering::Relaxed),
            self.uploaded.load(Ordering::Relaxed),
        );
    }

    pub fn details(&self) -> PeerDetails {
        let (download_bps, upload_bps) = self.rates.lock().per_second();
        PeerDetails {
            connection: self.connection,
            address: self
                .addr
                .map(|addr| SocketAddr::new(addr.ip().to_canonical(), addr.port()).to_string()),
            client: self.client.lock().clone(),
            has_pieces: self.has_pieces.load(Ordering::Relaxed),
            download_bps,
            upload_bps,
            downloaded_bytes: self.downloaded.load(Ordering::Relaxed),
            uploaded_bytes: self.uploaded.load(Ordering::Relaxed),
            incoming: self.incoming,
            receiving: !self.peer_choking.load(Ordering::Relaxed)
                && self.am_interested.load(Ordering::Relaxed),
            sending: !self.is_choking() && self.is_interested(),
        }
    }

    pub fn push(&self, out: Out) {
        self.outbox.lock().control.push_back(out);
        self.writer_wake.notify_one();
    }

    /// Asks this peer's reader to look for work, because something changed.
    pub fn nudge(&self) {
        self.reader_wake.notify_one();
    }

    /// Another peer delivered this chunk, so asking this one is no longer needed.
    pub fn chunk_finished_elsewhere(&self, chunk: Chunk) {
        self.finished_chunks.lock().push(chunk);
        self.reader_wake.notify_one();
    }

    pub fn is_choking(&self) -> bool {
        self.choking.load(Ordering::Acquire)
    }

    pub fn is_interested(&self) -> bool {
        self.interested.load(Ordering::Acquire)
    }

    #[cfg(test)]
    pub fn mark_interested(&self) {
        self.interested.store(true, Ordering::Release);
    }

    pub fn choke(&self) {
        if !self.choking.swap(true, Ordering::AcqRel) {
            let mut outbox = self.outbox.lock();
            outbox.control.push_back(Out::Choke);
            if self.v2.load(Ordering::Relaxed) {
                let queued = std::mem::take(&mut outbox.uploads);
                outbox.control.extend(queued.into_iter().map(Out::Reject));
            } else {
                outbox.uploads.clear();
            }
            drop(outbox);
            self.writer_wake.notify_one();
        }
    }

    pub fn unchoke(&self) {
        if self.choking.swap(false, Ordering::AcqRel) {
            self.push(Out::Unchoke);
        }
    }

    /// Counts a bad piece against this peer. Returns true when it should be dropped.
    pub fn add_strike(&self, limit: u32) -> bool {
        self.strikes.fetch_add(1, Ordering::AcqRel) + 1 >= limit
    }

    pub fn kick(&self) {
        self.kicked.cancel();
    }

    fn queue_upload(&self, request: Request) {
        let mut outbox = self.outbox.lock();
        if outbox.uploads.len() < MAX_UPLOAD_QUEUE {
            outbox.uploads.push_back(request);
            drop(outbox);
            self.writer_wake.notify_one();
        } else if self.v2.load(Ordering::Relaxed) {
            if outbox.control.len() >= MAX_UPLOAD_QUEUE {
                self.kick();
            } else {
                outbox.control.push_back(Out::Reject(request));
                drop(outbox);
                self.writer_wake.notify_one();
            }
        }
    }

    fn cancel_upload(&self, request: Request) {
        self.outbox.lock().uploads.retain(|queued| {
            (queued.index, queued.begin, queued.length)
                != (request.index, request.begin, request.length)
        });
    }

    fn queue_metadata(&self, out: Out) {
        let mut outbox = self.outbox.lock();
        if outbox.pending_metadata < MAX_PENDING_METADATA {
            outbox.pending_metadata += 1;
            outbox.control.push_back(out);
            drop(outbox);
            self.writer_wake.notify_one();
        }
    }
}

/// Runs a connection after both handshakes, until it ends. Returns whether it was any use,
/// which decides how soon to try this peer again.
pub(crate) async fn run_connection(
    live: Arc<Live>,
    stream: BoxedStream,
    hello: Hello,
    addr: Option<SocketAddr>,
    incoming: bool,
) -> bool {
    let Some(link) = live.register_connection(hello.peer_id, addr, incoming, hello.connection)
    else {
        debug_log!("already connected to {:?}", addr);
        return false;
    };
    let (mut read_half, mut write_half) = tokio::io::split(stream);
    link.v2.store(
        live.core
            .meta
            .hashes
            .v2
            .is_some_and(|h| h.truncate_for_dht() == hello.hash),
        Ordering::Relaxed,
    );
    if hello.supports_extended {
        link.push(Out::ExtendedHandshake);
    }
    let have = live.core.picker.lock().have().clone();
    if have.count() > 0 {
        link.push(Out::Bitfield(have.as_bytes().to_vec()));
    }

    let mut reader = Reader::new(live.clone(), link.clone());
    let mut upload_read = None;
    let result = tokio::select! {
        biased;
        _ = live.cancel.cancelled() => Ok(()),
        _ = link.kicked.cancelled() => Err(anyhow!("sent bad data too often")),
        result = read_loop(&mut read_half, &mut reader) => result,
        result = write_loop(&mut write_half, &live, &link, &mut upload_read) => result,
    };
    reader.hash_cancel.cancel();
    // Dropping the writer future leaves a blocking file read running until joined.
    if let Some(read) = upload_read {
        let _ = read.await;
    }
    if let Some(hash) = reader.pending_hash.take() {
        let _ = hash.await;
    }
    // Cancelling read_loop drops its await, not a blocking disk operation. Join it
    // before releasing the connection so Pause/Stop all cannot return ahead of a write.
    if let Some(write) = reader.pending_write.take() {
        let error = match write.await {
            Ok((Ok(()), _lease)) => None,
            Ok((Err(error), _lease)) => {
                Some(anyhow::Error::new(error).context("Could not write to the download folder"))
            }
            Err(error) => Some(anyhow::Error::new(error).context("A peer disk write failed")),
        };
        if let Some(error) = error {
            let _ = live.events.send(Event::Fatal(error));
        }
    }
    if let Err(error) = result {
        debug_log!("peer {:?}: {error:#}", addr);
    }
    let useful =
        link.downloaded.load(Ordering::Relaxed) > 0 || link.uploaded.load(Ordering::Relaxed) > 0;
    drop(reader);
    useful
}

async fn read_loop(read_half: &mut ReadHalf<BoxedStream>, reader: &mut Reader) -> Result<()> {
    let link = reader.link.clone();
    let mut buffer = BytesMut::with_capacity(READ_BUFFER);
    let mut tick = tokio::time::interval(TICK);
    tick.set_missed_tick_behavior(MissedTickBehavior::Delay);
    loop {
        while let Some(len) = frame_len(&buffer, reader.max_frame)? {
            let frame = buffer.split_to(len).freeze();
            reader.handle_frame(frame).await?;
        }
        if !reader.after_messages() {
            return Ok(());
        }
        buffer.reserve(READ_BUFFER / 2);
        tokio::select! {
            read = read_half.read_buf(&mut buffer) => {
                if read? == 0 {
                    bail!("peer closed the connection");
                }
                reader.last_message = Instant::now();
            }
            _ = link.reader_wake.notified() => {}
            _ = tick.tick() => reader.on_tick()?,
        }
    }
}

async fn write_loop(
    write_half: &mut WriteHalf<BoxedStream>,
    live: &Arc<Live>,
    link: &Arc<PeerLink>,
    upload_read: &mut Option<UploadRead>,
) -> Result<()> {
    let mut control = vec![0u8; MAX_MSG_LEN];
    let mut block = Vec::new();
    loop {
        let used = serialize_control(live, link, &mut control)?;
        if used > 0 {
            timeout(WRITE_TIMEOUT, write_half.write_all(&control[..used]))
                .await
                .context("timed out sending to a peer")??;
            continue;
        }
        let upload = link.outbox.lock().uploads.pop_front();
        let Some(request) = upload else {
            if timeout(KEEP_ALIVE, link.writer_wake.notified())
                .await
                .is_err()
            {
                link.push(Out::KeepAlive);
            }
            continue;
        };
        // Waiting for upload allowance can take seconds, and our requests to this same peer
        // must not wait with it, or a low upload limit would slow the download too.
        let allowance = live.core.context.up.take(request.length);
        tokio::pin!(allowance);
        loop {
            tokio::select! {
                _ = &mut allowance => break,
                _ = link.writer_wake.notified() => {
                    let used = serialize_control(live, link, &mut control)?;
                    timeout(WRITE_TIMEOUT, write_half.write_all(&control[..used]))
                        .await
                        .context("timed out sending to a peer")??;
                }
            }
        }
        let result = upload_read.insert(read_block(live, request, block)?).await;
        *upload_read = None;
        block = result??;
        timeout(WRITE_TIMEOUT, write_half.write_all(&block))
            .await
            .context("timed out sending to a peer")??;
        live.core.count_uploaded(u64::from(request.length));
        link.uploaded
            .fetch_add(u64::from(request.length), Ordering::Relaxed);
    }
}

type UploadRead = tokio::task::JoinHandle<io::Result<Vec<u8>>>;

/// Reads a block from disk into a whole piece message. Hands the buffer back to be reused.
fn read_block(live: &Arc<Live>, request: Request, mut block: Vec<u8>) -> Result<UploadRead> {
    let core = live.core.clone();
    let lengths = &core.meta.lengths;
    let piece = lengths
        .validate_piece_index(request.index)
        .context("bad piece number in a queued request")?;
    let offset = lengths.piece_offset(piece) + u64::from(request.begin);
    let total = PIECE_HEADER + request.length as usize;
    block.resize(total, 0);
    block[0..4].copy_from_slice(&(total as u32 - 4).to_be_bytes());
    block[4] = 7;
    block[5..9].copy_from_slice(&request.index.to_be_bytes());
    block[9..13].copy_from_slice(&request.begin.to_be_bytes());
    let storage = core.storage.clone();
    // V2 clients may request the last block through its 16 KiB alignment gap.
    // Never reuse old buffer bytes for that virtual padding.
    block[PIECE_HEADER..].fill(0);
    let readable = (core.meta.lengths.total_length().saturating_sub(offset))
        .min(u64::from(request.length)) as usize;
    Ok(tokio::task::spawn_blocking(move || {
        storage.read(offset, &mut block[PIECE_HEADER..PIECE_HEADER + readable])?;
        Ok(block)
    }))
}

/// Puts waiting control messages into `buffer`, and returns how many bytes that made.
fn serialize_control(live: &Live, link: &PeerLink, buffer: &mut Vec<u8>) -> Result<usize> {
    let ids = *link.extended_ids.lock();
    let mut used = 0;
    while used < WRITE_BATCH {
        let out = link.outbox.lock().control.pop_front();
        let Some(out) = out else {
            break;
        };
        let needed = match &out {
            Out::Bitfield(bytes) => bytes.len() + 5,
            Out::Hashes(bytes) => bytes.len(),
            _ => MAX_MSG_LEN,
        };
        if buffer.len() < used + needed {
            buffer.resize(used + needed, 0);
        }
        used += serialize_one(live, link, &out, ids, &mut buffer[used..])?;
    }
    Ok(used)
}

fn serialize_one(
    live: &Live,
    link: &PeerLink,
    out: &Out,
    ids: PeerExtendedMessageIds,
    buffer: &mut [u8],
) -> Result<usize> {
    let info = &live.core.meta.info_bytes;
    let message = match out {
        Out::Hashes(bytes) => {
            buffer[..bytes.len()].copy_from_slice(bytes);
            return Ok(bytes.len());
        }
        Out::Reject(request) => {
            buffer[..4].copy_from_slice(&13u32.to_be_bytes());
            buffer[4] = 16;
            for (offset, n) in [(5, request.index), (9, request.begin), (13, request.length)] {
                buffer[offset..offset + 4].copy_from_slice(&n.to_be_bytes());
            }
            return Ok(17);
        }
        Out::KeepAlive => Message::KeepAlive,
        Out::Choke => Message::Choke,
        Out::Unchoke => Message::Unchoke,
        Out::Interested => Message::Interested,
        Out::NotInterested => Message::NotInterested,
        Out::Have(piece) => Message::Have(*piece),
        Out::Bitfield(bytes) => Message::Bitfield(ByteBuf(bytes)),
        Out::Request(request) => Message::Request(*request),
        Out::Cancel(request) => Message::Cancel(*request),
        Out::ExtendedHandshake => {
            let mut handshake = ExtendedHandshake::new();
            if live.core.meta.private {
                handshake.m.ut_pex = None;
            }
            handshake.v = Some(ByteBuf(CLIENT_NAME.as_bytes()));
            handshake.reqq = Some(MAX_UPLOAD_QUEUE as u32);
            handshake.metadata_size = Some(info.len() as u32);
            handshake.p = live.core.options.listen_port.map(u32::from);
            Message::Extended(ExtendedMessage::Handshake(handshake))
        }
        Out::MetadataPiece(piece) => {
            link.outbox.lock().pending_metadata -= 1;
            let start = *piece as usize * CHUNK_SIZE as usize;
            let end = (start + CHUNK_SIZE as usize).min(info.len());
            Message::Extended(ExtendedMessage::UtMetadata(UtMetadata::Data(
                UtMetadataData::from_bytes(*piece, info.len() as u32, ByteBuf(&info[start..end])),
            )))
        }
        Out::MetadataReject(piece) => {
            link.outbox.lock().pending_metadata -= 1;
            Message::Extended(ExtendedMessage::UtMetadata(UtMetadata::Reject(*piece)))
        }
    };
    message
        .serialize(buffer, &|| ids)
        .map_err(|error| anyhow!("{error}"))
}

/// What came out of reading a frame, once the message borrowing it is gone.
enum Action {
    Nothing,
    Block { index: u32, begin: u32, data: Bytes },
}

struct Reader {
    hash_cancel: tokio_util::sync::CancellationToken,
    pending_hash: Option<tokio::task::JoinHandle<Result<Bytes>>>,
    hash_requests: u32,
    hash_window: Instant,
    pending_write: Option<tokio::task::JoinHandle<(io::Result<()>, crate::torrent::WriteLease)>>,
    live: Arc<Live>,
    link: Arc<PeerLink>,
    pieces: u32,
    max_frame: usize,
    peer_has: Bitfield,
    peer_choking: bool,
    am_interested: bool,
    in_flight: HashMap<Chunk, Instant>,
    /// Chunks given up on. If they arrive after all, they are still welcome.
    released: HashSet<Chunk>,
    peer_queue_limit: usize,
    queue_target: usize,
    unsolicited: u32,
    timeouts: u32,
    recent_bytes: u64,
    /// When `recent_bytes` started counting. A tick can be late.
    recent_since: Instant,
    last_message: Instant,
    /// When the last block was dealt with, including any wait for our own speed limits.
    last_block: Instant,
    last_pex: Option<Instant>,
}

impl Reader {
    fn new(live: Arc<Live>, link: Arc<PeerLink>) -> Self {
        let pieces = live.core.meta.lengths.total_pieces();
        let bitfield_message = pieces.div_ceil(8) as usize + 5;
        Self {
            hash_cancel: tokio_util::sync::CancellationToken::new(),
            pending_hash: None,
            pending_write: None,
            hash_requests: 0,
            hash_window: Instant::now(),
            live,
            link,
            pieces,
            max_frame: bitfield_message
                .max(MAX_MSG_LEN)
                .max(crate::v2_wire::MAX_FRAME),
            peer_has: Bitfield::new(pieces),
            peer_choking: true,
            am_interested: false,
            in_flight: HashMap::new(),
            released: HashSet::new(),
            peer_queue_limit: MAX_QUEUE,
            queue_target: MIN_QUEUE,
            unsolicited: 0,
            timeouts: 0,
            recent_bytes: 0,
            recent_since: Instant::now(),
            last_message: Instant::now(),
            last_block: Instant::now(),
            last_pex: None,
        }
    }

    async fn handle_frame(&mut self, frame: Bytes) -> Result<()> {
        if frame.get(4) == Some(&21) {
            if self.hash_window.elapsed() >= Duration::from_secs(1) {
                self.hash_requests = 0;
                self.hash_window = Instant::now();
            }
            self.hash_requests += 1;
            ensure!(
                self.hash_requests <= 64,
                "Peer exceeded hash request rate limit"
            );
            ensure!(frame.len() == 53, "Incorrect hash request length");
            let request = crate::v2_wire::Request::parse(&frame)?;
            ensure!(
                self.link.outbox.lock().control.len() < 32,
                "Too many pending control messages"
            );
            let meta = self.live.core.meta.clone();
            // Hashes are an upload too, like a magnet link's details.
            let work = (!self.live.core.uploads_off())
                .then(|| request.work_bytes(&meta).ok())
                .flatten();
            let Some(work) = work else {
                let response = request.frame(23, &[]);
                self.live.core.context.up.take(response.len() as u32).await;
                self.link.push(Out::Hashes(response));
                return Ok(());
            };
            let permit = crate::v2_wire::hash_worker(work).await?;
            self.live.core.context.up.take(request.response_len()).await;
            let storage = self.live.core.storage.clone();
            let have = self.live.core.picker.lock().have().clone();
            let cancel = self.hash_cancel.clone();
            self.pending_hash = Some(tokio::task::spawn_blocking(move || {
                let _permit = permit;
                crate::v2_wire::answer_cancellable(request, &storage, &meta, &have, &cancel)
            }));
            let result = self.pending_hash.as_mut().unwrap().await;
            self.pending_hash.take();
            let response = result?.unwrap_or_else(|_| request.frame(23, &[]));
            self.link.push(Out::Hashes(response));
            return Ok(());
        }
        if frame.get(4) == Some(&16) {
            ensure!(frame.len() == 17, "Incorrect request rejection length");
            let number = |offset| u32::from_be_bytes(frame[offset..offset + 4].try_into().unwrap());
            let (piece, begin, length) = (number(5), number(9), number(13));
            let request = self
                .live
                .core
                .meta
                .chunk_request(piece, begin)
                .context("Invalid rejected block")?;
            ensure!(length == request.length, "Invalid rejected block length");
            let chunk = Chunk {
                piece,
                index: begin / CHUNK_SIZE,
            };
            if self.in_flight.remove(&chunk).is_some() {
                self.live.core.picker.lock().release(chunk);
            }
            return Ok(());
        }
        let action = self.parse_frame(&frame)?;
        if let Action::Block { index, begin, data } = action {
            self.on_block(index, begin, data).await?;
            self.last_block = Instant::now();
        }
        Ok(())
    }

    fn parse_frame(&mut self, frame: &Bytes) -> Result<Action> {
        let message = match Message::deserialize(frame, &[]) {
            Ok((message, _)) => message,
            // Messages for extensions we didn't ask for can simply be skipped.
            Err(MessageDeserializeError::UnsupportedMessageId(_)) => return Ok(Action::Nothing),
            Err(error) => bail!("bad message: {error}"),
        };
        match message {
            Message::KeepAlive => {}
            Message::Choke => {
                self.peer_choking = true;
                self.link.peer_choking.store(true, Ordering::Relaxed);
                self.release_all();
            }
            Message::Unchoke => {
                self.peer_choking = false;
                self.link.peer_choking.store(false, Ordering::Relaxed);
            }
            Message::Interested => {
                self.link.interested.store(true, Ordering::Release);
                self.live.try_unchoke(&self.link);
            }
            Message::NotInterested => {
                self.link.interested.store(false, Ordering::Release);
            }
            Message::Have(piece) => self.on_have(piece)?,
            Message::Bitfield(bytes) => self.on_bitfield(bytes.0)?,
            Message::Request(request) => self.on_request(request)?,
            Message::Cancel(request) => self.link.cancel_upload(request),
            Message::Piece(piece) => {
                let (first, second) = piece.data();
                ensure!(second.is_empty(), "a block arrived in two parts");
                return Ok(Action::Block {
                    index: piece.index,
                    begin: piece.begin,
                    data: frame.slice_ref(first),
                });
            }
            Message::Extended(extended) => self.on_extended(extended)?,
        }
        Ok(Action::Nothing)
    }

    fn on_have(&mut self, piece: u32) -> Result<()> {
        ensure!(
            piece < self.pieces,
            "peer claims a piece that doesn't exist"
        );
        if self.peer_has.set(piece) {
            self.live.core.picker.lock().peer_has_piece(piece);
            self.link.has_pieces.fetch_add(1, Ordering::Relaxed);
        }
        Ok(())
    }

    fn on_bitfield(&mut self, bytes: &[u8]) -> Result<()> {
        let field = Bitfield::from_wire(bytes, self.pieces)
            .context("peer sent a bitfield of the wrong size")?;
        let mut picker = self.live.core.picker.lock();
        picker.peer_removed(&self.peer_has);
        picker.peer_added(&field);
        drop(picker);
        self.link.has_pieces.store(field.count(), Ordering::Relaxed);
        self.peer_has = field;
        Ok(())
    }

    fn on_request(&mut self, request: Request) -> Result<()> {
        let core = &self.live.core;
        let lengths = &core.meta.lengths;
        let piece = lengths
            .validate_piece_index(request.index)
            .context("peer asked for a piece that doesn't exist")?;
        let end = request
            .begin
            .checked_add(request.length)
            .context("peer asked for a block past the end of a piece")?;
        let available = if self.link.v2.load(Ordering::Relaxed) {
            core.meta
                .piece_data_length(request.index)
                .context("Invalid v2 piece")?
                .next_multiple_of(CHUNK_SIZE)
        } else {
            lengths.piece_length(piece)
        };
        ensure!(
            request.length > 0 && request.length <= CHUNK_SIZE && end <= available,
            "peer asked for a block that doesn't fit its piece (index={}, begin={}, length={}, piece_length={})",
            request.index,
            request.begin,
            request.length,
            lengths.piece_length(piece)
        );
        if !self.link.is_choking() && core.picker.lock().have().get(request.index) {
            self.link.queue_upload(request);
        } else if self.link.v2.load(Ordering::Relaxed) {
            ensure!(
                self.link.outbox.lock().control.len() < MAX_UPLOAD_QUEUE,
                "Too many pending rejected blocks"
            );
            self.link.push(Out::Reject(request));
        }
        Ok(())
    }

    fn on_extended(&mut self, message: ExtendedMessage<ByteBuf<'_>>) -> Result<()> {
        match message {
            ExtendedMessage::Handshake(handshake) => {
                if let Some(client) = &handshake.v {
                    let client = String::from_utf8_lossy(client.as_ref());
                    debug_log!("peer {:?} runs {}", self.link.addr, client.escape_debug());
                    *self.link.client.lock() = clean_text(&client, MAX_CLIENT_CHARS);
                }
                *self.link.extended_ids.lock() = handshake.peer_extended_messages();
                if let Some(limit) = handshake.reqq {
                    self.peer_queue_limit = (limit as usize).clamp(1, MAX_QUEUE);
                    self.queue_target = self.queue_target.min(self.peer_queue_limit);
                }
            }
            ExtendedMessage::UtMetadata(UtMetadata::Request(piece)) => {
                self.on_metadata_request(piece)
            }
            ExtendedMessage::UtPex(pex)
                if !self.live.core.meta.private
                    && self.last_pex.is_none_or(|at| at.elapsed() >= MIN_PEX_GAP) =>
            {
                self.last_pex = Some(Instant::now());
                let found = pex.added_peers().take(MAX_PEX_PEERS).map(|peer| peer.addr);
                self.live.discovered(found);
            }
            _ => {}
        }
        Ok(())
    }

    fn on_metadata_request(&self, piece: u32) {
        if self.link.extended_ids.lock().ut_metadata.is_none() {
            return;
        }
        let size = self.live.core.meta.info_bytes.len() as u32;
        if piece < size.div_ceil(CHUNK_SIZE) && !self.live.core.uploads_off() {
            self.link.queue_metadata(Out::MetadataPiece(piece));
        } else {
            self.link.queue_metadata(Out::MetadataReject(piece));
        }
    }

    async fn on_block(&mut self, index: u32, begin: u32, data: Bytes) -> Result<()> {
        let core = self.live.core.clone();
        let lengths = &core.meta.lengths;
        let piece = lengths
            .validate_piece_index(index)
            .context("peer sent a block for a piece that doesn't exist")?;
        let request = core
            .meta
            .chunk_request(index, begin)
            .context("peer sent a block that doesn't match any request")?;
        ensure!(
            request.length as usize == data.len(),
            "Peer sent an incorrect block length"
        );
        let chunk = Chunk {
            piece: index,
            index: begin / CHUNK_SIZE,
        };
        let expected = self.in_flight.contains_key(&chunk) | self.released.remove(&chunk);
        if !expected {
            self.unsolicited += 1;
            ensure!(
                self.unsolicited <= MAX_UNSOLICITED,
                "peer keeps sending blocks nobody asked for"
            );
            return Ok(());
        }
        self.recent_bytes += data.len() as u64;
        self.timeouts = 0;
        let offset = lengths.piece_offset(piece) + u64::from(begin);
        // The chunk stays in `in_flight` until this ends. A connection that is dropped while
        // it waits for a speed limit or the disk then still gives the chunk back.
        let stored = self.store_block(chunk, offset, data).await;
        if self.in_flight.remove(&chunk).is_some() {
            // Only a chunk that never reached the disk is still marked as requested.
            core.picker.lock().release(chunk);
        }
        stored
    }

    async fn store_block(&mut self, chunk: Chunk, offset: u64, data: Bytes) -> Result<()> {
        let core = self.live.core.clone();
        let size = data.len() as u64;
        if !core.picker.lock().wants_chunk(chunk) {
            core.count_downloaded(size);
            return Ok(());
        }
        core.context.down.take(size as u32).await;
        core.options.allowance.take(size as u32).await;

        let Some(write_lease) = core.lease_write(chunk) else {
            core.count_downloaded(size);
            return Ok(());
        };
        let storage = core.storage.clone();
        self.pending_write = Some(tokio::task::spawn_blocking(move || {
            (storage.write(offset, &data), write_lease)
        }));
        let written = self.pending_write.as_mut().unwrap().await;
        self.pending_write.take();
        let (written, _write_lease) = written?;
        if let Err(error) = written {
            let failure =
                anyhow::Error::new(error).context("Could not write to the download folder");
            let _ = self.live.events.send(Event::Fatal(failure));
            bail!("Peer disk write failed");
        }

        core.count_downloaded(size);
        self.link.downloaded.fetch_add(size, Ordering::Relaxed);
        let (outcome, copies) = {
            let mut picker = core.picker.lock();
            let copies = picker.copies_out(chunk);
            (picker.chunk_written(chunk, self.link.key), copies)
        };
        if outcome == Written::PieceComplete {
            let _ = self.live.events.send(Event::PieceComplete(chunk.piece));
        }
        if copies > 1 {
            self.live.chunk_finished(chunk, self.link.key);
        }
        Ok(())
    }

    /// Runs after each batch of messages, and whenever something else changes. Returns
    /// false when this connection has no more use.
    fn after_messages(&mut self) -> bool {
        self.drop_finished_chunks();
        self.fill_requests();
        let picker = self.live.core.picker.lock();
        // A seed needs nothing from us, and once we're done we need nothing from it.
        !(picker.is_finished() && self.peer_has.is_full())
    }

    fn drop_finished_chunks(&mut self) {
        let finished = std::mem::take(&mut *self.link.finished_chunks.lock());
        for chunk in finished {
            if self.in_flight.remove(&chunk).is_some()
                && let Some(request) = self.live.core.request_for(chunk)
            {
                self.link.push(Out::Cancel(request));
                // The block may already be on its way, which is no fault of the peer's.
                self.remember_released(chunk);
            }
        }
    }

    fn remember_released(&mut self, chunk: Chunk) {
        if self.released.len() >= MAX_RELEASED {
            self.released.clear();
        }
        self.released.insert(chunk);
    }

    fn fill_requests(&mut self) {
        if self.link.outbox.lock().control.len() >= MAX_WAITING {
            return;
        }
        let core = &self.live.core;
        let mut picker = core.picker.lock();
        let interesting = !core.options.seed_only && picker.is_interesting(&self.peer_has);
        if interesting != self.am_interested {
            self.am_interested = interesting;
            self.link
                .am_interested
                .store(interesting, Ordering::Relaxed);
            self.link.push(if interesting {
                Out::Interested
            } else {
                Out::NotInterested
            });
        }
        if !interesting || self.peer_choking {
            return;
        }
        let room = self.queue_target.saturating_sub(self.in_flight.len());
        // Waiting for a little room avoids taking the lock for each block.
        if room == 0 || (room < self.queue_target / 4 && !self.in_flight.is_empty()) {
            return;
        }
        let in_flight = &self.in_flight;
        let requests = picker.next_requests(
            &self.peer_has,
            &|chunk| in_flight.contains_key(&chunk),
            room,
            std::time::Instant::now(),
        );
        drop(picker);
        let now = Instant::now();
        for request in requests {
            self.in_flight.insert(request.chunk, now);
            self.link.push(Out::Request(Request::new(
                request.chunk.piece,
                request.begin,
                request.length,
            )));
        }
    }

    /// Gives every open request back, so that other peers can be asked.
    fn release_all(&mut self) {
        if self.in_flight.is_empty() {
            return;
        }
        // Those the peer hasn't been sent yet must not follow later.
        let mut outbox = self.link.outbox.lock();
        outbox.control.retain(|out| !matches!(out, Out::Request(_)));
        drop(outbox);
        let given_up: Vec<Chunk> = self.in_flight.drain().map(|(chunk, _)| chunk).collect();
        let mut picker = self.live.core.picker.lock();
        for chunk in &given_up {
            picker.release(*chunk);
        }
        drop(picker);
        for chunk in given_up {
            self.remember_released(chunk);
        }
        self.live.nudge_all();
    }

    fn on_tick(&mut self) -> Result<()> {
        let now = Instant::now();
        ensure!(
            now.duration_since(self.last_message.max(self.last_block)) < IDLE_TIMEOUT,
            "peer went quiet"
        );
        if let Some(oldest) = self.in_flight.values().min().copied()
            && stopped_answering(now, oldest, self.last_block)
        {
            self.timeouts += 1;
            ensure!(self.timeouts < MAX_TIMEOUTS, "peer stopped answering");
            self.release_all();
        }
        // Keep about two seconds of this peer's speed in requests.
        let elapsed = now
            .duration_since(self.recent_since)
            .max(TICK)
            .as_secs_f64();
        let per_second = self.recent_bytes as f64 / elapsed;
        self.recent_bytes = 0;
        self.recent_since = now;
        self.queue_target = ((per_second * 2.0 / f64::from(CHUNK_SIZE)) as usize)
            .clamp(MIN_QUEUE, MAX_QUEUE)
            .min(self.peer_queue_limit);
        Ok(())
    }
}

/// Whether a peer has given up on a request. One that still sends other blocks is only slow,
/// and taking its requests back would just make it send the same blocks twice.
fn stopped_answering(now: Instant, oldest_request: Instant, last_block: Instant) -> bool {
    now.duration_since(oldest_request.max(last_block)) > REQUEST_TIMEOUT
        || now.duration_since(oldest_request) > SLOW_REQUEST_TIMEOUT
}

impl Drop for Reader {
    /// However a connection ends, what it held goes back, or those chunks would stay
    /// "requested" forever and the download could never finish.
    fn drop(&mut self) {
        self.hash_cancel.cancel();
        {
            let mut picker = self.live.core.picker.lock();
            picker.peer_removed(&self.peer_has);
            for chunk in self.in_flight.keys() {
                picker.release(*chunk);
            }
        }
        self.live.forget(self.link.key);
        self.live.nudge_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_a_frame_needs_its_whole_length() {
        assert_eq!(frame_len(&[0, 0], 100).unwrap(), None);
        assert_eq!(frame_len(&[0, 0, 0, 2, 1], 100).unwrap(), None);
        assert_eq!(frame_len(&[0, 0, 0, 2, 1, 2], 100).unwrap(), Some(6));
        assert_eq!(frame_len(&[0, 0, 0, 0], 100).unwrap(), Some(4));
    }

    #[test]
    fn a_slow_peer_keeps_its_requests_while_blocks_arrive_but_not_forever() {
        let start = Instant::now();
        let at = |seconds| start + Duration::from_secs(seconds);
        // Nothing for 30 seconds, whether or not it ever sent a block.
        assert!(stopped_answering(at(31), start, start));
        assert!(stopped_answering(at(60), start, at(29)));
        // Still sending. At 10 KiB a second the smallest queue takes 51 seconds.
        assert!(!stopped_answering(at(51), start, at(50)));
        // The rest arrives, but this one request never does.
        assert!(stopped_answering(at(121), start, at(120)));
    }

    #[test]
    fn test_a_huge_announced_length_is_refused_at_once() {
        assert!(frame_len(&[0xff, 0xff, 0xff, 0xff], MAX_MSG_LEN).is_err());
        assert!(frame_len(&[0, 0, 1, 0], 100).is_err());
    }

    /// A connection whose peer takes nothing we send, so nothing leaves the queue.
    async fn unread(folder: &crate::testkit::TempFolder) -> (Arc<crate::torrent::Torrent>, Reader) {
        use crate::testkit::*;
        let data = sample_bytes(8 * 1024 * 1024, 5);
        let meta = meta_of(&single_file_torrent("a.bin", &data, 32 * 1024));
        let torrent = start_torrent(&meta, folder.path(), 2);
        torrent.start().await;
        wait_until(&torrent, "the torrent to go live", is_live).await;
        let live = torrent.live();
        let link = live.register(Id20::new([9; 20]), None, true).unwrap();
        let mut reader = Reader::new(live, link);
        let mut everything = vec![0, 0, 0, 33, 5];
        everything.extend([0xff; 32]);
        reader.handle_frame(everything.into()).await.unwrap();
        (torrent, reader)
    }

    fn requests(link: &PeerLink) -> Vec<Request> {
        let outbox = link.outbox.lock();
        let requests = outbox.control.iter().filter_map(|out| match out {
            Out::Request(request) => Some(*request),
            _ => None,
        });
        requests.collect()
    }

    const CHOKE: &[u8] = &[0, 0, 0, 1, 0];
    const UNCHOKE: &[u8] = &[0, 0, 0, 1, 1];

    #[tokio::test(flavor = "multi_thread")]
    async fn a_choke_takes_back_requests_that_were_never_sent() {
        let folder = crate::testkit::TempFolder::new();
        let (_torrent, mut reader) = unread(&folder).await;
        for _ in 0..2_000 {
            reader
                .handle_frame(Bytes::from_static(UNCHOKE))
                .await
                .unwrap();
            assert!(reader.after_messages());
            assert_eq!(requests(&reader.link).len(), MIN_QUEUE);
            reader
                .handle_frame(Bytes::from_static(CHOKE))
                .await
                .unwrap();
            assert!(reader.after_messages());
            assert_eq!(requests(&reader.link).len(), 0);
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_peer_that_reads_nothing_gets_no_more_requests_until_it_does() {
        let folder = crate::testkit::TempFolder::new();
        let (_torrent, mut reader) = unread(&folder).await;
        let link = reader.link.clone();
        reader
            .handle_frame(Bytes::from_static(UNCHOKE))
            .await
            .unwrap();
        assert!(reader.after_messages());
        // It turns every request down, which makes room for the next ones.
        for _ in 0..500 {
            for request in requests(&link).iter().rev().take(MIN_QUEUE) {
                let mut reject = vec![0, 0, 0, 13, 16];
                for value in [request.index, request.begin, request.length] {
                    reject.extend(value.to_be_bytes());
                }
                reader.handle_frame(reject.into()).await.unwrap();
            }
            assert!(reader.after_messages());
        }
        let waiting = link.outbox.lock().control.len();
        assert!(waiting < 2_000, "{waiting} messages are waiting");
        // Once it reads again, the download carries on.
        link.outbox.lock().control.clear();
        assert!(reader.after_messages());
        assert!(!requests(&link).is_empty());
    }

    #[tokio::test]
    async fn test_handshakes_round_trip() {
        let (mut left, mut right) = tokio::io::duplex(256);
        let hash = Id20::new([7; 20]);
        let id = Id20::new([9; 20]);
        send_handshake(&mut left, hash, id, false).await.unwrap();
        let (seen_hash, hello) = read_handshake(&mut right).await.unwrap();
        assert_eq!(seen_hash, hash);
        assert_eq!(hello.peer_id, id);
        assert!(hello.supports_extended);
    }

    #[tokio::test]
    async fn test_a_bad_handshake_is_refused() {
        let (mut left, mut right) = tokio::io::duplex(256);
        left.write_all(&[0u8; HANDSHAKE_LEN]).await.unwrap();
        assert!(read_handshake(&mut right).await.is_err());
    }
}
