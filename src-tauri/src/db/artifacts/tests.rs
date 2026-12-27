use std::{
    fs::{self, File},
    io::Read,
    path::Path,
    sync::Arc,
    thread::sleep,
    time::{Duration, Instant},
};

use base64::{Engine, engine::general_purpose::STANDARD};
use calamine::{Data, Reader, Xlsx, open_workbook};
use rusqlite::{Connection, OpenFlags};
use serde_json::{Value, json};
use tempfile::tempdir;

use super::*;
use crate::db::{master::MasterRecord, reporting::ReportPeriod};

fn update_policy(db: &Database, version: i64, day: u32) -> Uuid {
    let id = Uuid::new_v4();
    db.change_fiscal_policy(id, version, 5, day).unwrap();
    id
}

fn workbook_revision(path: &Path) -> String {
    let mut book: Xlsx<_> = open_workbook(path).unwrap();
    let range = book.worksheet_range("Metadata").unwrap();
    assert_eq!(
        range.get_value((3, 0)),
        Some(&Data::String("dataRevision".into()))
    );
    range.get_value((3, 1)).unwrap().to_string()
}

fn await_export(worker: &ExportWorker, check: impl Fn(&ExportStatus) -> bool) -> ExportStatus {
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        let status = worker.status().unwrap();
        if check(&status) {
            return status;
        }
        assert!(Instant::now() < deadline, "{status:?}");
        sleep(Duration::from_millis(15));
    }
}

fn primary_at(status: &ExportStatus, revision: &str) -> bool {
    status.phase == ExportPhase::Ready
        && status
            .last_success
            .as_ref()
            .is_some_and(|last| last.metadata.data_revision == revision)
}

fn create_master(db: &Database, data: Value, photo: Option<String>) -> MasterRecord {
    let mut change = json!({"operation":"create", "data":data});
    if let Some(png) = photo {
        change["photo"] = json!({"operation":"replace", "pngBase64":png});
    }
    db.write_master(
        &serde_json::from_value(json!({
            "requestId":Uuid::new_v4(), "change":change
        }))
        .unwrap(),
    )
    .unwrap()
}

#[test]
fn ac19_wal_projection_keeps_its_revision_while_another_write_commits() {
    let profile = tempdir().unwrap();
    let db = Database::open(profile.path()).unwrap();
    let file = profile.path().join("fixture.xlsx");
    let metadata = db
        .artifact_view(|view, metadata, at| {
            assert_eq!(at, 0);
            update_policy(&db, 1, 2);
            assert_eq!(revision(view)?, 0);
            let report = crate::db::reporting::project_summary(view, at, &Default::default())?;
            workbook::build(&metadata, report, view, at)?.save(&file)?;
            Ok(metadata)
        })
        .unwrap();
    assert_eq!(db.status().unwrap().data_revision, "1");
    workbook::verify(&file, &metadata).unwrap();
    assert_eq!(workbook_revision(&file), "0");
}

#[test]
fn ac19_coalesces_commits_and_catches_up_on_restart() {
    let profile = tempdir().unwrap();
    let db = Arc::new(Database::open(profile.path()).unwrap());
    let worker = ExportWorker::start(&db, Duration::from_millis(300)).unwrap();
    let startup = await_export(&worker, |status| primary_at(status, "0"));
    for version in 1..=4 {
        let id = update_policy(&db, version, version as u32 + 1);
        db.change_fiscal_policy(id, version, 5, version as u32 + 1)
            .unwrap();
    }
    assert!(db.change_fiscal_policy(Uuid::new_v4(), 1, 5, 2).is_err());
    let changed = await_export(&worker, |status| primary_at(status, "4"));
    assert_eq!(changed.attempts, startup.attempts + 1);
    let origin = changed.last_success.unwrap().metadata.origin;
    drop(worker);
    drop(db);

    let closed_worker = Database::open(profile.path()).unwrap();
    update_policy(&closed_worker, 5, 2);
    drop(closed_worker);
    let db = Arc::new(Database::open(profile.path()).unwrap());
    let worker = ExportWorker::start(&db, Duration::from_millis(10)).unwrap();
    let caught_up = await_export(&worker, |status| primary_at(status, "5"));
    assert_eq!(caught_up.last_success.unwrap().metadata.origin, origin);
    assert_eq!(
        workbook_revision(&profile.path().join("exports/good-luck-footwear.xlsx")),
        "5"
    );
}

#[cfg(unix)]
#[test]
fn ac19_destination_failure_keeps_last_workbook_and_retries_after_commit() {
    use std::os::unix::fs::PermissionsExt;

    let profile = tempdir().unwrap();
    let db = Arc::new(Database::open(profile.path()).unwrap());
    let worker = ExportWorker::start(&db, Duration::from_millis(10)).unwrap();
    await_export(&worker, |status| primary_at(status, "0"));
    let directory = profile.path().join("exports");
    let primary = directory.join("good-luck-footwear.xlsx");
    let original = fs::read(&primary).unwrap();
    fs::set_permissions(&directory, fs::Permissions::from_mode(0o500)).unwrap();
    // Root bypasses Unix file permissions. Use an obstructed destination on that runner.
    let probe = NamedTempFile::new_in(&directory);
    if probe.is_ok() {
        drop(probe);
        fs::set_permissions(&directory, fs::Permissions::from_mode(0o700)).unwrap();
        let preserved = profile.path().join("preserved-exports");
        fs::rename(&directory, &preserved).unwrap();
        File::create(&directory).unwrap();
        update_policy(&db, 1, 2);
        await_export(&worker, |status| {
            status.failure == Some(ExportFailure::Destination)
        });
        assert_eq!(
            fs::read(preserved.join("good-luck-footwear.xlsx")).unwrap(),
            original
        );
        fs::remove_file(&directory).unwrap();
        fs::rename(preserved, &directory).unwrap();
    } else {
        update_policy(&db, 1, 2);
        await_export(&worker, |status| {
            status.failure == Some(ExportFailure::Destination)
        });
        assert_eq!(fs::read(&primary).unwrap(), original);
        fs::set_permissions(&directory, fs::Permissions::from_mode(0o700)).unwrap();
    }
    assert_eq!(db.status().unwrap().data_revision, "1");
    await_export(&worker, |status| primary_at(status, "1"));

    let preserved = directory.join("preserved.xlsx");
    fs::rename(&primary, &preserved).unwrap();
    fs::create_dir(&primary).unwrap();
    update_policy(&db, 2, 3);
    let fallback = await_export(&worker, |status| {
        status.failure == Some(ExportFailure::Replacement)
    });
    let alternate = fallback.alternate.unwrap();
    assert_eq!(alternate.metadata.data_revision, "2");
    assert_eq!(workbook_revision(&directory.join(alternate.name)), "2");
    assert_eq!(workbook_revision(&preserved), "1");
    fs::remove_dir(primary).unwrap();
    await_export(&worker, |status| primary_at(status, "2"));
    assert_eq!(db.fiscal_policy().unwrap().version, "3");
}

#[test]
fn ac19_report_names_and_large_amounts_are_literal_strings() {
    let profile = tempdir().unwrap();
    let db = Database::open(profile.path()).unwrap();
    let location = create_master(
        &db,
        json!({"kind":"location","name":"Synthetic","region":"east"}),
        None,
    );
    for (index, name) in ["=1+2", "+123", "-123", "@SUM(A1)"].into_iter().enumerate() {
        let customer = create_master(
            &db,
            json!({
                "kind":"customer","name":name,"pan":format!("{index:09}"),
                "collectionLocationId":location.id
            }),
            None,
        );
        db.write_customer_receipt(
            &serde_json::from_value(json!({
                "requestId":Uuid::new_v4(),
                "expectedDataRevision":db.status().unwrap().data_revision,
                "allowBackdate":true,
                "draft":{"customerId":customer.id,"businessDate":"2026-07-18",
                         "cash":"20.01","notes":name,"method":"Synthetic"}
            }))
            .unwrap(),
        )
        .unwrap();
    }
    let report = db.reporting_summary(ReportPeriod::All).unwrap();
    let mut report = report.data;
    report.customer_activity.net_sales =
        crate::values::MoneyTotal::from_paisa(9_223_372_036_854_775_807);
    let path = profile.path().join("fixture.xlsx");
    let metadata = db
        .artifact_view(|view, metadata, at| {
            workbook::build(&metadata, report, view, at)?.save(&path)?;
            Ok(metadata)
        })
        .unwrap();
    workbook::verify(&path, &metadata).unwrap();
    let mut book: Xlsx<_> = open_workbook(&path).unwrap();
    let names = book.worksheet_range("Customer Balances").unwrap();
    assert!(
        book.worksheet_formula("Customer Balances")
            .unwrap()
            .is_empty()
    );
    let raw_name = book
        .sheet_names()
        .into_iter()
        .find(|name| name.ends_with(" customer_receipts"))
        .unwrap()
        .to_owned();
    let receipts = book.worksheet_range(&raw_name).unwrap();
    assert!(book.worksheet_formula(&raw_name).unwrap().is_empty());
    for name in ["=1+2", "+123", "-123", "@SUM(A1)"] {
        assert!(names.rows().any(|row| row[1] == Data::String(name.into())));
        assert!(
            receipts
                .rows()
                .any(|row| row[4] == Data::String(name.into()))
        );
    }
    let overview = book.worksheet_range("Overview").unwrap();
    assert_eq!(
        overview.get_value((1, 1)),
        Some(&Data::String("92233720368547758.07".into()))
    );
    assert_eq!(db.status().unwrap().data_revision, "9");
}

#[test]
fn ac20_verified_backup_restores_embedded_photograph_settings_and_revision() {
    let profile = tempdir().unwrap();
    let db = Database::open(profile.path()).unwrap();
    let mut png = Vec::new();
    {
        let mut writer = png::Encoder::new(&mut png, 1, 1).write_header().unwrap();
        writer.write_image_data(&[42]).unwrap();
        writer.finish().unwrap();
    }
    let article = create_master(
        &db,
        json!({
            "kind":"article","articleNumber":"007","sizeRange":"39–43",
            "productionCost":"75.01","sellingPrice":"95.05"
        }),
        Some(STANDARD.encode(png)),
    );
    let photo_id = article.photo_id.unwrap();
    let photo = db.read_photograph(photo_id).unwrap().png_base64;
    update_policy(&db, 1, 2);
    let manifest = db.create_recovery_backup().unwrap();
    assert_eq!(
        db.backup_status().unwrap().last_verified,
        Some(manifest.clone())
    );
    assert_eq!(
        manifest,
        db.verify_recovery_backup(manifest.backup_id).unwrap()
    );
    assert_eq!(manifest.metadata.data_revision, "2");
    assert_eq!(manifest.metadata.schema_version, 22);

    let image = profile
        .path()
        .join("recovery")
        .join(format!("backup-{}", manifest.backup_id))
        .join("database.sqlite3");
    let mut header = [0; 20];
    File::open(&image).unwrap().read_exact(&mut header).unwrap();
    assert_eq!(&header[18..20], &[1, 1]);
    let independent =
        Connection::open_with_flags(&image, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    let (number, cost): (String, i64) = independent
        .query_row(
            "SELECT article_number, production_cost_paisa FROM articles WHERE id = ?",
            [article.id.to_string()],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!((number.as_str(), cost), ("007", 7501));
    drop(independent);

    update_policy(&db, 2, 3);
    let safety = db.restore_recovery_backup(manifest.backup_id).unwrap();
    assert_eq!(safety.data_revision, "3");
    assert_eq!(db.fiscal_policy().unwrap().start_day, 2);
    assert_eq!(db.read_photograph(photo_id).unwrap().png_base64, photo);
    let restored = db.artifact_metadata().unwrap();
    assert_eq!(restored.data_revision, "2");
    assert_eq!(
        restored.origin.database_id,
        manifest.metadata.origin.database_id
    );
    assert_eq!(
        restored.origin.restore_generation,
        manifest.metadata.origin.restore_generation + 1
    );
    assert!(profile.path().join("backups").join(safety.name).is_file());
    drop(db);
    let db = Database::open(profile.path()).unwrap();
    assert_eq!(db.artifact_metadata().unwrap().origin, restored.origin);
}

#[test]
fn ac20_corrupt_backup_or_unsafe_manifest_cannot_activate() {
    let profile = tempdir().unwrap();
    let db = Database::open(profile.path()).unwrap();
    let backup = db.create_recovery_backup().unwrap();
    update_policy(&db, 1, 2);
    let origin = db.artifact_metadata().unwrap().origin;
    let bundle = profile
        .path()
        .join("recovery")
        .join(format!("backup-{}", backup.backup_id));
    let manifest_path = bundle.join("manifest.json");
    let image = bundle.join("database.sqlite3");
    let mut unsafe_backup = backup.clone();
    unsafe_backup.files[0].name = "../database.sqlite3".into();
    write_json(&mut File::create(&manifest_path).unwrap(), &unsafe_backup).unwrap();
    assert!(matches!(
        db.restore_recovery_backup(backup.backup_id),
        Err(Error::InvalidSnapshot)
    ));
    write_json(&mut File::create(&manifest_path).unwrap(), &backup).unwrap();
    let modified = Connection::open(&image).unwrap();
    modified
        .execute("UPDATE data_state SET revision = 20", [])
        .unwrap();
    drop(modified);
    assert!(matches!(
        db.verify_recovery_backup(backup.backup_id),
        Err(Error::InvalidSnapshot)
    ));
    assert!(matches!(
        db.restore_recovery_backup(backup.backup_id),
        Err(Error::InvalidSnapshot)
    ));
    assert_eq!(db.status().unwrap().data_revision, "1");
    assert_eq!(db.artifact_metadata().unwrap().origin, origin);
}

#[cfg(unix)]
#[test]
fn ac20_recovery_does_not_open_links_or_special_inputs() {
    use std::os::unix::fs::symlink;

    let profile = tempdir().unwrap();
    let db = Database::open(profile.path()).unwrap();
    let backup = db.create_recovery_backup().unwrap();
    let folder = profile
        .path()
        .join("recovery")
        .join(format!("backup-{}", backup.backup_id));
    let settings = folder.join("settings.json");
    let outside = profile.path().join("synthetic-settings.json");
    std::fs::rename(&settings, &outside).unwrap();
    symlink(&outside, &settings).unwrap();
    assert!(db.verify_recovery_backup(backup.backup_id).is_err());
    assert!(crate::db::open_regular_input(&settings).is_err());
    #[cfg(target_os = "linux")]
    {
        let fifo = profile.path().join("synthetic-input-pipe");
        rustix::fs::mknodat(
            rustix::fs::CWD,
            &fifo,
            rustix::fs::FileType::Fifo,
            rustix::fs::Mode::RUSR,
            0,
        )
        .unwrap();
        assert!(crate::db::open_regular_input(&fifo).is_err());
    }
    assert_eq!(db.status().unwrap().data_revision, "0");
}

#[test]
fn ac19_export_metadata_failure_leaves_the_live_database_available() {
    let profile = tempdir().unwrap();
    fs::write(profile.path().join(ORIGIN_FILE), "malformed").unwrap();
    let db = Arc::new(Database::open(profile.path()).unwrap());
    let worker = ExportWorker::start(&db, Duration::from_millis(10)).unwrap();
    await_export(&worker, |status| {
        status.failure == Some(ExportFailure::Snapshot)
    });
    update_policy(&db, 1, 2);
    let snapshot = db.create_snapshot().unwrap();
    assert_eq!(snapshot.data_revision, "1");
}

#[test]
fn ac20_automatic_backup_retention_keeps_manual_and_verified_local_after_disconnect() {
    let profile = tempdir().unwrap();
    let simulated_disk = tempdir().unwrap();
    let mount = simulated_disk.path().join("drive");
    fs::create_dir(&mount).unwrap();
    let db = Database::open(profile.path()).unwrap();
    db.save_recovery_theme(BackupTheme::Dark).unwrap();
    db.configure_backup(1, 1, Some(mount.clone())).unwrap();
    let manual = db.create_recovery_backup().unwrap();
    let now = OffsetDateTime::now_utc();
    db.refresh_backups_at(now).unwrap();
    assert_eq!(
        db.backup_status().unwrap().last_external.unwrap().backup_id,
        manual.backup_id
    );

    let detached = simulated_disk.path().join("detached");
    fs::rename(&mount, &detached).unwrap();
    fs::create_dir(&mount).unwrap();
    db.configure_backup(1, 1, Some(mount.clone())).unwrap();
    assert!(mount.read_dir().unwrap().next().is_none());
    update_policy(&db, 1, 2);
    db.refresh_backups_at(now + time::Duration::hours(2))
        .unwrap();
    let latest = db.backup_status().unwrap().last_verified.unwrap();
    assert_eq!(latest.metadata.data_revision, "1");
    assert!(db.backup_status().unwrap().external_failure_code.is_some());
    assert!(mount.read_dir().unwrap().next().is_none());
    assert_eq!(
        db.stage_recovery_backup(latest.backup_id)
            .unwrap()
            .settings
            .theme,
        Some(BackupTheme::Dark)
    );

    fs::remove_dir(&mount).unwrap();
    fs::rename(detached, &mount).unwrap();
    update_policy(&db, 2, 3);
    db.refresh_backups_at(now + time::Duration::hours(3))
        .unwrap();
    let status = db.backup_status().unwrap();
    let last = status.last_verified.unwrap();
    assert_eq!(status.last_external.unwrap(), last);
    assert!(status.external_failure_code.is_none());
    assert!(db.verify_recovery_backup(latest.backup_id).is_err());
    assert_eq!(db.verify_recovery_backup(manual.backup_id).unwrap(), manual);
    assert_eq!(db.backup_workspace().unwrap().history.len(), 2);

    drop(db);
    let db = Database::open(profile.path()).unwrap();
    db.refresh_backups_at(OffsetDateTime::now_utc()).unwrap();
    assert_eq!(db.backup_status().unwrap().last_external.unwrap(), last);
}

#[test]
fn ac20_guided_restore_checks_confirmation_and_current_revision_before_activation() {
    use super::restore::{BackupLocation, RestoreSelection};

    let profile = tempdir().unwrap();
    let db = Database::open(profile.path()).unwrap();
    db.save_recovery_theme(BackupTheme::Dark).unwrap();
    let original = db.create_recovery_backup().unwrap();
    db.save_recovery_theme(BackupTheme::Light).unwrap();
    update_policy(&db, 1, 2);
    let selection = || RestoreSelection::Recovery {
        backup_id: original.backup_id,
        location: BackupLocation::Local,
    };

    let abandoned = db.prepare_recovery_restore(selection()).unwrap();
    db.cancel_recovery_restore(abandoned.token).unwrap();
    assert!(
        db.confirm_recovery_restore(abandoned.token, "RESTORE")
            .is_err()
    );
    let first = db.prepare_recovery_restore(selection()).unwrap();
    assert_eq!(first.current.data_revision, "1");
    assert_eq!(first.safety_backup.metadata.data_revision, "1");
    update_policy(&db, 2, 3);
    assert!(matches!(
        db.confirm_recovery_restore(first.token, "RESTORE"),
        Err(Error::StaleRevision)
    ));
    assert_eq!(db.status().unwrap().data_revision, "2");

    let preview = db.prepare_recovery_restore(selection()).unwrap();
    assert!(db.confirm_recovery_restore(preview.token, "WRONG").is_err());
    let result = db
        .confirm_recovery_restore(preview.token, "RESTORE")
        .unwrap();
    assert_eq!(result.restored_data_revision, "0");
    assert_eq!(result.theme, Some(BackupTheme::Dark));
    assert_eq!(db.status().unwrap().data_revision, "0");
    assert_eq!(db.artifact_metadata().unwrap().origin.restore_generation, 1);
    assert_eq!(
        db.verify_recovery_backup(preview.safety_backup.backup_id)
            .unwrap()
            .metadata
            .data_revision,
        "2"
    );
}

#[test]
fn ac20_rechecks_external_bytes_on_restart_and_after_reconnecting() {
    let profile = tempdir().unwrap();
    let drive = tempdir().unwrap();
    let db = Database::open(profile.path()).unwrap();
    db.configure_backup(24, 14, Some(drive.path().to_owned()))
        .unwrap();
    let local = db.create_recovery_backup().unwrap();
    db.refresh_backups_at(OffsetDateTime::now_utc()).unwrap();
    assert_eq!(
        db.backup_status().unwrap().last_external.as_ref(),
        Some(&local)
    );

    let external = drive
        .path()
        .join("Good Luck Footwear Recovery")
        .join(format!("backup-{}", local.backup_id))
        .join("database.sqlite3");
    let clean = fs::read(&external).unwrap();
    let mut corrupt = clean.clone();
    corrupt[0] ^= 1;
    fs::write(&external, &corrupt).unwrap();
    drop(db);

    let db = Database::open(profile.path()).unwrap();
    db.refresh_backups_at(OffsetDateTime::now_utc()).unwrap();
    assert!(db.backup_status().unwrap().external_failure_code.is_some());
    assert_eq!(db.verify_recovery_backup(local.backup_id).unwrap(), local);
    assert_eq!(db.status().unwrap().data_revision, "0");

    fs::write(&external, &clean).unwrap();
    db.refresh_backups_at(OffsetDateTime::now_utc()).unwrap();
    assert!(db.backup_status().unwrap().external_failure_code.is_none());
    assert_eq!(
        db.backup_status().unwrap().last_external.as_ref(),
        Some(&local)
    );

    let folder = drive.path().join("Good Luck Footwear Recovery");
    let disconnected = drive.path().join("disconnected");
    fs::rename(&folder, &disconnected).unwrap();
    db.refresh_backups_at(OffsetDateTime::now_utc()).unwrap();
    assert!(db.backup_status().unwrap().external_failure_code.is_some());
    fs::write(
        disconnected.join(format!("backup-{}/database.sqlite3", local.backup_id)),
        &corrupt,
    )
    .unwrap();
    fs::rename(disconnected, folder).unwrap();
    db.refresh_backups_at(OffsetDateTime::now_utc()).unwrap();
    assert!(db.backup_status().unwrap().external_failure_code.is_some());
}

#[test]
fn ac20_rejects_invalid_settings_and_oversized_images_before_review() {
    use super::restore::{BackupLocation, RestoreSelection};
    use crate::db::snapshot::MAX_IMAGE_BYTES;

    let profile = tempdir().unwrap();
    let db = Database::open(profile.path()).unwrap();
    let original = db.create_recovery_backup().unwrap();
    update_policy(&db, 1, 2);
    let origin = db.artifact_metadata().unwrap().origin;
    let directory = profile
        .path()
        .join("recovery")
        .join(format!("backup-{}", original.backup_id));
    let select = || RestoreSelection::Recovery {
        backup_id: original.backup_id,
        location: BackupLocation::Local,
    };

    let settings = directory.join("settings.json");
    let clean = fs::read(&settings).unwrap();
    let mut altered = clean.clone();
    altered[0] = b'[';
    fs::write(&settings, altered).unwrap();
    assert!(db.prepare_recovery_restore(select()).is_err());
    fs::write(&settings, clean).unwrap();

    // A sparse file exercises the bound without allocating four GiB.
    File::options()
        .write(true)
        .open(directory.join("database.sqlite3"))
        .unwrap()
        .set_len(MAX_IMAGE_BYTES + 1)
        .unwrap();
    assert!(db.prepare_recovery_restore(select()).is_err());
    assert!(
        db.prepare_recovery_restore(RestoreSelection::Snapshot {
            name: "../erp.sqlite3".into()
        })
        .is_err()
    );
    assert_eq!(db.status().unwrap().data_revision, "1");
    assert_eq!(db.artifact_metadata().unwrap().origin, origin);
    assert_eq!(
        db.backup_workspace()
            .unwrap()
            .history
            .iter()
            .filter(|manifest| matches!(manifest.kind, super::backup::BackupKind::Safety))
            .count(),
        0
    );
}

#[test]
fn ac19_changed_export_destination_during_debounce_gets_the_initial_workbook() {
    let profile = tempdir().unwrap();
    let chosen = tempdir().unwrap();
    let db = Arc::new(Database::open(profile.path()).unwrap());
    let worker = ExportWorker::start(&db, Duration::from_millis(750)).unwrap();
    // Let the initial wake enter its quiet period, before it captures a snapshot.
    sleep(Duration::from_millis(80));
    worker
        .configure(
            &db,
            ExportSettings {
                directory: Some(chosen.path().to_owned()),
                debounce_ms: 50,
            },
        )
        .unwrap();
    let ready = await_export(&worker, |status| primary_at(status, "0"));
    assert_eq!(ready.attempts, 1);
    assert_eq!(
        workbook_revision(&chosen.path().join("good-luck-footwear.xlsx")),
        "0"
    );
    assert!(
        !profile
            .path()
            .join("exports/good-luck-footwear.xlsx")
            .exists()
    );
}
