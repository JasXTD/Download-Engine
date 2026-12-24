//! Torrents through the real scheduler and the real `de-torrent` helper. The only peer is a
//! small seeder in this test, on 127.0.0.1, so nothing here reaches a network.
use download_engine::{
    bandwidth,
    model::{Job, Status},
    paths::AppPaths,
    quota,
    scheduler::{Command, Scheduler},
    store::Store,
    torrent::{Details, OFF_MESSAGE, Settings, Stage},
};
use std::{
    net::SocketAddr,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicU64, AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
};

const PATIENCE: Duration = Duration::from_secs(60);
/// Every look at the store opens a database, and many tests run at once.
const POLL: Duration = Duration::from_millis(100);
const PIECE: usize = 16384;
const MAIN: &str = download_engine::queue::MAIN_QUEUE;

#[track_caller]
fn wait_sharing(bench: &Bench, id: &str, expected: bool) {
    let deadline = Instant::now() + PATIENCE;
    loop {
        let active = bench.store.activity.get(id)
            == Some(download_engine::transfer_activity::Phase::Seeding);
        if active == expected && (expected || bench.store.activity.get(id).is_none()) {
            return;
        }
        let error = bench.store.torrent_sharing_error(id).unwrap();
        assert!(error.is_none(), "Sharing failed: {error:?}");
        assert!(
            Instant::now() < deadline,
            "Sharing did not become {expected}"
        );
        std::thread::sleep(POLL);
    }
}

fn wait_sharing_saved(bench: &Bench, id: &str, expected: bool) {
    let deadline = Instant::now() + PATIENCE;
    while bench.store.torrent_sharing(id).unwrap() != expected {
        assert!(
            Instant::now() < deadline,
            "Sharing preference was not saved: {:?}",
            bench.scheduler.errors.try_iter().collect::<Vec<_>>()
        );
        std::thread::sleep(POLL);
    }
}

#[test]
fn sharing_auto_start_stop_all_rename_and_history_cleanup_keep_completed_data() {
    let bench = Bench::with_settings(
        sample("original.bin", &[("original.bin", 8 * PIECE)], 901),
        Settings {
            enabled: true,
            upload: true,
            dht: false,
            seed_completed: true,
            ..Default::default()
        },
    );
    let job = bench.add(&bench.details(), vec![0]);
    let completed = bench.wait_complete(&job.id);
    wait_sharing(&bench, &job.id, true);
    assert!(bench.store.torrent_sharing(&job.id).unwrap());
    bench.scheduler.send(Command::PauseAll).unwrap();
    wait_sharing(&bench, &job.id, false);
    bench.wait_for_helper_to_stop();
    // Stop all cancels first and saves "off" while the run saves its totals, so the
    // saved state can land just after the helper stops.
    wait_sharing_saved(&bench, &job.id, false);
    assert_eq!(
        bench.store.get(&job.id).unwrap().unwrap().status,
        Status::Complete
    );
    assert_eq!(
        std::fs::read(completed.saved_path.unwrap()).unwrap(),
        bench.seeder.sample.data
    );
    bench
        .scheduler
        .send(Command::StartSharing(job.id.clone()))
        .unwrap();
    wait_sharing(&bench, &job.id, true);
    bench.rename(&job.id, "renamed.bin");
    let renamed = bench.wait(
        "rename after stopping the seed",
        |job| job.name == "renamed.bin",
        &job.id,
    );
    assert!(!bench.store.torrent_sharing(&job.id).unwrap());
    bench
        .scheduler
        .send(Command::StartSharing(job.id.clone()))
        .unwrap();
    wait_sharing(&bench, &job.id, true);
    bench
        .scheduler
        .send(Command::ClearHistory {
            id: job.id.clone(),
            queue: MAIN.into(),
        })
        .unwrap();
    let deadline = Instant::now() + PATIENCE;
    while bench.store.get(&job.id).unwrap().is_some() {
        assert!(Instant::now() < deadline);
        std::thread::sleep(POLL);
    }
    bench.wait_for_helper_to_stop();
    assert!(bench.state_files().is_empty());
    assert_eq!(
        std::fs::read(renamed.saved_path.unwrap()).unwrap(),
        bench.seeder.sample.data
    );
}

#[test]
fn sharing_waits_for_a_used_up_data_quota_and_then_goes_on() {
    let bench = Bench::with_settings(
        sample("quota.bin", &[("quota.bin", 4 * PIECE)], 905),
        Settings {
            enabled: true,
            upload: true,
            dht: false,
            seed_completed: true,
            ..Default::default()
        },
    );
    let job = bench.add(&bench.details(), vec![0]);
    bench.wait_complete(&job.id);
    wait_sharing(&bench, &job.id, true);
    bench.set_hourly_quota(Some(quota::MIN_LIMIT));
    bench
        .store
        .record_quota_bytes_at(quota::MIN_LIMIT, jiff::Timestamp::now().as_second())
        .unwrap();
    wait_sharing(&bench, &job.id, false);
    bench.wait_for_helper_to_stop();
    assert!(bench.store.torrent_sharing(&job.id).unwrap());
    assert_eq!(bench.store.torrent_sharing_error(&job.id).unwrap(), None);
    bench.set_hourly_quota(None);
    wait_sharing(&bench, &job.id, true);
}

/// Choosing files stops nothing but sharing that hasn't begun, so it must not switch off the
/// sharing that follows the download.
#[test]
fn a_torrent_whose_files_were_chosen_while_paused_still_shares_when_it_finishes() {
    let bench = Bench::with_settings(
        several(),
        Settings {
            enabled: true,
            upload: true,
            dht: false,
            seed_completed: true,
            ..Default::default()
        },
    );
    bench.seeder.gate.hold_after(0);
    let job = bench.add(&bench.details(), vec![0]);
    bench.wait("a start", |job| job.status == Status::Downloading, &job.id);
    bench
        .scheduler
        .send(Command::Pause(job.id.clone()))
        .unwrap();
    bench.wait("the pause", |job| job.status == Status::Paused, &job.id);
    bench.seeder.gate.release();
    bench
        .scheduler
        .send(Command::ChooseTorrentFiles {
            id: job.id.clone(),
            chosen: vec![0, 2],
        })
        .unwrap();
    bench.wait_complete(&job.id);
    wait_sharing(&bench, &job.id, true);
}

#[test]
fn sharing_selected_folder_moves_then_shares_again_without_skipped_files() {
    let bench = Bench::with_settings(
        sample(
            "pack",
            &[("a.bin", 4 * PIECE), ("nested/b.bin", 4 * PIECE)],
            902,
        ),
        Settings {
            enabled: true,
            upload: true,
            dht: false,
            seed_completed: true,
            ..Default::default()
        },
    );
    let job = bench.add(&bench.details(), vec![1]);
    let completed = bench.wait_complete(&job.id);
    wait_sharing(&bench, &job.id, true);
    let old = completed.saved_path.unwrap();
    let destination = bench.folder.join("relocated");
    std::fs::create_dir(&destination).unwrap();
    bench
        .scheduler
        .send(Command::MoveFileToChosenFolder {
            id: job.id.clone(),
            folder: destination.clone(),
        })
        .unwrap();
    let moved = bench.wait(
        "folder relocation after closing seed files",
        |job| job.directory == destination,
        &job.id,
    );
    assert!(!old.exists());
    assert!(!moved.saved_path.as_ref().unwrap().join("a.bin").exists());
    // Normal shutdown joins the file operation, whose persisted path is visible
    // before its final cleanup has finished. Reopen also verifies the moved metadata.
    let bench = bench.reopen();
    bench.rename(&job.id, "Renamed collection");
    let moved = bench.wait(
        "renaming the moved folder",
        |job| job.name == "Renamed collection",
        &job.id,
    );
    bench
        .scheduler
        .send(Command::StartSharing(job.id.clone()))
        .unwrap();
    wait_sharing(&bench, &job.id, true);
    bench
        .scheduler
        .send(Command::StopSharing(job.id.clone()))
        .unwrap();
    wait_sharing(&bench, &job.id, false);
    bench.wait_for_helper_to_stop();
    assert_eq!(
        std::fs::read(moved.saved_path.unwrap().join("nested/b.bin")).unwrap(),
        bench.seeder.sample.data[4 * PIECE..]
    );
}

#[test]
fn sharing_recovers_after_normal_restart_but_stop_all_and_helper_failure_stay_stopped() {
    let bench = Bench::with_settings(
        single(),
        Settings {
            enabled: true,
            upload: true,
            dht: false,
            seed_completed: true,
            ..Default::default()
        },
    );
    let job = bench.add(&bench.details(), vec![0]);
    let completed = bench.wait_complete(&job.id);
    wait_sharing(&bench, &job.id, true);
    let bench = bench.reopen();
    wait_sharing(&bench, &job.id, true);
    bench.store.torrents.kill_for_tests();
    let deadline = Instant::now() + PATIENCE;
    while bench
        .store
        .torrent_sharing_error(&job.id)
        .unwrap()
        .is_none()
        || bench.store.activity.get(&job.id).is_some()
    {
        assert!(
            Instant::now() < deadline,
            "the failed helper must stop sharing"
        );
        std::thread::sleep(POLL);
    }
    assert!(!bench.store.torrent_sharing(&job.id).unwrap());
    assert_eq!(
        std::fs::read(completed.saved_path.unwrap()).unwrap(),
        bench.seeder.sample.data
    );
    bench
        .scheduler
        .send(Command::StartSharing(job.id.clone()))
        .unwrap();
    wait_sharing_saved(&bench, &job.id, true);
    wait_sharing(&bench, &job.id, true);
    bench.scheduler.send(Command::PauseAll).unwrap();
    wait_sharing(&bench, &job.id, false);
    let bench = bench.reopen();
    assert!(!bench.store.torrent_sharing(&job.id).unwrap());
    assert!(!bench.store.torrents.is_running());
    assert_eq!(
        bench.store.get(&job.id).unwrap().unwrap().status,
        Status::Complete
    );
}

#[test]
fn sharing_stop_all_cancels_even_when_its_database_write_fails() {
    let bench = Bench::with_settings(
        single(),
        Settings {
            enabled: true,
            upload: true,
            dht: false,
            seed_completed: true,
            ..Default::default()
        },
    );
    let job = bench.add(&bench.details(), vec![0]);
    bench.wait_complete(&job.id);
    wait_sharing(&bench, &job.id, true);
    bench.set_speed_limit(Some(512 * 1024));
    let gate = Arc::new(PayloadGate::default());
    // Let the normal progress checkpoint publish before holding the response open.
    gate.hold_after(1024 * 1024);
    let direct = bench
        .store
        .new_download(
            &http_file_with_gate(&bench, Arc::new(bytes_of(2_000_000, 41)), gate),
            Some("stop-fixture.bin"),
            Some(&bench.folder),
            "stop-write-failure-http".into(),
        )
        .unwrap();
    bench.store.enqueue(&direct).unwrap();
    bench.wait(
        "ordinary download to start",
        |job| job.status == Status::Downloading && job.downloaded > 0,
        &direct.id,
    );
    // Only schema DDL on this disposable profile. App writes still use its registered functions.
    let db = rusqlite::Connection::open(bench.store.paths.data.join("queue.sqlite3")).unwrap();
    db.busy_timeout(Duration::from_secs(5)).unwrap();
    db.execute_batch("CREATE TRIGGER fail_sharing_stop BEFORE INSERT ON torrent_sharing BEGIN SELECT RAISE(ABORT,'fixture sharing write failure'); END;").unwrap();
    bench.scheduler.send(Command::PauseAll).unwrap();
    wait_sharing(&bench, &job.id, false);
    bench.wait_for_helper_to_stop();
    bench.wait(
        "Stop all still stops ordinary downloads",
        |job| job.status == Status::Paused,
        &direct.id,
    );
    assert!(
        bench.store.torrent_sharing(&job.id).unwrap(),
        "the injected error prevented persistence"
    );
    assert!(
        bench
            .scheduler
            .errors
            .recv_timeout(Duration::from_secs(5))
            .unwrap()
            .contains("fixture sharing write failure")
    );
    // Observe several scheduler turns: a persisted enabled flag must not undo Stop all.
    let until = Instant::now() + Duration::from_secs(1);
    while Instant::now() < until {
        assert!(!bench.store.torrents.is_running());
        std::thread::sleep(POLL);
    }
    db.execute_batch("DROP TRIGGER fail_sharing_stop;").unwrap();
    bench
        .scheduler
        .send(Command::StartSharing(job.id.clone()))
        .unwrap();
    wait_sharing(&bench, &job.id, true);
    bench.scheduler.send(Command::PauseAll).unwrap();
    wait_sharing(&bench, &job.id, false);
    wait_sharing_saved(&bench, &job.id, false);
    assert!(!bench.store.torrent_sharing(&job.id).unwrap());
}

fn text(value: &str) -> Vec<u8> {
    format!("{}:{value}", value.len()).into_bytes()
}

/// One torrent, built by hand so that this test depends on nothing in the engine.
struct Sample {
    data: Vec<u8>,
    info: Vec<u8>,
    hash: [u8; 20],
    torrent: Vec<u8>,
}

fn sha1(data: &[u8]) -> [u8; 20] {
    use sha1::{Digest, Sha1};
    Sha1::digest(data).into()
}

fn bytes_of(len: usize, seed: u32) -> Vec<u8> {
    let mut state = seed.wrapping_mul(2654435761) | 1;
    (0..len)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            state as u8
        })
        .collect()
}

fn sample(name: &str, files: &[(&str, usize)], seed: u32) -> Sample {
    let total: usize = files.iter().map(|(_, len)| len).sum();
    let data = bytes_of(total, seed);
    let pieces: Vec<u8> = data.chunks(PIECE).flat_map(sha1).collect();
    let mut info = b"d".to_vec();
    if let [(_, len)] = files
        && files[0].0 == name
    {
        info.extend(format!("6:lengthi{len}e").bytes());
    } else {
        info.extend(b"5:filesl");
        for (path, len) in files {
            info.extend(format!("d6:lengthi{len}e4:pathl").bytes());
            for part in path.split('/') {
                info.extend(text(part));
            }
            info.extend(b"ee");
        }
        info.push(b'e');
    }
    info.extend(b"4:name");
    info.extend(text(name));
    info.extend(format!("12:piece lengthi{PIECE}e6:pieces{}:", pieces.len()).bytes());
    info.extend(&pieces);
    info.push(b'e');
    let hash = sha1(&info);
    let torrent = [b"d4:info".as_slice(), &info, b"e"].concat();
    Sample {
        data,
        info,
        hash,
        torrent,
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn magnet(sample: &Sample) -> String {
    format!("magnet:?xt=urn:btih:{}&dn=sample", hex(&sample.hash))
}

#[derive(Clone)]
struct Seeder {
    sample: Arc<Sample>,
    sent: Arc<AtomicU64>,
    connections: Arc<AtomicUsize>,
    gate: Arc<PayloadGate>,
}

/// Keep control tests in the transferring state until the test releases them.
/// Wall-clock throttles alone can finish while a heavily loaded host is descheduled.
struct PayloadGate {
    limit: AtomicU64,
    changed: tokio::sync::Notify,
}
impl Default for PayloadGate {
    fn default() -> Self {
        Self {
            limit: AtomicU64::new(u64::MAX),
            changed: Default::default(),
        }
    }
}
impl PayloadGate {
    fn hold_after(&self, bytes: u64) {
        self.limit.store(bytes, Ordering::Release);
    }
    fn release(&self) {
        self.limit.store(u64::MAX, Ordering::Release);
        self.changed.notify_waiters();
    }
    async fn wait(&self, sent: u64) {
        loop {
            let changed = self.changed.notified();
            if sent < self.limit.load(Ordering::Acquire) {
                return;
            }
            changed.await;
        }
    }
}

impl Seeder {
    async fn serve(self, mut peer: TcpStream) -> std::io::Result<()> {
        let mut hello = [0u8; 68];
        peer.read_exact(&mut hello).await?;
        let mut answer = hello;
        answer[20..28].copy_from_slice(&[0, 0, 0, 0, 0, 0x10, 0, 0]);
        answer[28..48].copy_from_slice(&self.sample.hash);
        answer[48..68].copy_from_slice(b"-TS0001-seeder-peer1");
        peer.write_all(&answer).await?;
        let extended = hello[25] & 0x10 != 0;
        if extended {
            let body = format!(
                "d1:md11:ut_metadatai1ee13:metadata_sizei{}ee",
                self.sample.info.len()
            );
            send(&mut peer, 20, &[&[0], body.as_bytes()].concat()).await?;
        }
        let pieces = self.sample.data.len().div_ceil(PIECE);
        let mut bits = vec![0u8; pieces.div_ceil(8)];
        for piece in 0..pieces {
            bits[piece / 8] |= 0x80 >> (piece % 8);
        }
        send(&mut peer, 5, &bits).await?;
        send(&mut peer, 1, &[]).await?;
        let mut their_id = 0;
        loop {
            let mut size = [0u8; 4];
            peer.read_exact(&mut size).await?;
            let size = u32::from_be_bytes(size) as usize;
            if size == 0 {
                continue;
            }
            let mut message = vec![0u8; size];
            peer.read_exact(&mut message).await?;
            match message[0] {
                6 => {
                    let number = |at: usize| {
                        u32::from_be_bytes(message[at..at + 4].try_into().unwrap()) as usize
                    };
                    let (piece, begin, length) = (number(1), number(5), number(9));
                    let start = piece * PIECE + begin;
                    let block = &self.sample.data[start..start + length];
                    let body = [&message[1..9], block].concat();
                    self.gate.wait(self.sent.load(Ordering::Relaxed)).await;
                    send(&mut peer, 7, &body).await?;
                    self.sent.fetch_add(length as u64, Ordering::Relaxed);
                }
                20 if message[1] == 0 => their_id = ut_metadata_id(&message[2..]),
                20 if message[1] == 1 => {
                    let header = format!(
                        "d8:msg_typei1e5:piecei0e10:total_sizei{}ee",
                        self.sample.info.len()
                    );
                    let body = [&[their_id][..], header.as_bytes(), &self.sample.info[..]].concat();
                    send(&mut peer, 20, &body).await?;
                }
                _ => {}
            }
        }
    }
}

/// The number the other side wants its metadata messages to carry.
fn ut_metadata_id(handshake: &[u8]) -> u8 {
    let key = b"11:ut_metadatai";
    let at = handshake
        .windows(key.len())
        .position(|window| window == key)
        .expect("a metadata id");
    handshake[at + key.len()..]
        .iter()
        .take_while(|byte| byte.is_ascii_digit())
        .fold(0, |id, byte| id * 10 + (byte - b'0'))
}

async fn send(peer: &mut TcpStream, id: u8, body: &[u8]) -> std::io::Result<()> {
    let size = (body.len() as u32 + 1).to_be_bytes();
    peer.write_all(&[&size[..], &[id][..], body].concat()).await
}

struct Bench {
    scheduler: Scheduler,
    store: Store,
    seeder: Seeder,
    address: SocketAddr,
    folder: PathBuf,
    runtime: tokio::runtime::Runtime,
    // Close both runtimes and their file handles before removing the fixture.
    _temp: tempfile::TempDir,
}

impl Bench {
    fn new(sample: Sample) -> Self {
        Self::with_settings(
            sample,
            Settings {
                enabled: true,
                dht: false,
                ..Default::default()
            },
        )
    }

    fn with_settings(sample: Sample, settings: Settings) -> Self {
        let temp = tempfile::tempdir().unwrap();
        let store = Store::open(AppPaths {
            data: temp.path().join("data"),
            downloads: temp.path().join("downloads"),
        })
        .unwrap();
        let proxy = store.proxy_settings().unwrap();
        store
            .save_proxy_settings(
                &proxy,
                download_engine::proxy::Settings {
                    mode: download_engine::proxy::Mode::Direct,
                    ..Default::default()
                },
                download_engine::proxy::LoginChange::Remove,
            )
            .unwrap();
        store.save_torrent_settings(&settings).unwrap();
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .unwrap();
        let seeder = Seeder {
            sample: Arc::new(sample),
            sent: Arc::default(),
            connections: Arc::default(),
            gate: Arc::default(),
        };
        let listener = runtime.block_on(TcpListener::bind("127.0.0.1:0")).unwrap();
        let address = listener.local_addr().unwrap();
        let accepting = seeder.clone();
        runtime.spawn(async move {
            while let Ok((peer, _)) = listener.accept().await {
                accepting.connections.fetch_add(1, Ordering::Relaxed);
                let _ = peer.set_nodelay(true);
                tokio::spawn(accepting.clone().serve(peer));
            }
        });
        store.torrents.set_test_peers(vec![address]);
        let folder = temp.path().join("saved");
        std::fs::create_dir_all(&folder).unwrap();
        let scheduler = Scheduler::start(store.clone()).unwrap();
        Self {
            _temp: temp,
            store,
            scheduler,
            seeder,
            address,
            folder,
            runtime,
        }
    }

    /// Gives up on a file list that never comes, instead of waiting forever as the app would.
    fn fetch(&self, link: &str) -> Option<Details> {
        let cancel = tokio_util::sync::CancellationToken::new();
        let watchdog = cancel.clone();
        std::thread::spawn(move || {
            std::thread::sleep(PATIENCE);
            watchdog.cancel();
        });
        let details = self
            .store
            .fetch_torrent_details(link, &cancel, false)
            .unwrap();
        assert!(!cancel.is_cancelled(), "no file list arrived");
        details
    }

    fn details(&self) -> Details {
        let path = self.folder.parent().unwrap().join("sample.torrent");
        std::fs::write(&path, &self.seeder.sample.torrent).unwrap();
        self.store.read_torrent_file(&path).unwrap()
    }

    fn add(&self, details: &Details, chosen: Vec<usize>) -> Job {
        self.store
            .add_torrent(
                details,
                chosen,
                Some(&self.folder),
                MAIN,
                uuid::Uuid::new_v4().to_string(),
            )
            .unwrap()
    }

    fn rename(&self, id: &str, name: &str) {
        let key = uuid::Uuid::new_v4().to_string();
        self.store
            .submit_control(
                &key,
                &download_engine::control::Action::Rename {
                    id: id.into(),
                    name: name.into(),
                    script_run: None,
                },
            )
            .unwrap();
        let deadline = Instant::now() + PATIENCE;
        loop {
            let receipt = self.store.control_receipt(&key).unwrap();
            if !matches!(receipt.state.as_str(), "pending" | "running") {
                assert_eq!(receipt.state, "done", "{receipt:?}");
                return;
            }
            assert!(Instant::now() < deadline, "{receipt:?}");
            std::thread::sleep(POLL);
        }
    }

    fn wait(&self, what: &str, done: impl Fn(&Job) -> bool, id: &str) -> Job {
        let deadline = Instant::now() + PATIENCE;
        loop {
            let job = self.store.get(id).unwrap().unwrap();
            if done(&job) {
                return job;
            }
            assert!(
                Instant::now() < deadline,
                "{what}: {:?} {:?}; control errors: {:?}",
                job.status,
                job.error,
                self.scheduler.errors.try_iter().collect::<Vec<_>>()
            );
            assert!(job.status != Status::Failed, "{what}: {:?}", job.error);
            std::thread::sleep(POLL);
        }
    }

    fn wait_complete(&self, id: &str) -> Job {
        self.wait(
            "the download to finish",
            |job| job.status == Status::Complete,
            id,
        )
    }

    fn wait_for_helper_to_stop(&self) {
        let deadline = Instant::now() + PATIENCE;
        while self.store.torrents.is_running() {
            assert!(Instant::now() < deadline, "the helper kept running");
            std::thread::sleep(POLL);
        }
    }

    fn reopen(self) -> Self {
        let Self {
            _temp,
            store,
            scheduler,
            seeder,
            address,
            folder,
            runtime,
        } = self;
        let paths = store.paths.clone();
        drop(scheduler);
        assert!(!store.torrents.is_running());
        drop(store);
        let store = Store::open(paths).unwrap();
        store.torrents.set_test_peers(vec![address]);
        let scheduler = Scheduler::start(store.clone()).unwrap();
        Self {
            _temp,
            store,
            scheduler,
            seeder,
            address,
            folder,
            runtime,
        }
    }

    fn leftovers(&self) -> Vec<String> {
        std::fs::read_dir(&self.folder)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|name| name.starts_with(".idm-ex-"))
            .collect()
    }

    fn state_files(&self) -> Vec<String> {
        match std::fs::read_dir(self.store.paths.data.join("torrents")) {
            Ok(entries) => entries
                .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
                .filter(|name| !name.starts_with("dht"))
                .collect(),
            Err(_) => Vec::new(),
        }
    }

    fn set_hourly_quota(&self, hourly: Option<u64>) {
        let limits = quota::Limits {
            hourly,
            daily: None,
        };
        self.scheduler
            .send(Command::Quota(quota::Update {
                request: uuid::Uuid::new_v4(),
                limits,
            }))
            .unwrap();
        while self.store.quota_status().unwrap().limits != limits {
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Returns once the scheduler has the limit, so that later downloads start under it.
    fn set_speed_limit(&self, rate: Option<u64>) {
        self.scheduler
            .send(Command::Bandwidth(bandwidth::Update {
                request: uuid::Uuid::new_v4(),
                global: rate,
                download: None,
            }))
            .unwrap();
        while self.store.bandwidth_limits().unwrap().global != rate {
            std::thread::sleep(POLL);
        }
    }

    fn set_enabled(&self, enabled: bool) {
        let settings = self.store.torrent_settings().unwrap();
        self.store
            .save_torrent_settings(&Settings {
                enabled,
                ..settings
            })
            .unwrap();
        self.scheduler.send(Command::TorrentSettings).unwrap();
    }
}

fn single() -> Sample {
    sample("one.bin", &[("one.bin", 300_000)], 1)
}

fn several() -> Sample {
    sample(
        "pack",
        &[
            ("a.bin", 100_000),
            ("sub/b.bin", 150_000),
            ("c.bin", 50_000),
        ],
        2,
    )
}

#[test]
fn torrents_start_switched_off_and_nothing_can_run_until_they_are_on() {
    let bench = Bench::with_settings(single(), Settings::default());
    assert!(!bench.store.torrent_settings().unwrap().enabled);

    let error = bench
        .store
        .read_torrent_file(Path::new("missing.torrent"))
        .unwrap_err();
    assert!(error.to_string().contains(OFF_MESSAGE), "{error}");
    let cancel = tokio_util::sync::CancellationToken::new();
    let error = bench
        .store
        .fetch_torrent_details(&magnet(&bench.seeder.sample), &cancel, false)
        .unwrap_err();
    assert!(error.to_string().contains(OFF_MESSAGE), "{error}");
    let error = bench
        .store
        .add_magnet_for_later(
            &magnet(&bench.seeder.sample),
            Some(&bench.folder),
            MAIN,
            uuid::Uuid::new_v4().to_string(),
            false,
        )
        .unwrap_err();
    assert!(error.to_string().contains(OFF_MESSAGE), "{error}");

    assert!(
        !bench.store.torrents.is_running(),
        "the helper must not start"
    );
    assert_eq!(bench.seeder.connections.load(Ordering::Relaxed), 0);
}

#[test]
fn a_torrent_resumed_while_off_fails_without_starting_the_helper() {
    let bench = Bench::new(single());
    let details = bench.details();
    bench.wait_for_helper_to_stop();
    // A new queue doesn't run, so this download can't start before the switch goes off.
    let queue = bench.store.create_queue("Held").unwrap();
    let job = bench
        .store
        .add_torrent(
            &details,
            vec![0],
            Some(&bench.folder),
            &queue.id,
            uuid::Uuid::new_v4().to_string(),
        )
        .unwrap();
    bench.set_enabled(false);
    bench.wait("the pause", |job| job.status == Status::Paused, &job.id);
    // Nothing a script or a schedule does can get around the switch.
    bench.scheduler.send(Command::StartQueue(queue.id)).unwrap();
    bench
        .scheduler
        .send(Command::Resume(job.id.clone()))
        .unwrap();
    let deadline = Instant::now() + PATIENCE;
    let failed = loop {
        let saved = bench.store.get(&job.id).unwrap().unwrap();
        if saved.status == Status::Failed {
            break saved;
        }
        assert!(
            Instant::now() < deadline,
            "{:?}; control errors: {:?}",
            saved.status,
            bench.scheduler.errors.try_iter().collect::<Vec<_>>()
        );
        std::thread::sleep(POLL);
    };
    assert_eq!(failed.error.as_deref(), Some(OFF_MESSAGE));
    assert!(!bench.store.torrents.is_running());
    assert_eq!(bench.seeder.connections.load(Ordering::Relaxed), 0);
}

#[test]
fn a_lone_file_lands_in_the_download_folder_and_nothing_stays_behind() {
    let bench = Bench::new(single());
    let details = bench.details();
    assert_eq!(details.name, "one.bin");
    assert_eq!(details.files.len(), 1);

    let job = bench.add(&details, vec![0]);
    let finished = bench.wait_complete(&job.id);

    let saved = bench.folder.join("one.bin");
    assert_eq!(finished.saved_path.as_deref(), Some(saved.as_path()));
    assert_eq!(std::fs::read(&saved).unwrap(), bench.seeder.sample.data);
    bench.set_enabled(false);
    bench.wait_for_helper_to_stop();
    let verify = || {
        download_engine::torrent::verify_saved(
            &bench.store,
            &finished,
            &tokio_util::sync::CancellationToken::new(),
        )
        .unwrap()
    };
    let report = verify();
    assert!(report.verified_pieces > 0);
    assert_eq!(report.damaged_pieces, 0);
    let mut changed = bench.seeder.sample.data.clone();
    changed[0] ^= 1;
    std::fs::write(&saved, &changed).unwrap();
    assert_eq!(verify().damaged_pieces, 1);
    assert_eq!(std::fs::read(&saved).unwrap(), changed);
    assert!(!bench.store.torrents.is_running());
    assert_eq!(finished.downloaded, 300_000);
    assert_eq!(bench.leftovers(), Vec::<String>::new());
    bench.wait_for_helper_to_stop();
    let mut state_files = bench.state_files();
    state_files.sort();
    assert_eq!(
        state_files,
        vec![
            format!("{}.info", details.info_hash),
            format!("{}.webseeds.json", details.info_hash),
        ],
        "only torrent and web-seed metadata remains for later read-only sharing"
    );
    let state = bench.store.paths.data.join("torrents");
    assert_eq!(
        std::fs::read(state.join(format!("{}.info", details.info_hash))).unwrap(),
        bench.seeder.sample.info,
    );
    let seeds: serde_json::Value = serde_json::from_slice(
        &std::fs::read(state.join(format!("{}.webseeds.json", details.info_hash))).unwrap(),
    )
    .unwrap();
    assert_eq!(
        seeds,
        serde_json::json!([]),
        "this fixture has no web seeds or resumable payload state"
    );
}

#[test]
fn a_finished_torrent_never_replaces_a_file_that_is_already_there() {
    let bench = Bench::new(single());
    let existing = bench.folder.join("one.bin");
    std::fs::write(&existing, b"something of the user's").unwrap();
    let details = bench.details();
    let job = bench.add(&details, vec![0]);
    let finished = bench.wait_complete(&job.id);
    assert_eq!(
        std::fs::read(&existing).unwrap(),
        b"something of the user's"
    );
    let saved = bench.folder.join("one (1).bin");
    assert_eq!(finished.saved_path.as_deref(), Some(saved.as_path()));
    assert_eq!(std::fs::read(&saved).unwrap(), bench.seeder.sample.data);
}

#[test]
fn several_files_keep_their_folder_and_skipped_files_are_not_kept() {
    let bench = Bench::new(several());
    let details = bench.details();
    assert_eq!(details.files.len(), 3);
    let job = bench.add(&details, vec![1]);
    let finished = bench.wait_complete(&job.id);

    let folder = bench.folder.join("pack");
    assert_eq!(finished.saved_path.as_deref(), Some(folder.as_path()));
    let data = &bench.seeder.sample.data;
    assert_eq!(
        std::fs::read(folder.join("sub").join("b.bin")).unwrap(),
        data[100_000..250_000]
    );
    assert!(!folder.join("a.bin").exists());
    assert!(!folder.join("c.bin").exists());
    let report = download_engine::torrent::verify_saved(
        &bench.store,
        &finished,
        &tokio_util::sync::CancellationToken::new(),
    )
    .unwrap();
    assert_eq!(report.shared_pieces, 2);
    assert_eq!(report.damaged_pieces, 0);
    assert!(report.verified_pieces > 0);
    assert!(!folder.join("a.bin").exists());
    assert_eq!(bench.leftovers(), Vec::<String>::new());
}

#[test]
fn a_folder_with_the_same_name_is_left_alone() {
    let bench = Bench::new(several());
    let existing = bench.folder.join("pack");
    std::fs::create_dir(&existing).unwrap();
    std::fs::write(existing.join("mine.txt"), b"mine").unwrap();
    let details = bench.details();
    let job = bench.add(&details, vec![0, 1, 2]);
    let finished = bench.wait_complete(&job.id);
    let saved = bench.folder.join("pack (1)");
    assert_eq!(finished.saved_path.as_deref(), Some(saved.as_path()));
    assert!(saved.join("c.bin").exists());
    assert_eq!(std::fs::read_dir(&existing).unwrap().count(), 1);
}

#[test]
fn the_same_torrent_cannot_be_added_twice() {
    let bench = Bench::new(single());
    let details = bench.details();
    let job = bench.add(&details, vec![0]);
    let second = bench.store.add_torrent(
        &details,
        vec![0],
        Some(&bench.folder),
        MAIN,
        uuid::Uuid::new_v4().to_string(),
    );
    assert!(
        second
            .unwrap_err()
            .to_string()
            .contains("Already in your list")
    );
    bench.wait_complete(&job.id);
}

#[test]
fn a_magnet_link_added_for_later_waits_for_a_choice_then_downloads_only_that() {
    let bench = Bench::new(several());
    let job = bench
        .store
        .add_magnet_for_later(
            &magnet(&bench.seeder.sample),
            Some(&bench.folder),
            MAIN,
            uuid::Uuid::new_v4().to_string(),
            false,
        )
        .unwrap();
    assert_eq!(job.name, "sample");
    assert!(
        !bench.store.torrent_dht_consent(&job).unwrap(),
        "no yes was given"
    );

    let waiting = bench.wait(
        "the file list",
        |job| job.torrent.as_ref().unwrap().stage == Stage::Choosing,
        &job.id,
    );
    let waiting = bench.wait("the pause", |job| job.status == Status::Paused, &waiting.id);
    assert_eq!(waiting.name, "pack");
    assert!(download_engine::torrent::waiting_for_choice(&waiting));
    bench.wait_for_helper_to_stop();
    assert_eq!(
        bench.seeder.sent.load(Ordering::Relaxed),
        0,
        "no file data yet"
    );

    // Resuming without choosing must not download everything.
    bench
        .scheduler
        .send(Command::Resume(job.id.clone()))
        .unwrap();
    std::thread::sleep(Duration::from_secs(1));
    assert_eq!(bench.seeder.sent.load(Ordering::Relaxed), 0);
    assert!(!bench.store.torrents.is_running());
    bench.wait(
        "the second pause",
        |job| job.status == Status::Paused,
        &job.id,
    );

    bench
        .scheduler
        .send(Command::ChooseTorrentFiles {
            id: job.id.clone(),
            chosen: vec![2],
        })
        .unwrap();
    let finished = bench.wait_complete(&job.id);
    let folder = finished.saved_path.unwrap();
    assert_eq!(
        std::fs::read(folder.join("c.bin")).unwrap(),
        bench.seeder.sample.data[250_000..]
    );
    assert!(!folder.join("a.bin").exists());
}

/// The list of chosen files can grow at any moment, also while the engine finishes the old
/// one or the app saves it. Whatever the list says at the end must really be there.
#[test]
fn a_file_chosen_while_a_torrent_finishes_is_never_saved_without_its_data() {
    let first_file = 100_000;
    for delay in [0, 150, 300, 450, 600] {
        let bench = Bench::new(several());
        let job = bench.add(&bench.details(), vec![0]);
        let deadline = Instant::now() + PATIENCE;
        while bench.seeder.sent.load(Ordering::Relaxed) < first_file {
            assert!(Instant::now() < deadline, "the first file never arrived");
            std::thread::sleep(Duration::from_millis(1));
        }
        std::thread::sleep(Duration::from_millis(delay));
        bench
            .scheduler
            .send(Command::KeepTorrentFiles {
                id: job.id.clone(),
                chosen: vec![0, 2],
            })
            .unwrap();
        // Another command settles only after the choice was taken or refused.
        bench.set_speed_limit(Some(100 * 1024 * 1024));
        let folder = bench.wait_complete(&job.id).saved_path.unwrap();
        let files = bench.store.torrent_files(&job.id).unwrap();
        let data = &bench.seeder.sample.data;
        for index in &files.chosen {
            let file = &files.list[*index];
            let start: usize = files.list[..*index].iter().map(|f| f.len as usize).sum();
            assert_eq!(
                std::fs::read(folder.join(&file.saved_as)).unwrap(),
                data[start..start + file.len as usize],
                "{} after {delay} ms",
                file.path
            );
        }
        assert_eq!(folder.join("c.bin").exists(), files.chosen.contains(&2));
    }
}

#[test]
fn the_file_list_of_a_magnet_link_comes_from_peers_and_can_be_cancelled() {
    let bench = Bench::new(several());
    let details = bench.fetch(&magnet(&bench.seeder.sample)).unwrap();
    assert_eq!(details.name, "pack");
    assert_eq!(details.files.len(), 3);
    assert_eq!(details.files[1].path, "sub/b.bin");
    bench.wait_for_helper_to_stop();

    // The details are remembered, so the second time needs no peer at all.
    bench.store.torrents.set_test_peers(Vec::new());
    assert!(bench.fetch(&magnet(&bench.seeder.sample)).is_some());
    bench.wait_for_helper_to_stop();

    let unknown = sample("other", &[("other", 40_000)], 9);
    let error = bench
        .store
        .fetch_torrent_details(
            &magnet(&unknown),
            &tokio_util::sync::CancellationToken::new(),
            false,
        )
        .unwrap_err();
    assert!(error.to_string().contains(".torrent file"));
    // The helper's reason reaches the window, which explains it in the person's language.
    assert_eq!(
        download_engine::torrent::MagnetStop::of(&error),
        Some(download_engine::torrent::MagnetStop::DhtOff)
    );
    // A yes doesn't help while the DHT is off, and nothing searches.
    let error = bench
        .store
        .fetch_torrent_details(
            &magnet(&unknown),
            &tokio_util::sync::CancellationToken::new(),
            true,
        )
        .unwrap_err();
    assert_eq!(
        download_engine::torrent::MagnetStop::of(&error),
        Some(download_engine::torrent::MagnetStop::DhtOff)
    );
    bench.wait_for_helper_to_stop();
    let cancel = tokio_util::sync::CancellationToken::new();
    cancel.cancel();
    assert!(
        bench
            .store
            .fetch_torrent_details(&magnet(&unknown), &cancel, false)
            .unwrap()
            .is_none()
    );
    bench.wait_for_helper_to_stop();
}

#[test]
fn turning_torrents_off_stops_a_running_torrent_and_its_helper() {
    let bench = Bench::new(sample("big.bin", &[("big.bin", 4_000_000)], 3));
    let details = bench.details();
    bench.set_speed_limit(Some(64 * 1024));
    let job = bench.add(&details, vec![0]);
    bench.wait(
        "some progress",
        |job| job.status == Status::Downloading && job.downloaded > 0,
        &job.id,
    );

    bench.set_enabled(false);
    bench.wait("the pause", |job| job.status == Status::Paused, &job.id);
    bench.wait_for_helper_to_stop();
    let sent = bench.seeder.sent.load(Ordering::Relaxed);
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(bench.seeder.sent.load(Ordering::Relaxed), sent);
    assert!(!bench.folder.join("big.bin").exists(), "not finished yet");
    assert_eq!(bench.leftovers().len(), 1, "progress stays for later");

    // Turning them on again picks up where it stopped.
    bench.set_enabled(true);
    bench.set_speed_limit(None);
    bench
        .scheduler
        .send(Command::Resume(job.id.clone()))
        .unwrap();
    let finished = bench.wait_complete(&job.id);
    assert_eq!(
        std::fs::read(finished.saved_path.unwrap()).unwrap(),
        bench.seeder.sample.data
    );
    assert!(
        bench.seeder.sent.load(Ordering::Relaxed) < 2 * 4_000_000,
        "resuming must not start over"
    );
}

#[test]
fn a_speed_limit_holds_a_torrent_like_any_other_download() {
    const SIZE: usize = 1_500_000;
    const RATE: u64 = 512 * 1024;
    let bench = Bench::new(sample("limited.bin", &[("limited.bin", SIZE)], 4));
    let details = bench.details();
    bench.set_speed_limit(Some(RATE));
    let started = Instant::now();
    let job = bench.add(&details, vec![0]);
    bench.wait_complete(&job.id);
    let seconds = started.elapsed().as_secs_f64();
    // The first window arrives before it is paid for, so this runs slightly over the limit.
    let unlimited = (SIZE as f64 - 128.0 * 1024.0) / RATE as f64;
    assert!(seconds > unlimited * 0.9, "{seconds}");
}

#[test]
fn a_proxy_stops_torrents_from_starting() {
    let bench = Bench::new(single());
    let details = bench.details();
    bench.wait_for_helper_to_stop();
    let proxy = bench.store.proxy_settings().unwrap();
    bench
        .store
        .save_proxy_settings(
            &proxy,
            download_engine::proxy::Settings {
                mode: download_engine::proxy::Mode::Custom,
                endpoint: "http://127.0.0.1:9".into(),
                ..Default::default()
            },
            download_engine::proxy::LoginChange::Remove,
        )
        .unwrap();
    assert!(bench.store.proxy_blocks_torrents().unwrap());
    let job = bench.add(&details, vec![0]);
    let deadline = Instant::now() + PATIENCE;
    loop {
        let saved = bench.store.get(&job.id).unwrap().unwrap();
        if saved.status == Status::Failed {
            let error = saved.error.unwrap();
            assert!(error.contains("proxy"), "{error}");
            break;
        }
        assert!(Instant::now() < deadline);
        std::thread::sleep(POLL);
    }
    assert!(!bench.store.torrents.is_running());
    assert_eq!(bench.seeder.connections.load(Ordering::Relaxed), 0);
}

#[test]
fn removing_a_paused_torrent_clears_its_temporary_folder() {
    let bench = Bench::new(sample("big.bin", &[("big.bin", 4_000_000)], 5));
    let details = bench.details();
    bench.set_speed_limit(Some(64 * 1024));
    let job = bench.add(&details, vec![0]);
    bench.wait(
        "some progress",
        |job| job.status == Status::Downloading && job.downloaded > 0,
        &job.id,
    );
    bench
        .scheduler
        .send(Command::Pause(job.id.clone()))
        .unwrap();
    bench.wait("the pause", |job| job.status == Status::Paused, &job.id);
    bench.wait_for_helper_to_stop();
    assert_eq!(bench.leftovers().len(), 1);

    bench
        .scheduler
        .send(Command::Remove(job.id.clone()))
        .unwrap();
    let deadline = Instant::now() + PATIENCE;
    while bench.store.get(&job.id).unwrap().is_some() {
        assert!(Instant::now() < deadline);
        std::thread::sleep(POLL);
    }
    assert_eq!(bench.leftovers(), Vec::<String>::new());
    assert_eq!(bench.state_files(), Vec::<String>::new());
}

#[test]
fn deleting_a_finished_torrent_leaves_what_the_user_added_to_its_folder() {
    let bench = Bench::new(several());
    let details = bench.details();
    let job = bench.add(&details, vec![0, 1, 2]);
    let finished = bench.wait_complete(&job.id);
    let folder = finished.saved_path.clone().unwrap();
    std::fs::write(folder.join("notes.txt"), b"mine").unwrap();
    std::fs::write(folder.join("c.bin"), b"replaced by the user").unwrap();
    let replaced = folder.join("a.bin");
    let metadata = replaced.metadata().unwrap();
    std::fs::rename(&replaced, folder.join("original-a")).unwrap();
    let replacement = vec![42; metadata.len() as usize];
    std::fs::write(&replaced, &replacement).unwrap();
    std::fs::OpenOptions::new()
        .write(true)
        .open(&replaced)
        .unwrap()
        .set_modified(metadata.modified().unwrap())
        .unwrap();

    bench
        .scheduler
        .send(Command::DeleteFile {
            id: job.id.clone(),
            path: folder.clone(),
        })
        .unwrap();
    let deadline = Instant::now() + PATIENCE;
    while bench.store.get(&job.id).unwrap().is_some() {
        assert!(Instant::now() < deadline);
        std::thread::sleep(POLL);
    }
    assert!(folder.join("notes.txt").exists());
    assert!(
        folder.join("c.bin").exists(),
        "it isn't the downloaded file now"
    );
    assert_eq!(std::fs::read(replaced).unwrap(), replacement);
    assert!(!folder.join("sub").exists());
}

#[test]
fn a_finished_torrent_in_a_synchronized_queue_does_not_break_the_list() {
    let bench = Bench::new(single());
    let details = bench.details();
    let queue = bench.store.create_sync_queue("Mirrors").unwrap();
    let job = bench
        .store
        .add_torrent(
            &details,
            vec![0],
            Some(&bench.folder),
            &queue.id,
            uuid::Uuid::new_v4().to_string(),
        )
        .unwrap();
    bench
        .scheduler
        .send(Command::StartQueue(queue.id.clone()))
        .unwrap();
    bench.wait_complete(&job.id);
    bench
        .scheduler
        .send(Command::PauseQueue(queue.id.clone()))
        .unwrap();
    bench.scheduler.send(Command::StartQueue(queue.id)).unwrap();
    std::thread::sleep(Duration::from_secs(1));
    assert_eq!(bench.store.list().unwrap().len(), 1);
    let saved = bench.store.get(&job.id).unwrap().unwrap();
    assert_eq!(saved.status, Status::Complete);
    assert!(saved.synchronization.is_none());
}

#[test]
fn a_magnet_link_cannot_choose_its_own_files() {
    let bench = Bench::new(several());
    let link = format!("{}&so=0", magnet(&bench.seeder.sample));
    let details = bench.fetch(&link).unwrap();
    assert_eq!(details.files.len(), 3);
    bench.wait_for_helper_to_stop();
    assert_eq!(bench.seeder.sent.load(Ordering::Relaxed), 0, "no file data");

    let job = bench
        .store
        .add_magnet_for_later(
            &link,
            Some(&bench.folder),
            MAIN,
            uuid::Uuid::new_v4().to_string(),
            false,
        )
        .unwrap();
    bench.wait(
        "the file list",
        |job| job.torrent.as_ref().unwrap().stage == Stage::Choosing,
        &job.id,
    );
    assert_eq!(bench.seeder.sent.load(Ordering::Relaxed), 0, "no file data");
}

#[test]
fn a_proxy_turned_on_stops_a_running_torrent() {
    let bench = Bench::new(sample("big.bin", &[("big.bin", 4_000_000)], 9));
    let details = bench.details();
    // Slow enough to outlast a busy scheduler, which can take seconds to get to the command.
    bench.set_speed_limit(Some(64 * 1024));
    let job = bench.add(&details, vec![0]);
    bench.wait(
        "some progress",
        |job| job.status == Status::Downloading && job.downloaded > 0,
        &job.id,
    );
    let proxy = bench.store.proxy_settings().unwrap();
    bench
        .store
        .save_proxy_settings(
            &proxy,
            download_engine::proxy::Settings {
                mode: download_engine::proxy::Mode::Custom,
                endpoint: "http://127.0.0.1:9".into(),
                ..Default::default()
            },
            download_engine::proxy::LoginChange::Remove,
        )
        .unwrap();
    bench.scheduler.send(Command::TorrentSettings).unwrap();
    bench.wait("the pause", |job| job.status == Status::Paused, &job.id);
    bench.wait_for_helper_to_stop();
}

#[test]
fn a_lone_file_keeps_its_own_name_inside_a_differently_named_torrent() {
    let bench = Bench::new(sample("Ubuntu 22", &[("ubuntu.iso", 100_000)], 10));
    let details = bench.details();
    assert_eq!(details.name, "Ubuntu 22");
    let job = bench.add(&details, vec![0]);
    let finished = bench.wait_complete(&job.id);
    assert_eq!(
        finished.saved_path.as_deref(),
        Some(bench.folder.join("ubuntu.iso").as_path())
    );
}

#[test]
fn a_helper_that_dies_is_replaced_and_the_download_carries_on() {
    let bench = Bench::new(sample("big.bin", &[("big.bin", 4_000_000)], 6));
    let details = bench.details();
    bench.set_speed_limit(Some(512 * 1024));
    let job = bench.add(&details, vec![0]);
    bench.wait(
        "some progress",
        |job| job.status == Status::Downloading && job.downloaded > 0,
        &job.id,
    );
    bench.store.torrents.kill_for_tests();
    bench.wait(
        "the automatic retry",
        |job| job.retry.attempts > 0 || job.status == Status::Complete,
        &job.id,
    );
    bench.set_speed_limit(None);
    let finished = bench.wait_complete(&job.id);
    assert_eq!(
        std::fs::read(finished.saved_path.unwrap()).unwrap(),
        bench.seeder.sample.data
    );
}

#[test]
fn a_data_quota_holds_a_torrent_and_counts_its_traffic() {
    let bench = Bench::new(sample("big.bin", &[("big.bin", 3_000_000)], 7));
    let details = bench.details();
    bench.set_hourly_quota(Some(quota::MIN_LIMIT));
    // Slow enough for the worker's next look at the traffic to come before the end.
    bench.set_speed_limit(Some(512 * 1024));
    let job = bench.add(&details, vec![0]);
    let held = bench.wait("the quota", |job| job.quota_waiting, &job.id);
    assert_eq!(
        held.status,
        Status::Queued,
        "it continues when the quota allows"
    );
    assert!(bench.store.quota_status().unwrap().blocked());
    assert!(!bench.folder.join("big.bin").exists());
    bench.wait_for_helper_to_stop();
    assert_eq!(bench.leftovers().len(), 1, "progress is kept");
}

#[test]
fn a_magnet_link_is_not_a_download_url_for_anything_else() {
    let bench = Bench::new(single());
    let link = magnet(&bench.seeder.sample);
    assert!(Job::new(&link, None, bench.folder.clone(), "request".into()).is_err());
    assert!(
        bench
            .store
            .new_download(&link, None, None, "request".into())
            .is_err()
    );
    assert_eq!(bench.seeder.connections.load(Ordering::Relaxed), 0);
    drop(bench.runtime);
    let _ = bench.address;
}

/// A direct HTTP file beside the torrent seeder, so Stop all crosses both worker types.
fn http_file(bench: &Bench, data: Arc<Vec<u8>>) -> String {
    http_file_with_gate(bench, data, Arc::default())
}

fn http_file_with_gate(bench: &Bench, data: Arc<Vec<u8>>, gate: Arc<PayloadGate>) -> String {
    let listener = bench
        .runtime
        .block_on(TcpListener::bind("127.0.0.1:0"))
        .unwrap();
    let address = listener.local_addr().unwrap();
    bench.runtime.spawn(async move {
        while let Ok((mut peer, _)) = listener.accept().await {
            let data = data.clone();
            let gate = gate.clone();
            tokio::spawn(async move {
                let mut request = Vec::new();
                while request.len() < 8192 && !request.ends_with(b"\r\n\r\n") {
                    let mut byte = [0];
                    if peer.read_exact(&mut byte).await.is_err() { return; }
                    request.push(byte[0]);
                }
                let header = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nContent-Type: application/octet-stream\r\nETag: \"fixed\"\r\nConnection: close\r\n\r\n", data.len());
                if peer.write_all(header.as_bytes()).await.is_err() || request.starts_with(b"HEAD ") { return; }
                for (index, chunk) in data.chunks(16384).enumerate() {
                    gate.wait((index * 16384) as u64).await;
                    if peer.write_all(chunk).await.is_err() { return; }
                    tokio::time::sleep(Duration::from_millis(2)).await;
                }
            });
        }
    });
    format!("http://{address}/direct.bin")
}

#[test]
fn stop_all_holds_torrents_and_http_until_each_is_resumed() {
    let bench = Bench::new(sample("torrent.bin", &[("torrent.bin", 4_000_000)], 12));
    bench.set_speed_limit(Some(128 * 1024));
    let details = bench.details();
    let torrent = bench.add(&details, vec![0]);
    let direct_data = Arc::new(bytes_of(2_000_000, 13));
    let direct = bench
        .store
        .new_download(
            &http_file(&bench, direct_data.clone()),
            Some("direct.bin"),
            Some(&bench.folder),
            "mixed-http".into(),
        )
        .unwrap();
    bench.store.enqueue(&direct).unwrap();
    for id in [&torrent.id, &direct.id] {
        bench.wait(
            "both transports to start",
            |j| j.status == Status::Downloading && j.downloaded > 0,
            id,
        );
    }
    bench.scheduler.send(Command::PauseAll).unwrap();
    for id in [&torrent.id, &direct.id] {
        bench.wait("Stop all to settle", |j| j.status == Status::Paused, id);
    }
    bench.wait_for_helper_to_stop();
    let progress = bench.store.get(&torrent.id).unwrap().unwrap().downloaded;
    assert!(progress > 0 && progress < 4_000_000);
    std::thread::sleep(Duration::from_millis(500));
    for id in [&torrent.id, &direct.id] {
        assert_eq!(bench.store.get(id).unwrap().unwrap().status, Status::Paused);
    }
    assert_eq!(
        bench.store.get(&torrent.id).unwrap().unwrap().downloaded,
        progress
    );
    bench.set_speed_limit(None);
    for id in [&torrent.id, &direct.id] {
        bench.scheduler.send(Command::Resume(id.clone())).unwrap();
    }
    let torrent = bench.wait_complete(&torrent.id);
    let direct = bench.wait_complete(&direct.id);
    assert_eq!(
        std::fs::read(torrent.saved_path.unwrap()).unwrap(),
        bench.seeder.sample.data
    );
    assert_eq!(
        std::fs::read(direct.saved_path.unwrap()).unwrap(),
        *direct_data
    );
    assert_eq!(
        bench.store.list().unwrap().len(),
        2,
        "no duplicate downloads"
    );
    let errors: Vec<_> = bench.scheduler.errors.try_iter().collect();
    assert!(errors.is_empty(), "scheduler errors: {errors:?}");
}

#[test]
fn pause_survives_reopening_the_profile_and_resumes_verified_pieces() {
    resume_partial_torrent(false);
}

#[test]
fn resume_repairs_a_changed_verified_piece_even_when_the_timestamp_is_preserved() {
    resume_partial_torrent(true);
}

fn resume_partial_torrent(change_piece: bool) {
    let bench = Bench::new(sample("resume.bin", &[("resume.bin", 4_000_000)], 14));
    bench.seeder.gate.hold_after(1024 * 1024);
    bench.set_speed_limit(Some(512 * 1024));
    let job = bench.add(&bench.details(), vec![0]);
    bench.wait("verified progress", |j| j.downloaded >= 512 * 1024, &job.id);
    bench
        .scheduler
        .send(Command::Pause(job.id.clone()))
        .unwrap();
    let paused = bench.wait("pause", |j| j.status == Status::Paused, &job.id);
    bench.wait_for_helper_to_stop();
    if change_piece {
        use std::io::{Seek, SeekFrom, Write};
        let state = bench
            .state_files()
            .into_iter()
            .find(|name| name.ends_with(".resume.json"))
            .unwrap();
        let state: serde_json::Value = serde_json::from_slice(
            &std::fs::read(bench.store.paths.data.join("torrents").join(state)).unwrap(),
        )
        .unwrap();
        let map = state["have"].as_str().unwrap();
        let (pairs, remainder) = map.as_bytes().as_chunks::<2>();
        assert!(
            remainder.is_empty(),
            "incomplete hex byte in the resume map"
        );
        let piece = pairs
            .iter()
            .enumerate()
            .find_map(|(index, pair)| {
                let bits = u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap();
                (bits != 0).then(|| index * 8 + bits.leading_zeros() as usize)
            })
            .unwrap();
        let offset = piece * PIECE;
        let path = bench.folder.join(&bench.leftovers()[0]).join("resume.bin");
        let mut file = std::fs::OpenOptions::new().write(true).open(path).unwrap();
        let modified = file.metadata().unwrap().modified().unwrap();
        file.seek(SeekFrom::Start(offset as u64)).unwrap();
        file.write_all(&[bench.seeder.sample.data[offset] ^ 1])
            .unwrap();
        file.sync_all().unwrap();
        file.set_modified(modified).unwrap();
    }
    let bench = bench.reopen();
    let restored = bench.store.get(&job.id).unwrap().unwrap();
    assert_eq!(restored.status, Status::Paused);
    assert_eq!(restored.downloaded, paused.downloaded);
    bench.set_speed_limit(None);
    bench.seeder.gate.release();
    let sent_before = bench.seeder.sent.load(Ordering::Relaxed);
    bench
        .scheduler
        .send(Command::Resume(job.id.clone()))
        .unwrap();
    let finished = bench.wait_complete(&job.id);
    assert_eq!(
        std::fs::read(finished.saved_path.unwrap()).unwrap(),
        bench.seeder.sample.data
    );
    let sent_after = bench.seeder.sent.load(Ordering::Relaxed) - sent_before;
    assert!(
        sent_after < 4_000_000,
        "resume fetched the entire file again: {sent_after}"
    );
    assert_eq!(bench.store.list().unwrap().len(), 1);
    assert!(bench.leftovers().is_empty());
}

fn wait_outcome(bench: &Bench, id: &str, ticket: u64) -> download_engine::torrent::RequestOutcome {
    let deadline = Instant::now() + PATIENCE;
    loop {
        if let Some(outcome) = bench.store.torrents.outcome(id, ticket) {
            return outcome;
        }
        assert!(Instant::now() < deadline, "no outcome for request {ticket}");
        std::thread::sleep(POLL);
    }
}

fn ask(
    bench: &Bench,
    id: &str,
    request: download_engine::torrent::Request,
) -> download_engine::torrent::RequestOutcome {
    let ticket = bench.store.torrents.new_ticket();
    bench
        .scheduler
        .send(Command::TorrentRequest {
            id: id.into(),
            ticket,
            request,
        })
        .unwrap();
    wait_outcome(bench, id, ticket)
}

#[test]
fn a_watched_torrent_shows_its_peer_and_pieces_refuses_a_local_tracker_and_checks_again() {
    use download_engine::torrent::Request;
    let bench = Bench::new(sample("watched.bin", &[("watched.bin", 4_000_000)], 15));
    bench.seeder.gate.hold_after(1024 * 1024);
    let job = bench.add(&bench.details(), vec![0]);
    bench.wait("verified progress", |j| j.downloaded >= 256 * 1024, &job.id);

    // Watch the way an open status window does, until the worker has fetched details.
    let deadline = Instant::now() + PATIENCE;
    let seen = loop {
        bench.store.torrents.watch(&job.id);
        if let Some(seen) = bench
            .store
            .activity
            .torrent_details(&job.id)
            .filter(|seen| !seen.peers.is_empty())
        {
            break seen;
        }
        assert!(Instant::now() < deadline, "no details arrived");
        std::thread::sleep(POLL);
    };
    let pieces = seen.pieces.as_ref().expect("pieces");
    let total = 4_000_000usize.div_ceil(PIECE) as u32;
    assert_eq!((pieces.total, pieces.wanted), (total, total));
    assert!(pieces.have > 0 && pieces.have < total, "{pieces:?}");
    assert_eq!(
        pieces.map.len() as u32,
        total,
        "one cell a piece for a small torrent"
    );
    let peer = &seen.peers[0];
    assert_eq!(
        peer.address.as_deref(),
        Some(bench.address.to_string().as_str())
    );
    assert_eq!(peer.client, None, "the seeder gives no name");
    assert_eq!(peer.has_pieces, total);
    assert!(!peer.incoming);
    assert_eq!(seen.private, Some(false));
    assert!(seen.trackers.is_empty(), "the sample has no trackers");

    // The helper refuses a tracker on this computer, and nothing is saved for later.
    let refused = ask(
        &bench,
        &job.id,
        Request::AddTracker("http://127.0.0.1:9/announce".into()),
    );
    assert!(
        refused
            .as_ref()
            .unwrap_err()
            .contains("this computer or its network"),
        "{refused:?}"
    );
    assert!(
        bench
            .store
            .torrent_added_trackers(&job.id)
            .unwrap()
            .is_empty()
    );

    // Checking again reads the staged file, and the download then carries on to the end.
    assert_eq!(ask(&bench, &job.id, Request::Recheck), Ok(None));
    bench.seeder.gate.release();
    let finished = bench.wait_complete(&job.id);
    assert_eq!(
        std::fs::read(finished.saved_path.unwrap()).unwrap(),
        bench.seeder.sample.data
    );
    let errors: Vec<_> = bench.scheduler.errors.try_iter().collect();
    assert!(errors.is_empty(), "scheduler errors: {errors:?}");
}
