use std::{
    fs,
    process::Command,
    sync::{Arc, Barrier},
};

use rusqlite::{Transaction, params};
use tempfile::{TempDir, tempdir};
use time::OffsetDateTime;
use uuid::Uuid;

use super::{
    migration::{self, MIGRATIONS, Migration},
    *,
};
use crate::calendar::BusinessDate;

fn fresh() -> (TempDir, Database) {
    let dir = tempdir().unwrap();
    let db = Database::open(dir.path()).unwrap();
    (dir, db)
}

fn now() -> OffsetDateTime {
    super::timestamps::parse_posted_at("2026-07-17T08:00:00Z").unwrap()
}

fn request(date: &str, prefix: &str) -> EventRequest<i64> {
    EventRequest {
        request_id: Uuid::new_v4(),
        business_date: date.parse().unwrap(),
        allow_backdate: true,
        action: EventAction::Post {
            prefix: ReferencePrefix::new(prefix).unwrap(),
        },
        payload: 125,
    }
}

fn run(db: &Database, req: &EventRequest<i64>) -> Result<WriteReceipt> {
    db.write_event_with_clock(req, now, |_, _, _| Ok(()))
}

fn scalar(connection: &Connection, sql: &str) -> i64 {
    connection.query_row(sql, [], |row| row.get(0)).unwrap()
}

fn names(dir: &Path) -> Vec<String> {
    fs::read_dir(dir.join("backups"))
        .unwrap()
        .map(|file| file.unwrap().file_name().into_string().unwrap())
        .collect()
}

fn v1(dir: &Path) -> Connection {
    fs::create_dir(dir.join("backups")).unwrap();
    let mut conn = open_connection(
        &dir.join(DATABASE_FILE),
        OpenFlags::SQLITE_OPEN_CREATE | OpenFlags::SQLITE_OPEN_READ_WRITE,
    )
    .unwrap();
    migration::upgrade(&mut conn, &dir.join("backups"), &MIGRATIONS[..1]).unwrap();
    conn.execute_batch(include_str!("../../tests/fixtures/m02_v1.sql"))
        .unwrap();
    conn
}

#[test]
fn ac01_clean_open_foreign_keys_and_second_instance() {
    let (dir, db) = fresh();
    assert_eq!(db.status().unwrap().schema_version, 22);
    let conn = db.connection().unwrap();
    assert_eq!(scalar(&conn, "PRAGMA foreign_keys"), 1);
    assert_eq!(scalar(&conn, "PRAGMA synchronous"), 2);
    let journal: String = conn
        .query_row("PRAGMA journal_mode", [], |row| row.get(0))
        .unwrap();
    assert_eq!(journal, "wal");
    assert_eq!(scalar(&conn, "SELECT count(*) FROM schema_migrations"), 22);
    assert!(
        conn.execute(
            "INSERT INTO audit_log (revision, action, fiscal_policy_version)
        VALUES (99, 'fiscal_policy', 1)",
            []
        )
        .is_err()
    );
    drop(conn);
    assert!(matches!(
        Database::open(dir.path()),
        Err(Error::AlreadyOpen)
    ));
    drop(db);
    assert_eq!(
        Database::open(dir.path())
            .unwrap()
            .status()
            .unwrap()
            .data_revision,
        "0"
    );
}

#[test]
fn ac01_ac15_old_fixture_upgrades_with_recoverable_backup() {
    let dir = tempdir().unwrap();
    drop(v1(dir.path()));
    let db = Database::open(dir.path()).unwrap();
    assert_eq!(db.status().unwrap().schema_version, 22);
    assert_eq!(db.status().unwrap().data_revision, "1");
    let next = run(&db, &request("2026-07-17", "D")).unwrap();
    assert_eq!(next.event.unwrap().reference, "D-83/0002");
    let old = names(dir.path()).pop().unwrap();
    assert!(old.starts_with("erp-v0001-r1-"));
    let old_conn = open_connection(
        &dir.path().join("backups").join(&old),
        OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .unwrap();
    assert_eq!(migration::verify_image(&old_conn).unwrap(), 1);
    assert_eq!(revision(&old_conn).unwrap(), 1);
    drop(old_conn);
    let recovery = db.restore_snapshot(&old).unwrap();
    assert_eq!(recovery.data_revision, "2");
    assert_eq!(db.status().unwrap().schema_version, 22);
    assert_eq!(db.status().unwrap().data_revision, "1");
}

#[test]
fn ac01_failed_migration_rolls_back_ddl_and_data() {
    let dir = tempdir().unwrap();
    let mut conn = v1(dir.path());
    let broken = [
        Migration {
            name: MIGRATIONS[0].name,
            sql: MIGRATIONS[0].sql,
        },
        Migration {
            name: "broken",
            sql: "CREATE TABLE partial (id INTEGER);
            UPDATE data_state SET revision = 90;
            INSERT INTO missing VALUES (1);",
        },
    ];
    assert!(matches!(
        migration::upgrade(&mut conn, &dir.path().join("backups"), &broken),
        Err(Error::MigrationFailed(_))
    ));
    assert_eq!(migration::verify_image(&conn).unwrap(), 1);
    assert_eq!(revision(&conn).unwrap(), 1);
    let [pre_failure]: [String; 1] = names(dir.path()).try_into().unwrap();
    let independent = open_connection(
        &dir.path().join("backups").join(&pre_failure),
        OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .unwrap();
    assert_eq!(migration::verify_image(&independent).unwrap(), 1);
    assert_eq!(revision(&independent).unwrap(), 1);
    drop(independent);
    drop(conn);

    let db = Database::open(dir.path()).unwrap();
    assert_eq!(db.status().unwrap().schema_version, 22);
    run(&db, &request("2026-07-17", "D")).unwrap();
    let recovery = db.restore_snapshot(&pre_failure).unwrap();
    assert_eq!(recovery.data_revision, "2");
    assert_eq!(db.status().unwrap().schema_version, 22);
    assert_eq!(db.status().unwrap().data_revision, "1");
    migration::verify_integrity(&db.connection().unwrap()).unwrap();
}

#[test]
fn ac01_backup_failure_leaves_old_schema_and_rows() {
    let dir = tempdir().unwrap();
    let mut conn = v1(dir.path());
    fs::remove_dir(dir.path().join("backups")).unwrap();
    assert!(migration::upgrade(&mut conn, &dir.path().join("backups"), MIGRATIONS).is_err());
    assert_eq!(migration::verify_image(&conn).unwrap(), 1);
    assert_eq!(revision(&conn).unwrap(), 1);
}

#[test]
fn ac01_refuses_unrelated_and_future_databases() {
    let dir = tempdir().unwrap();
    let path = dir.path().join(DATABASE_FILE);
    let connection = Connection::open(&path).unwrap();
    connection
        .execute("CREATE TABLE unrelated (key TEXT)", [])
        .unwrap();
    assert!(matches!(
        Database::open(dir.path()),
        Err(Error::UnsupportedDatabase)
    ));
    assert_eq!(
        scalar(
            &connection,
            "SELECT count(*) FROM sqlite_schema WHERE name = 'unrelated'"
        ),
        1
    );
    drop(connection);

    let (dir, db) = fresh();
    db.connection()
        .unwrap()
        .pragma_update(None, "user_version", 999)
        .unwrap();
    drop(db);
    assert!(matches!(
        Database::open(dir.path()),
        Err(Error::UnsupportedDatabase)
    ));
}

#[test]
fn ac02_fiscal_boundary_policy_reuses_suffix_without_reusing_reference() {
    let (_dir, db) = fresh();
    for (date, prefix, expected) in [
        ("2026-07-16", "D", "D-82/0001"),
        ("2026-07-17", "D", "D-83/0001"),
        ("2026-07-17", "TEST", "TEST-83/0001"),
    ] {
        assert_eq!(
            run(&db, &request(date, prefix))
                .unwrap()
                .event
                .unwrap()
                .reference,
            expected
        );
    }
    assert!(matches!(
        db.change_fiscal_policy(Uuid::new_v4(), 1, 8, 30),
        Err(Error::InvalidInput(_))
    ));
    let id = Uuid::new_v4();
    let change = db.change_fiscal_policy(id, 1, 5, 1).unwrap();
    assert_eq!(change.fiscal_policy_version, Some(2));
    assert_eq!(db.change_fiscal_policy(id, 1, 5, 1).unwrap(), change);
    assert!(matches!(
        db.change_fiscal_policy(id, 1, 4, 1),
        Err(Error::RequestConflict)
    ));
    assert!(matches!(
        db.change_fiscal_policy(Uuid::new_v4(), 1, 4, 1),
        Err(Error::StaleRevision)
    ));
    assert_eq!(
        run(&db, &request("2026-07-17", "D"))
            .unwrap()
            .event
            .unwrap()
            .reference,
        "D-82/0002"
    );
    db.change_fiscal_policy(Uuid::new_v4(), 2, 4, 1).unwrap();
    assert_eq!(
        run(&db, &request("2026-07-17", "D"))
            .unwrap()
            .event
            .unwrap()
            .reference,
        "D-83/0002"
    );
    assert_eq!(
        scalar(
            &db.connection().unwrap(),
            "SELECT count(DISTINCT reference) FROM posted_events"
        ),
        5
    );
}

#[test]
fn ac02_database_rejects_duplicate_reference_and_counter_overflow() {
    let (_dir, db) = fresh();
    run(&db, &request("2026-07-17", "D")).unwrap();
    let conn = db.connection().unwrap();
    assert!(
        conn.execute(
            "INSERT INTO posted_events (event_id, prefix, fiscal_policy_version, fiscal_year,
            reference_number, initial_business_date, created_revision)
         VALUES (?1, 'D', 1, 2083, 1, '2026-07-17', 2)",
            [Uuid::new_v4().to_string()],
        )
        .is_err_and(
            |error| matches!(error, rusqlite::Error::SqliteFailure(code, _)
        if code.extended_code == rusqlite::ffi::SQLITE_CONSTRAINT_UNIQUE)
        )
    );
    conn.execute("UPDATE reference_counters SET last_number = ?1", [i64::MAX])
        .unwrap();
    drop(conn);
    assert!(matches!(
        run(&db, &request("2026-07-17", "D")),
        Err(Error::Overflow)
    ));
    assert_eq!(db.status().unwrap().data_revision, "1");
}

#[test]
fn ac02_invalid_prefix_future_and_backdate_are_rejected_before_post() {
    let (_dir, db) = fresh();
    assert!(ReferencePrefix::new("D/").is_err());
    let mut req = request("2026-07-18", "D");
    assert!(matches!(run(&db, &req), Err(Error::FutureDate)));
    req.business_date = "2026-07-16".parse::<BusinessDate>().unwrap();
    req.allow_backdate = false;
    assert!(matches!(run(&db, &req), Err(Error::BackdateConfirmation)));
    req.request_id = Uuid::nil();
    assert!(matches!(run(&db, &req), Err(Error::InvalidInput(_))));
    assert_eq!(db.status().unwrap().data_revision, "0");
}

#[test]
fn ac03_every_event_path_rolls_back_and_corrections_keep_history() {
    let (dir, db) = fresh();
    db.connection()
        .unwrap()
        .execute_batch(
            "CREATE TABLE fixture_effect (
            revision INTEGER PRIMARY KEY REFERENCES audit_log (revision),
            value INTEGER NOT NULL);",
        )
        .unwrap();
    let injected_failure = |tx: &Transaction<'_>, receipt: &WriteReceipt, _: &EventRequest<i64>| {
        tx.execute(
            "INSERT INTO fixture_effect VALUES (?1, 125)",
            [receipt.revision],
        )?;
        Err(Error::Storage)
    };
    let post_request = request("2026-07-17", "D");
    assert!(
        db.write_event_with_clock(&post_request, now, injected_failure)
            .is_err()
    );
    assert_eq!(db.status().unwrap().data_revision, "0");
    let posted = db
        .write_event_with_clock(&post_request, now, |tx, receipt, req| {
            tx.execute(
                "INSERT INTO fixture_effect VALUES (?1, ?2)",
                params![receipt.revision, req.payload],
            )?;
            Ok(())
        })
        .unwrap();
    assert_eq!(
        db.write_event_with_clock(&post_request, now, |_, _, _| panic!("duplicate effect"))
            .unwrap(),
        posted
    );
    let event = posted.event.as_ref().unwrap();
    let target = event.event_id;
    let revision = posted.revision;
    assert_eq!(event.reference, "D-83/0001");
    let mut req = request("2026-07-16", "D");
    let reason = String::from("synthetic correction");
    for action in [
        EventAction::Edit {
            event_id: target,
            expected_revision: revision,
            reason: reason.clone(),
        },
        EventAction::Void {
            event_id: target,
            expected_revision: revision,
            reason: reason.clone(),
        },
        EventAction::Reverse {
            event_id: target,
            expected_revision: revision,
            reason: reason.clone(),
        },
    ] {
        req.action = action;
        assert!(
            db.write_event_with_clock(&req, now, injected_failure)
                .is_err()
        );
        assert_eq!(db.status().unwrap().data_revision, "1");
    }
    req.action = EventAction::Edit {
        event_id: target,
        expected_revision: revision,
        reason: reason.clone(),
    };
    let edited = run(&db, &req).unwrap();
    assert_eq!(edited.event.as_ref().unwrap(), event);
    req.request_id = Uuid::new_v4();
    assert!(matches!(run(&db, &req), Err(Error::StaleRevision)));
    req.action = EventAction::Reverse {
        event_id: target,
        expected_revision: edited.revision,
        reason: reason.clone(),
    };
    req.business_date = post_request.business_date;
    let reversed = run(&db, &req).unwrap().event.unwrap();
    assert_eq!(reversed.reference, "D-83/0002");
    assert_eq!(reversed.reverses_event_id, Some(target));
    req.request_id = Uuid::new_v4();
    assert!(matches!(run(&db, &req), Err(Error::EventUnavailable)));
    let other = run(&db, &request("2026-07-17", "D")).unwrap();
    req.action = EventAction::Void {
        event_id: other.event.as_ref().unwrap().event_id,
        expected_revision: other.revision,
        reason,
    };
    let voided = run(&db, &req).unwrap();
    assert_eq!(voided.event, other.event);
    req.request_id = Uuid::new_v4();
    assert!(matches!(run(&db, &req), Err(Error::EventUnavailable)));
    let conn = db.connection().unwrap();
    assert_eq!(scalar(&conn, "SELECT sum(value) FROM fixture_effect"), 125);
    assert_eq!(scalar(&conn, "SELECT count(*) FROM audit_log"), 5);
    assert_eq!(scalar(&conn, "SELECT count(*) FROM write_requests"), 5);
    assert_eq!(scalar(&conn, "SELECT count(*) FROM posted_events"), 3);
    let actions: String = conn
        .query_row(
            "SELECT group_concat(action, ',' ORDER BY revision) FROM audit_log",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(actions, "post,edit,reverse,post,void");
    let order: String = conn.query_row(
        "SELECT group_concat(sequence, ',' ORDER BY initial_business_date, sequence) FROM posted_events",
        [], |row| row.get(0),
    ).unwrap();
    assert_eq!(order, "1,2,3");
    assert!(
        conn.execute(
            "UPDATE posted_events SET sequence = 9 WHERE sequence = 1",
            []
        )
        .is_err()
    );
    assert!(
        conn.execute("DELETE FROM audit_log WHERE revision = 1", [])
            .is_err()
    );
    assert!(
        conn.execute("DELETE FROM posted_events WHERE sequence = 1", [])
            .is_err()
    );
    // The domain fixture table is solely for atomicity tests, outside the shipping schema.
    conn.execute("DROP TABLE fixture_effect", []).unwrap();
    drop(conn);
    drop(db);
    assert_eq!(
        Database::open(dir.path())
            .unwrap()
            .status()
            .unwrap()
            .data_revision,
        "5"
    );
}

#[test]
fn ac03_duplicate_submit_from_two_threads_returns_same_result() {
    let (_dir, db) = fresh();
    let db = Arc::new(db);
    let req = Arc::new(request("2026-07-17", "D"));
    let start = Arc::new(Barrier::new(2));
    let receipts = std::thread::scope(|scope| {
        let threads = (0..2)
            .map(|_| {
                scope.spawn(|| {
                    start.wait();
                    run(&db, &req).unwrap()
                })
            })
            .collect::<Vec<_>>();
        threads
            .into_iter()
            .map(|thread| thread.join().unwrap())
            .collect::<Vec<_>>()
    });
    assert_eq!(receipts[0], receipts[1]);
    let mut changed = Arc::try_unwrap(req).unwrap();
    changed.payload += 1;
    assert!(matches!(run(&db, &changed), Err(Error::RequestConflict)));
    assert_eq!(db.status().unwrap().data_revision, "1");
}

#[test]
fn abrupt_exit_helper() {
    if std::env::var("GLF_M02_CRASH_FIXTURE").as_deref() != Ok("1") {
        return;
    }
    let path = std::env::current_dir().unwrap();
    assert!(
        path.file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("glf-m02-crash-")
    );
    let db = Database::open(&path).unwrap();
    let req = request("2026-07-17", "D");
    db.write_event_with_clock(&req, now, |_, _, _| std::process::exit(77))
        .unwrap();
}

#[test]
fn ac03_abrupt_exit_releases_lock_and_leaves_no_partial_post() {
    let dir = tempfile::Builder::new()
        .prefix("glf-m02-crash-")
        .tempdir()
        .unwrap();
    let db = Database::open(dir.path()).unwrap();
    run(&db, &request("2026-07-17", "D")).unwrap();
    drop(db);
    let exit = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "db::tests::abrupt_exit_helper"])
        .env("GLF_M02_CRASH_FIXTURE", "1")
        .current_dir(dir.path())
        .output()
        .unwrap();
    assert_eq!(exit.status.code(), Some(77));
    let db = Database::open(dir.path()).unwrap();
    assert_eq!(db.status().unwrap().data_revision, "1");
    let after = run(&db, &request("2026-07-17", "D")).unwrap();
    assert_eq!(after.event.unwrap().reference, "D-83/0002");
}

#[test]
fn ac15_snapshot_during_uncommitted_write_restores_committed_state() {
    let (dir, db) = fresh();
    run(&db, &request("2026-07-17", "D")).unwrap();
    let mut captured = None;
    db.write_event_with_clock(&request("2026-07-17", "D"), now, |_, _, _| {
        captured = Some(db.create_snapshot()?);
        Ok(())
    })
    .unwrap();
    let snapshot = captured.unwrap();
    assert_eq!(snapshot.data_revision, "1");
    assert_eq!(db.status().unwrap().data_revision, "2");
    let recovery = db.restore_snapshot(&snapshot.name).unwrap();
    assert_eq!(recovery.data_revision, "2");
    {
        let conn = db.connection().unwrap();
        assert_eq!(migration::verify_image(&conn).unwrap(), 22);
        assert_eq!(
            scalar(&conn, "SELECT sum(reference_number) FROM posted_events"),
            1
        );
    }
    drop(db);
    let db = Database::open(dir.path()).unwrap();
    assert_eq!(db.status().unwrap().data_revision, "1");
    db.restore_snapshot(&recovery.name).unwrap();
    assert_eq!(db.status().unwrap().data_revision, "2");
}

#[test]
fn ac15_snapshot_copy_releases_the_live_wal_before_validation() {
    let (dir, db) = fresh();
    run(&db, &request("2026-07-17", "D")).unwrap();
    let image = tempfile::NamedTempFile::new_in(dir.path()).unwrap();
    let copied = db.copy_snapshot(image.path()).unwrap();

    run(&db, &request("2026-07-17", "D")).unwrap();
    let live = db.connection().unwrap();
    live.busy_timeout(std::time::Duration::ZERO).unwrap();
    let checkpoint: (i64, i64, i64) = live
        .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?))
        })
        .unwrap();

    assert_eq!(checkpoint, (0, 0, 0));
    drop(live);
    assert_eq!(db.status().unwrap().data_revision, "2");
    snapshot::check_image(&copied, 22, 1).unwrap();
}

#[test]
fn ac15_invalid_backups_leave_active_database_untouched() {
    let (dir, db) = fresh();
    run(&db, &request("2026-07-17", "D")).unwrap();
    let snapshot = db.create_snapshot().unwrap();
    run(&db, &request("2026-07-17", "D")).unwrap();
    assert!(matches!(
        db.restore_snapshot("../erp.sqlite3"),
        Err(Error::InvalidSnapshot)
    ));

    let backup_path = dir.path().join("backups").join(&snapshot.name);
    let damaged = Connection::open(&backup_path).unwrap();
    damaged.pragma_update(None, "foreign_keys", false).unwrap();
    damaged.execute(
        "INSERT INTO audit_log (revision, action, fiscal_policy_version) VALUES (90, 'fiscal_policy', 1)",
        [],
    ).unwrap();
    drop(damaged);
    assert!(matches!(
        db.restore_snapshot(&snapshot.name),
        Err(Error::InvalidSnapshot)
    ));
    assert_eq!(db.status().unwrap().data_revision, "2");

    let next = db.create_snapshot().unwrap();
    let next_path = dir.path().join("backups").join(&next.name);
    let altered = Connection::open(&next_path).unwrap();
    altered
        .execute("CREATE TABLE unrelated (id INTEGER)", [])
        .unwrap();
    drop(altered);
    assert!(matches!(
        db.restore_snapshot(&next.name),
        Err(Error::InvalidSnapshot)
    ));
    fs::write(next_path, b"not a database").unwrap();
    assert!(matches!(
        db.restore_snapshot(&next.name),
        Err(Error::InvalidSnapshot)
    ));
    assert_eq!(db.status().unwrap().data_revision, "2");
    assert_eq!(
        scalar(
            &db.connection().unwrap(),
            "SELECT sum(reference_number) FROM posted_events"
        ),
        3
    );
    assert_eq!(names(dir.path()).len(), 2);
}

#[test]
fn ac15_restore_does_not_reissue_references_from_discarded_revisions() {
    let (_dir, db) = fresh();
    run(&db, &request("2026-07-17", "D")).unwrap();
    let snapshot = db.create_snapshot().unwrap();
    let later = run(&db, &request("2026-07-17", "D")).unwrap();
    assert_eq!(later.event.unwrap().reference, "D-83/0002");
    run(&db, &request("2026-07-17", "TEST")).unwrap();
    db.restore_snapshot(&snapshot.name).unwrap();
    assert_eq!(db.status().unwrap().data_revision, "1");
    assert_eq!(
        run(&db, &request("2026-07-17", "D"))
            .unwrap()
            .event
            .unwrap()
            .reference,
        "D-83/0003"
    );
    assert_eq!(
        run(&db, &request("2026-07-17", "TEST"))
            .unwrap()
            .event
            .unwrap()
            .reference,
        "TEST-83/0002"
    );
}

#[test]
fn ac15_failed_live_replacement_keeps_active_image_and_recovery_copy() {
    let (dir, db) = fresh();
    let snapshot = db.create_snapshot().unwrap();
    run(&db, &request("2026-07-17", "D")).unwrap();
    db.connection()
        .unwrap()
        .busy_timeout(Duration::from_millis(10))
        .unwrap();
    let mut blocker = open_connection(
        &dir.path().join(DATABASE_FILE),
        OpenFlags::SQLITE_OPEN_READ_WRITE,
    )
    .unwrap();
    let external_writer = blocker
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .unwrap();
    assert!(db.restore_snapshot(&snapshot.name).is_err());
    drop(external_writer);
    assert_eq!(db.status().unwrap().data_revision, "1");
    assert!(
        names(dir.path())
            .iter()
            .any(|name| name.starts_with("erp-v0022-r1-"))
    );
    assert_eq!(
        migration::verify_image(&db.connection().unwrap()).unwrap(),
        22
    );
}

#[test]
fn ac02_events_sort_by_effective_date_then_immutable_sequence() {
    let (_dir, db) = fresh();
    let first = run(&db, &request("2026-07-17", "D")).unwrap();
    run(&db, &request("2026-07-16", "D")).unwrap();
    run(&db, &request("2026-07-17", "D")).unwrap();
    let mut edit = request("2026-07-16", "D");
    edit.action = EventAction::Edit {
        event_id: first.event.unwrap().event_id,
        expected_revision: first.revision,
        reason: "synthetic effective date correction".into(),
    };
    let read_order = || {
        db.connection()
            .unwrap()
            .query_row(
                "SELECT group_concat(sequence, ',' ORDER BY a.business_date, p.sequence)
             FROM posted_events AS p JOIN audit_log AS a ON a.revision = (
                 SELECT max(revision) FROM audit_log WHERE event_id = p.event_id
             )",
                [],
                |row| row.get::<_, String>(0),
            )
            .unwrap()
    };
    assert_eq!(read_order(), "2,1,3");
    run(&db, &edit).unwrap();
    assert_eq!(read_order(), "1,2,3");
}

#[test]
fn ac03_fiscal_policy_audit_failure_rolls_back_setting_and_request() {
    let (_dir, db) = fresh();
    db.connection()
        .unwrap()
        .execute_batch(
            "CREATE TRIGGER fixture_reject_audit BEFORE INSERT ON audit_log
         BEGIN SELECT RAISE(ABORT, 'synthetic failure'); END;",
        )
        .unwrap();
    let id = Uuid::new_v4();
    assert!(db.change_fiscal_policy(id, 1, 5, 1).is_err());
    assert_eq!(db.fiscal_policy().unwrap().version, "1");
    assert_eq!(db.status().unwrap().data_revision, "0");
    let conn = db.connection().unwrap();
    assert_eq!(scalar(&conn, "SELECT count(*) FROM write_requests"), 0);
    conn.execute_batch("DROP TRIGGER fixture_reject_audit")
        .unwrap();
    drop(conn);
    let result = db.change_fiscal_policy(id, 1, 5, 1).unwrap();
    assert_eq!(result.revision, 1);
    assert_eq!(result.fiscal_policy_version, Some(2));
}

#[test]
fn ac01_ac15_calendar_extension_preserves_saved_fiscal_policy_dates_and_references() {
    let dir = tempdir().unwrap();
    let old = v1(dir.path());
    old.execute_batch(
        "INSERT INTO write_requests VALUES (
             2, '1d0a37e9-8ac1-48a6-901f-b3003473a562', zeroblob(32), '2026-07-17T08:00:00+00:00'
         );
         INSERT INTO fiscal_policies VALUES (2, 7, 30, 2);
         INSERT INTO audit_log (revision, action, fiscal_policy_version) VALUES (2, 'fiscal_policy', 2);
         UPDATE data_state SET revision = 2;"
    ).unwrap();
    drop(old);

    let db = Database::open(dir.path()).unwrap();
    let pre_upgrade = names(dir.path()).pop().unwrap();
    assert!(pre_upgrade.starts_with("erp-v0001-r2-"));
    assert_eq!(db.fiscal_policy().unwrap().start_day, 30);
    assert!(matches!(
        db.change_fiscal_policy(Uuid::new_v4(), 2, 7, 30),
        Err(Error::InvalidInput(_))
    ));
    // B.S. 2070 had only 29 days in month 7. The legacy policy can still be
    // restored but this fiscal period needs a defined boundary before posting.
    assert!(matches!(
        run(&db, &request("2013-12-01", "D")),
        Err(Error::FiscalBoundaryUnavailable {
            year: 2070,
            month: 7,
            day: 30
        })
    ));
    assert_eq!(db.status().unwrap().data_revision, "2");

    let within_original_range = run(&db, &request("2026-07-17", "D")).unwrap();
    assert_eq!(within_original_range.event.unwrap().reference, "D-82/0001");
    let recovery = db.restore_snapshot(&pre_upgrade).unwrap();
    assert_eq!(recovery.data_revision, "3");
    let conn = db.connection().unwrap();
    let saved: (String, String, String) = conn
        .query_row(
            "SELECT e.initial_business_date, a.business_date, e.reference
         FROM posted_events e JOIN audit_log a ON a.revision = e.created_revision",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .unwrap();
    assert_eq!(
        saved,
        ("2026-07-17".into(), "2026-07-17".into(), "D-83/0001".into())
    );
    let dates: BusinessDate = saved.0.parse().unwrap();
    assert_eq!(dates.calendars().bs, "2083-04-01");
    drop(conn);
    assert_eq!(db.fiscal_policy().unwrap().start_day, 30);
    assert_eq!(
        run(&db, &request("2026-07-17", "D"))
            .unwrap()
            .event
            .unwrap()
            .reference,
        "D-82/0002",
    );
}

#[test]
fn ac15_rejects_snapshot_with_a_valid_gregorian_date_outside_calendar_coverage() {
    let old_dir = tempdir().unwrap();
    let old = v1(old_dir.path());
    old.execute_batch(
        "UPDATE posted_events SET initial_business_date = '2044-02-29';
         UPDATE audit_log SET business_date = '2044-02-29';",
    )
    .unwrap();
    drop(old);

    let (dir, db) = fresh();
    let name = format!("erp-v0001-r1-{}.sqlite3", Uuid::new_v4());
    // The fixture source is an already closed rollback-journal database.
    fs::copy(
        old_dir.path().join(DATABASE_FILE),
        dir.path().join("backups").join(&name),
    )
    .unwrap();
    assert!(matches!(
        db.restore_snapshot(&name),
        Err(Error::InvalidSnapshot)
    ));
    assert_eq!(db.status().unwrap().data_revision, "0");
    assert_eq!(names(dir.path()), [name]);
}

#[test]
fn ac01_m03_upgrades_v2_with_existing_audit_and_recovers_v2_backup() {
    let dir = tempdir().unwrap();
    let mut connection = v1(dir.path());
    migration::upgrade(
        &mut connection,
        &dir.path().join("backups"),
        &MIGRATIONS[..2],
    )
    .unwrap();
    assert_eq!(migration::verify_image(&connection).unwrap(), 2);
    drop(connection);

    let db = Database::open(dir.path()).unwrap();
    assert_eq!(db.status().unwrap().schema_version, 22);
    assert_eq!(db.status().unwrap().data_revision, "1");
    let legacy = names(dir.path())
        .into_iter()
        .find(|name| name.starts_with("erp-v0002-r1-"))
        .unwrap();
    let backup = open_connection(
        &dir.path().join("backups").join(&legacy),
        OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .unwrap();
    assert_eq!(migration::verify_image(&backup).unwrap(), 2);
    assert_eq!(scalar(&backup, "SELECT count(*) FROM audit_log"), 1);
    drop(backup);
    let recovery = db.restore_snapshot(&legacy).unwrap();
    assert_eq!(recovery.schema_version, 22);
    let (variants, audit) = db.connection().unwrap().query_row(
        "SELECT (SELECT count(*) FROM materials WHERE carton_mode IS NOT NULL), count(*) FROM audit_log WHERE master_id IS NULL",
        [], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)),
    ).unwrap();
    assert_eq!((variants, audit), (2, 1));
    let next = run(&db, &request("2026-07-17", "D")).unwrap();
    assert_eq!(next.event.unwrap().reference, "D-83/0002");
}

#[test]
fn ac01_m03_rebuild_rolls_back_if_migration_fails_late() {
    let dir = tempdir().unwrap();
    let mut connection = v1(dir.path());
    migration::upgrade(
        &mut connection,
        &dir.path().join("backups"),
        &MIGRATIONS[..2],
    )
    .unwrap();
    let broken_sql = concat!(
        include_str!("../../migrations/0003_master_data.sql"),
        " INSERT INTO missing VALUES (1);"
    );
    let migrations = [
        Migration {
            name: MIGRATIONS[0].name,
            sql: MIGRATIONS[0].sql,
        },
        Migration {
            name: MIGRATIONS[1].name,
            sql: MIGRATIONS[1].sql,
        },
        Migration {
            name: MIGRATIONS[2].name,
            sql: broken_sql,
        },
    ];
    assert!(matches!(
        migration::upgrade(&mut connection, &dir.path().join("backups"), &migrations),
        Err(Error::MigrationFailed(_))
    ));
    assert_eq!(migration::verify_image(&connection).unwrap(), 2);
    assert_eq!(revision(&connection).unwrap(), 1);
    assert!(
        names(dir.path())
            .iter()
            .any(|name| name.starts_with("erp-v0002-r1-"))
    );
    assert!(connection.execute("DELETE FROM audit_log", []).is_err());
}

#[test]
fn ac01_ac15_m04_upgrades_populated_schema_3_and_restores_it() {
    use base64::{Engine, engine::general_purpose::STANDARD};
    use serde_json::json;

    let dir = tempdir().unwrap();
    fs::create_dir(dir.path().join("backups")).unwrap();
    let connection = configure(Connection::open(dir.path().join(DATABASE_FILE)).unwrap()).unwrap();
    let legacy = Database {
        connection: Mutex::new(connection),
        directory: dir.path().to_owned(),
        artifacts: super::artifacts::Artifacts::default(),
        _instance_lock: File::create(dir.path().join("instance.lock")).unwrap(),
    };
    migration::upgrade(
        &mut legacy.connection().unwrap(),
        &dir.path().join("backups"),
        &MIGRATIONS[..3],
    )
    .unwrap();
    let mut image = Vec::new();
    let mut encoder = png::Encoder::new(&mut image, 1, 1);
    encoder.set_color(png::ColorType::Rgb);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&[12, 34, 56]).unwrap();
    writer.finish().unwrap();
    let master_request: master::MasterWrite = serde_json::from_value(json!({
        "requestId": Uuid::new_v4(),
        "change": {
            "operation": "create",
            "data": {
                "kind": "article", "articleNumber": "Synthetic Legacy", "sizeRange": "39–43",
                "productionCost": "123.45", "sellingPrice": "150.00", "packingMode": "loose"
            },
            "photo": { "operation": "replace", "pngBase64": STANDARD.encode(image) }
        }
    }))
    .unwrap();
    let article = legacy.write_master(&master_request).unwrap();
    let photo_id = article.photo_id.unwrap();
    let photo = serde_json::to_value(legacy.read_photograph(photo_id).unwrap()).unwrap();
    let previous = run(&legacy, &request("2026-07-17", "D")).unwrap();
    drop(legacy);

    let db = Database::open(dir.path()).unwrap();
    assert_eq!(db.status().unwrap().schema_version, 22);
    assert_eq!(db.status().unwrap().data_revision, "2");
    assert_eq!(db.read_master(article.id).unwrap(), article);
    assert_eq!(db.write_master(&master_request).unwrap(), article);
    assert_eq!(
        serde_json::to_value(db.read_photograph(photo_id).unwrap()).unwrap(),
        photo
    );
    assert_eq!(db.master_history(article.id).unwrap().len(), 1);
    let backup = names(dir.path())
        .into_iter()
        .find(|name| name.starts_with("erp-v0003-r2-"))
        .unwrap();
    let image = open_connection(
        &dir.path().join("backups").join(&backup),
        OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .unwrap();
    assert_eq!(migration::verify_image(&image).unwrap(), 3);
    drop(image);

    let later = run(&db, &request("2026-07-17", "D")).unwrap();
    assert_eq!(later.event.unwrap().reference, "D-83/0002");
    let recovery = db.restore_snapshot(&backup).unwrap();
    assert_eq!(recovery.schema_version, 22);
    assert_eq!(db.status().unwrap().data_revision, "2");
    assert_eq!(db.read_master(article.id).unwrap(), article);
    assert_eq!(
        serde_json::to_value(db.read_photograph(photo_id).unwrap()).unwrap(),
        photo
    );
    let conn = db.connection().unwrap();
    assert_eq!(migration::verify_image(&conn).unwrap(), 22);
    let reference: String = conn
        .query_row("SELECT reference FROM posted_events", [], |row| row.get(0))
        .unwrap();
    assert_eq!(reference, previous.event.unwrap().reference);
}

#[test]
fn ac01_m04_failed_upgrade_keeps_schema_3_and_verified_backup() {
    let dir = tempdir().unwrap();
    fs::create_dir(dir.path().join("backups")).unwrap();
    let mut connection =
        configure(Connection::open(dir.path().join(DATABASE_FILE)).unwrap()).unwrap();
    migration::upgrade(
        &mut connection,
        &dir.path().join("backups"),
        &MIGRATIONS[..3],
    )
    .unwrap();
    let broken = [
        Migration { ..MIGRATIONS[0] },
        Migration { ..MIGRATIONS[1] },
        Migration { ..MIGRATIONS[2] },
        Migration {
            name: "opening_inventory",
            sql: concat!(
                include_str!("../../migrations/0004_opening_inventory.sql"),
                " INSERT INTO missing VALUES (1);"
            ),
        },
    ];
    assert!(matches!(
        migration::upgrade(&mut connection, &dir.path().join("backups"), &broken),
        Err(Error::MigrationFailed(_))
    ));
    assert_eq!(migration::verify_image(&connection).unwrap(), 3);
    assert_eq!(scalar(&connection, "SELECT count(*) FROM materials"), 2);
    assert_eq!(names(dir.path()).len(), 1);
}

#[test]
fn ac01_ac15_m05_migrates_populated_schema_4_and_recovers_after_failed_ddl() {
    use serde_json::json;

    let dir = tempdir().unwrap();
    let backups = dir.path().join("backups");
    fs::create_dir(&backups).unwrap();
    let connection = configure(Connection::open(dir.path().join(DATABASE_FILE)).unwrap()).unwrap();
    let legacy = Database {
        connection: Mutex::new(connection),
        directory: dir.path().to_owned(),
        artifacts: super::artifacts::Artifacts::default(),
        _instance_lock: File::create(dir.path().join("instance.lock")).unwrap(),
    };
    migration::upgrade(
        &mut legacy.connection().unwrap(),
        &backups,
        &MIGRATIONS[..4],
    )
    .unwrap();

    let carton = "00000000-0000-4000-8000-000000000002";
    let unit = "00000000-0000-4000-8000-000000000001";
    let mut input = json!({
        "requestId": Uuid::new_v4(), "businessDate": "2026-07-17", "allowBackdate": true,
        "change": {"operation":"open", "lines":[{
            "kind":"stock", "count":{"kind":"material", "materialId":carton, "unitId":unit, "quantity":"1.125"}
        }]}
    });
    let write = |db: &Database, input: &serde_json::Value| {
        db.write_opening_inventory(&serde_json::from_value(input.clone()).unwrap())
            .unwrap()
    };
    let opening = write(&legacy, &input);
    input["requestId"] = json!(Uuid::new_v4());
    input["change"] = json!({
        "operation":"correctOpening", "eventId":opening.event_id, "expectedRevision":opening.revision,
        "reason":"Synthetic opening recount", "line":{
            "kind":"stock", "count":{"kind":"material", "materialId":carton, "unitId":unit, "quantity":"2.5"}
        }
    });
    let corrected = write(&legacy, &input);
    assert_eq!(opening.reference, corrected.reference);
    let view = |db: &Database| {
        let query = json!({"target":{"kind":"material", "materialId":carton}});
        serde_json::to_value(
            db.inventory_stock(serde_json::from_value(query).unwrap())
                .unwrap(),
        )
        .unwrap()
    };
    let prior = view(&legacy);
    {
        let mut conn = legacy.connection().unwrap();
        let broken = [
            Migration { ..MIGRATIONS[0] },
            Migration { ..MIGRATIONS[1] },
            Migration { ..MIGRATIONS[2] },
            Migration { ..MIGRATIONS[3] },
            Migration {
                name: "production",
                sql: concat!(
                    include_str!("../../migrations/0005_production.sql"),
                    " INSERT INTO missing VALUES (1);",
                ),
            },
        ];
        assert!(matches!(
            migration::upgrade(&mut conn, &backups, &broken),
            Err(Error::MigrationFailed(_))
        ));
        assert_eq!(migration::verify_image(&conn).unwrap(), 4);
        assert_eq!(scalar(&conn, "SELECT count(*) FROM inventory_movements"), 2);
    }
    assert_eq!(view(&legacy), prior);
    drop(legacy);

    let db = Database::open(dir.path()).unwrap();
    assert_eq!(db.status().unwrap().schema_version, 22);
    assert_eq!(view(&db), prior);
    assert_eq!(write(&db, &input), corrected);
    let backup = names(dir.path())
        .into_iter()
        .find(|name| name.starts_with("erp-v0004-r2-"))
        .unwrap();
    let image = open_connection(&backups.join(&backup), OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    assert_eq!(migration::verify_image(&image).unwrap(), 4);
    drop(image);
    db.restore_snapshot(&backup).unwrap();
    assert_eq!(view(&db), prior);
    assert_eq!(
        migration::verify_image(&db.connection().unwrap()).unwrap(),
        22
    );
}

#[test]
fn ac01_ac15_m06_upgrades_and_restores_populated_m05_database() {
    use serde_json::json;

    let dir = tempdir().unwrap();
    let backups = dir.path().join("backups");
    fs::create_dir(&backups).unwrap();
    let mut connection =
        configure(Connection::open(dir.path().join(DATABASE_FILE)).unwrap()).unwrap();
    migration::upgrade(&mut connection, &backups, &MIGRATIONS[..5]).unwrap();
    let legacy = Database {
        connection: Mutex::new(connection),
        directory: dir.path().to_owned(),
        artifacts: super::artifacts::Artifacts::default(),
        _instance_lock: File::create(dir.path().join("instance.lock")).unwrap(),
    };
    let create = |data| {
        legacy
            .write_master(
                &serde_json::from_value(json!({
                    "requestId": Uuid::new_v4(), "change": {"operation":"create", "data":data},
                }))
                .unwrap(),
            )
            .unwrap()
            .id
    };
    let article = create(
        json!({"kind":"article","articleNumber":"Synthetic 5","sizeRange":"39–43",
        "productionCost":"750","sellingPrice":"950"}),
    );
    let colour = create(json!({"kind":"colour","articleId":article,"name":"Synthetic white"}));
    let request = serde_json::from_value(json!({
        "requestId": Uuid::new_v4(), "businessDate":"2026-07-17", "allowBackdate": true,
        "change": {"operation":"open", "lines":[{
            "kind":"stock", "count":{"kind":"material",
                "materialId":"00000000-0000-4000-8000-000000000002",
                "unitId":"00000000-0000-4000-8000-000000000001","quantity":"25"}
        }]}
    }))
    .unwrap();
    legacy.write_opening_inventory(&request).unwrap();
    let produce = serde_json::from_value(json!({
        "requestId":Uuid::new_v4(), "expectedDataRevision":"3","allowBackdate":true,
        "draft":{"department":"shoe","businessDate":"2026-07-18",
            "change":{"operation":"post","lines":[{"articleId":article,"colourId":colour,"pairs":"210"}]}}
    })).unwrap();
    let receipt = legacy.write_production(&produce).unwrap();
    let view = |db: &Database| {
        serde_json::to_value(
            db.inventory_stock(
                serde_json::from_value(json!({"target":{"kind":"finished","colourId":colour}}))
                    .unwrap(),
            )
            .unwrap(),
        )
        .unwrap()
    };
    let before = view(&legacy);
    assert_eq!(before["packedCartons"], "10");
    assert_eq!(before["quantity"]["unpackedPairs"], "10");
    {
        let mut connection = legacy.connection().unwrap();
        let mut broken = MIGRATIONS[..5]
            .iter()
            .map(|migration| Migration {
                name: migration.name,
                sql: migration.sql,
            })
            .collect::<Vec<_>>();
        broken.push(Migration {
            name: "dispatch",
            sql: concat!(
                include_str!("../../migrations/0006_dispatch.sql"),
                " INSERT INTO missing VALUES (1);"
            ),
        });
        assert!(matches!(
            migration::upgrade(&mut connection, &backups, &broken),
            Err(Error::MigrationFailed(_))
        ));
        assert_eq!(migration::verify_image(&connection).unwrap(), 5);
        assert_eq!(
            scalar(
                &connection,
                "SELECT count(*) FROM production_stock_movements"
            ),
            2
        );
    }
    assert_eq!(view(&legacy), before);
    drop(legacy);

    let db = Database::open(dir.path()).unwrap();
    assert_eq!(db.status().unwrap().schema_version, 22);
    assert_eq!(view(&db), before);
    assert_eq!(db.write_production(&produce).unwrap(), receipt);
    let backup = names(dir.path())
        .into_iter()
        .find(|name| name.starts_with("erp-v0005-r4-"))
        .unwrap();
    let image = open_connection(&backups.join(&backup), OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    assert_eq!(migration::verify_image(&image).unwrap(), 5);
    drop(image);
    db.restore_snapshot(&backup).unwrap();
    assert_eq!(view(&db), before);
    assert_eq!(
        migration::verify_image(&db.connection().unwrap()).unwrap(),
        22
    );
}

#[test]
fn ac01_ac15_m07_upgrades_populated_m06_and_replays_legacy_dispatch() {
    use serde_json::json;

    let dir = tempdir().unwrap();
    let backups = dir.path().join("backups");
    fs::create_dir(&backups).unwrap();
    let mut connection =
        configure(Connection::open(dir.path().join(DATABASE_FILE)).unwrap()).unwrap();
    migration::upgrade(&mut connection, &backups, &MIGRATIONS[..6]).unwrap();
    let legacy = Database {
        connection: Mutex::new(connection),
        directory: dir.path().to_owned(),
        artifacts: super::artifacts::Artifacts::default(),
        _instance_lock: File::create(dir.path().join("instance.lock")).unwrap(),
    };
    let create = |data| {
        legacy
            .write_master(
                &serde_json::from_value(json!({
                    "requestId": Uuid::new_v4(), "change": {"operation":"create","data":data}
                }))
                .unwrap(),
            )
            .unwrap()
            .id
    };
    let article = create(
        json!({"kind":"article","articleNumber":"Synthetic 6","sizeRange":"39–43",
        "productionCost":"750","sellingPrice":"950"}),
    );
    let colour = create(json!({"kind":"colour","articleId":article,"name":"Synthetic white"}));
    let location = create(json!({"kind":"location","name":"Synthetic M06 collection"}));
    let customer = create(
        json!({"kind":"customer","name":"Synthetic M06 buyer","pan":"000000001",
        "collectionLocationId":location}),
    );
    legacy.write_opening_inventory(&serde_json::from_value(json!({
        "requestId":Uuid::new_v4(),"businessDate":"2026-07-17","allowBackdate":true,
        "change":{"operation":"open","lines":[
            {"kind":"customer","customerId":customer,"amount":"100"},
            {"kind":"stock","count":{"kind":"finished","articleId":article,"colourId":colour,
                "packedCartons":"1","unpackedPairs":"1","damagedPairs":"0"}}]}
    })).unwrap()).unwrap();
    let payload: dispatch::DispatchWrite = serde_json::from_value(json!({
        "requestId":Uuid::new_v4(),"expectedDataRevision":"5","allowBackdate":true,
        "draft":{"businessDate":"2026-07-18","customerId":customer,
            "lines":[{"articleId":article,"colourId":colour,"cartons":"0","loosePairs":"1"}]}
    }))
    .unwrap();
    let request = EventRequest {
        request_id: payload.request_id,
        business_date: payload.draft.business_date.parse().unwrap(),
        allow_backdate: true,
        action: EventAction::Post {
            prefix: ReferencePrefix::new("D").unwrap(),
        },
        payload: &payload,
    };
    let original = legacy
        .write_event(&request, |tx, receipt, _| {
            let revision = receipt.revision;
            tx.execute(
                "INSERT INTO dispatches VALUES (?1, ?2, NULL, 1, 1, 95000, 75000, 0, 0)",
                params![revision, customer.to_string()],
            )?;
            tx.execute(
                "INSERT INTO dispatch_lines (
                revision, position, article_id, colour_id, pairs_per_carton, carton_material_id,
                cartons, loose_pairs, selling_price_paisa, estimated_cost_paisa, price_source,
                cost_source, archived_variant
            ) VALUES (?1, 1, ?2, ?3, 20, '00000000-0000-4000-8000-000000000002',
                      0, 1, 95000, 75000, 'catalogue', 'catalogue', 0)",
                params![revision, article.to_string(), colour.to_string()],
            )?;
            tx.execute(
                "INSERT INTO dispatch_stock_movements VALUES (?1, ?2, 0, -1, 0)",
                params![revision, colour.to_string()],
            )?;
            tx.execute(
                "INSERT INTO dispatch_obligations VALUES (?1, ?2, 95000)",
                params![revision, customer.to_string()],
            )?;
            Ok(())
        })
        .unwrap()
        .event
        .unwrap();
    let broken = MIGRATIONS[..6]
        .iter()
        .map(|migration| Migration {
            name: migration.name,
            sql: migration.sql,
        })
        .chain([Migration {
            name: "customer_accounting",
            sql: concat!(
                include_str!("../../migrations/0007_customer_accounting.sql"),
                " INSERT INTO missing VALUES (1);"
            ),
        }])
        .collect::<Vec<_>>();
    {
        let mut connection = legacy.connection().unwrap();
        assert!(matches!(
            migration::upgrade(&mut connection, &backups, &broken),
            Err(Error::MigrationFailed(_))
        ));
        assert_eq!(migration::verify_image(&connection).unwrap(), 6);
        assert_eq!(
            scalar(&connection, "SELECT count(*) FROM dispatch_obligations"),
            1
        );
    }
    drop(legacy);

    let db = Database::open(dir.path()).unwrap();
    assert_eq!(db.status().unwrap().schema_version, 22);
    let replay = db.write_dispatch(&payload).unwrap();
    assert_eq!(replay.event_id, original.event_id);
    assert_eq!(replay.reference, original.reference);
    let account = db.customer_account(customer).unwrap();
    assert_eq!(account.outstanding.paisa(), 105_000);
    assert_eq!(account.actual_cash.paisa(), 0);
    assert_eq!(account.realised_margin.known.paisa(), 0);
    let receipt = serde_json::from_value(json!({
        "requestId":Uuid::new_v4(),"expectedDataRevision":"6","allowBackdate":true,
        "draft":{"businessDate":"2026-07-19","customerId":customer,"cash":"575",
            "method":"Synthetic transfer","allocation":{"mode":"fifo"}}
    }))
    .unwrap();
    let posted = db.write_customer_receipt(&receipt).unwrap();
    let result = db.customer_receipt(posted.event_id).unwrap();
    assert_eq!(result.accounting.realised_margin.known.paisa(), 10_000);
    assert_eq!(
        result.accounting.realised_margin.unknown_cash.paisa(),
        10_000
    );
    let old = names(dir.path())
        .into_iter()
        .find(|name| name.starts_with("erp-v0006-r6-"))
        .unwrap();
    assert_eq!(
        migration::verify_image(
            &open_connection(&backups.join(&old), OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap()
        )
        .unwrap(),
        6
    );
    db.restore_snapshot(&old).unwrap();
    assert_eq!(db.status().unwrap().schema_version, 22);
    assert_eq!(
        db.customer_account(customer).unwrap().outstanding.paisa(),
        105_000
    );
    assert_eq!(
        db.write_customer_receipt(&receipt).unwrap().reference,
        "P-83/0002"
    );
}

#[test]
fn ac01_ac15_m07e_upgrades_and_restores_schema_7_receipt_history() {
    use serde_json::json;

    let dir = tempdir().unwrap();
    let backups = dir.path().join("backups");
    fs::create_dir(&backups).unwrap();
    let mut connection =
        configure(Connection::open(dir.path().join(DATABASE_FILE)).unwrap()).unwrap();
    migration::upgrade(&mut connection, &backups, &MIGRATIONS[..7]).unwrap();
    let legacy = Database {
        connection: Mutex::new(connection),
        directory: dir.path().to_owned(),
        artifacts: super::artifacts::Artifacts::default(),
        _instance_lock: File::create(dir.path().join("instance.lock")).unwrap(),
    };
    let create = |data| {
        legacy
            .write_master(
                &serde_json::from_value(json!({
                    "requestId": Uuid::new_v4(), "change":{"operation":"create","data":data}
                }))
                .unwrap(),
            )
            .unwrap()
            .id
    };
    let location = create(json!({"kind":"location","name":"Synthetic audit upgrade"}));
    let customer = create(json!({
        "kind":"customer","name":"Synthetic audit buyer","pan":"000000008",
        "collectionLocationId":location
    }));
    let input: accounting::ReceiptWrite = serde_json::from_value(json!({
        "requestId": Uuid::new_v4(), "expectedDataRevision":"2","allowBackdate":true,
        "draft":{"businessDate":"2026-07-18","customerId":customer,"cash":"60",
            "method":"Synthetic cash"}
    }))
    .unwrap();
    let original = legacy
        .write_event(
            &EventRequest {
                request_id: input.request_id,
                business_date: input.draft.business_date.parse().unwrap(),
                allow_backdate: true,
                action: EventAction::Post {
                    prefix: ReferencePrefix::new("P").unwrap(),
                },
                payload: &input,
            },
            |tx, receipt, _| {
                tx.execute(
            "INSERT INTO customer_receipts VALUES (?1, ?2, 6000, 'Synthetic cash', NULL, 'fifo')",
            params![receipt.revision, customer.to_string()],
        )?;
                Ok(())
            },
        )
        .unwrap()
        .event
        .unwrap();
    drop(legacy);

    let db = Database::open(dir.path()).unwrap();
    assert_eq!(db.status().unwrap().schema_version, 22);
    assert_eq!(
        db.write_customer_receipt(&input).unwrap().event_id,
        original.event_id
    );
    let check = |db: &Database| {
        let connection = db.connection().unwrap();
        assert_eq!(
            scalar(&connection, "SELECT count(*) FROM customer_receipt_audit"),
            1
        );
        assert_eq!(
            scalar(
                &connection,
                "SELECT json_extract(snapshot, '$.cashPaisa') FROM customer_receipt_audit"
            ),
            6000
        );
        assert_eq!(migration::verify_image(&connection).unwrap(), 22);
    };
    check(&db);
    let old = names(dir.path())
        .into_iter()
        .find(|name| name.starts_with("erp-v0007-r3-"))
        .unwrap();
    let recovery = db.restore_snapshot(&old).unwrap();
    assert_eq!(recovery.schema_version, 22);
    check(&db);
    assert_eq!(
        db.write_customer_receipt(&input).unwrap().reference,
        "P-83/0001"
    );
}

#[test]
fn ac01_ac15_m08a_upgrades_and_restores_sealed_schema_8_receipt_and_allocation() {
    use serde_json::json;

    let dir = tempdir().unwrap();
    let backups = dir.path().join("backups");
    fs::create_dir(&backups).unwrap();
    let mut connection =
        configure(Connection::open(dir.path().join(DATABASE_FILE)).unwrap()).unwrap();
    migration::upgrade(&mut connection, &backups, &MIGRATIONS[..8]).unwrap();
    let legacy = Database {
        connection: Mutex::new(connection),
        directory: dir.path().to_owned(),
        artifacts: super::artifacts::Artifacts::default(),
        _instance_lock: File::create(dir.path().join("instance.lock")).unwrap(),
    };
    let create = |data| {
        legacy
            .write_master(
                &serde_json::from_value(json!({
                    "requestId":Uuid::new_v4(),"change":{"operation":"create","data":data}
                }))
                .unwrap(),
            )
            .unwrap()
            .id
    };
    let location = create(json!({"kind":"location","name":"Synthetic schema 8 upgrade"}));
    let customer = create(
        json!({"kind":"customer","name":"Synthetic buyer","pan":"000000001",
        "collectionLocationId":location}),
    );
    let due = legacy
        .write_opening_inventory(
            &serde_json::from_value(json!({
                "requestId":Uuid::new_v4(),"businessDate":"2026-07-17","allowBackdate":true,
                "change":{"operation":"open","lines":[{"kind":"customer","customerId":customer,
                    "amount":"100","historicalCost":"50"}]}
            }))
            .unwrap(),
        )
        .unwrap();
    let posted = legacy
        .write_customer_receipt(
            &serde_json::from_value(json!({
                "requestId":Uuid::new_v4(),"expectedDataRevision":"3","allowBackdate":true,
                "draft":{"businessDate":"2026-07-18","customerId":customer,"cash":"60",
                    "method":"Synthetic transfer","allocation":{"mode":"manual","lines":[
                        {"obligationId":due.event_id,"cash":"60","waiver":"0"}
                    ]}}
            }))
            .unwrap(),
        )
        .unwrap();
    let baseline = |db: &Database| -> String {
        db.connection()
            .unwrap()
            .query_row("SELECT snapshot FROM customer_receipt_audit", [], |row| {
                row.get(0)
            })
            .unwrap()
    };
    let original = baseline(&legacy);
    assert_eq!(
        migration::verify_image(&legacy.connection().unwrap()).unwrap(),
        8
    );
    drop(legacy);

    let db = Database::open(dir.path()).unwrap();
    let check = || {
        assert_eq!(db.status().unwrap().schema_version, 22);
        assert_eq!(baseline(&db), original);
        let record = db.customer_receipt(posted.event_id).unwrap();
        assert_eq!(record.posting, posted);
        assert_eq!(record.accounting.allocations[0].obligation_id, due.event_id);
        assert_eq!(
            record.accounting.allocations[0]
                .realised_margin
                .unwrap()
                .paisa(),
            3000
        );
        assert!(
            db.receipt_metadata_history(posted.event_id)
                .unwrap()
                .is_empty()
        );
    };
    check();
    let snapshot = names(dir.path())
        .into_iter()
        .find(|name| name.starts_with("erp-v0008-r4-"))
        .unwrap();
    let recovery = db.restore_snapshot(&snapshot).unwrap();
    assert_eq!(recovery.schema_version, 22);
    check();
}

#[test]
fn ac01_ac14_m09a_preserves_schema_10_on_rollback_and_upgrade() {
    use serde_json::json;

    let dir = tempdir().unwrap();
    let backups = dir.path().join("backups");
    fs::create_dir(&backups).unwrap();
    let mut connection =
        configure(Connection::open(dir.path().join(DATABASE_FILE)).unwrap()).unwrap();
    migration::upgrade(&mut connection, &backups, &MIGRATIONS[..10]).unwrap();
    let legacy = Database {
        connection: Mutex::new(connection),
        directory: dir.path().to_owned(),
        artifacts: super::artifacts::Artifacts::default(),
        _instance_lock: File::create(dir.path().join("instance.lock")).unwrap(),
    };
    let create = |data| {
        legacy
            .write_master(
                &serde_json::from_value(json!({
                    "requestId": Uuid::new_v4(), "change": { "operation": "create", "data": data }
                }))
                .unwrap(),
            )
            .unwrap()
            .id
    };
    let article = create(json!({
        "kind": "article", "articleNumber": "Synthetic M08 article", "sizeRange": "39–43",
        "productionCost": "750", "sellingPrice": "950"
    }));
    let colour = create(json!({"kind": "colour", "articleId": article, "name": "Blue"}));
    let posted = legacy
        .write_production(
            &serde_json::from_value(json!({
                "requestId": Uuid::new_v4(), "expectedDataRevision": "2", "allowBackdate": true,
                "draft": {
                    "department": "upper", "businessDate": "2026-07-18",
                    "change": { "operation": "post", "lines": [
                        {"articleId": article, "colourId": colour, "pairs": "12"}
                    ]}
                }
            }))
            .unwrap(),
        )
        .unwrap();
    let posted_revision = parse_revision(&posted.revision).unwrap();
    let original = |db: &Database| {
        serde_json::to_value(
            db.production_history(
                serde_json::from_value(json!({
                    "department": "upper", "eventId": posted.event_id, "includeHistory": true
                }))
                .unwrap(),
            )
            .unwrap(),
        )
        .unwrap()
    };
    let preserved = original(&legacy);
    let mut connection = legacy.connection.into_inner().unwrap();
    let broken_sql = concat!(
        include_str!("../../migrations/0011_department_wages.sql"),
        "\nINSERT INTO missing_table VALUES (1);",
    );
    let mut broken = MIGRATIONS[..10]
        .iter()
        .map(|migration| Migration {
            name: migration.name,
            sql: migration.sql,
        })
        .collect::<Vec<_>>();
    broken.push(Migration {
        name: MIGRATIONS[10].name,
        sql: broken_sql,
    });
    assert!(matches!(
        migration::upgrade(&mut connection, &backups, &broken),
        Err(Error::MigrationFailed(_))
    ));
    assert_eq!(migration::verify_image(&connection).unwrap(), 10);
    assert_eq!(revision(&connection).unwrap(), posted_revision);
    assert_eq!(
        scalar(
            &connection,
            "SELECT count(*) FROM sqlite_schema WHERE name LIKE 'wage_%'"
        ),
        0
    );
    assert_eq!(
        write::receipt(&connection, posted_revision)
            .unwrap()
            .event
            .unwrap()
            .event_id,
        posted.event_id
    );
    let prior = names(dir.path())
        .into_iter()
        .find(|name| name.starts_with("erp-v0010-r3-"))
        .unwrap();
    drop(connection);
    drop(legacy._instance_lock);

    let db = Database::open(dir.path()).unwrap();
    assert_eq!(db.status().unwrap().schema_version, 22);
    assert_eq!(original(&db), preserved);
    let read_wages = |db: &Database| {
        db.wage_department_summary(
            serde_json::from_value(json!({
                "department": "upper", "period": {}
            }))
            .unwrap(),
        )
        .unwrap()
    };
    assert_eq!(read_wages(&db).unsettled_pairs.pairs(), 12);
    let settlement = db
        .write_wage(
            &serde_json::from_value(json!({
                "requestId": Uuid::new_v4(), "expectedDataRevision": "3", "allowBackdate": true,
                "confirmed": true,
                "draft": { "businessDate": "2026-07-18", "change": {
                    "operation": "settle", "department": "upper",
                    "selection": { "mode": "records", "eventIds": [posted.event_id] }
                }}
            }))
            .unwrap(),
        )
        .unwrap();
    assert_eq!(read_wages(&db).settled_pairs.pairs(), 12);
    let restored = db.restore_snapshot(&prior).unwrap();
    assert_eq!(restored.schema_version, 22);
    assert_eq!(db.status().unwrap().data_revision, "3");
    assert_eq!(original(&db), preserved);
    assert_eq!(read_wages(&db).unsettled_pairs.pairs(), 12);
    assert!(db.wage_settlement_record(settlement.event_id).is_err());
}

#[test]
fn ac01_ac15_m10a_upgrades_and_restores_populated_schema_11() {
    use serde_json::{json, to_value};

    let dir = tempdir().unwrap();
    let backups = dir.path().join("backups");
    fs::create_dir(&backups).unwrap();
    let mut connection =
        configure(Connection::open(dir.path().join(DATABASE_FILE)).unwrap()).unwrap();
    migration::upgrade(&mut connection, &backups, &MIGRATIONS[..11]).unwrap();
    let legacy = Database {
        connection: Mutex::new(connection),
        directory: dir.path().to_owned(),
        artifacts: super::artifacts::Artifacts::default(),
        _instance_lock: File::create(dir.path().join("instance.lock")).unwrap(),
    };
    let supplier = legacy.write_master(&serde_json::from_value(json!({
        "requestId": Uuid::new_v4(), "change": {"operation":"create",
            "data":{"kind":"supplier","name":"Synthetic schema 11 supplier","supplierType":"individual"}}
    })).unwrap()).unwrap().id;
    let boxed = "00000000-0000-4000-8000-000000000002";
    let units = "00000000-0000-4000-8000-000000000001";
    let opening = legacy.write_opening_inventory(&serde_json::from_value(json!({
        "requestId":Uuid::new_v4(), "businessDate":"2026-07-18", "allowBackdate":true,
        "change":{"operation":"open","lines":[
            {"kind":"supplier","supplierId":supplier,"amount":"50000"},
            {"kind":"stock","count":{"kind":"material","materialId":boxed,"unitId":units,"quantity":"100"}}
        ]}
    })).unwrap()).unwrap();
    let wage = serde_json::from_value(json!({
        "requestId":Uuid::new_v4(), "expectedDataRevision":opening.revision, "confirmed":true,"allowBackdate":true,
        "draft":{"businessDate":"2026-07-20","change":{"operation":"payment","department":"packing",
            "payment":{"amount":"123.45","paymentType":"ordinary"}}}
    })).unwrap();
    let wage_post = legacy.write_wage(&wage).unwrap();
    let preserved = to_value(legacy.wage_payment_record(wage_post.event_id).unwrap()).unwrap();
    let create = |data| {
        legacy
            .write_master(
                &serde_json::from_value(json!({
                    "requestId":Uuid::new_v4(), "change":{"operation":"create","data":data}
                }))
                .unwrap(),
            )
            .unwrap()
            .id
    };
    let article = create(
        json!({"kind":"article","articleNumber":"M10E-M09","sizeRange":"39–43",
        "productionCost":"70","sellingPrice":"100"}),
    );
    let colour =
        create(json!({"kind":"colour","articleId":article,"name":"Synthetic migration blue"}));
    let production = legacy.write_production(&serde_json::from_value(json!({
        "requestId": Uuid::new_v4(), "expectedDataRevision":legacy.status().unwrap().data_revision, "allowBackdate":true,
        "draft":{"businessDate":"2026-07-20","department":"upper","change":{
            "operation":"post","lines":[{"articleId":article,"colourId":colour,"pairs":"45"}]
        }}
    })).unwrap()).unwrap();
    let coverage = legacy.write_wage(&serde_json::from_value(json!({
        "requestId": Uuid::new_v4(), "expectedDataRevision":production.revision, "allowBackdate":true, "confirmed":true,
        "draft":{"businessDate":"2026-07-21","change":{"operation":"settle","department":"upper",
            "selection":{"mode":"records","eventIds":[production.event_id]}}}
    })).unwrap()).unwrap();
    let coverage_record =
        |db: &Database| to_value(db.wage_settlement_record(coverage.event_id).unwrap()).unwrap();
    let original_coverage = coverage_record(&legacy);
    let baseline = legacy.create_snapshot().unwrap();
    assert_eq!(baseline.schema_version, 11);
    let mut connection = legacy.connection.into_inner().unwrap();
    let broken_sql = concat!(
        include_str!("../../migrations/0012_supplier_materials.sql"),
        "\nINSERT INTO missing_m10_fixture_table VALUES (1);",
    );
    let mut broken = MIGRATIONS[..11]
        .iter()
        .map(|m| Migration {
            name: m.name,
            sql: m.sql,
        })
        .collect::<Vec<_>>();
    broken.push(Migration {
        name: MIGRATIONS[11].name,
        sql: broken_sql,
    });
    assert!(matches!(
        migration::upgrade(&mut connection, &backups, &broken),
        Err(Error::MigrationFailed(_))
    ));
    assert_eq!(migration::verify_image(&connection).unwrap(), 11);
    assert_eq!(
        revision(&connection).unwrap().to_string(),
        baseline.data_revision
    );
    assert_eq!(
        scalar(
            &connection,
            "SELECT count(*) FROM sqlite_schema WHERE name='supplier_material_writes'"
        ),
        0
    );
    assert!(
        names(dir.path())
            .iter()
            .filter(|name| name.starts_with(&format!("erp-v0011-r{}-", baseline.data_revision)))
            .count()
            >= 2
    );
    drop(connection);
    drop(legacy._instance_lock);
    let db = Database::open(dir.path()).unwrap();
    assert_eq!(db.status().unwrap().schema_version, 22);
    assert_eq!(
        to_value(db.wage_payment_record(wage_post.event_id).unwrap()).unwrap(),
        preserved
    );
    assert_eq!(db.write_wage(&wage).unwrap(), wage_post);
    assert_eq!(coverage_record(&db), original_coverage);
    let balance = || {
        db.supplier_balance(serde_json::from_value(json!({"supplierId":supplier})).unwrap())
            .unwrap()
    };
    assert_eq!(balance().outstanding.paisa(), 5_000_000);
    assert_eq!(balance().actual_cash_paid.paisa(), 0);
    let stock = || {
        to_value(
            db.inventory_stock(
                serde_json::from_value(json!({"target":{"kind":"material","materialId":boxed}}))
                    .unwrap(),
            )
            .unwrap(),
        )
        .unwrap()
    };
    assert_eq!(stock()["quantity"]["quantity"], "100.000000");
    db.write_supplier_material(&serde_json::from_value(json!({
        "requestId":Uuid::new_v4(),"expectedDataRevision":baseline.data_revision,"allowBackdate":true,
        "draft":{"businessDate":"2026-07-21","change":{"operation":"post","transaction":{
            "kind":"purchase","supplierId":supplier,"pricing":{"mode":"totalOnly","total":"3"},
            "lines":[{"materialId":boxed,"unitId":units,"quantity":"1"}]
        }}}
    })).unwrap()).unwrap();
    assert_eq!(balance().outstanding.paisa(), 5_000_300);
    assert_eq!(stock()["quantity"]["quantity"], "101.000000");
    db.restore_snapshot(&baseline.name).unwrap();
    assert_eq!(db.status().unwrap().schema_version, 22);
    assert_eq!(db.status().unwrap().data_revision, baseline.data_revision);
    assert_eq!(
        to_value(db.wage_payment_record(wage_post.event_id).unwrap()).unwrap(),
        preserved
    );
    assert_eq!(balance().outstanding.paisa(), 5_000_000);
    assert_eq!(stock()["quantity"]["quantity"], "100.000000");
    assert_eq!(coverage_record(&db), original_coverage);
}

#[test]
fn ac01_ac15_m14b_upgrades_and_restores_populated_schema_12() {
    use serde_json::{json, to_value};

    let directory = tempdir().unwrap();
    let backups = directory.path().join("backups");
    fs::create_dir(&backups).unwrap();
    let mut connection =
        configure(Connection::open(directory.path().join(DATABASE_FILE)).unwrap()).unwrap();
    migration::upgrade(&mut connection, &backups, &MIGRATIONS[..12]).unwrap();
    let legacy = Database {
        connection: Mutex::new(connection),
        directory: directory.path().to_owned(),
        artifacts: artifacts::Artifacts::default(),
        _instance_lock: File::create(directory.path().join("instance.lock")).unwrap(),
    };
    let create = |data| {
        legacy
            .write_master(
                &serde_json::from_value(json!({
                    "requestId": Uuid::new_v4(), "change": {"operation": "create", "data": data}
                }))
                .unwrap(),
            )
            .unwrap()
            .id
    };
    let location = create(json!({"kind":"location","name":"Synthetic migration location"}));
    let customer = create(
        json!({"kind":"customer","name":"Synthetic migration buyer","pan":"012345678",
        "collectionLocationId":location}),
    );
    let article = create(
        json!({"kind":"article","articleNumber":"M14","sizeRange":"39–43",
        "productionCost":"70","sellingPrice":"100"}),
    );
    let colour =
        create(json!({"kind":"colour","articleId":article,"name":"Synthetic migration blue"}));
    legacy
        .write_opening_inventory(
            &serde_json::from_value(json!({
                "requestId":Uuid::new_v4(), "businessDate":"2026-07-16", "allowBackdate":true,
                "change":{"operation":"open","lines":[{"kind":"stock","count":{
                    "kind":"finished","articleId":article,"colourId":colour,
                    "packedCartons":"1","unpackedPairs":"10","damagedPairs":"0"
                }}]}
            }))
            .unwrap(),
        )
        .unwrap();
    let original = legacy.write_dispatch(&serde_json::from_value(json!({
        "requestId":Uuid::new_v4(),"expectedDataRevision":legacy.status().unwrap().data_revision,"allowBackdate":true,
        "draft":{"businessDate":"2026-07-18","customerId":customer,"lines":[
            {"articleId":article,"colourId":colour,"cartons":"0","loosePairs":"5"}]}
    })).unwrap()).unwrap();
    let original_record = to_value(legacy.dispatch_record(original.event_id).unwrap()).unwrap();
    let pre_upgrade = legacy.create_snapshot().unwrap();
    assert_eq!(pre_upgrade.schema_version, 12);
    drop(legacy);

    let mut connection =
        configure(Connection::open(directory.path().join(DATABASE_FILE)).unwrap()).unwrap();
    migration::upgrade(&mut connection, &backups, &MIGRATIONS[..13]).unwrap();
    let db = Database {
        connection: Mutex::new(connection),
        directory: directory.path().to_owned(),
        artifacts: artifacts::Artifacts::default(),
        _instance_lock: File::create(directory.path().join("instance.lock")).unwrap(),
    };
    assert_eq!(db.status().unwrap().schema_version, 13);
    assert_eq!(
        to_value(db.dispatch_record(original.event_id).unwrap()).unwrap(),
        original_record
    );
    let draft = json!({
        "dispatchId":original.event_id,"expectedDispatchRevision":original.revision,
        "businessDate":"2026-07-16","reason":"Checked synthetic shipment date",
        "lines":[{"priorPosition":1,"line":{"articleId":article,"colourId":colour,
            "cartons":"0","loosePairs":"4"}}]
    });
    let preview = db
        .preview_dispatch_edit(&serde_json::from_value(draft.clone()).unwrap())
        .unwrap();
    let write = serde_json::from_value(json!({
        "requestId":Uuid::new_v4(),"origin":preview.origin,"expectedDataRevision":preview.data_revision,
        "review":preview.review,"confirmEstimatedCost":false,"confirmArchivedStock":false,
        "stockShortages":[],"cartonShortages":[],"draft":draft
    })).unwrap();
    let revised = db.write_dispatch_edit(&write).unwrap();
    assert_eq!(revised.reference, original.reference);
    let edited = db.dispatch_record(original.event_id).unwrap();
    assert_eq!(edited.source.business_date, "2026-07-16");
    assert_eq!(edited.totals.revenue.paisa(), 40_000);
    let snapshot = db.create_snapshot().unwrap();
    assert_eq!(snapshot.schema_version, 13);
    drop(db);
    let mut connection =
        configure(Connection::open(directory.path().join(DATABASE_FILE)).unwrap()).unwrap();
    migration::upgrade(&mut connection, &backups, &MIGRATIONS[..14]).unwrap();
    let db = Database {
        connection: Mutex::new(connection),
        directory: directory.path().to_owned(),
        artifacts: artifacts::Artifacts::default(),
        _instance_lock: File::create(directory.path().join("instance.lock")).unwrap(),
    };
    let payment = db.write_customer_receipt(&serde_json::from_value(json!({
        "requestId":Uuid::new_v4(),"expectedDataRevision":db.status().unwrap().data_revision,"allowBackdate":true,
        "draft":{"customerId":customer,"businessDate":"2026-07-19","cash":"200","method":"Synthetic transfer"}
    })).unwrap()).unwrap();
    let populated_14 = db.create_snapshot().unwrap();
    assert_eq!(populated_14.schema_version, 14);
    drop(db);
    let mut connection =
        configure(Connection::open(directory.path().join(DATABASE_FILE)).unwrap()).unwrap();
    migration::upgrade(&mut connection, &backups, &MIGRATIONS[..15]).unwrap();
    let db = Database {
        connection: Mutex::new(connection),
        directory: directory.path().to_owned(),
        artifacts: artifacts::Artifacts::default(),
        _instance_lock: File::create(directory.path().join("instance.lock")).unwrap(),
    };
    db.write_customer_return(&serde_json::from_value(json!({
        "requestId":Uuid::new_v4(),"expectedDataRevision":db.status().unwrap().data_revision,
        "allowBackdate":true,"confirmed":true,"draft":{
            "businessDate":"2026-07-20","customerId":customer,
            "source":{"kind":"linked","dispatchId":original.event_id,
                "lines":[{"position":1,"packedCartons":"0","unpackedPairs":"1","damagedPairs":"0"}]}
        }
    })).unwrap()).unwrap();
    let populated_15 = db.create_snapshot().unwrap();
    assert_eq!(populated_15.schema_version, 15);
    drop(db);
    let mut connection =
        configure(Connection::open(directory.path().join(DATABASE_FILE)).unwrap()).unwrap();
    migration::upgrade(&mut connection, &backups, &MIGRATIONS[..16]).unwrap();
    let db = Database {
        connection: Mutex::new(connection),
        directory: directory.path().to_owned(),
        artifacts: artifacts::Artifacts::default(),
        _instance_lock: File::create(directory.path().join("instance.lock")).unwrap(),
    };
    let populated_16 = db.create_snapshot().unwrap();
    assert_eq!(populated_16.schema_version, 16);
    drop(db);
    let mut connection =
        configure(Connection::open(directory.path().join(DATABASE_FILE)).unwrap()).unwrap();
    migration::upgrade(&mut connection, &backups, &MIGRATIONS[..21]).unwrap();
    let db = Database {
        connection: Mutex::new(connection),
        directory: directory.path().to_owned(),
        artifacts: artifacts::Artifacts::default(),
        _instance_lock: File::create(directory.path().join("instance.lock")).unwrap(),
    };
    let move_date = json!({
        "receiptId":payment.event_id,"expectedReceiptRevision":payment.revision,
        "businessDate":"2026-07-15","reason":"Synthetic date reconciliation before migration",
    });
    let review = db
        .preview_receipt_date_correction(&serde_json::from_value(move_date.clone()).unwrap())
        .unwrap();
    db.write_receipt_date_correction(&serde_json::from_value(json!({
        "requestId":Uuid::new_v4(),"origin":review.origin,"expectedDataRevision":review.data_revision,
        "review":review.review,"confirmed":true,"manualReceipts":[],"advanceDispatches":[],"draft":move_date
    })).unwrap()).unwrap();
    let populated_21 = db.create_snapshot().unwrap();
    assert_eq!(populated_21.schema_version, 21);
    drop(db);
    let db = Database::open(directory.path()).unwrap();
    assert_eq!(db.status().unwrap().schema_version, 22);
    assert_eq!(db.dispatch_versions(original.event_id).unwrap().len(), 2);
    assert_eq!(
        db.customer_receipt_history(Default::default()).unwrap()[0]
            .dates
            .ad,
        "2026-07-15"
    );
    db.restore_snapshot(&pre_upgrade.name).unwrap();
    assert_eq!(
        to_value(db.dispatch_record(original.event_id).unwrap()).unwrap(),
        original_record
    );
    db.restore_snapshot(&populated_14.name).unwrap();
    assert_eq!(
        db.customer_account(customer).unwrap().actual_cash.paisa(),
        20_000
    );
    assert_eq!(
        db.customer_account(customer).unwrap().outstanding.paisa(),
        20_000
    );
    db.restore_snapshot(&populated_15.name).unwrap();
    let account = db.customer_account(customer).unwrap();
    assert_eq!(account.actual_cash.paisa(), 20_000);
    assert_eq!(account.outstanding.paisa(), 10_000);
    assert_eq!(account.return_credits.paisa(), 10_000);
    db.restore_snapshot(&populated_16.name).unwrap();
    assert_eq!(
        db.customer_account(customer).unwrap().outstanding.paisa(),
        10_000
    );
    db.restore_snapshot(&populated_21.name).unwrap();
    assert_eq!(
        db.customer_receipt_history(Default::default()).unwrap()[0].reference,
        payment.reference
    );
    assert_eq!(
        db.customer_account(customer).unwrap().outstanding.paisa(),
        10_000
    );
    db.restore_snapshot(&snapshot.name).unwrap();
    assert_eq!(db.dispatch_versions(original.event_id).unwrap().len(), 2);
    assert_eq!(
        db.dispatch_record(original.event_id)
            .unwrap()
            .totals
            .revenue
            .paisa(),
        40_000
    );
}
