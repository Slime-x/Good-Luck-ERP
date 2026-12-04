use std::sync::{Arc, Barrier};

use good_luck_footwear_erp::{
    Error,
    db::{
        Database,
        master::{MasterRecord, MasterWrite},
        opening_inventory::{OpeningInventoryWrite, Posting, StockQuery},
        production::{ProductionDraft, ProductionPreview, ProductionQuery, ProductionWrite},
    },
};
use rusqlite::Connection;
use serde_json::{Value, json};
use tempfile::{TempDir, tempdir};
use uuid::Uuid;

const OPEN: &str = "2026-07-17";
const FIRST: &str = "2026-07-18";
const SECOND: &str = "2026-07-19";
const THIRD: &str = "2026-07-20";
const BOX: &str = "00000000-0000-4000-8000-000000000002";
const LOOSE: &str = "00000000-0000-4000-8000-000000000003";
const UNIT: &str = "00000000-0000-4000-8000-000000000001";

fn fresh() -> (TempDir, Database) {
    let dir = tempdir().unwrap();
    let db = Database::open(dir.path()).unwrap();
    (dir, db)
}

fn master(db: &Database, change: Value) -> MasterRecord {
    let request: MasterWrite = serde_json::from_value(json!({
        "requestId": Uuid::new_v4(), "change": change
    }))
    .unwrap();
    db.write_master(&request).unwrap()
}

fn create(db: &Database, data: Value) -> MasterRecord {
    master(db, json!({"operation": "create", "data": data}))
}

fn variant(db: &Database, mode: &str) -> (MasterRecord, MasterRecord) {
    let article = create(
        db,
        json!({
            "kind": "article", "articleNumber": mode, "sizeRange": "39–43",
            "packingMode": mode, "productionCost": "200", "sellingPrice": "300"
        }),
    );
    let colour = create(
        db,
        json!({"kind": "colour", "articleId": article.id, "name": "White"}),
    );
    (article, colour)
}

fn line(article: &MasterRecord, colour: &MasterRecord, pairs: &str) -> Value {
    json!({"articleId": article.id, "colourId": colour.id, "pairs": pairs})
}

fn draft(department: &str, date: &str, total: Option<&str>, lines: Vec<Value>) -> Value {
    json!({"department": department, "businessDate": date, "change": {
        "operation": "post", "totalPairs": total, "lines": lines
    }})
}

fn preview(db: &Database, draft: &Value) -> Result<ProductionPreview, Error> {
    let input: ProductionDraft = serde_json::from_value(draft.clone()).unwrap();
    db.preview_production(&input)
}

fn input(db: &Database, draft: Value, confirm: bool) -> Value {
    json!({
        "requestId": Uuid::new_v4(), "expectedDataRevision": db.status().unwrap().data_revision,
        "allowBackdate": true, "allowCartonShortage": confirm, "draft": draft
    })
}

fn write(db: &Database, input: &Value) -> Result<Posting, Error> {
    let request: ProductionWrite = serde_json::from_value(input.clone()).unwrap();
    db.write_production(&request)
}

fn post(db: &Database, draft: Value) -> Posting {
    write(db, &input(db, draft, false)).unwrap()
}

fn ledger(db: &Database, query: Value) -> Value {
    let query: ProductionQuery = serde_json::from_value(query).unwrap();
    serde_json::to_value(db.production_history(query).unwrap()).unwrap()
}

fn stock(db: &Database, target: Value, through: Option<&str>) -> Value {
    let query: StockQuery =
        serde_json::from_value(json!({"target": target, "throughDate": through})).unwrap();
    serde_json::to_value(db.inventory_stock(query).unwrap()).unwrap()
}

fn finished(db: &Database, colour: &MasterRecord, through: Option<&str>) -> Value {
    stock(
        db,
        json!({"kind": "finished", "colourId": colour.id}),
        through,
    )
}

fn material(db: &Database, id: &str) -> Value {
    stock(db, json!({"kind": "material", "materialId": id}), None)
}

fn opening(db: &Database, change: Value, date: &str) -> Result<Posting, Error> {
    let request: OpeningInventoryWrite = serde_json::from_value(json!({
        "requestId": Uuid::new_v4(), "businessDate": date, "allowBackdate": true, "change": change
    }))
    .unwrap();
    db.write_opening_inventory(&request)
}

fn cartons(id: &str, quantity: &str) -> Value {
    json!({"kind": "material", "materialId": id, "unitId": UNIT, "quantity": quantity})
}

fn open_cartons(db: &Database, boxed: &str, loose: &str) {
    opening(
        db,
        json!({"operation": "open", "lines": [
            {"kind": "stock", "count": cartons(BOX, boxed)},
            {"kind": "stock", "count": cartons(LOOSE, loose)}
        ]}),
        OPEN,
    )
    .unwrap();
}

#[test]
fn ac07_ac08_multiline_packing_remainder_and_upper_totals() {
    let (_dir, db) = fresh();
    let (boxed, white) = variant(&db, "boxed");
    let black = create(
        &db,
        json!({"kind":"colour", "articleId":boxed.id, "name":"Black"}),
    );
    let (loose, cream) = variant(&db, "loose");
    let tape = create(
        &db,
        json!({"kind":"material", "name":"Tape", "unitId":UNIT, "minimumStock":"0"}),
    );
    open_cartons(&db, "30", "25");
    let request = draft(
        "shoe",
        FIRST,
        Some("529"),
        vec![
            line(&boxed, &white, "200"),
            line(&loose, &cream, "300"),
            line(&boxed, &black, "19"),
            line(&boxed, &white, "10"),
        ],
    );
    let before = db.status().unwrap().data_revision;
    let review = preview(&db, &request).unwrap();
    assert_eq!(review.total_pairs.pairs(), 529);
    assert_eq!(review.data_revision, before);
    assert!(review.stock.unwrap().shortages.is_empty());
    assert_eq!(db.status().unwrap().data_revision, before);
    assert_eq!(finished(&db, &white, None)["sellablePairs"], "0");
    let first = post(&db, request);
    assert_eq!(first.reference, "SHOE-83/0001");
    assert_eq!(
        finished(&db, &white, None)["quantity"],
        json!({
            "kind":"finished", "packedPairs":"200", "unpackedPairs":"10", "damagedPairs":"0"
        })
    );
    assert_eq!(finished(&db, &cream, None)["packedCartons"], "10");
    assert_eq!(finished(&db, &black, None)["packedCartons"], "0");
    assert_eq!(material(&db, BOX)["quantity"]["quantity"], "20.000000");
    assert_eq!(material(&db, LOOSE)["quantity"]["quantity"], "15.000000");
    post(
        &db,
        draft("shoe", SECOND, None, vec![line(&boxed, &white, "10")]),
    );
    let state = finished(&db, &white, None);
    assert_eq!(state["packedCartons"], "11");
    assert_eq!(state["quantity"]["unpackedPairs"], "0");
    assert_eq!(state["sellablePairs"], "220");
    assert_eq!(finished(&db, &white, Some(FIRST))["sellablePairs"], "210");
    assert_eq!(material(&db, BOX)["quantity"]["quantity"], "19.000000");
    assert_eq!(
        material(&db, tape.id.to_string().as_str())["quantity"]["quantity"],
        "0.000000"
    );
    let upper = draft("upper", FIRST, None, vec![line(&boxed, &white, "1000")]);
    assert!(preview(&db, &upper).unwrap().stock.is_none());
    assert_eq!(post(&db, upper).reference, "UPPER-83/0001");
    assert_eq!(finished(&db, &white, None), state);
    assert_eq!(material(&db, BOX)["quantity"]["quantity"], "19.000000");
    assert_eq!(
        ledger(&db, json!({"department":"upper"}))["totalPairs"],
        "1000"
    );
    let report = ledger(
        &db,
        json!({"department":"shoe", "fromDate":FIRST, "throughDate":FIRST}),
    );
    assert_eq!(report["totalPairs"], "529");
    assert_eq!(report["records"][0]["lines"].as_array().unwrap().len(), 4);
    assert_eq!(
        report["records"][0]["lines"][1]["packing"]["cartonMaterialId"],
        LOOSE
    );
    assert_eq!(
        ledger(&db, json!({"department":"shoe", "colourId":white.id}))["totalPairs"],
        "220"
    );
    assert_eq!(
        ledger(&db, json!({"department":"shoe", "articleId":boxed.id}))["totalPairs"],
        "239"
    );
}

#[test]
fn ac07_ac16_shortage_preview_confirmation_and_negative_count_baseline() {
    let (_dir, db) = fresh();
    let (boxed, white) = variant(&db, "boxed");
    let request = draft("shoe", FIRST, Some("20"), vec![line(&boxed, &white, "20")]);
    let review = serde_json::to_value(preview(&db, &request).unwrap()).unwrap();
    assert_eq!(review["stock"]["shortages"][0]["materialId"], BOX);
    assert_eq!(review["stock"]["shortages"][0]["cartonsUsed"], "1.000000");
    assert_eq!(
        review["stock"]["shortages"][0]["resultingQuantity"],
        "-1.000000"
    );
    assert!(
        review["stock"]["balances"]
            .as_array()
            .unwrap()
            .iter()
            .any(|row| { row["item"]["materialId"] == BOX && row["belowMinimum"] == true })
    );
    let mut input = input(&db, request, false);
    assert!(matches!(write(&db, &input), Err(Error::CartonShortage)));
    assert_eq!(db.status().unwrap().data_revision, review["dataRevision"]);
    assert_eq!(ledger(&db, json!({"department":"shoe"}))["totalPairs"], "0");
    assert_eq!(material(&db, BOX)["quantity"]["quantity"], "0.000000");
    assert_eq!(finished(&db, &white, None)["packedCartons"], "0");
    input["allowCartonShortage"] = json!(true);
    let receipt = write(&db, &input).unwrap();
    assert_eq!(receipt.reference, "SHOE-83/0001");
    assert_eq!(receipt, write(&db, &input).unwrap());
    assert_eq!(material(&db, BOX)["quantity"]["quantity"], "-1.000000");
    assert_eq!(finished(&db, &white, None)["packedCartons"], "1");
    assert_eq!(
        ledger(&db, json!({"department":"shoe"}))["records"][0]["shortageConfirmed"],
        true
    );

    opening(
        &db,
        json!({"operation":"count", "reason":"Synthetic material recount",
        "expectedStockRevision":receipt.revision, "count":cartons(BOX, "0")}),
        SECOND,
    )
    .unwrap();
    let counted = material(&db, BOX);
    assert_eq!(counted["history"][1]["kind"], "count");
    assert_eq!(counted["history"][1]["postedDelta"]["quantity"], "1.000000");
    assert_eq!(counted["quantity"]["quantity"], "0.000000");
    db.create_snapshot().unwrap();
}

#[test]
fn ac07_ac08_opening_counts_and_corrections_restate_later_production() {
    let (dir, db) = fresh();
    let (boxed, white) = variant(&db, "boxed");
    open_cartons(&db, "30", "20");
    let count = json!({"kind":"finished", "articleId":boxed.id, "colourId":white.id,
        "packedCartons":"4", "unpackedPairs":"10", "damagedPairs":"22"});
    opening(
        &db,
        json!({"operation":"open", "lines":[{"kind":"stock","count":count}]}),
        OPEN,
    )
    .unwrap();
    assert_eq!(material(&db, BOX)["quantity"]["quantity"], "30.000000");
    let first = post(
        &db,
        draft("shoe", FIRST, None, vec![line(&boxed, &white, "10")]),
    );
    let second = post(
        &db,
        draft("shoe", SECOND, None, vec![line(&boxed, &white, "10")]),
    );
    assert_eq!(finished(&db, &white, None)["packedCartons"], "5");
    let edit = json!({"department":"shoe", "businessDate":FIRST, "change":{
        "operation":"edit", "eventId":first.event_id, "expectedRevision":first.revision,
        "reason":"Correct synthetic tally", "lines":[line(&boxed, &white, "9")]
    }});
    let effect = serde_json::to_value(preview(&db, &edit).unwrap()).unwrap();
    assert!(
        effect["stock"]["movements"]
            .as_array()
            .unwrap()
            .iter()
            .any(|change| {
                change["eventId"] == second.event_id.to_string()
                    && change["after"]["quantity"] == "-1.000000"
            })
    );
    let updated = post(&db, edit);
    assert_eq!(first.event_id, updated.event_id);
    assert_eq!(first.reference, updated.reference);
    let stock = finished(&db, &white, None);
    assert_eq!(stock["sellablePairs"], "109");
    assert_eq!(stock["quantity"]["damagedPairs"], "22");
    assert_eq!(stock["quantity"]["unpackedPairs"], "9");
    assert_eq!(stock["history"][1]["effectiveDelta"], Value::Null);
    assert_eq!(
        stock["history"][3]["reconciliationRevision"],
        updated.revision
    );
    let box_state = material(&db, BOX);
    assert_eq!(box_state["quantity"]["quantity"], "29.000000");
    assert_eq!(
        box_state["history"][2]["postedDelta"]["quantity"],
        "0.000000"
    );
    assert_eq!(
        box_state["history"][2]["effectiveDelta"]["quantity"],
        "-1.000000"
    );
    let saved = db.create_snapshot().unwrap();

    let void = json!({"department":"shoe", "businessDate":FIRST, "change":{
        "operation":"void", "eventId":updated.event_id, "expectedRevision":updated.revision,
        "reason":"Void synthetic tally"
    }});
    let voided = post(&db, void);
    let records = ledger(
        &db,
        json!({"department":"shoe", "eventId":first.event_id,"includeHistory":true}),
    );
    assert_eq!(records["records"].as_array().unwrap().len(), 3);
    assert_eq!(records["records"][0]["action"], "void");
    assert_eq!(records["totalPairs"], "0");
    assert_eq!(
        finished(&db, &white, None)["stockRevision"],
        voided.revision
    );
    assert_eq!(finished(&db, &white, None)["sellablePairs"], "100");
    drop(db);

    let db = Database::open(dir.path()).unwrap();
    assert_eq!(
        ledger(&db, json!({"department":"shoe"}))["totalPairs"],
        "10"
    );
    db.restore_snapshot(&saved.name).unwrap();
    assert_eq!(finished(&db, &white, None)["sellablePairs"], "109");
    assert_eq!(material(&db, BOX)["quantity"]["quantity"], "29.000000");
    assert_eq!(
        ledger(&db, json!({"department":"shoe"}))["totalPairs"],
        "19"
    );
    let connection = Connection::open(dir.path().join("erp.sqlite3")).unwrap();
    assert_eq!(
        connection
            .query_row("PRAGMA integrity_check", [], |row| row.get::<_, String>(0))
            .unwrap(),
        "ok"
    );
    assert!(
        !connection
            .prepare("PRAGMA foreign_key_check")
            .unwrap()
            .exists([])
            .unwrap()
    );
}

#[test]
fn ac03_input_errors_archive_stale_and_duplicate_requests_are_atomic() {
    let (dir, db) = fresh();
    let (boxed, white) = variant(&db, "boxed");
    let (loose, cream) = variant(&db, "loose");
    open_cartons(&db, "30", "20");
    let bad_inputs = [
        (
            draft("shoe", FIRST, Some("3"), vec![line(&boxed, &white, "2")]),
            "invalidInput",
        ),
        (
            draft("shoe", FIRST, None, vec![line(&boxed, &white, "0")]),
            "invalidInput",
        ),
        (
            draft(
                "shoe",
                FIRST,
                None,
                vec![line(&boxed, &white, "20"), line(&boxed, &cream, "1")],
            ),
            "invalidInput",
        ),
        (
            draft(
                "shoe",
                FIRST,
                None,
                vec![
                    line(&boxed, &white, "9223372036854775807"),
                    line(&boxed, &white, "1"),
                ],
            ),
            "overflow",
        ),
        (
            draft(
                "shoe",
                FIRST,
                None,
                vec![line(&boxed, &white, "9223372036854775807")],
            ),
            "overflow",
        ),
    ];
    let baseline = db.status().unwrap().data_revision;
    for (bad, code) in bad_inputs {
        assert_eq!(write(&db, &input(&db, bad, true)).unwrap_err().code(), code);
        assert_eq!(db.status().unwrap().data_revision, baseline);
        assert_eq!(finished(&db, &white, None)["sellablePairs"], "0");
    }
    let invalid_pairs = draft("upper", FIRST, None, vec![line(&boxed, &white, "1.5")]);
    assert!(serde_json::from_value::<ProductionDraft>(invalid_pairs).is_err());
    let valid = draft("shoe", FIRST, None, vec![line(&boxed, &white, "20")]);
    let stale = input(&db, valid.clone(), false);
    master(
        &db,
        json!({"operation":"archive", "id":cream.id, "expectedRevision":cream.revision}),
    );
    assert!(matches!(write(&db, &stale), Err(Error::StaleRevision)));
    let archived = draft("shoe", FIRST, None, vec![line(&loose, &cream, "30")]);
    assert!(matches!(
        write(&db, &input(&db, archived, false)),
        Err(Error::MasterUnavailable)
    ));

    let request = input(&db, valid.clone(), false);
    let barrier = Barrier::new(2);
    let db = Arc::new(db);
    let receipt = std::thread::scope(|scope| {
        let again = scope.spawn(|| {
            barrier.wait();
            write(&db, &request).unwrap()
        });
        barrier.wait();
        let receipt = write(&db, &request).unwrap();
        assert_eq!(again.join().unwrap(), receipt);
        receipt
    });
    assert_eq!(receipt.reference, "SHOE-83/0001");
    let mut conflict = request.clone();
    conflict["allowCartonShortage"] = json!(true);
    assert!(matches!(write(&db, &conflict), Err(Error::RequestConflict)));
    assert!(matches!(
        write(&db, &input(&db, valid, false)),
        Err(Error::ProductionDuplicate)
    ));
    master(
        &db,
        json!({"operation":"archive", "id":boxed.id, "expectedRevision":boxed.revision}),
    );
    let archived_parent = draft("upper", SECOND, None, vec![line(&boxed, &white, "2")]);
    assert!(matches!(
        preview(&db, &archived_parent),
        Err(Error::MasterUnavailable)
    ));
    let historic = json!({"department":"shoe", "businessDate":FIRST, "change":{
        "operation":"edit", "eventId":receipt.event_id, "expectedRevision":receipt.revision,
        "reason":"Correct archived variant", "lines":[line(&boxed, &white, "19")]
    }});
    post(&db, historic);
    assert_eq!(finished(&db, &white, None)["sellablePairs"], "19");
    db.create_snapshot().unwrap();
    let conn = Connection::open(dir.path().join("erp.sqlite3")).unwrap();
    let counts = conn.query_row(
        "SELECT (SELECT count(*) FROM production_writes), (SELECT count(*) FROM production_lines),
            (SELECT last_number FROM reference_counters WHERE prefix = 'SHOE')",
        [], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?))
    ).unwrap();
    assert_eq!(counts, (2, 2, 1));
    assert!(
        conn.execute("UPDATE production_lines SET pairs = 42", [])
            .is_err()
    );
    assert!(
        conn.execute("DELETE FROM production_stock_movements", [])
            .is_err()
    );
}

#[test]
fn ac08_later_physical_count_anchors_inventory_and_can_reflow_future_packing() {
    let (_dir, db) = fresh();
    let (boxed, white) = variant(&db, "boxed");
    open_cartons(&db, "5", "0");
    let first = post(
        &db,
        draft("shoe", FIRST, None, vec![line(&boxed, &white, "19")]),
    );
    let later = post(
        &db,
        draft("shoe", THIRD, None, vec![line(&boxed, &white, "1")]),
    );
    assert_eq!(material(&db, BOX)["quantity"]["quantity"], "4.000000");
    let count = |revision: &str, unpacked: &str| {
        json!({"operation":"count", "reason":"Synthetic physical check",
        "expectedStockRevision":revision, "count":{"kind":"finished", "articleId":boxed.id, "colourId":white.id,
            "packedCartons":"0", "unpackedPairs":unpacked,"damagedPairs":"2"}})
    };
    assert!(matches!(
        opening(&db, count(&first.revision, "18"), SECOND),
        Err(Error::StaleRevision)
    ));
    let posted = opening(&db, count(&later.revision, "18"), SECOND).unwrap();
    let at_count = finished(&db, &white, Some(SECOND));
    assert_eq!(at_count["history"][1]["postedDelta"]["unpackedPairs"], "-1");
    assert_eq!(at_count["sellablePairs"], "18");
    let current = finished(&db, &white, None);
    assert_eq!(current["quantity"]["unpackedPairs"], "19");
    assert_eq!(current["quantity"]["damagedPairs"], "2");
    assert_eq!(material(&db, BOX)["quantity"]["quantity"], "5.000000");
    assert_eq!(material(&db, BOX)["stockRevision"], posted.revision);
    assert_eq!(
        ledger(&db, json!({"department":"shoe"}))["totalPairs"],
        "20"
    );
    db.create_snapshot().unwrap();
}

#[test]
fn ac16_backdated_reconciliation_rejects_unconfirmed_downstream_shortages() {
    let (_dir, db) = fresh();
    let (boxed, white) = variant(&db, "boxed");
    open_cartons(&db, "1", "0");
    let first = post(
        &db,
        draft("shoe", FIRST, None, vec![line(&boxed, &white, "19")]),
    );
    post(
        &db,
        draft("shoe", THIRD, None, vec![line(&boxed, &white, "1")]),
    );
    let before = db.status().unwrap().data_revision;
    let expected = material(&db, BOX)["stockRevision"].clone();
    let count = json!({"operation":"count", "reason":"Earlier synthetic count",
        "expectedStockRevision":expected, "count":cartons(BOX, "0")});
    assert!(matches!(
        opening(&db, count, SECOND),
        Err(Error::StockReconciliation(_))
    ));
    assert_eq!(db.status().unwrap().data_revision, before);
    let edit = json!({"department":"shoe", "businessDate":FIRST, "change":{
        "operation":"edit", "eventId":first.event_id, "expectedRevision":first.revision,
        "reason":"Earlier synthetic tally correction", "lines":[line(&boxed, &white, "39")]
    }});
    let review = preview(&db, &edit).unwrap();
    let warnings = review.stock.unwrap().shortages;
    assert_eq!(warnings.len(), 1);
    assert_eq!(warnings[0].business_date, THIRD);
    assert_eq!(warnings[0].resulting_quantity.millionths(), -1_000_000);
    let mut request = input(&db, edit, false);
    assert!(matches!(write(&db, &request), Err(Error::CartonShortage)));
    assert_eq!(db.status().unwrap().data_revision, before);
    assert_eq!(finished(&db, &white, None)["sellablePairs"], "20");
    request["allowCartonShortage"] = json!(true);
    write(&db, &request).unwrap();
    assert_eq!(material(&db, BOX)["quantity"]["quantity"], "-1.000000");
    assert_eq!(finished(&db, &white, None)["packedCartons"], "2");
    db.create_snapshot().unwrap();
}

#[test]
fn ac07_daily_records_have_no_fixed_line_limit() {
    let (_dir, db) = fresh();
    let (boxed, white) = variant(&db, "boxed");
    let lines = vec![line(&boxed, &white, "1"); 1100];
    let posted = post(&db, draft("upper", FIRST, None, lines));
    let result = ledger(
        &db,
        json!({"department":"upper", "eventId":posted.event_id}),
    );
    assert_eq!(result["totalPairs"], "1100");
    assert_eq!(
        result["records"][0]["lines"].as_array().unwrap().len(),
        1100
    );
    assert_eq!(finished(&db, &white, None)["sellablePairs"], "0");
    assert_eq!(material(&db, BOX)["quantity"]["quantity"], "0.000000");
}

#[test]
fn ac15_rejects_a_structurally_valid_snapshot_with_incorrect_carton_use() {
    let (dir, db) = fresh();
    let (boxed, white) = variant(&db, "boxed");
    open_cartons(&db, "5", "0");
    post(
        &db,
        draft("shoe", FIRST, None, vec![line(&boxed, &white, "20")]),
    );
    let good = db.create_snapshot().unwrap();
    let backup = dir.path().join("backups").join(&good.name);
    let conn = Connection::open(backup).unwrap();
    let guard: String = conn
        .query_row(
            "SELECT sql FROM sqlite_schema WHERE name = 'production_stock_no_update'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    conn.execute_batch("DROP TRIGGER production_stock_no_update")
        .unwrap();
    assert_eq!(conn.execute(
        "UPDATE production_stock_movements SET material_millionths = -2000000 WHERE target_id = ?1",
        [BOX],
    ).unwrap(), 1);
    conn.execute_batch(&guard).unwrap();
    assert_eq!(
        conn.query_row("PRAGMA integrity_check", [], |row| row.get::<_, String>(0))
            .unwrap(),
        "ok"
    );
    assert!(
        !conn
            .prepare("PRAGMA foreign_key_check")
            .unwrap()
            .exists([])
            .unwrap()
    );
    drop(conn);
    assert!(matches!(
        db.restore_snapshot(&good.name),
        Err(Error::InvalidSnapshot)
    ));
    assert_eq!(material(&db, BOX)["quantity"]["quantity"], "4.000000");
    assert_eq!(finished(&db, &white, None)["packedCartons"], "1");
}

#[test]
fn ac08_finished_catalogue_balances_use_the_same_projection_as_stock_history() {
    let (_dir, db) = fresh();
    let (article, colour) = variant(&db, "boxed");
    open_cartons(&db, "20", "0");
    let first = post(
        &db,
        draft("shoe", FIRST, None, vec![line(&article, &colour, "210")]),
    );
    let balances = db.finished_stock_balances(&[colour.id]).unwrap();
    assert_eq!(balances[0].packed_cartons.pairs(), 10);
    assert_eq!(balances[0].unpacked_pairs.pairs(), 10);
    assert_eq!(balances[0].sellable_pairs.pairs(), 210);
    let void = json!({"department":"shoe", "businessDate":FIRST, "change":{
        "operation":"void", "eventId":first.event_id, "expectedRevision":first.revision,
        "reason":"Synthetic production void"
    }});
    post(&db, void);
    let balances = db.finished_stock_balances(&[colour.id]).unwrap();
    let history = finished(&db, &colour, None);
    assert_eq!(
        balances[0].packed_cartons.pairs().to_string(),
        history["packedCartons"]
    );
    assert_eq!(history["sellablePairs"], "0");
    assert_eq!(balances[0].sellable_pairs.pairs(), 0);
}

#[test]
fn ac07_ac08_ac16_independent_m05_reconciliation() {
    use rusqlite::{OpenFlags, params};

    let (dir, db) = fresh();
    let (boxed, white) = variant(&db, "boxed");
    let (loose, cream) = variant(&db, "loose");
    let blue = create(
        &db,
        json!({"kind":"colour", "articleId":boxed.id, "name":"Blue"}),
    );
    let red = create(
        &db,
        json!({"kind":"colour", "articleId":boxed.id, "name":"Red"}),
    );
    let tape = create(
        &db,
        json!({"kind":"material", "name":"Synthetic tape", "unitId":UNIT,"minimumStock":"0"}),
    );
    let boxed_cartons = db.read_master(Uuid::parse_str(BOX).unwrap()).unwrap();
    master(
        &db,
        json!({
            "operation": "update", "id": boxed_cartons.id, "expectedRevision": boxed_cartons.revision,
            "data": {"kind": "material", "name": "Boxed big carton", "unitId": UNIT, "minimumStock": "16"}
        }),
    );
    let tape_id = tape.id.to_string();
    let targets = [white.id, blue.id, red.id, cream.id];
    let expect_stock = |db: &Database,
                        expected: [(i64, i64, i64, i64); 4],
                        boxed_qty: &str,
                        loose_qty: &str,
                        tape_qty: &str| {
        let rows = db.finished_stock_balances(&targets).unwrap();
        let actual: Vec<_> = rows
            .iter()
            .map(|row| {
                (
                    row.packed_cartons.pairs(),
                    row.unpacked_pairs.pairs(),
                    row.sellable_pairs.pairs(),
                    row.damaged_pairs.pairs(),
                )
            })
            .collect();
        assert_eq!(actual, expected);
        assert_eq!(material(db, BOX)["quantity"]["quantity"], boxed_qty);
        assert_eq!(material(db, LOOSE)["quantity"]["quantity"], loose_qty);
        assert_eq!(material(db, &tape_id)["quantity"]["quantity"], tape_qty);
    };

    let observed = json!({"kind":"finished", "articleId":boxed.id, "colourId":red.id,
        "packedCartons":"2", "unpackedPairs":"5", "damagedPairs":"3"});
    opening(
        &db,
        json!({"operation":"open", "lines":[
            {"kind":"stock", "count":observed},
            {"kind":"stock", "count":cartons(BOX, "25")},
            {"kind":"stock", "count":cartons(LOOSE, "17")},
            {"kind":"stock", "count":cartons(&tape_id, "2.125")}
        ]}),
        OPEN,
    )
    .unwrap();
    expect_stock(
        &db,
        [(0, 0, 0, 0), (0, 0, 0, 0), (2, 5, 45, 3), (0, 0, 0, 0)],
        "25.000000",
        "17.000000",
        "2.125000",
    );

    let first_draft = draft(
        "shoe",
        FIRST,
        Some("500"),
        vec![
            line(&boxed, &white, "180"),
            line(&boxed, &white, "20"),
            line(&loose, &cream, "300"),
        ],
    );
    let planned = serde_json::to_value(preview(&db, &first_draft).unwrap()).unwrap();
    assert_eq!(planned["stock"]["shortages"], json!([]));
    let boxed_balance = planned["stock"]["balances"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["item"]["materialId"] == BOX)
        .unwrap();
    assert_eq!(boxed_balance["after"]["quantity"], "15.000000");
    assert_eq!(boxed_balance["belowMinimum"], true);
    let first = post(&db, first_draft);
    expect_stock(
        &db,
        [
            (10, 0, 200, 0),
            (0, 0, 0, 0),
            (2, 5, 45, 3),
            (10, 0, 300, 0),
        ],
        "15.000000",
        "7.000000",
        "2.125000",
    );

    let second_request = input(
        &db,
        draft(
            "shoe",
            SECOND,
            Some("222"),
            vec![
                line(&boxed, &blue, "210"),
                line(&boxed, &white, "7"),
                line(&loose, &cream, "5"),
            ],
        ),
        false,
    );
    let second = write(&db, &second_request).unwrap();
    expect_stock(
        &db,
        [
            (10, 7, 207, 0),
            (10, 10, 210, 0),
            (2, 5, 45, 3),
            (10, 5, 305, 0),
        ],
        "5.000000",
        "7.000000",
        "2.125000",
    );
    assert_eq!(write(&db, &second_request).unwrap(), second);
    assert_eq!(db.status().unwrap().data_revision, second.revision);

    let third = post(
        &db,
        draft(
            "shoe",
            THIRD,
            None,
            vec![line(&boxed, &blue, "10"), line(&boxed, &red, "15")],
        ),
    );
    // Blue supplies 10 unpacked pairs and red supplies 5 from opening. Neither can
    // use white's seven unpacked pairs. Two boxed cartons are needed on this day.
    let saved_stock = [
        (10, 7, 207, 0),
        (11, 0, 220, 0),
        (3, 0, 60, 3),
        (10, 5, 305, 0),
    ];
    expect_stock(&db, saved_stock, "3.000000", "7.000000", "2.125000");
    post(
        &db,
        draft(
            "upper",
            THIRD,
            Some("500"),
            vec![line(&boxed, &red, "300"), line(&loose, &cream, "200")],
        ),
    );
    assert_eq!(
        ledger(&db, json!({"department":"shoe"}))["totalPairs"],
        "747"
    );
    assert_eq!(
        ledger(&db, json!({"department":"upper"}))["totalPairs"],
        "500"
    );
    expect_stock(&db, saved_stock, "3.000000", "7.000000", "2.125000");

    let sql = Connection::open_with_flags(
        dir.path().join("erp.sqlite3"),
        OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .unwrap();
    let posted_cartons = |reference: &str, sku: &str| {
        sql.query_row(
            "SELECT m.material_millionths FROM production_stock_movements AS m
         JOIN audit_log AS a ON a.revision = m.production_revision
         JOIN posted_events AS e USING (event_id)
         WHERE e.reference = ?1 AND m.target_id = ?2 AND m.revision = m.production_revision",
            params![reference, sku],
            |row| row.get::<_, i64>(0),
        )
        .unwrap()
    };
    assert_eq!(posted_cartons(&first.reference, BOX), -10_000_000);
    assert_eq!(posted_cartons(&first.reference, LOOSE), -10_000_000);
    assert_eq!(posted_cartons(&third.reference, BOX), -2_000_000);
    let saved = db.create_snapshot().unwrap();
    let mut edit = json!({"department":"shoe","businessDate":THIRD,"change":{
        "operation":"edit", "eventId":second.event_id, "expectedRevision":second.revision,
        "reason":"Synthetic production reconciliation", "lines":[
            line(&boxed, &blue, "209"), line(&boxed, &white, "7"), line(&loose, &cream, "5")
        ]
    }});
    assert!(matches!(
        write(&db, &input(&db, edit.clone(), false)),
        Err(Error::ProductionDuplicate)
    ));
    assert_eq!(db.status().unwrap().data_revision, saved.data_revision);
    edit["businessDate"] = json!(SECOND);
    let corrected = post(&db, edit);
    assert_eq!(corrected.reference, second.reference);
    assert_eq!(corrected.event_id, second.event_id);
    expect_stock(
        &db,
        [
            (10, 7, 207, 0),
            (10, 19, 219, 0),
            (3, 0, 60, 3),
            (10, 5, 305, 0),
        ],
        "4.000000",
        "7.000000",
        "2.125000",
    );

    let restated = material(&db, BOX);
    let third_move = restated["history"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["source"]["posting"]["reference"] == third.reference)
        .unwrap();
    assert_eq!(third_move["postedDelta"]["quantity"], "-2.000000");
    assert_eq!(third_move["effectiveDelta"]["quantity"], "-1.000000");
    assert_eq!(third_move["reconciliationRevision"], corrected.revision);

    let voided = post(
        &db,
        json!({"department":"shoe","businessDate":SECOND,"change":{
            "operation":"void", "eventId":corrected.event_id, "expectedRevision":corrected.revision,
            "reason":"Synthetic production void"
        }}),
    );
    assert_eq!(voided.reference, second.reference);
    let after_void = [
        (10, 0, 200, 0),
        (0, 10, 10, 0),
        (3, 0, 60, 3),
        (10, 0, 300, 0),
    ];
    expect_stock(&db, after_void, "14.000000", "7.000000", "2.125000");
    assert_eq!(
        ledger(
            &db,
            json!({"department":"shoe", "includeHistory":true, "eventId":second.event_id})
        )["records"]
            .as_array()
            .unwrap()
            .len(),
        3
    );

    let mut shortage = input(
        &db,
        draft("shoe", "2026-07-21", None, vec![line(&boxed, &red, "300")]),
        false,
    );
    assert!(matches!(write(&db, &shortage), Err(Error::CartonShortage)));
    assert_eq!(db.status().unwrap().data_revision, voided.revision);
    assert_eq!(
        ledger(&db, json!({"department":"shoe"}))["totalPairs"],
        "525"
    );
    expect_stock(&db, after_void, "14.000000", "7.000000", "2.125000");
    shortage["allowCartonShortage"] = json!(true);
    let confirmed = write(&db, &shortage).unwrap();
    assert_eq!(confirmed.reference, "SHOE-83/0004");
    expect_stock(
        &db,
        [
            (10, 0, 200, 0),
            (0, 10, 10, 0),
            (18, 0, 360, 3),
            (10, 0, 300, 0),
        ],
        "-1.000000",
        "7.000000",
        "2.125000",
    );

    let count = json!({"kind":"finished", "articleId":boxed.id, "colourId":red.id,
        "packedCartons":"18","unpackedPairs":"1","damagedPairs":"4"});
    opening(
        &db,
        json!({"operation":"count", "reason":"Synthetic surplus and damage recount",
        "expectedStockRevision":confirmed.revision,"count":count}),
        "2026-07-22",
    )
    .unwrap();
    expect_stock(
        &db,
        [
            (10, 0, 200, 0),
            (0, 10, 10, 0),
            (18, 1, 361, 4),
            (10, 0, 300, 0),
        ],
        "-1.000000",
        "7.000000",
        "2.125000",
    );
    assert_eq!(
        ledger(&db, json!({"department":"shoe"}))["totalPairs"],
        "825"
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
    drop(db);

    let reopened = Database::open(dir.path()).unwrap();
    assert_eq!(
        ledger(&reopened, json!({"department":"shoe"}))["totalPairs"],
        "825"
    );
    reopened.restore_snapshot(&saved.name).unwrap();
    expect_stock(&reopened, saved_stock, "3.000000", "7.000000", "2.125000");
    assert_eq!(
        ledger(&reopened, json!({"department":"shoe"}))["totalPairs"],
        "747"
    );
    assert_eq!(
        ledger(&reopened, json!({"department":"upper"}))["totalPairs"],
        "500"
    );
    assert_eq!(reopened.read_master(boxed.id).unwrap(), boxed);
    assert_eq!(write(&reopened, &second_request).unwrap(), second);
    let recovered = post(
        &reopened,
        draft("shoe", "2026-07-23", None, vec![line(&boxed, &red, "1")]),
    );
    assert_eq!(recovered.reference, "SHOE-83/0005");
}
