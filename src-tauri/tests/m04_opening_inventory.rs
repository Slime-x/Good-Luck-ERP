use std::sync::{Arc, Barrier};

use good_luck_footwear_erp::{
    Error,
    db::{
        Database,
        master::{MasterRecord, MasterWrite},
        opening_inventory::{InventoryState, OpeningInventoryWrite, Posting, StockQuery},
    },
};
use rusqlite::Connection;
use serde_json::{Value, json};
use tempfile::{TempDir, tempdir};
use uuid::Uuid;

const OPEN_DATE: &str = "2026-07-17";
const COUNT_DATE: &str = "2026-07-19";
const BOXED_CARTON: &str = "00000000-0000-4000-8000-000000000002";
const LOOSE_CARTON: &str = "00000000-0000-4000-8000-000000000003";
const CARTON_UNIT: &str = "00000000-0000-4000-8000-000000000001";

fn fresh() -> (TempDir, Database) {
    let dir = tempdir().unwrap();
    let db = Database::open(dir.path()).unwrap();
    (dir, db)
}

fn master(db: &Database, change: Value) -> MasterRecord {
    let request: MasterWrite =
        serde_json::from_value(json!({"requestId": Uuid::new_v4(), "change": change})).unwrap();
    db.write_master(&request).unwrap()
}

fn create(db: &Database, data: Value) -> MasterRecord {
    master(db, json!({"operation": "create", "data": data}))
}

fn archive(db: &Database, record: &MasterRecord) {
    master(
        db,
        json!({"operation": "archive", "id": record.id, "expectedRevision": record.revision}),
    );
}

fn variant(db: &Database, mode: &str) -> (MasterRecord, MasterRecord) {
    let article = create(
        db,
        json!({
            "kind": "article", "articleNumber": mode, "sizeRange": "39–43", "packingMode": mode,
            "productionCost": "500.25", "sellingPrice": "1000.10"
        }),
    );
    let colour = create(
        db,
        json!({"kind": "colour", "articleId": article.id, "name": "White"}),
    );
    (article, colour)
}

fn input(date: &str, change: Value) -> Value {
    json!({
        "requestId": Uuid::new_v4(), "businessDate": date, "allowBackdate": true, "change": change
    })
}

fn open(lines: Vec<Value>) -> Value {
    input(OPEN_DATE, json!({"operation": "open", "lines": lines}))
}

fn write(db: &Database, input: &Value) -> Result<Posting, Error> {
    let request: OpeningInventoryWrite = serde_json::from_value(input.clone()).unwrap();
    db.write_opening_inventory(&request)
}

fn correct(db: &Database, posting: &Posting, line: Value) -> Posting {
    write(db, &input(OPEN_DATE, json!({
        "operation": "correctOpening", "eventId": posting.event_id,
        "expectedRevision": posting.revision, "reason": "Reconciled synthetic opening", "line": line
    }))).unwrap()
}

fn finished(article: Uuid, colour: Uuid, packed: &str, unpacked: &str, damaged: &str) -> Value {
    json!({
        "kind": "finished", "articleId": article, "colourId": colour,
        "packedCartons": packed, "unpackedPairs": unpacked, "damagedPairs": damaged
    })
}

fn material(id: impl serde::Serialize, unit: impl serde::Serialize, quantity: &str) -> Value {
    json!({"kind": "material", "materialId": id, "unitId": unit, "quantity": quantity})
}

fn opening_stock(count: Value, cost: Option<&str>) -> Value {
    json!({"kind": "stock", "count": count, "historicalCostPerPair": cost})
}

fn stock(db: &Database, target: Value, date: Option<&str>) -> Value {
    let query: StockQuery =
        serde_json::from_value(json!({"target": target, "throughDate": date})).unwrap();
    let report: InventoryState = db.inventory_stock(query).unwrap();
    serde_json::to_value(report).unwrap()
}

fn count(date: &str, stock_revision: &str, recorded: Value) -> Value {
    input(
        date,
        json!({
            "operation": "count", "expectedStockRevision": stock_revision,
            "reason": "Synthetic recount", "count": recorded
        }),
    )
}

#[test]
fn ac06_opening_accounts_use_shared_identity_location_and_exact_nullable_cost() {
    let (_dir, db) = fresh();
    let location = create(
        &db,
        json!({"kind": "location", "name": "Synthetic East", "region": "east"}),
    );
    let customer = create(
        &db,
        json!({
            "kind": "customer", "name": "Synthetic Shop", "pan": "000000010", "collectionLocationId": location.id
        }),
    );
    let branch = create(
        &db,
        json!({
            "kind": "branch", "customerId": customer.id, "name": "Second shop", "locationId": location.id
        }),
    );
    let supplier = create(
        &db,
        json!({
            "kind": "supplier", "name": "Synthetic Supply", "supplierType": "business"
        }),
    );
    let customer_line = json!({
        "kind": "customer", "customerId": customer.id, "amount": "20000.00", "historicalCost": "18000.00"
    });
    let supplier_line = json!({"kind": "supplier", "supplierId": supplier.id, "amount": "1200.01"});
    let initial = write(
        &db,
        &open(vec![customer_line.clone(), supplier_line.clone()]),
    )
    .unwrap();
    assert!(initial.reference.starts_with("OPEN-"));
    let history = db.opening_account_history(customer.id).unwrap();
    assert_eq!(history[0].amount.paisa(), 2_000_000);
    assert_eq!(history[0].historical_cost.unwrap().paisa(), 1_800_000);
    assert_eq!(history[0].collection_location_id, Some(location.id));
    assert!(db.opening_account_history(branch.id).unwrap().is_empty());
    assert_eq!(
        db.opening_account_history(supplier.id).unwrap()[0]
            .amount
            .paisa(),
        120_001
    );

    let wrong_target = json!({"kind": "customer", "customerId": branch.id, "amount": "1"});
    assert!(matches!(
        write(&db, &open(vec![wrong_target])),
        Err(Error::MasterUnavailable)
    ));
    assert!(matches!(
        write(&db, &open(vec![supplier_line])),
        Err(Error::OpeningDuplicate)
    ));
    let other_location = create(
        &db,
        json!({"kind": "location", "name": "Synthetic West", "region": "west"}),
    );
    master(
        &db,
        json!({
            "operation": "update", "id": customer.id, "expectedRevision": customer.revision,
            "data": {
                "kind": "customer", "name": "Synthetic Shop", "pan": "000000010",
                "collectionLocationId": other_location.id
            }
        }),
    );

    let mut revised = customer_line;
    revised["historicalCost"] = json!(null);
    let corrected = correct(&db, &initial, revised.clone());
    assert_eq!(initial.reference, corrected.reference);
    revised["historicalCost"] = json!("0.00");
    correct(&db, &corrected, revised);
    let history = db.opening_account_history(customer.id).unwrap();
    assert_eq!(history.len(), 3);
    assert!(history[0].effective && !history[1].effective && !history[2].effective);
    assert_eq!(history[0].historical_cost.unwrap().paisa(), 0);
    assert!(history[1].historical_cost.is_none());
    assert_eq!(history[0].collection_location_id, Some(location.id));
    assert_eq!(
        history[0].source.reason.as_deref(),
        Some("Reconciled synthetic opening")
    );
}

#[test]
fn ac06_finished_opening_preserves_physical_split_capacity_costs_and_carton_skus() {
    let (_dir, db) = fresh();
    let (boxed, white) = variant(&db, "boxed");
    let (loose, cream) = variant(&db, "loose");
    let opening = open(vec![
        opening_stock(finished(boxed.id, white.id, "10", "10", "5"), None),
        opening_stock(finished(loose.id, cream.id, "2", "30", "1"), Some("0")),
        opening_stock(material(BOXED_CARTON, CARTON_UNIT, "50"), None),
        opening_stock(material(LOOSE_CARTON, CARTON_UNIT, "27"), None),
    ]);
    let posting = write(&db, &opening).unwrap();
    assert_eq!(write(&db, &opening).unwrap(), posting);
    let boxed = stock(&db, json!({"kind": "finished", "colourId": white.id}), None);
    assert_eq!(boxed["stockRevision"], posting.revision);
    assert_eq!(boxed["packedCartons"], "10");
    assert_eq!(boxed["sellablePairs"], "210");
    assert_eq!(boxed["quantity"]["packedPairs"], "200");
    assert_eq!(boxed["quantity"]["damagedPairs"], "5");
    assert_eq!(boxed["item"]["packing"]["cartonMaterialId"], BOXED_CARTON);
    assert!(boxed["history"][0]["historicalCostPerPair"].is_null());
    let loose = stock(&db, json!({"kind": "finished", "colourId": cream.id}), None);
    assert_eq!(loose["packedCartons"], "2");
    assert_eq!(loose["quantity"]["unpackedPairs"], "30");
    assert_eq!(loose["sellablePairs"], "90");
    assert_eq!(loose["item"]["packing"]["cartonMaterialId"], LOOSE_CARTON);
    assert_eq!(loose["history"][0]["historicalCostPerPair"], "0.00");
    for (id, quantity) in [(BOXED_CARTON, "50.000000"), (LOOSE_CARTON, "27.000000")] {
        let report = stock(&db, json!({"kind": "material", "materialId": id}), None);
        assert_eq!(report["quantity"]["quantity"], quantity);
        assert_eq!(report["history"].as_array().unwrap().len(), 1);
    }
}

#[test]
fn ac06_counts_reconcile_effective_and_posted_deltas_and_preserve_archived_history() {
    let (_dir, db) = fresh();
    let (boxed, white) = variant(&db, "boxed");
    let target = json!({"kind": "finished", "colourId": white.id});
    let original = opening_stock(finished(boxed.id, white.id, "4", "20", "2"), None);
    let posting = write(&db, &open(vec![original])).unwrap();
    archive(&db, &boxed);
    let later = count(
        COUNT_DATE,
        &posting.revision,
        finished(boxed.id, white.id, "4", "18", "2"),
    );
    let counted = write(&db, &later).unwrap();
    assert_eq!(write(&db, &later).unwrap(), counted);
    assert!(counted.reference.starts_with("COUNT-"));
    let replacement = opening_stock(finished(boxed.id, white.id, "4", "21", "2"), Some("10.25"));
    let corrected = correct(&db, &posting, replacement.clone());
    let report = stock(&db, target.clone(), None);
    assert_eq!(report["stockRevision"], corrected.revision);
    assert_eq!(report["sellablePairs"], "98");
    assert_eq!(report["history"][0]["effectiveDelta"], Value::Null);
    assert_eq!(report["history"][1]["historicalCostPerPair"], "10.25");
    assert_eq!(report["history"][2]["postedDelta"]["unpackedPairs"], "-2");
    assert_eq!(
        report["history"][2]["effectiveDelta"]["unpackedPairs"],
        "-3"
    );
    assert_eq!(
        report["history"][2]["source"]["reason"],
        "Synthetic recount"
    );
    assert_eq!(
        stock(&db, target.clone(), Some(OPEN_DATE))["sellablePairs"],
        "101"
    );

    let wrong_date = input(
        "2026-07-20",
        json!({
            "operation": "correctOpening", "eventId": posting.event_id, "expectedRevision": corrected.revision,
            "reason": "Synthetic date change", "line": replacement
        }),
    );
    assert!(matches!(
        write(&db, &wrong_date),
        Err(Error::InvalidInput(_))
    ));
    let stale = count(
        COUNT_DATE,
        &counted.revision,
        finished(boxed.id, white.id, "4", "19", "2"),
    );
    assert!(matches!(write(&db, &stale), Err(Error::StaleRevision)));
    let backdated = count(
        "2026-07-18",
        &corrected.revision,
        finished(boxed.id, white.id, "3", "10", "0"),
    );
    write(&db, &backdated).unwrap();
    let report = stock(&db, target, None);
    assert_eq!(report["history"][3]["postedDelta"]["unpackedPairs"], "-2");
    assert_eq!(report["history"][3]["effectiveDelta"]["unpackedPairs"], "8");
    assert_eq!(report["sellablePairs"], "98");
}

#[test]
fn ac03_ac06_atomic_batch_retry_race_and_relationship_validation() {
    let (dir, db) = fresh();
    let (article, colour) = variant(&db, "boxed");
    let (other, _) = variant(&db, "loose");
    let target = json!({"kind": "finished", "colourId": colour.id});
    let line = opening_stock(finished(article.id, colour.id, "1", "10", "1"), None);
    let wrong_article = opening_stock(finished(other.id, colour.id, "1", "0", "0"), None);
    let before = db.status().unwrap().data_revision;
    assert!(matches!(
        write(&db, &open(vec![line.clone(), wrong_article.clone()])),
        Err(Error::OpeningDuplicate)
    ));
    for invalid in [
        wrong_article,
        opening_stock(
            finished(article.id, colour.id, "461168601842738791", "0", "0"),
            None,
        ),
        opening_stock(
            finished(article.id, colour.id, "0", "9223372036854775807", "1"),
            None,
        ),
        opening_stock(finished(article.id, colour.id, "1", "-1", "0"), None),
    ] {
        assert!(
            write(
                &db,
                &open(vec![
                    opening_stock(material(BOXED_CARTON, CARTON_UNIT, "7.123456"), None),
                    invalid
                ])
            )
            .is_err()
        );
    }
    assert_eq!(db.status().unwrap().data_revision, before);
    assert_eq!(stock(&db, target, None)["sellablePairs"], "0");

    let db = Arc::new(db);
    let ready = Arc::new(Barrier::new(2));
    let valid = open(vec![line]);
    let second = {
        let db = db.clone();
        let ready = ready.clone();
        let valid = valid.clone();
        std::thread::spawn(move || {
            ready.wait();
            write(&db, &valid).unwrap()
        })
    };
    ready.wait();
    let posting = write(&db, &valid).unwrap();
    assert_eq!(posting, second.join().unwrap());
    assert!(posting.reference.ends_with("/0001"));
    let mut different = valid.clone();
    different["change"]["lines"][0]["count"]["damagedPairs"] = json!("5");
    assert!(matches!(
        write(&db, &different),
        Err(Error::RequestConflict)
    ));
    let sql = Connection::open(dir.path().join("erp.sqlite3")).unwrap();
    assert_eq!(
        sql.query_row("SELECT count(*) FROM inventory_movements", [], |row| row
            .get::<_, i64>(0))
            .unwrap(),
        1
    );
    assert_eq!(
        sql.query_row("SELECT count(*) FROM posted_events", [], |row| row
            .get::<_, i64>(0))
            .unwrap(),
        1
    );
    assert_eq!(
        sql.query_row("SELECT count(*) FROM opening_inventory_writes", [], |row| {
            row.get::<_, i64>(0)
        })
        .unwrap(),
        1
    );
}

#[test]
fn ac06_ac15_exact_material_counts_and_real_snapshot_restore() {
    let (dir, db) = fresh();
    let unit = create(&db, json!({"kind": "unit", "name": "Synthetic kg"}));
    let item = create(
        &db,
        json!({
            "kind": "material", "name": "Synthetic Cloth", "unitId": unit.id, "minimumStock": "1.000001"
        }),
    );
    let target = json!({"kind": "material", "materialId": item.id});
    let opening = open(vec![opening_stock(
        material(item.id, unit.id, "1.234567"),
        None,
    )]);
    let posted = write(&db, &opening).unwrap();
    let snapshot = db.create_snapshot().unwrap();
    let adjustment = count(
        COUNT_DATE,
        &posted.revision,
        material(item.id, unit.id, "0.934567"),
    );
    write(&db, &adjustment).unwrap();
    let report = stock(&db, target.clone(), None);
    assert_eq!(report["quantity"]["quantity"], "0.934567");
    assert_eq!(report["item"]["minimumStock"], "1.000001");
    assert_eq!(report["history"][1]["postedDelta"]["quantity"], "-0.300000");
    let bad = count(
        COUNT_DATE,
        report["stockRevision"].as_str().unwrap(),
        material(item.id, unit.id, "-0.1"),
    );
    assert!(matches!(write(&db, &bad), Err(Error::InvalidInput(_))));
    let too_precise = count(
        COUNT_DATE,
        &posted.revision,
        material(item.id, unit.id, "0.0000001"),
    );
    assert!(serde_json::from_value::<OpeningInventoryWrite>(too_precise).is_err());

    let sql = Connection::open(dir.path().join("erp.sqlite3")).unwrap();
    sql.pragma_update(None, "foreign_keys", true).unwrap();
    assert!(
        sql.execute("UPDATE inventory_movements SET material_millionths = 0", [])
            .is_err()
    );
    assert!(sql.execute("DELETE FROM inventory_movements", []).is_err());
    assert!(
        sql.execute(
            "UPDATE materials SET unit_id = ?1 WHERE id = ?2",
            [CARTON_UNIT, &item.id.to_string()]
        )
        .is_err()
    );
    let different_unit = create(&db, json!({"kind": "unit", "name": "Synthetic m"}));
    let update: MasterWrite = serde_json::from_value(json!({
        "requestId": Uuid::new_v4(),
        "change": {
            "operation": "update", "id": item.id, "expectedRevision": item.revision,
            "data": {
                "kind": "material", "name": "Synthetic Cloth", "unitId": different_unit.id, "minimumStock": "0"
            }
        }
    })).unwrap();
    assert!(matches!(
        db.write_master(&update),
        Err(Error::InvalidInput(_))
    ));
    let recovery = db.restore_snapshot(&snapshot.name).unwrap();
    assert_eq!(recovery.schema_version, 22);
    drop(sql);
    drop(db);

    let db = Database::open(dir.path()).unwrap();
    assert_eq!(write(&db, &opening).unwrap(), posted);
    let restored = stock(&db, target, None);
    assert_eq!(restored["quantity"]["quantity"], "1.234567");
    assert_eq!(restored["stockRevision"], posted.revision);
    assert_eq!(restored["history"].as_array().unwrap().len(), 1);
    assert_eq!(
        restored["history"][0]["source"]["posting"]["reference"],
        posted.reference
    );
    db.create_snapshot().unwrap();
}

#[test]
fn ac15_m04_rejects_snapshot_with_a_missing_opening_line() {
    let (dir, db) = fresh();
    let (article, colour) = variant(&db, "boxed");
    let (other_article, other_colour) = variant(&db, "loose");
    write(
        &db,
        &open(vec![
            opening_stock(finished(article.id, colour.id, "1", "2", "3"), None),
            opening_stock(
                finished(other_article.id, other_colour.id, "1", "2", "3"),
                None,
            ),
        ]),
    )
    .unwrap();
    let snapshot = db.create_snapshot().unwrap();
    let image = Connection::open(dir.path().join("backups").join(&snapshot.name)).unwrap();
    let trigger: String = image
        .query_row(
            "SELECT sql FROM sqlite_schema WHERE name = 'inventory_movement_no_delete'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    image
        .execute_batch("DROP TRIGGER inventory_movement_no_delete")
        .unwrap();
    image
        .execute(
            "DELETE FROM inventory_movements WHERE target_id = ?1",
            [colour.id.to_string()],
        )
        .unwrap();
    image.execute_batch(&trigger).unwrap();
    let integrity: String = image
        .query_row("PRAGMA integrity_check", [], |row| row.get(0))
        .unwrap();
    assert_eq!(integrity, "ok");
    assert!(
        !image
            .prepare("PRAGMA foreign_key_check")
            .unwrap()
            .exists([])
            .unwrap()
    );
    drop(image);
    assert!(matches!(
        db.restore_snapshot(&snapshot.name),
        Err(Error::InvalidSnapshot)
    ));
    assert_eq!(
        stock(
            &db,
            json!({"kind": "finished", "colourId": colour.id}),
            None
        )["sellablePairs"],
        "22"
    );
}

fn alter_snapshot(image: &Connection, trigger: &str, change: &str) {
    let definition: String = image
        .query_row(
            "SELECT sql FROM sqlite_schema WHERE name = ?1",
            [trigger],
            |row| row.get(0),
        )
        .unwrap();
    image
        .execute_batch(&format!("DROP TRIGGER {trigger}"))
        .unwrap();
    assert_eq!(image.execute(change, []).unwrap(), 1);
    image.execute_batch(&definition).unwrap();
    assert_eq!(
        image
            .query_row("PRAGMA integrity_check", [], |row| row.get::<_, String>(0))
            .unwrap(),
        "ok"
    );
    assert!(
        !image
            .prepare("PRAGMA foreign_key_check")
            .unwrap()
            .exists([])
            .unwrap()
    );
}

#[test]
fn ac15_m04_rejects_a_snapshot_with_a_false_posted_count_baseline() {
    let (dir, db) = fresh();
    let (article, colour) = variant(&db, "boxed");
    let opening = write(
        &db,
        &open(vec![opening_stock(
            finished(article.id, colour.id, "10", "10", "2"),
            None,
        )]),
    )
    .unwrap();
    let adjustment = write(
        &db,
        &count(
            COUNT_DATE,
            &opening.revision,
            finished(article.id, colour.id, "10", "8", "2"),
        ),
    )
    .unwrap();
    let snapshot = db.create_snapshot().unwrap();
    let image = Connection::open(dir.path().join("backups").join(snapshot.name.as_str())).unwrap();
    alter_snapshot(
        &image,
        "inventory_movement_no_update",
        "UPDATE inventory_movements SET previous_unpacked_pairs = 7 WHERE kind = 'count'",
    );
    drop(image);
    assert!(matches!(
        db.restore_snapshot(&snapshot.name),
        Err(Error::InvalidSnapshot)
    ));
    let state = stock(
        &db,
        json!({"kind": "finished", "colourId": colour.id}),
        None,
    );
    assert_eq!(state["stockRevision"], adjustment.revision);
    assert_eq!(state["history"][1]["postedDelta"]["unpackedPairs"], "-2");
}

#[test]
fn ac15_m04_rejects_a_snapshot_that_reattributes_a_customer_opening() {
    let (dir, db) = fresh();
    let original = create(
        &db,
        json!({"kind": "location", "name": "Synthetic East", "region": "east"}),
    );
    let other = create(
        &db,
        json!({"kind": "location", "name": "Synthetic West", "region": "west"}),
    );
    let customer = create(
        &db,
        json!({
            "kind": "customer", "name": "Synthetic Customer", "pan": "100000001",
            "collectionLocationId": original.id
        }),
    );
    write(
        &db,
        &open(vec![json!({
            "kind": "customer", "customerId": customer.id, "amount": "20000.01"
        })]),
    )
    .unwrap();
    let snapshot = db.create_snapshot().unwrap();
    let image = Connection::open(dir.path().join("backups").join(snapshot.name.as_str())).unwrap();
    alter_snapshot(
        &image,
        "opening_account_no_update",
        &format!(
            "UPDATE opening_accounts SET collection_location_id = '{}'",
            other.id
        ),
    );
    drop(image);
    assert!(matches!(
        db.restore_snapshot(&snapshot.name),
        Err(Error::InvalidSnapshot)
    ));
    assert_eq!(
        db.opening_account_history(customer.id).unwrap()[0].collection_location_id,
        Some(original.id)
    );
}

#[test]
fn ac03_ac06_ac15_reconcile_the_mixed_opening_after_snapshot_and_restart() {
    let (dir, db) = fresh();
    let collection = create(
        &db,
        json!({"kind": "location", "name": "Synthetic Collection", "region": "east"}),
    );
    let shop = create(
        &db,
        json!({"kind": "location", "name": "Synthetic Branch", "region": "west"}),
    );
    let customer = create(
        &db,
        json!({
            "kind": "customer", "name": "Synthetic Retail", "pan": "100000002",
            "collectionLocationId": collection.id
        }),
    );
    for (name, address) in [("Shop A", shop.id), ("Shop B", collection.id)] {
        create(
            &db,
            json!({
                "kind": "branch", "customerId": customer.id, "name": name, "locationId": address
            }),
        );
    }
    let supplier = create(
        &db,
        json!({"kind": "supplier", "name": "Synthetic Supplier", "supplierType": "business"}),
    );
    let boxed = master(
        &db,
        json!({
            "operation": "create",
            "data": { "kind": "article", "articleNumber": "557", "sizeRange": "39–43",
                "productionCost": "90.00", "sellingPrice": "100.00" },
            "photo": { "operation": "replace", "pngBase64":
                "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAAAAAA6fptVAAAACklEQVR4nGOoBwAAgQCA05RTSgAAAABJRU5ErkJggg==" }
        }),
    );
    let white = create(
        &db,
        json!({"kind": "colour", "articleId": boxed.id, "name": "White"}),
    );
    let (loose, colour) = variant(&db, "loose");
    let unit = create(&db, json!({"kind": "unit", "name": "Synthetic roll"}));
    let tape = create(
        &db,
        json!({
            "kind": "material", "name": "Synthetic Tape", "unitId": unit.id, "minimumStock": "1.100001"
        }),
    );
    let opening = open(vec![
        json!({"kind": "customer", "customerId": customer.id, "amount": "20000.01", "historicalCost": "18000.02"}),
        json!({"kind": "supplier", "supplierId": supplier.id, "amount": "500.25"}),
        opening_stock(finished(boxed.id, white.id, "10", "10", "2"), None),
        opening_stock(finished(loose.id, colour.id, "2", "30", "1"), Some("0.00")),
        opening_stock(material(tape.id, unit.id, "1.234567"), None),
        opening_stock(material(BOXED_CARTON, CARTON_UNIT, "50"), None),
        opening_stock(material(LOOSE_CARTON, CARTON_UNIT, "27"), None),
    ]);
    let original = write(&db, &opening).unwrap();
    assert_eq!(original.reference, "OPEN-83/0001");
    assert_eq!(write(&db, &opening).unwrap(), original);
    let mut duplicate = opening.clone();
    duplicate["requestId"] = json!(Uuid::new_v4());
    assert!(matches!(
        write(&db, &duplicate),
        Err(Error::OpeningDuplicate)
    ));
    let white_target = json!({"kind": "finished", "colourId": white.id});
    let initial = stock(&db, white_target.clone(), None);
    assert_eq!(initial["sellablePairs"], "210");

    let finished_count = count(
        COUNT_DATE,
        &original.revision,
        finished(boxed.id, white.id, "10", "8", "3"),
    );
    let adjustment = write(&db, &finished_count).unwrap();
    assert_eq!(adjustment.reference, "COUNT-83/0001");
    let material_count = write(
        &db,
        &count(
            COUNT_DATE,
            &original.revision,
            material(tape.id, unit.id, "0.934567"),
        ),
    )
    .unwrap();
    assert_eq!(material_count.reference, "COUNT-83/0002");
    let replacement = correct(
        &db,
        &original,
        opening_stock(finished(boxed.id, white.id, "10", "11", "2"), None),
    );
    let account = correct(
        &db,
        &replacement,
        json!({
            "kind": "customer", "customerId": customer.id, "amount": "20005.01", "historicalCost": null
        }),
    );
    assert_eq!(account.reference, original.reference);

    let photo_id = boxed.photo_id.unwrap();
    let photo = serde_json::to_value(db.read_photograph(photo_id).unwrap()).unwrap();
    let snapshot = db.create_snapshot().unwrap();
    let discard_count = write(
        &db,
        &count(
            COUNT_DATE,
            &replacement.revision,
            finished(boxed.id, white.id, "10", "7", "3"),
        ),
    )
    .unwrap();
    assert_eq!(discard_count.reference, "COUNT-83/0003");
    let recovery = db.restore_snapshot(&snapshot.name).unwrap();
    assert_eq!(recovery.data_revision, discard_count.revision);
    drop(db);
    let db = Database::open(dir.path()).unwrap();
    assert_eq!(db.status().unwrap().data_revision, account.revision);
    assert_eq!(db.read_master(boxed.id).unwrap(), boxed);
    assert_eq!(
        serde_json::to_value(db.read_photograph(photo_id).unwrap()).unwrap(),
        photo
    );
    assert_eq!(write(&db, &finished_count).unwrap(), adjustment);
    assert_eq!(write(&db, &opening).unwrap(), original);

    let customer_history = db.opening_account_history(customer.id).unwrap();
    assert_eq!(customer_history.len(), 2);
    assert_eq!(customer_history[0].amount.paisa(), 2_000_501);
    assert!(customer_history[0].historical_cost.is_none());
    assert_eq!(
        customer_history[1].historical_cost.unwrap().paisa(),
        1_800_002
    );
    assert_eq!(
        customer_history[0].collection_location_id,
        Some(collection.id)
    );
    assert_eq!(
        db.opening_account_history(supplier.id).unwrap()[0]
            .amount
            .paisa(),
        50_025
    );

    let white_stock = stock(&db, white_target, None);
    assert_eq!(white_stock["sellablePairs"], "208");
    assert_eq!(white_stock["quantity"]["damagedPairs"], "3");
    assert_eq!(
        white_stock["history"][2]["postedDelta"]["unpackedPairs"],
        "-2"
    );
    assert_eq!(
        white_stock["history"][2]["effectiveDelta"]["unpackedPairs"],
        "-3"
    );
    let loose_stock = stock(&db, json!({"kind":"finished","colourId":colour.id}), None);
    assert_eq!(loose_stock["sellablePairs"], "90");
    assert_eq!(loose_stock["quantity"]["unpackedPairs"], "30");
    assert_eq!(loose_stock["history"][0]["historicalCostPerPair"], "0.00");
    for (id, expected) in [
        (tape.id.to_string(), "0.934567"),
        (BOXED_CARTON.to_owned(), "50.000000"),
        (LOOSE_CARTON.to_owned(), "27.000000"),
    ] {
        let quantities = stock(&db, json!({"kind":"material","materialId":id}), None);
        assert_eq!(quantities["quantity"]["quantity"], expected);
    }

    let sql = Connection::open(dir.path().join("erp.sqlite3")).unwrap();
    assert_eq!(
        sql.query_row(
            "SELECT count(*) FROM customer_branches WHERE customer_id = ?1",
            [customer.id.to_string()],
            |row| row.get::<_, i64>(0),
        )
        .unwrap(),
        2
    );
    assert_eq!(
        sql.query_row(
            "SELECT group_concat(prefix || ':' || n, ',') FROM (
            SELECT prefix, count(*) AS n FROM posted_events GROUP BY prefix ORDER BY prefix
        )",
            [],
            |row| row.get::<_, String>(0),
        )
        .unwrap(),
        "COUNT:2,OPEN:1"
    );
    assert_eq!(
        sql.query_row("PRAGMA integrity_check", [], |row| row.get::<_, String>(0))
            .unwrap(),
        "ok"
    );
    assert!(
        !sql.prepare("PRAGMA foreign_key_check")
            .unwrap()
            .exists([])
            .unwrap()
    );
    drop(sql);
    let after_restore = write(
        &db,
        &count(
            COUNT_DATE,
            &replacement.revision,
            finished(boxed.id, white.id, "10", "8", "3"),
        ),
    )
    .unwrap();
    assert_eq!(after_restore.reference, "COUNT-83/0004");
}
