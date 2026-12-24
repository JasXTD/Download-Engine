#[path = "../src/desktop/fixture_database.rs"]
mod fixture_database;
use download_engine::{
    browser_batch::Destination,
    browser_video::{Item, Kind, Review},
    native,
    paths::AppPaths,
    store::Store,
};
use serde_json::json;

fn fixture() -> (tempfile::TempDir, Store) {
    let temp = tempfile::tempdir().unwrap();
    let store = Store::open(AppPaths {
        data: temp.path().join("data"),
        downloads: temp.path().join("downloads"),
    })
    .unwrap();
    store.set_queue_running("main", false).unwrap();
    (temp, store)
}
fn id() -> String {
    format!("video:{}", uuid::Uuid::new_v4())
}

#[test]
fn native_ping_advertises_video_alternative_support_without_queuing() {
    let (_temp, store) = fixture();
    let reply = native::handle_request(&store, native::Request::Ping);
    assert!(reply.ok);
    assert!(
        reply
            .capabilities
            .iter()
            .any(|v| v == "browser_source_page_v1")
    );
    assert!(
        reply
            .capabilities
            .iter()
            .any(|v| v == "released_video_reviews_v1")
    );
    assert!(
        reply
            .capabilities
            .iter()
            .any(|v| v == "released_stream_reviews_v1")
    );
    assert!(
        reply
            .capabilities
            .iter()
            .any(|v| v == "tiktok_feed_offer_v1")
    );
    assert!(
        reply
            .capabilities
            .iter()
            .any(|value| value == "tab_download_v1")
    );
    assert!(
        reply
            .capabilities
            .iter()
            .any(|value| value == "tiktok_playing_file_v1")
    );
    assert!(
        reply
            .capabilities
            .iter()
            .any(|v| v == "tiktok_post_fallback_v1")
    );
    assert!(
        reply
            .capabilities
            .iter()
            .any(|value| value == "browser_video_user_agent_v1")
    );
    assert!(
        reply
            .capabilities
            .iter()
            .any(|value| value == "browser_video_alternatives_v1")
    );
    assert!(store.list().unwrap().is_empty());
    assert!(store.next_browser_video_review().unwrap().is_none());
}

#[test]
fn native_browser_identity_is_optional_bounded_and_survives_review_reload() {
    let (_temp, store) = fixture();
    let mut value = review();
    let legacy = serde_json::to_value(&value).unwrap();
    assert!(legacy.get("user_agent").is_none());
    let legacy: Review = serde_json::from_value(legacy).unwrap();
    assert!(send(&store, &id(), &legacy).ok);
    store
        .dismiss_browser_video_review(&store.next_browser_video_review().unwrap().unwrap().id)
        .unwrap();
    value.user_agent = Some("Mozilla/5.0 (Test browser)".into());
    let request = id();
    let reply = send(&store, &request, &value);
    assert!(reply.ok, "{}", reply.message);
    let reopened = Store::open(store.paths.clone()).unwrap();
    let pending = reopened.next_browser_video_review().unwrap().unwrap();
    assert_eq!(pending.review.user_agent, value.user_agent);
    for invalid in [
        "".to_owned(),
        " ".into(),
        "bad\r\nCookie: secret".into(),
        "hidden\u{200b}value".into(),
        "x".repeat(513),
    ] {
        value.user_agent = Some(invalid);
        assert!(!send(&store, &id(), &value).ok);
    }
    let mut raw = serde_json::to_value(&legacy).unwrap();
    raw["headers"] = json!({"Cookie":"secret"});
    assert!(serde_json::from_value::<Review>(raw).is_err());
}

fn review() -> Review {
    Review {
        tiktok_post_fallback: None,
        tiktok_playing_post: None,
        offered_file: None,
        user_agent: None,
        browser_relay: None,
        single_connection: false,
        public_only: false,
        page_url: "https://example.test/watch".into(),
        page_title: "A video".into(),
        truncated: false,
        items: vec![
            Item {
                fallback_urls: Vec::new(),
                url: "https://cdn.example.test/video.mp4?token=private".into(),
                filename: "video.mp4".into(),
                label: "Video".into(),
                kind: Kind::File,
                size: Some(42),
            },
            Item {
                fallback_urls: Vec::new(),
                url: "https://cdn.example.test/master.m3u8".into(),
                filename: "Stream".into(),
                label: "Choose quality".into(),
                kind: Kind::Hls,
                size: None,
            },
        ],
    }
}

#[test]
fn generated_link_connection_limit_survives_selection_receipt_and_reload() {
    let (_temp, store) = fixture();
    store.set_queue_running("main", false).unwrap();
    let mut value = review();
    value.single_connection = true;
    value.public_only = true;
    let request = id();
    store
        .request_browser_video_review(&request, &value)
        .unwrap();
    let first = store
        .add_browser_video_selection(&request, &[0], "main", Destination::Automatic)
        .unwrap();
    let again = store
        .add_browser_video_selection(&request, &[0], "main", Destination::Automatic)
        .unwrap();
    assert_eq!(first, again);
    assert_eq!(store.list().unwrap().len(), 1);
    let saved = store.get(&first[0]).unwrap().unwrap();
    assert!(saved.single_connection && saved.public_only);
    assert!(saved.authentication.is_none());
}
fn send(store: &Store, id: &str, review: &Review) -> native::Reply {
    native::handle(
        store,
        &serde_json::to_vec(
            &json!({"action":"review_browser_video","request_id":id,"review":review}),
        )
        .unwrap(),
    )
}

fn playing_review() -> Review {
    let mut valid = review();
    valid.single_connection = true;
    valid.page_url = "https://www.tiktok.com/@previous/video/11?modal_id=22".into();
    valid.tiktok_playing_post = Some("https://www.tiktok.com/@creator/video/22".into());
    valid.browser_relay = Some(download_engine::browser_relay::Session {
        page: valid.page_url.clone(),
        origins: vec!["https://v16.tiktok.com".into()],
        port: 42000,
        token: uuid::Uuid::new_v4(),
        expires: jiff::Timestamp::now().as_second() + 120,
    });
    valid.items.truncate(1);
    valid.items[0].url = "https://v16.tiktok.com/movie".into();
    valid.items[0].filename = "TikTok 22.mp4".into();
    valid
}

#[test]
fn tiktok_player_receipt_binds_one_public_file_and_expires_with_the_review() {
    let (_temp, store) = fixture();
    let valid = playing_review();
    for field in [
        "public_only",
        "single_connection",
        "post",
        "filename",
        "url",
        "multiple",
        "alternates",
        "legacy",
        "agent",
        "session",
        "truncated",
    ] {
        let mut bad = valid.clone();
        match field {
            "public_only" => bad.public_only = true,
            "single_connection" => bad.single_connection = false,
            "post" => {
                bad.tiktok_playing_post = Some("https://www.tiktok.com/@creator/video/11".into())
            }
            "filename" => bad.items[0].filename = "TikTok 11.mp4".into(),
            "url" => bad.items[0].url = "https://tiktok.com.example/movie".into(),
            "multiple" => bad.items.push(review().items.remove(0)),
            "alternates" => bad.items[0]
                .fallback_urls
                .push("https://v16.tiktok.com/other".into()),
            "legacy" => bad.tiktok_post_fallback = bad.tiktok_playing_post.clone(),
            "agent" => bad.user_agent = Some("Other".into()),
            "session" => bad.browser_relay = None,
            "truncated" => bad.truncated = true,
            _ => unreachable!(),
        }
        assert!(!send(&store, &id(), &bad).ok, "{field}");
    }
    let key = id();
    assert!(send(&store, &key, &valid).ok);
    let reopened = Store::open(store.paths.clone()).unwrap();
    let pending = reopened.next_browser_video_review().unwrap().unwrap();
    assert_eq!(
        pending.review.tiktok_playing_post,
        valid.tiktok_playing_post
    );
    assert!(reopened.list().unwrap().is_empty());
    let mut other = valid.clone();
    other.tiktok_playing_post = None;
    assert!(!send(&reopened, &key, &other).ok);
    let jobs = reopened
        .add_browser_video_selection(&key, &[0], "main", Destination::Automatic)
        .unwrap();
    let job = reopened.get(&jobs[0]).unwrap().unwrap();
    assert_eq!(job.url, valid.items[0].url);
    assert!(
        job.single_connection
            && !job.public_only
            && job.tiktok_player.is_some()
            && job.authentication.is_none()
    );
    assert_eq!(job.expected_file.unwrap().size, 42);
    let db = fixture_database::open(store.paths.data.join("queue.sqlite3")).unwrap();
    assert_eq!(
        db.query_row(
            "SELECT min_writer_version FROM profile_format WHERE id=1",
            [],
            |row| row.get::<_, i64>(0)
        )
        .unwrap(),
        20
    );
    assert!(db.query_row("SELECT data IS NULL AND tiktok_playing_post IS NULL FROM browser_video_reviews WHERE request_id=?1", [&key], |row| row.get::<_, bool>(0)).unwrap());
}

fn offered_review() -> Review {
    let mut value = review();
    value.offered_file = Some(download_engine::browser_video::OfferedFile {
        url: "https://example.test/author-export.mp4".into(),
        filename: "Author export.mp4".into(),
        post: None,
        confirm_in_tab: false,
        session: download_engine::browser_relay::Session {
            page: value.page_url.clone(),
            origins: vec!["https://example.test".into()],
            port: 42000,
            token: uuid::Uuid::new_v4(),
            expires: jiff::Timestamp::now().as_second() + 120,
        },
    });
    value
}

fn browser_jobs(store: &Store, queue: &str) -> Vec<download_engine::model::Job> {
    let (playing, offered) = (id(), id());
    assert!(send(store, &playing, &playing_review()).ok);
    assert!(send(store, &offered, &offered_review()).ok);
    let mut ids = store
        .add_browser_video_selection(&playing, &[0], queue, Destination::Automatic)
        .unwrap();
    ids.extend(
        store
            .approve_tab_download(&offered, queue, Destination::Automatic)
            .unwrap(),
    );
    assert_eq!(ids.len(), 2);
    ids.iter()
        .map(|id| store.get(id).unwrap().unwrap())
        .collect()
}

#[test]
fn browser_files_reject_link_and_login_edits_without_losing_the_queue_or_partials() {
    use download_engine::{
        auth, link_recovery,
        model::Status,
        scheduler::{Command, Scheduler},
    };
    use std::time::Duration;
    let (_temp, store) = fixture();
    let mut jobs = browser_jobs(&store, "main");
    for (job, status) in jobs.iter_mut().zip([Status::Paused, Status::Failed]) {
        job.status = status;
        job.downloaded = 4;
        store.save(job).unwrap();
        let parts = store.paths.parts(&job.id).unwrap();
        std::fs::create_dir_all(&parts).unwrap();
        std::fs::write(parts.join("whole.part"), b"test").unwrap();
    }
    let scheduler = Scheduler::start(store.clone()).unwrap();
    let before = serde_json::to_value(store.list().unwrap()).unwrap();
    let timeout = Duration::from_secs(15);
    for job in &jobs {
        let request = uuid::Uuid::new_v4();
        scheduler
            .send(Command::Authentication(auth::Update {
                request,
                job: job.id.clone(),
                expected_url: job.url.clone(),
                credentials: None,
                restart_confirmed: true,
                resume: false,
            }))
            .unwrap();
        let reply = scheduler.auth_events.recv_timeout(timeout).unwrap();
        assert_eq!(reply.request, request);
        assert!(reply.result.unwrap_err().contains("browser tab"));
        let request = uuid::Uuid::new_v4();
        scheduler
            .send(Command::Link(link_recovery::Command::Check {
                request,
                job: job.id.clone(),
                url: "http://127.0.0.1:1/replacement.mp4".into(),
            }))
            .unwrap();
        let reply = scheduler.link_events.recv_timeout(timeout).unwrap();
        assert!(
            matches!(reply, link_recovery::Event::Failed { request: id, ref message }
            if id == request && message.contains("browser tab")),
            "{reply:?}"
        );
        assert!(
            store
                .begin_browser_recovery(&job.id, job.source_page.as_deref().unwrap())
                .is_err()
        );
        assert_eq!(
            std::fs::read(store.paths.parts(&job.id).unwrap().join("whole.part")).unwrap(),
            b"test"
        );
    }
    drop(scheduler);
    let paths = store.paths.clone();
    drop(store);
    assert_eq!(
        serde_json::to_value(Store::open(paths).unwrap().list().unwrap()).unwrap(),
        before
    );
}

#[test]
fn synchronization_skips_browser_files_but_still_checks_normal_downloads() {
    use download_engine::model::Status;
    let (_temp, store) = fixture();
    let queue = store.create_sync_queue("Check for changes").unwrap();
    let mut jobs = browser_jobs(&store, &queue.id);
    let ordinary = store
        .new_download("https://example.test/file.bin", None, None, id())
        .unwrap();
    store
        .enqueue_batch(std::slice::from_ref(&ordinary), &queue.id)
        .unwrap();
    jobs.push(ordinary);
    for job in &mut jobs {
        job.status = Status::Complete;
        job.downloaded = 42;
        job.total = Some(42);
        job.saved_path = Some(job.directory.join(&job.name));
        store.save(job).unwrap();
    }
    store.set_queue_running(&queue.id, true).unwrap();
    let paths = store.paths.clone();
    drop(store);
    let reopened = Store::open(paths).unwrap();
    assert_eq!(reopened.list().unwrap().len(), 3);
    for job in &jobs[..2] {
        let saved = reopened.get(&job.id).unwrap().unwrap();
        assert_eq!(
            serde_json::to_value(saved).unwrap(),
            serde_json::to_value(job).unwrap()
        );
    }
    let regular = reopened.get(&jobs[2].id).unwrap().unwrap();
    assert_eq!(regular.status, Status::Queued);
    assert!(regular.synchronization.is_some());
}

#[test]
fn browser_relay_slots_require_a_handled_review_and_no_unfinished_downloads() {
    use download_engine::model::Status;
    let (_temp, store) = fixture();
    let (key, unknown, dismissed) = (id(), id(), id());
    let check = || {
        let reply = native::handle_request(
            &store,
            native::Request::ReleasedVideoReviews {
                request_ids: vec![unknown.clone(), dismissed.clone(), key.clone()],
            },
        );
        assert!(reply.ok, "{}", reply.message);
        reply.released_reviews
    };
    assert!(send(&store, &key, &playing_review()).ok);
    assert!(send(&store, &dismissed, &playing_review()).ok);
    assert!(check().is_empty());
    store.dismiss_browser_video_review(&dismissed).unwrap();
    assert_eq!(check(), std::slice::from_ref(&dismissed));
    let jobs = store
        .add_browser_video_selection(&key, &[0], "main", Destination::Automatic)
        .unwrap();
    let mut job = store.get(&jobs[0]).unwrap().unwrap();
    for status in [
        Status::Queued,
        Status::Downloading,
        Status::Paused,
        Status::Failed,
    ] {
        job.status = status;
        store.save(&job).unwrap();
        assert_eq!(check(), std::slice::from_ref(&dismissed));
    }
    job.status = Status::Complete;
    job.downloaded = 42;
    job.total = Some(42);
    job.saved_path = Some(job.directory.join(&job.name));
    store.save(&job).unwrap();
    assert_eq!(check(), [dismissed, key]);
    for request_ids in [vec![], vec![id(); 65], vec!["invalid".into()]] {
        let reply = native::handle_request(
            &store,
            native::Request::ReleasedVideoReviews { request_ids },
        );
        assert!(!reply.ok && reply.released_reviews.is_empty());
    }
}

#[test]
fn only_approving_the_offered_file_can_create_a_tab_session_job() {
    let (_temp, store) = fixture();
    let value = offered_review();
    let file = value.offered_file.as_ref().unwrap();
    let normal = id();
    assert!(send(&store, &normal, &value).ok);
    assert!(store.list().unwrap().is_empty());
    let normal = store
        .add_browser_video_selection(&normal, &[0], "main", Destination::Automatic)
        .unwrap();
    assert!(store.get(&normal[0]).unwrap().unwrap().tab_file.is_none());
    let request = id();
    assert!(send(&store, &request, &value).ok);
    let jobs = store
        .approve_tab_download(&request, "main", Destination::Automatic)
        .unwrap();
    assert_eq!(
        jobs,
        store
            .approve_tab_download(&request, "main", Destination::Automatic)
            .unwrap()
    );
    let job = store.get(&jobs[0]).unwrap().unwrap();
    assert_eq!(job.url, file.url);
    assert!(job.single_connection && job.tab_file.is_some());
    job.validate_persisted().unwrap();
    for field in ["url", "public", "page", "name", "session", "expired"] {
        let mut bad = value.clone();
        let offer = bad.offered_file.as_mut().unwrap();
        match field {
            "url" => offer.url = "https://unrelated.example/export.mp4".into(),
            "public" => bad.public_only = true,
            "page" => offer.session.page = "https://example.test/other".into(),
            "name" => offer.filename = "../video.mp4".into(),
            "session" => offer.session.origins.push("https://extra.example".into()),
            _ => offer.session.expires = jiff::Timestamp::now().as_second() - 1,
        }
        let key = id();
        if field == "expired" {
            assert!(send(&store, &key, &bad).ok);
            assert!(
                store
                    .approve_tab_download(&key, "main", Destination::Automatic)
                    .is_err()
            );
        } else {
            assert!(!send(&store, &key, &bad).ok, "{field}");
        }
    }
}

#[test]
fn a_feed_card_can_offer_only_its_exact_download_from_the_reviewed_tab() {
    let (_temp, store) = fixture();
    let mut value = review();
    let nearby = value.items.remove(0);
    value.items.clear();
    value.page_url = "https://www.tiktok.com/foryou".into();
    value.offered_file = Some(download_engine::browser_video::OfferedFile {
        url: "https://v16.tiktok.com/export22".into(),
        filename: "TikTok 22.mp4".into(),
        post: Some("https://www.tiktok.com/@creator/video/22".into()),
        confirm_in_tab: false,
        session: download_engine::browser_relay::Session {
            page: value.page_url.clone(),
            origins: vec!["https://v16.tiktok.com".into()],
            port: 42000,
            token: uuid::Uuid::new_v4(),
            expires: jiff::Timestamp::now().as_second() + 120,
        },
    });
    for case in [
        "nearby",
        "modal",
        "lookalike",
        "author",
        "name",
        "fallback",
        "public",
    ] {
        let mut bad = value.clone();
        let offer = bad.offered_file.as_mut().unwrap();
        match case {
            "nearby" => bad.items.push(nearby.clone()),
            "modal" | "lookalike" => {
                bad.page_url = if case == "modal" {
                    "https://www.tiktok.com/foryou?modal_id=11"
                } else {
                    "https://www.tiktok.com.example/foryou"
                }
                .into();
                offer.session.page = bad.page_url.clone();
            }
            "author" => offer.post = Some("https://www.tiktok.com/@/video/22".into()),
            "name" => offer.filename = "TikTok 11.mp4".into(),
            "fallback" => bad.tiktok_post_fallback = offer.post.clone(),
            _ => bad.public_only = true,
        }
        assert!(!send(&store, &id(), &bad).ok, "{case}");
    }
    assert!(value.is_single_tiktok_offer());
    let request = id();
    assert!(send(&store, &request, &value).ok);
    assert!(store.list().unwrap().is_empty());
    let job = store
        .approve_tab_download(&request, "main", Destination::Automatic)
        .unwrap();
    let saved = store.get(&job[0]).unwrap().unwrap();
    assert_eq!(saved.url, "https://v16.tiktok.com/export22");
    saved.validate_persisted().unwrap();
}

/// The Chrome harness compares this completed file with the site's own download
/// afterwards, so opening the site's menu cannot grant our transfer permission.
#[tokio::test]
#[ignore = "reads a freshly observed Chrome receipt from stdin and contacts the public CDN"]
async fn live_tiktok_playing_file_matches_chrome() {
    use download_engine::{
        bandwidth::{Limiter, Limits},
        engine,
        model::Status,
    };
    use std::io::Read;
    use tokio_util::sync::CancellationToken;
    #[derive(serde::Deserialize)]
    struct Evidence {
        review: Review,
        #[serde(default)]
        pause: bool,
        #[serde(default)]
        queued: Option<download_engine::hls::Download>,
        #[serde(default)]
        expect_short_retry: bool,
    }
    let data: Evidence = serde_json::from_reader(std::io::stdin().lock()).expect("Chrome evidence");
    assert!(data.review.tiktok_playing_post.is_some() || data.review.offered_file.is_some());
    let output = std::env::var_os("DE_TAB_TEST_SAVE_TO").expect("Test output for comparison");
    let (_temp, store) = fixture();
    let request = id();
    assert!(send(&store, &request, &data.review).ok);
    if let Some(previous) = data.queued {
        previous.validate().unwrap();
        let file = data
            .review
            .offered_file
            .as_ref()
            .expect("The site must offer a download");
        assert_eq!(file.post.as_ref(), Some(&previous.playlist.source));
        let preview = download_engine::tiktok::Preview {
            playlist: previous.playlist,
            selection: previous.tiktok.expect("TikTok preview"),
        };
        let (native, _) = store
            .enqueue_video_preview(
                download_engine::hls::VideoPreview::TikTok(&preview.playlist, &preview.selection),
                "Preview.mp4",
                None,
                "main",
                "live-queued-preview",
                Some(download_engine::browser_video::ReviewChoice::Page(
                    request.clone(),
                )),
            )
            .unwrap();
        assert!(store.next_browser_video_review().unwrap().is_none());
        let id = native.id.clone();
        engine::run(
            store.clone(),
            native,
            CancellationToken::new(),
            Limiter::new(&Limits::default()).unwrap(),
        )
        .await
        .unwrap();
        let attempted = store.get(&id).unwrap().unwrap();
        assert_eq!(
            attempted.status,
            Status::Failed,
            "The live transfer did not reproduce the refresh failure"
        );
        assert!(
            attempted.hls.unwrap().tiktok_refresh_challenged,
            "The worker did not receive a browser check"
        );
        let restored = store
            .next_browser_video_review()
            .unwrap()
            .expect("The queued transfer's browser offer");
        assert_eq!(restored.id, request);
        assert!(restored.failed_transfer_queue.is_some());
        assert_eq!(restored.review.offered_file.unwrap().url, file.url);
    }
    let jobs = if data.review.offered_file.is_some() {
        store.approve_tab_download(&request, "main", Destination::Automatic)
    } else {
        store.add_browser_video_selection(&request, &[0], "main", Destination::Automatic)
    }
    .unwrap();
    let mut job = store.get(&jobs[0]).unwrap().unwrap();
    if data.pause {
        let stop = CancellationToken::new();
        let worker = tokio::spawn(engine::run(
            store.clone(),
            job,
            stop.clone(),
            Limiter::new(&Limits::default()).unwrap(),
        ));
        tokio::time::timeout(std::time::Duration::from_secs(30), async {
            loop {
                let queued = store.get(&jobs[0]).unwrap().unwrap();
                assert!(
                    !matches!(queued.status, Status::Complete | Status::Failed),
                    "transfer ended before pause"
                );
                if queued.downloaded > 0 {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_millis(25)).await;
            }
        })
        .await
        .expect("an in-progress saved prefix");
        stop.cancel();
        worker.await.unwrap().unwrap();
        job = Store::open(store.paths.clone())
            .unwrap()
            .get(&jobs[0])
            .unwrap()
            .unwrap();
        assert_eq!(job.status, Status::Paused);
        assert!(job.downloaded > 0 && job.total.is_some_and(|total| job.downloaded < total));
    }
    let result = engine::run(
        store.clone(),
        job,
        CancellationToken::new(),
        Limiter::new(&Limits::default()).unwrap(),
    )
    .await;
    assert!(result.is_ok(), "Engine transfer failed");
    let mut saved = store.get(&jobs[0]).unwrap().unwrap();
    if data.expect_short_retry {
        assert_eq!(
            saved.status,
            Status::Queued,
            "The incomplete transfer must not be published"
        );
        assert!(saved.retry.next_at.is_some());
    }
    if saved.status == Status::Queued
        && let Some(at) = saved.retry.next_at
    {
        assert_eq!(saved.retry.attempts, 1);
        assert!(
            saved
                .error
                .as_deref()
                .is_some_and(|msg| msg.contains("ended before its advertised size"))
        );
        assert!(saved.saved_path.is_none());
        let delay = at
            .saturating_sub(jiff::Timestamp::now().as_millisecond())
            .clamp(0, 5000) as u64;
        tokio::time::sleep(std::time::Duration::from_millis(delay)).await;
        engine::run(
            store.clone(),
            saved,
            CancellationToken::new(),
            Limiter::new(&Limits::default()).unwrap(),
        )
        .await
        .unwrap();
        saved = store.get(&jobs[0]).unwrap().unwrap();
    }
    assert!(
        saved.status == Status::Complete,
        "Transfer {:?}: {}",
        saved.status,
        saved
            .error
            .as_deref()
            .unwrap_or("no reason")
            .split_whitespace()
            .map(|word| if word.contains("://") {
                "[address]"
            } else {
                word
            })
            .collect::<Vec<_>>()
            .join(" ")
    );
    let saved_path = saved.saved_path.unwrap();
    let mut file = std::fs::File::open(&saved_path).unwrap();
    let length = file.metadata().unwrap().len();
    assert!((12..=download_engine::hls::MAX_PART_BYTES).contains(&length));
    assert_eq!(saved.downloaded, length);
    let mut header = [0; 8];
    file.read_exact(&mut header).unwrap();
    assert_eq!(&header[4..], b"ftyp");
    let mut copy = std::fs::File::create_new(output).unwrap();
    assert_eq!(
        std::io::copy(&mut std::fs::File::open(saved_path).unwrap(), &mut copy).unwrap(),
        length
    );
    copy.sync_all().unwrap();
}

#[test]
fn tiktok_button_fallback_survives_restart_binds_the_receipt_and_clears_with_the_review() {
    let (_temp, store) = fixture();
    let mut value = review();
    let post = "https://www.tiktok.com/@creator/video/67890";
    value.page_url = "https://www.tiktok.com/@previous/video/12345?modal_id=67890".into();
    value.tiktok_post_fallback = Some(post.into());
    let key = id();
    assert!(send(&store, &key, &value).ok);
    let reopened = Store::open(store.paths.clone()).unwrap();
    assert_eq!(
        reopened
            .next_browser_video_review()
            .unwrap()
            .unwrap()
            .review
            .tiktok_post_fallback
            .as_deref(),
        Some(post)
    );
    let conn = fixture_database::open(store.paths.data.join("queue.sqlite3")).unwrap();
    let old_json: String = conn
        .query_row(
            "SELECT data FROM browser_video_reviews WHERE request_id=?1",
            [&key],
            |r| r.get(0),
        )
        .unwrap();
    assert!(
        serde_json::from_str::<serde_json::Value>(&old_json)
            .unwrap()
            .get("tiktok_post_fallback")
            .is_none()
    );
    assert!(send(&reopened, &key, &value).ok);
    value.tiktok_post_fallback = None;
    assert!(!send(&reopened, &key, &value).ok);
    reopened.dismiss_browser_video_review(&key).unwrap();
    let cleared: bool = conn.query_row("SELECT data IS NULL AND tiktok_post_fallback IS NULL FROM browser_video_reviews WHERE request_id=?1", [&key], |r| r.get(0)).unwrap();
    assert!(cleared);
    assert!(reopened.list().unwrap().is_empty());
}

#[test]
fn existing_video_receipt_survives_the_additive_tiktok_upgrade() {
    let (_temp, store) = fixture();
    let key = id();
    let original = review();
    assert!(send(&store, &key, &original).ok);
    let paths = store.paths.clone();
    drop(store);
    // Recreate the released table layout in this disposable profile.
    let conn = fixture_database::open(paths.data.join("queue.sqlite3")).unwrap();
    conn.execute_batch(
        "DROP TRIGGER clear_browser_video_fallback;
         ALTER TABLE browser_video_reviews DROP COLUMN tiktok_post_fallback;",
    )
    .unwrap();
    drop(conn);
    let reopened = Store::open(paths).unwrap();
    let pending = reopened.next_browser_video_review().unwrap().unwrap();
    assert_eq!(pending.id, key);
    assert!(pending.review.tiktok_post_fallback.is_none());
    assert!(send(&reopened, &key, &original).ok);
    assert!(reopened.list().unwrap().is_empty());
}

#[test]
fn legacy_video_receipt_survives_the_media_filename_upgrade() {
    use sha2::{Digest, Sha256};

    let (_temp, store) = fixture();
    let key = id();
    let mut original = review();
    original.items[0].filename = "get_video.php".into();
    // The previous host sanitized filenames without adding a media suffix.
    let data = serde_json::to_string(&original).unwrap();
    let paths = store.paths.clone();
    drop(store);
    let conn = fixture_database::open(paths.data.join("queue.sqlite3")).unwrap();
    conn.execute(
        "INSERT INTO browser_video_reviews(request_id,fingerprint,data,created)
         VALUES(?1,?2,?3,unixepoch())",
        rusqlite::params![key, Sha256::digest(data.as_bytes()).as_slice(), data],
    )
    .unwrap();
    drop(conn);

    let store = Store::open(paths).unwrap();
    let retry = send(&store, &key, &original);
    assert!(retry.ok, "{}", retry.message);
    let pending = store.next_browser_video_review().unwrap().unwrap();
    assert_eq!(pending.review.items[0].filename, "get_video.php.mp4");
    assert_eq!(pending.review.items[1].filename, "Stream");
    let mut changed = original.clone();
    changed.items[0].url = "https://cdn.example.test/other.mp4".into();
    assert!(!send(&store, &key, &changed).ok);
    assert!(store.list().unwrap().is_empty());

    let jobs = store
        .add_browser_video_selection(&key, &[0], "main", Destination::Automatic)
        .unwrap();
    assert_eq!(
        store.get(&jobs[0]).unwrap().unwrap().name,
        "get_video.php.mp4"
    );
    assert!(!store.request_browser_video_review(&key, &original).unwrap());
    assert!(store.next_browser_video_review().unwrap().is_none());
    assert_eq!(store.list().unwrap().len(), 1);
}

#[test]
fn native_tiktok_fallback_requires_a_canonical_link_for_the_reviewed_post() {
    let (_temp, store) = fixture();
    let good_page = "https://www.tiktok.com/@profile?modal_id=67890";
    let good_post = "https://www.tiktok.com/@creator/video/67890";
    let mut value = review();
    for (page, post) in [
        (
            "https://www.tiktok.com.evil.test/@creator/video/67890",
            good_post,
        ),
        (
            "https://www.tiktok.com/@profile?modal_id=67890&modal_id=12345",
            good_post,
        ),
        ("https://www.tiktok.com/@creator/video/12345", good_post),
        ("https://www.tiktok.com/@different/video/67890", good_post),
        ("https://www.tiktok.com/@profile", good_post),
        (good_page, "https://cdn.example.test/video.mp4"),
        (
            good_page,
            "https://www.tiktok.com/@creator/video/67890?tracking=yes",
        ),
        (good_page, "http://www.tiktok.com/@creator/video/67890"),
        (good_page, "https://www.tiktok.com:444/@creator/video/67890"),
    ] {
        value.page_url = page.into();
        value.tiktok_post_fallback = Some(post.into());
        assert!(!send(&store, &id(), &value).ok, "{page}, {post}");
    }
    value.page_url = good_page.into();
    value.tiktok_post_fallback = Some(good_post.into());
    value.public_only = true;
    assert!(!send(&store, &id(), &value).ok);
    assert!(store.next_browser_video_review().unwrap().is_none());
}

#[test]
fn same_video_alternatives_survive_native_receipt_and_are_never_queued_as_files() {
    let (_temp, store) = fixture();
    let mut value = review();
    value.page_url = "https://www.dailymotion.com/video/xbv5ovm".into();
    value.items.remove(0);
    value.items[0].url =
        "https://cdndirector.dailymotion.com/cdn/manifest/video/xbv5ovm.m3u8".into();
    let fallback =
        "https://vod.dmcdn.net/sec/cloud/fmp4/717461554/h264_aac_hd/1/manifest.m3u8?token=private";
    value.items[0].fallback_urls = vec![fallback.into()];
    let request = id();
    let reply = send(&store, &request, &value);
    assert!(reply.ok, "{}", reply.message);
    let pending = store.next_browser_video_review().unwrap().unwrap();
    assert_eq!(pending.review.public_only, value.public_only);
    assert_eq!(pending.review.items.len(), 1);
    assert!(
        store
            .add_browser_video_selection(&request, &[0], "main", Destination::Automatic)
            .is_err()
    );
    let stream = store.preview_browser_video_stream(&request, 0).unwrap();
    assert_eq!(stream.fallback_urls, [fallback]);
    assert_eq!(stream.url, value.items[0].url);
    store.dismiss_browser_video_review(&request).unwrap();
    assert!(store.preview_browser_video_stream(&request, 0).is_err());
    assert!(store.list().unwrap().is_empty());
}

#[test]
fn native_rejects_unrelated_or_unbounded_video_alternatives() {
    let (_temp, store) = fixture();
    let mut value = review();
    value.page_url = "https://www.dailymotion.com/video/xbv5ovm".into();
    value.items.remove(0);
    value.items[0].url =
        "https://cdndirector.dailymotion.com/cdn/manifest/video/xbv5ovm.m3u8".into();
    let good = "https://vod.dmcdn.net/cloud/fmp4/717461554/h264_aac_hd/1/manifest.m3u8";
    for bad in [
        good.replace("717461554", "717479018"),
        good.replace("manifest.m3u8", "init.mp4"),
        good.replace("dmcdn.net", "dmcdn.net.evil.test"),
        good.replace("https:", "http:"),
        good.replace("vod.dmcdn.net", "user:password@vod.dmcdn.net"),
        good.replace("vod.dmcdn.net", "vod.dmcdn.net:444"),
        "https://127.0.0.1/video.m3u8".into(),
        "https://vod.dmcdn.net/unknown/manifest.m3u8".into(),
    ] {
        value.items[0].fallback_urls = vec![bad];
        assert!(!send(&store, &id(), &value).ok);
    }
    for urls in [
        vec![good.to_owned(); 5],
        vec![good.to_owned(); 2],
        vec![value.items[0].url.clone()],
    ] {
        value.items[0].fallback_urls = urls;
        assert!(!send(&store, &id(), &value).ok);
    }
    value.items[0].fallback_urls = vec![good.into()];
    value.items[0].kind = Kind::File;
    assert!(!send(&store, &id(), &value).ok);
    assert!(store.next_browser_video_review().unwrap().is_none());
    assert!(store.list().unwrap().is_empty());
}

#[test]
fn older_extensions_without_alternatives_keep_their_existing_contract() {
    let value = review();
    let encoded = serde_json::to_value(&value).unwrap();
    assert!(encoded["items"][0].get("fallback_urls").is_none());
    let decoded: Review = serde_json::from_value(encoded).unwrap();
    assert!(
        decoded
            .items
            .iter()
            .all(|item| item.fallback_urls.is_empty())
    );
}

#[test]
fn native_review_is_durable_idempotent_and_never_a_download() {
    let (_temp, store) = fixture();
    let id = id();
    let review = review();
    let reply = send(&store, &id, &review);
    assert!(reply.ok, "{}", reply.message);
    assert_eq!(reply.preview_id.as_deref(), Some(id.as_str()));
    assert!(reply.job_id.is_none() && reply.job_ids.is_empty());
    assert!(store.list().unwrap().is_empty());
    let reopened = Store::open(store.paths.clone()).unwrap();
    assert_eq!(
        reopened.next_browser_video_review().unwrap().unwrap().id,
        id
    );
    assert!(send(&reopened, &id, &review).ok);
    let mut changed = review.clone();
    changed.page_title = "Other".into();
    assert!(!send(&store, &id, &changed).ok);
    store.dismiss_browser_video_review(&id).unwrap();
    assert!(store.next_browser_video_review().unwrap().is_none());
    assert!(!store.request_browser_video_review(&id, &review).unwrap());
    assert!(store.list().unwrap().is_empty());
}

#[test]
fn native_empty_review_and_candidates_are_validated_at_the_boundary() {
    let (_temp, store) = fixture();
    let mut empty = review();
    empty.items.clear();
    assert!(send(&store, &id(), &empty).ok);
    for url in [
        "file:///C:/secret",
        "javascript:alert(1)",
        "blob:https://example.test/x",
        "https://user:password@example.test/v",
    ] {
        let mut invalid = review();
        invalid.items[0].url = url.into();
        assert!(!send(&store, &id(), &invalid).ok);
        invalid = review();
        invalid.page_url = url.into();
        assert!(!send(&store, &id(), &invalid).ok);
    }
    let mut invalid = review();
    invalid.items.push(invalid.items[0].clone());
    assert!(!send(&store, &id(), &invalid).ok);
    invalid = review();
    invalid.items[1].kind = Kind::File;
    assert!(!send(&store, &id(), &invalid).ok);
    invalid = review();
    invalid.items[0].size = Some(u64::MAX);
    assert!(!send(&store, &id(), &invalid).ok);
    invalid = review();
    invalid.items.resize(1001, invalid.items[0].clone());
    assert!(!send(&store, &id(), &invalid).ok);
    let mut extra = json!({"action":"review_browser_video","request_id":id(),"review":review()});
    extra["review"]["cookies"] = json!(["secret"]);
    assert!(!native::handle(&store, &serde_json::to_vec(&extra).unwrap()).ok);
    assert!(store.list().unwrap().is_empty());
}

#[test]
fn desktop_adds_only_selected_files_and_consumes_review_atomically() {
    let (_temp, store) = fixture();
    let id = id();
    store.request_browser_video_review(&id, &review()).unwrap();
    for indices in [vec![], vec![8], vec![0, 0], vec![0, 1]] {
        assert!(
            store
                .add_browser_video_selection(&id, &indices, "main", Destination::Video)
                .is_err()
        );
        assert!(store.list().unwrap().is_empty());
        assert!(store.next_browser_video_review().unwrap().is_some());
    }
    assert!(
        store
            .add_browser_video_selection(&id, &[0], "missing", Destination::Video)
            .is_err()
    );
    let ids = store
        .add_browser_video_selection(&id, &[0], "main", Destination::Video)
        .unwrap();
    assert_eq!(ids.len(), 1);
    assert_eq!(store.list().unwrap().len(), 1);
    assert!(store.next_browser_video_review().unwrap().is_none());
    assert_eq!(
        store
            .add_browser_video_selection(&id, &[0], "main", Destination::Video)
            .unwrap(),
        ids
    );
    let job = store.get(&ids[0]).unwrap().unwrap();
    assert!(job.hls.is_none());
    assert_eq!(job.name, "video.mp4");
    assert_eq!(job.url, review().items[0].url);
    // The page is kept so its origin is sent as the Referer.
    assert_eq!(
        job.source_page.as_deref(),
        Some("https://example.test/watch")
    );
    assert_eq!(store.job_queue(&job.id).unwrap().as_deref(), Some("main"));
}

#[test]
fn a_file_the_browser_calls_a_video_never_keeps_the_name_of_a_program() {
    use download_engine::categories::Category;
    let (_temp, store) = fixture();
    for (offered, saved) in [
        (
            "Trusted video 1080p.mp4.exe",
            "Trusted video 1080p.mp4.exe.mp4",
        ),
        ("get_video.php", "get_video.php.mp4"),
        ("clip", "clip.mp4"),
        // Other audio and video types keep their own names.
        ("Holiday.MOV", "Holiday.MOV"),
        ("Interview.flac", "Interview.flac"),
    ] {
        let mut review = review();
        review.items.truncate(1);
        review.items[0].filename = offered.into();
        let id = id();
        assert!(send(&store, &id, &review).ok);
        let shown = store.next_browser_video_review().unwrap().unwrap().review;
        assert_eq!(shown.items[0].filename, saved);
        let ids = store
            .add_browser_video_selection(&id, &[0], "main", Destination::Automatic)
            .unwrap();
        let job = store.get(&ids[0]).unwrap().unwrap();
        assert_eq!(job.name, saved);
        assert!(matches!(job.category(), Category::Music | Category::Video));
        store.remove(&job.id).unwrap();
    }
    // A name too long to keep whole is shortened before its type, not after.
    let mut review = review();
    review.items.truncate(1);
    review.items[0].filename = format!("{}.exe", "a".repeat(300));
    let long = id();
    // A retry after a lost reply is still the same request.
    for _ in 0..2 {
        assert!(send(&store, &long, &review).ok);
        let shown = store.next_browser_video_review().unwrap().unwrap().review;
        assert!(shown.items[0].filename.ends_with(".mp4"));
    }
}

#[test]
fn files_listed_by_a_site_reader_keep_their_own_types() {
    use download_engine::script_automation::Reading;
    let (_temp, store) = fixture();
    let reading = Reading::from_value(json!({"items":[
        {"kind":"file","url":"https://example.test/get?id=1","filename":"tool.zip"},
    ]}))
    .unwrap();
    let id = id();
    let review = reading.review("https://example.test/files").unwrap();
    assert!(store.request_browser_video_review(&id, &review).unwrap());
    let shown = store.next_browser_video_review().unwrap().unwrap().review;
    assert_eq!(shown.items[0].filename, "tool.zip");
}

#[test]
fn stream_choice_only_opens_quality_preview_and_expired_reviews_cannot_be_used() {
    let (_temp, store) = fixture();
    let first = id();
    store
        .request_browser_video_review(&first, &review())
        .unwrap();
    assert!(store.preview_browser_video_stream(&first, 0).is_err());
    assert_eq!(
        store.preview_browser_video_stream(&first, 1).unwrap().url,
        review().items[1].url
    );
    store.dismiss_browser_video_review(&first).unwrap();
    assert!(store.list().unwrap().is_empty());
    assert!(store.next_browser_video_review().unwrap().is_none());
    let second = id();
    store
        .request_browser_video_review(&second, &review())
        .unwrap();
    let conn = crate::fixture_database::open(store.paths.data.join("queue.sqlite3")).unwrap();
    conn.execute(
        "UPDATE browser_video_reviews SET created=?1 WHERE request_id=?2",
        rusqlite::params![jiff::Timestamp::now().as_second() - 1801, second],
    )
    .unwrap();
    assert!(store.preview_browser_video_stream(&second, 1).is_err());
    assert!(
        store
            .add_browser_video_selection(&second, &[0], "main", Destination::Automatic)
            .is_err()
    );
    assert!(store.next_browser_video_review().unwrap().is_none());
    let payloads: i64 = conn
        .query_row(
            "SELECT count(*) FROM browser_video_reviews WHERE data IS NOT NULL",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(payloads, 0);
}

#[test]
fn pending_reviews_are_bounded_and_concurrent_retries_share_one_request() {
    let (_temp, store) = fixture();
    let first = id();
    std::thread::scope(|scope| {
        let handles: Vec<_> = (0..8)
            .map(|_| {
                scope.spawn(|| {
                    store
                        .request_browser_video_review(&first, &review())
                        .unwrap()
                })
            })
            .collect();
        for handle in handles {
            assert!(handle.join().unwrap());
        }
    });
    for _ in 0..9 {
        store
            .request_browser_video_review(&id(), &review())
            .unwrap();
    }
    assert!(
        store
            .request_browser_video_review(&id(), &review())
            .is_err()
    );
    store.dismiss_browser_video_review(&first).unwrap();
    assert!(
        store
            .request_browser_video_review(&id(), &review())
            .unwrap()
    );
}

#[test]
fn real_native_host_frames_review_receipts_without_starting_downloads_or_logging_urls() {
    use std::{
        io::Write,
        process::{Command, Stdio},
    };
    let (temp, store) = fixture();
    // Simulate an already-running desktop in this isolated profile. The real
    // connector must acknowledge the saved review without opening another app.
    let lock = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(store.paths.data.join("desktop.lock"))
        .unwrap();
    lock.lock().unwrap();
    let id = id();
    let bytes = serde_json::to_vec(
        &json!({"action":"review_browser_video","request_id":id,"review":review()}),
    )
    .unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_de-host"))
        .env("IDM_EX_HOME", temp.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    for _ in 0..2 {
        input
            .write_all(&(bytes.len() as u32).to_le_bytes())
            .unwrap();
        input.write_all(&bytes).unwrap();
    }
    drop(input);
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut stdout = std::io::Cursor::new(output.stdout);
    for _ in 0..2 {
        let reply: native::Reply =
            serde_json::from_slice(&native::read_frame(&mut stdout).unwrap().unwrap()).unwrap();
        assert!(reply.ok, "{}", reply.message);
        assert_eq!(reply.preview_id.as_deref(), Some(id.as_str()));
        assert!(reply.job_id.is_none() && reply.job_ids.is_empty());
    }
    assert!(native::read_frame(&mut stdout).unwrap().is_none());
    assert_eq!(store.next_browser_video_review().unwrap().unwrap().id, id);
    assert!(store.list().unwrap().is_empty());
    let log = std::fs::read_to_string(store.paths.data.join("logs/native-host.log")).unwrap();
    assert!(log.contains("review_video"));
    assert!(!log.contains("example.test") && !log.contains("token=private"));
}
