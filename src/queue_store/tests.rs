use super::*;
use crate::paths::AppPaths;

#[test]
fn unreadable_downloads_do_not_block_recovery_or_scheduling() {
    let temp = tempfile::tempdir().unwrap();
    let paths = AppPaths {
        data: temp.path().join("data"),
        downloads: temp.path().join("downloads"),
    };
    let store = Store::open(paths.clone()).unwrap();
    let conn = store.connect().unwrap();
    let add = |status, queue_pause| {
        let mut job = Job::new(
            "https://example.invalid/test.bin",
            None,
            paths.downloads.clone(),
            uuid::Uuid::new_v4().to_string(),
        )
        .unwrap();
        job.status = status;
        store.enqueue(&job).unwrap();
        store.mark_queue_pause(&job.id, queue_pause).unwrap();
        job.id
    };
    let bad = [
        add(Status::Downloading, false),
        add(Status::Paused, false),
        add(Status::Queued, false),
        add(Status::Downloading, true),
    ];
    let mut originals = Vec::new();
    for id in &bad {
        let data: String = conn
            .query_row(
                "UPDATE jobs SET data=json_remove(data,'$.name') WHERE id=?1 RETURNING data",
                [id],
                |r| r.get(0),
            )
            .unwrap();
        originals.push(data);
    }
    let interrupted = add(Status::Downloading, false);
    let queue_owned = add(Status::Downloading, true);
    drop(conn);
    drop(store);

    let store = Store::open(paths).unwrap();
    store.recover().unwrap();
    assert_eq!(
        store.get(&interrupted).unwrap().unwrap().status,
        Status::Paused
    );
    let queued = store.queued_jobs(MAIN_QUEUE).unwrap();
    assert_eq!(queued.len(), 1);
    assert_eq!(queued[0].id, queue_owned);
    assert!(store.queue_paused_jobs().unwrap().is_empty());
    let view = store.queue_snapshot(MAIN_QUEUE).unwrap();
    assert_eq!(view.unreadable, bad);
    assert_eq!(view.jobs.len(), 2);
    assert_eq!(view.jobs[0].id, interrupted);
    assert_eq!(view.jobs[1].id, queue_owned);
    // Whole-queue actions must not mistake a partial list for a complete one.
    assert!(store.queue_jobs(MAIN_QUEUE).is_err());
    let conn = store.connect().unwrap();
    for (id, original) in bad.iter().zip(originals) {
        assert!(store.get(id).is_err());
        let (data, paused): (String, bool) = conn
            .query_row(
                "SELECT data,paused_by_queue FROM jobs JOIN job_queues ON id=job_id WHERE id=?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(data, original);
        assert_eq!(paused, id == &bad[3]);
    }
    conn.execute(
        "UPDATE jobs SET data=CAST(data AS BLOB) WHERE id=?1",
        [&interrupted],
    )
    .unwrap();
    let view = store.queue_snapshot(MAIN_QUEUE).unwrap();
    assert_eq!(view.unreadable.last(), Some(&interrupted));
    assert_eq!(view.jobs.len(), 1);
    assert_eq!(view.jobs[0].id, queue_owned);
    conn.execute("ALTER TABLE jobs RENAME TO inaccessible_jobs", [])
        .unwrap();
    assert!(store.queue_snapshot(MAIN_QUEUE).is_err());
    assert!(store.recover().is_err());
}

#[test]
fn legacy_queue_limit_migration_preserves_jobs_schedules_and_references() {
    let temp = tempfile::tempdir().unwrap();
    let paths = AppPaths {
        data: temp.path().join("data"),
        downloads: temp.path().join("downloads"),
    };
    paths.prepare().unwrap();
    // Reproduce the real old schema, including dependent tables populated by
    // the previous app. A foreign-key check alone would miss cascade deletion.
    let conn = Connection::open(paths.data.join("queue.sqlite3")).unwrap();
    conn.execute_batch(
        "CREATE TABLE download_queues(
        id TEXT PRIMARY KEY, name TEXT NOT NULL UNIQUE COLLATE NOCASE,
        max_active INTEGER NOT NULL CHECK(max_active BETWEEN 1 AND 8),
        running INTEGER NOT NULL, scheduled_at INTEGER);
        INSERT INTO download_queues VALUES('main','Main queue',3,0,NULL);",
    )
    .unwrap();
    drop(conn);
    // Create a complete modern profile, then restore just the legacy constraint
    // in an isolated test database using the same safe replacement sequence.
    let store = Store::open(paths.clone()).unwrap();
    let queue = store.create_sync_queue("Scheduled sync").unwrap();
    let recurring = RecurringSchedule::new(127, "23:00", "07:00").unwrap();
    store
        .schedule_recurring_queue(&queue.id, &recurring, jiff::Timestamp::now().as_second())
        .unwrap();
    let mut job = Job::new(
        "https://example.invalid/keep.bin",
        None,
        paths.downloads.clone(),
        "retained-job".into(),
    )
    .unwrap();
    job.status = Status::Paused;
    store.enqueue_batch(&[job.clone()], &queue.id).unwrap();
    let before = store.queues().unwrap();
    let conn = store.connect().unwrap();
    conn.pragma_update(None, "foreign_keys", false).unwrap();
    conn.execute_batch("BEGIN IMMEDIATE;
        CREATE TABLE legacy_queues(id TEXT PRIMARY KEY, name TEXT NOT NULL UNIQUE COLLATE NOCASE,
        max_active INTEGER NOT NULL CHECK(max_active BETWEEN 1 AND 8), running INTEGER NOT NULL, scheduled_at INTEGER);
        INSERT INTO legacy_queues SELECT * FROM download_queues;
        DROP TABLE download_queues;
        ALTER TABLE legacy_queues RENAME TO download_queues;
        COMMIT;").unwrap();
    // This fixture represents an old, unversioned profile. Remove the modern
    // format contract as well as restoring its historical queue constraint.
    crate::store::migrations::unversioned_fixture(&conn);
    drop(conn);
    drop(store);
    let store = Store::open(paths.clone()).unwrap();
    assert_eq!(store.queues().unwrap(), before);
    assert_eq!(store.queue_jobs(&queue.id).unwrap()[0].id, job.id);
    for limit in [1, 20, 30, 32] {
        store.set_queue_limit(&queue.id, limit).unwrap();
        assert_eq!(
            store
                .queues()
                .unwrap()
                .iter()
                .find(|q| q.id == queue.id)
                .unwrap()
                .max_active,
            limit
        );
    }
    for limit in [0, 33, usize::MAX] {
        assert!(store.set_queue_limit(&queue.id, limit).is_err());
    }
    let conn = store.connect().unwrap();
    assert!(
        conn.execute(
            "UPDATE download_queues SET max_active=33 WHERE id=?1",
            [&queue.id]
        )
        .is_err()
    );
    assert_eq!(
        conn.query_row("PRAGMA foreign_keys", [], |row| row.get::<_, i64>(0))
            .unwrap(),
        1
    );
    assert!(
        conn.query_row("PRAGMA foreign_key_check", [], |row| row
            .get::<_, String>(0))
            .optional()
            .unwrap()
            .is_none()
    );
    drop(conn);
    drop(store);
    let reopened = Store::open(paths).unwrap();
    assert_eq!(reopened.queues().unwrap()[1].max_active, 32);
    assert_eq!(reopened.queue_jobs(&queue.id).unwrap()[0].id, job.id);
    drop(reopened);
    temp.close().unwrap();
}
