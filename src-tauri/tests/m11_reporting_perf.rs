//! Reproducible synthetic workload for the optional M11e performance check.
use std::time::Instant;

use good_luck_footwear_erp::db::{
    Database,
    opening_inventory::Posting,
    reporting::{GlobalLedgerQuery, ReportPeriod},
};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use tempfile::tempdir;
use uuid::Uuid;

fn read<T: DeserializeOwned>(value: Value) -> T {
    serde_json::from_value(value).unwrap()
}

fn master(db: &Database, data: Value) -> Uuid {
    db.write_master(&read(json!({
        "requestId": Uuid::new_v4(), "change": { "operation": "create", "data": data }
    })))
    .unwrap()
    .id
}

fn request(revision: &str, draft: Value) -> Value {
    json!({
        "requestId": Uuid::new_v4(), "expectedDataRevision": revision,
        "allowBackdate": true, "draft": draft,
    })
}

fn time<T: Serialize>(name: &str, load: impl Fn() -> T) {
    let mut samples = Vec::new();
    let mut size = 0;
    for _ in 0..7 {
        let start = Instant::now();
        let value = load();
        size = serde_json::to_vec(&value).unwrap().len();
        samples.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    samples.sort_by(f64::total_cmp);
    println!(
        "{name}: median {:.2} ms, max {:.2} ms, {size} bytes",
        samples[3], samples[6]
    );
}

#[test]
#[ignore = "Synthetic 4,800-sale workload and opt-in performance evidence"]
fn ac17_reporting_workload() {
    if let Some(profile) = std::env::var_os("GLF_M14D_RECHECK_PROFILE") {
        let profile = std::path::PathBuf::from(profile);
        assert!(profile.join("M14D-SYNTHETIC").is_file());
        let db = Database::open(&profile.join("data/com.goodluckfootwear.erp/database")).unwrap();
        assert_eq!(db.status().unwrap().data_revision, "6736");
        let start = Instant::now();
        let snapshot = db.create_snapshot().unwrap();
        assert_eq!(snapshot.data_revision, "6736");
        println!(
            "SQLite transfer recheck: {:.2} ms",
            start.elapsed().as_secs_f64() * 1000.0
        );
        return;
    }
    if let Some(profile) = std::env::var_os("GLF_M11E_PERF_PROFILE") {
        let profile = std::path::PathBuf::from(profile);
        assert!(profile.join("M11E-SYNTHETIC").is_file());
        sample_reports(
            &Database::open(&profile.join("data/com.goodluckfootwear.erp/database")).unwrap(),
        );
        return;
    }
    let profile = tempdir().unwrap();
    let db = Database::open(
        &profile
            .path()
            .join("data/com.goodluckfootwear.erp/database"),
    )
    .unwrap();
    let seed_start = Instant::now();
    let location = master(
        &db,
        json!({"kind":"location","name":"Synthetic perf","region":"east"}),
    );
    let unit = master(&db, json!({"kind":"unit","name":"Synthetic perf unit"}));
    let mut stock = Vec::new();
    let mut suppliers = Vec::new();
    let mut opening = Vec::new();
    for n in 0..24 {
        let article = master(
            &db,
            json!({
                "kind":"article","articleNumber":format!("PERF-{n:02}"),"sizeRange":"39-43",
                "productionCost":"6.50","sellingPrice":"10.00"
            }),
        );
        let colour = master(
            &db,
            json!({"kind":"colour","articleId":article,"name":"Perf white"}),
        );
        stock.push((article, colour));
        opening.push(
            json!({"kind":"stock","count":{"kind":"finished","articleId":article,"colourId":colour,
            "packedCartons":"50","unpackedPairs":"0","damagedPairs":"0"}}),
        );
        let supplier = master(
            &db,
            json!({"kind":"supplier","name":format!("Perf supplier {n:02}"),"supplierType":"business"}),
        );
        let material = master(
            &db,
            json!({"kind":"material","name":format!("Perf material {n:02}"),"unitId":unit,"minimumStock":"5"}),
        );
        suppliers.push((supplier, material));
    }
    let mut customers = Vec::new();
    for n in 0..240 {
        customers.push(master(&db, json!({
            "kind":"customer","name":format!("Perf customer {n:03}"),"pan":format!("{:09}",900000+n),
            "collectionLocationId":location,
        })));
    }
    let posting = db
        .write_opening_inventory(&read(json!({
            "requestId":Uuid::new_v4(),"businessDate":"2026-05-30","allowBackdate":true,
            "change":{"operation":"open","lines":opening},
        })))
        .unwrap();
    let mut revision = posting.revision;
    let mut first_dispatch = None;
    for n in 0..60 {
        let date = if n < 30 {
            format!("2026-06-{:02}", n + 1)
        } else {
            format!("2026-07-{:02}", n - 29)
        };
        let (article, colour) = stock[n % stock.len()];
        let posting = db.write_production(&read(request(&revision,json!({
            "businessDate":date,"department":"upper",
            "change":{"operation":"post","lines":[{"articleId":article,"colourId":colour,"pairs":"12"}]},
        })))).unwrap();
        revision = posting.revision;
    }
    for (n, customer) in customers.iter().enumerate() {
        let (article, colour) = stock[n % stock.len()];
        for index in 1..=20 {
            let posting = db.write_dispatch(&read(request(&revision,json!({
                "customerId":customer,"businessDate":"2026-07-18",
                "lines":[{"articleId":article,"colourId":colour,"cartons":"0","loosePairs":"1"}],
            })))).unwrap();
            if first_dispatch.is_none() {
                first_dispatch = Some(posting.clone());
            }
            revision = posting.revision;
            if index % 5 == 0 {
                let payment = request(
                    &revision,
                    json!({
                        "customerId":customer,"businessDate":"2026-07-18","cash":"30.00","method":"Synthetic",
                    }),
                );
                revision = db.write_customer_receipt(&read(payment)).unwrap().revision;
            }
        }
    }
    for (id, material) in suppliers {
        for index in 0..24 {
            let business_date = format!("2026-07-{:02}", index + 1);
            let purchase = request(
                &revision,
                json!({
                    "businessDate":business_date,"change":{"operation":"post","transaction":{
                        "kind":"purchase","supplierId":id,"pricing":{"mode":"totalOnly","total":"10.00"},
                        "lines":[{"materialId":material,"unitId":unit,"quantity":"1.125"}],
                    }},
                }),
            );
            let posting: Posting = db.write_supplier_material(&read(purchase)).unwrap();
            revision = posting.revision;
        }
    }
    println!(
        "Seed {:.2} s through revision {revision}: 240 customers, 4800 dispatches, 960 receipts, 576 purchases, 60 production days",
        seed_start.elapsed().as_secs_f64()
    );
    sample_reports(&db);
    if std::env::var_os("GLF_M14D_PERF").is_some() {
        let (article, colour) = stock[0];
        sample_correction_and_artifacts(db, first_dispatch.unwrap(), article, colour);
        std::fs::write(profile.path().join("M14D-SYNTHETIC"), "revision 6736\n").unwrap();
        println!("Retained M14d profile: {}", profile.keep().display());
        return;
    }
    if std::env::var_os("GLF_M11E_KEEP_PROFILE").is_some() {
        drop(db);
        std::fs::write(profile.path().join("M11E-SYNTHETIC"), "revision 6735\n").unwrap();
        println!(
            "Retained synthetic PERF profile: {}",
            profile.keep().display()
        );
    }
}

fn sample_correction_and_artifacts(db: Database, original: Posting, article: Uuid, colour: Uuid) {
    use good_luck_footwear_erp::db::artifacts::{ExportPhase, ExportWorker};
    use std::{sync::Arc, thread, time::Duration};

    let draft = json!({
        "dispatchId": original.event_id, "expectedDispatchRevision": original.revision,
        "businessDate": "2026-07-18", "reason": "Synthetic workload source invoice",
        "recalculateDispatchStock": true, "lines": [{"priorPosition":1,"line":{
            "articleId": article, "colourId": colour, "cartons":"0", "loosePairs":"1",
            "sellingPriceOverride":"11.00"
        }}]
    });
    let start = Instant::now();
    let preview = db.preview_dispatch_edit(&read(draft.clone())).unwrap();
    println!(
        "Historical preview: {:.2} ms",
        start.elapsed().as_secs_f64() * 1000.0
    );
    let start = Instant::now();
    let posted = db.write_dispatch_edit(&read(json!({
       "requestId":Uuid::new_v4(), "origin":preview.origin, "expectedDataRevision":preview.data_revision,
       "review":preview.review, "confirmEstimatedCost":false, "confirmArchivedStock":false,
       "stockShortages":[], "cartonShortages":[], "draft":draft
    }))).unwrap();
    println!(
        "Historical commit: {:.2} ms",
        start.elapsed().as_secs_f64() * 1000.0
    );
    assert_eq!(
        (posted.event_id, posted.reference),
        (original.event_id, original.reference)
    );
    let report = db.reporting_summary(ReportPeriod::All).unwrap();
    assert_eq!(
        report.data.customer_balances.current.outstanding.paisa(),
        1_920_100
    );
    assert_eq!(report.data.customer_activity.actual_cash.paisa(), 2_880_000);

    let start = Instant::now();
    let snapshot = db.create_snapshot().unwrap();
    assert_eq!(snapshot.data_revision, posted.revision);
    println!(
        "SQLite transfer: {:.2} ms",
        start.elapsed().as_secs_f64() * 1000.0
    );
    let start = Instant::now();
    let backup = db.create_recovery_backup().unwrap();
    println!(
        "Recovery bundle creation: {:.2} ms",
        start.elapsed().as_secs_f64() * 1000.0
    );
    let start = Instant::now();
    db.verify_recovery_backup(backup.backup_id).unwrap();
    println!(
        "Recovery bundle verification: {:.2} ms",
        start.elapsed().as_secs_f64() * 1000.0
    );

    let db = Arc::new(db);
    let start = Instant::now();
    let export = ExportWorker::start(&db, Duration::from_millis(10)).unwrap();
    loop {
        let status = export.status().unwrap();
        if status.phase == ExportPhase::Ready {
            assert_eq!(
                status.last_success.unwrap().metadata.data_revision,
                posted.revision
            );
            break;
        }
        assert!(
            start.elapsed() < Duration::from_secs(180),
            "Workbook performance fixture timed out: {status:?}"
        );
        thread::sleep(Duration::from_millis(25));
    }
    println!(
        "Full workbook export: {:.2} ms",
        start.elapsed().as_secs_f64() * 1000.0
    );
}

fn sample_reports(db: &Database) {
    time("overview", || {
        db.reporting_summary(ReportPeriod::All).unwrap()
    });
    for view in [
        "sales",
        "customerActivity",
        "supplierTransactions",
        "uppers",
    ] {
        time(view, || {
            let input: GlobalLedgerQuery = read(json!({"view":view,"period":{"mode":"all"}}));
            db.reporting_global_ledger(input).unwrap()
        });
    }
    let report = db.reporting_summary(ReportPeriod::All).unwrap();
    assert_eq!(
        report.data.customer_balances.current.outstanding.paisa(),
        1_920_000
    );
    assert_eq!(report.data.customer_activity.actual_cash.paisa(), 2_880_000);
    assert_eq!(
        report.data.supplier_balances.current.outstanding.paisa(),
        576_000
    );
    assert_eq!(report.data.uppers.total_pairs.pairs(), 720);
}
