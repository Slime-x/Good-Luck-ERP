use std::sync::{Arc, Barrier};

#[path = "fixtures/m14e_evidence.rs"]
mod m14e_evidence;

use good_luck_footwear_erp::{
    Error,
    db::{
        Database,
        dispatch::{DispatchPreview, DispatchPricingQuery, DispatchRange},
        master::MasterRecord,
        opening_inventory::Posting,
        reporting::ReportPeriod,
    },
};
use rusqlite::Connection;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use tempfile::{TempDir, tempdir};
use uuid::Uuid;

const OPEN: &str = "2026-07-17";
const FIRST: &str = "2026-07-18";
const SECOND: &str = "2026-07-19";
const THIRD: &str = "2026-07-20";
const FOURTH: &str = "2026-07-21";
const BOX: &str = "00000000-0000-4000-8000-000000000002";
const LOOSE: &str = "00000000-0000-4000-8000-000000000003";
const UNIT: &str = "00000000-0000-4000-8000-000000000001";

fn fresh() -> (TempDir, Database) {
    let dir = tempdir().unwrap();
    let db = Database::open(dir.path()).unwrap();
    (dir, db)
}

fn decode<T: DeserializeOwned>(value: &Value) -> T {
    serde_json::from_value(value.clone()).unwrap()
}

fn master(db: &Database, change: Value) -> MasterRecord {
    db.write_master(
        &serde_json::from_value(json!({
            "requestId": Uuid::new_v4(), "change": change,
        }))
        .unwrap(),
    )
    .unwrap()
}

fn create(db: &Database, data: Value) -> MasterRecord {
    master(db, json!({"operation": "create", "data": data}))
}

fn variant(db: &Database, mode: &str) -> (Uuid, Uuid) {
    let article = create(db, article_data(mode, "750", "950"));
    let colour = create(
        db,
        json!({
            "kind": "colour", "articleId": article.id, "name": "Synthetic white",
        }),
    );
    (article.id, colour.id)
}

fn article_data(mode: &str, cost: &str, price: &str) -> Value {
    json!({"kind": "article", "articleNumber": mode, "sizeRange": "39–43",
        "packingMode": mode, "productionCost": cost, "sellingPrice": price})
}

fn customer(db: &Database, pan: &str) -> (Uuid, Uuid) {
    let location = create(
        db,
        json!({"kind": "location", "name": format!("Synthetic {pan}")}),
    )
    .id;
    let customer = create(
        db,
        json!({
            "kind": "customer", "name": "Synthetic wholesale", "pan": pan,
            "collectionLocationId": location,
        }),
    )
    .id;
    (customer, location)
}

fn branch(db: &Database, customer: Uuid, location: Uuid, name: &str) -> Uuid {
    create(
        db,
        json!({"kind": "branch", "customerId": customer,
        "locationId": location, "name": name}),
    )
    .id
}

fn count(variant: (Uuid, Uuid), cartons: &str, loose: &str, damaged: &str) -> Value {
    json!({"kind": "finished", "articleId": variant.0, "colourId": variant.1,
        "packedCartons": cartons, "unpackedPairs": loose, "damagedPairs": damaged})
}

fn stock_line(count: Value) -> Value {
    json!({"kind": "stock", "count": count})
}

fn opening(db: &Database, date: &str, change: Value) -> Result<Posting, Error> {
    db.write_opening_inventory(&serde_json::from_value(json!({
        "requestId": Uuid::new_v4(), "businessDate": date, "allowBackdate": true, "change": change,
    })).unwrap())
}

fn open(db: &Database, lines: Vec<Value>) -> Posting {
    opening(db, OPEN, json!({"operation": "open", "lines": lines})).unwrap()
}

fn production(db: &Database, date: &str, change: Value) -> Result<Posting, Error> {
    db.write_production(&serde_json::from_value(json!({
        "requestId": Uuid::new_v4(), "expectedDataRevision": db.status().unwrap().data_revision,
        "allowBackdate": true, "draft": {"department":"shoe", "businessDate":date, "change":change}
    })).unwrap())
}

fn produce(db: &Database, date: &str, variant: (Uuid, Uuid), pairs: &str) -> Posting {
    production(
        db,
        date,
        json!({"operation":"post",
        "lines":[{"articleId":variant.0, "colourId":variant.1, "pairs":pairs}]}),
    )
    .unwrap()
}

fn stock(db: &Database, target: Value, date: Option<&str>) -> Value {
    serde_json::to_value(
        db.inventory_stock(
            serde_json::from_value(json!({
                "target":target, "throughDate":date,
            }))
            .unwrap(),
        )
        .unwrap(),
    )
    .unwrap()
}

fn finished(db: &Database, colour: Uuid) -> Value {
    stock(db, json!({"kind":"finished", "colourId":colour}), None)
}

fn material(db: &Database, id: &str) -> Value {
    stock(db, json!({"kind":"material", "materialId":id}), None)["quantity"]["quantity"].clone()
}

fn line(variant: (Uuid, Uuid), cartons: &str, loose: &str) -> Value {
    json!({"articleId":variant.0, "colourId":variant.1, "cartons":cartons, "loosePairs":loose})
}

fn draft(date: &str, customer: Uuid, branch: Option<Uuid>, lines: Vec<Value>) -> Value {
    json!({"businessDate":date, "customerId":customer, "branchId":branch, "lines":lines})
}

fn preview(db: &Database, draft: &Value) -> Result<DispatchPreview, Error> {
    db.preview_dispatch(&serde_json::from_value(draft.clone()).unwrap())
}

fn request(db: &Database, draft: Value) -> Value {
    json!({"requestId":Uuid::new_v4(), "expectedDataRevision":db.status().unwrap().data_revision,
        "allowBackdate":true, "draft":draft})
}

fn write(db: &Database, request: &Value) -> Result<Posting, Error> {
    db.write_dispatch(&serde_json::from_value(request.clone()).unwrap())
}

fn receipt_state(db: &Database, event: Uuid) -> Value {
    serde_json::to_value(db.dispatch_record(event).unwrap()).unwrap()
}

#[test]
fn ac09_ac10_multiline_price_and_cost_priority_and_historical_snapshots() {
    let (_dir, db) = fresh();
    let boxed = variant(&db, "boxed");
    let loose = variant(&db, "loose");
    let red = create(
        &db,
        json!({"kind":"colour", "articleId":boxed.0, "name":"Synthetic red", "productionCost":"710.13"}),
    );
    let (customer, collection) = customer(&db, "000000001");
    let delivery = create(&db, json!({"kind":"location", "name":"Synthetic delivery"})).id;
    let a = branch(&db, customer, delivery, "Shop A");
    let b = branch(&db, customer, delivery, "Shop B");
    let price = create(
        &db,
        json!({"kind":"customerPrice", "customerId":customer,
        "articleId":boxed.0, "sellingPrice":"900.01"}),
    );
    open(
        &db,
        vec![
            stock_line(count(boxed, "10", "10", "4")),
            stock_line(count(loose, "3", "9", "0")),
            stock_line(count((boxed.0, red.id), "2", "6", "0")),
            json!({"kind":"customer", "customerId":customer, "amount":"50000", "historicalCost":null}),
        ],
    );
    let mut override_line = line((boxed.0, red.id), "1", "1");
    override_line["sellingPriceOverride"] = json!("700.10");
    override_line["estimatedCostOverride"] = json!("800.11");
    let sale = draft(
        FIRST,
        customer,
        Some(a),
        vec![
            line(boxed, "5", "0"),
            line(loose, "1", "2"),
            override_line,
            line((boxed.0, red.id), "0", "4"),
        ],
    );
    let preview = preview(&db, &sale).unwrap();
    assert_eq!(preview.totals.pairs.pairs(), 157);
    assert_eq!(preview.lines[0].price_source, "customer");
    assert_eq!(preview.lines[1].price_source, "catalogue");
    assert_eq!(preview.lines[2].price_source, "override");
    assert_eq!(preview.lines[2].cost_source, "override");
    assert_eq!(preview.lines[3].cost_source, "colour");
    assert_eq!(
        preview.lines[2].totals.estimated_gross_margin.paisa(),
        -210_021
    );
    assert_eq!(preview.totals.revenue.paisa(), 13_870_314);
    assert_eq!(preview.totals.estimated_cost.paisa(), 11_864_283);
    assert_eq!(preview.totals.estimated_gross_margin.paisa(), 2_006_031);
    assert_eq!(preview.account.opening_due.paisa(), 5_000_000);
    assert_eq!(preview.resulting_outstanding.paisa(), 18_870_314);
    assert_eq!(preview.stock.len(), 3);
    let first = write(&db, &request(&db, sale)).unwrap();
    assert_eq!(first.reference, "D-83/0001");
    let quoted = db
        .dispatch_pricing(DispatchPricingQuery {
            customer_id: customer,
            colour_id: boxed.1,
        })
        .unwrap();
    assert_eq!(quoted.selling_price_per_pair.paisa(), 90_001);
    assert_eq!(quoted.price_source, "customer");
    let original = receipt_state(&db, first.event_id);
    assert_eq!(original["source"]["businessDate"], FIRST);
    assert_eq!(original["dates"]["bs"], "2083-04-02");
    assert_eq!(original["branchId"], a.to_string());
    assert_eq!(original["lines"][1]["packing"]["pairsPerCarton"], 30);
    assert_eq!(finished(&db, boxed.1)["packedCartons"], "5");
    assert_eq!(finished(&db, boxed.1)["quantity"]["unpackedPairs"], "10");
    assert_eq!(finished(&db, boxed.1)["quantity"]["damagedPairs"], "4");

    let next = draft(SECOND, customer, Some(b), vec![line(boxed, "0", "1")]);
    let next_preview = db
        .preview_dispatch(&serde_json::from_value(next.clone()).unwrap())
        .unwrap();
    assert_eq!(next_preview.lines[0].selling_price_per_pair.paisa(), 90_001);
    let second = write(&db, &request(&db, next)).unwrap();
    assert_eq!(second.reference, "D-83/0002");
    let opening = db.opening_account_history(customer).unwrap();
    assert_eq!(opening[0].collection_location_id, Some(collection));
    assert_eq!(
        db.customer_dispatch_account(customer)
            .unwrap()
            .outstanding
            .paisa(),
        18_960_315
    );
    for (id, data) in [
        (boxed.0, article_data("boxed", "111", "222")),
        (
            red.id,
            json!({"kind":"colour","articleId":boxed.0,"name":"Synthetic red","productionCost":"111.22"}),
        ),
        (
            price.id,
            json!({"kind":"customerPrice","customerId":customer,"articleId":boxed.0,"sellingPrice":"333.44"}),
        ),
    ] {
        let revision = db.read_master(id).unwrap().revision;
        master(
            &db,
            json!({"operation":"update","id":id,"expectedRevision":revision,"data":data}),
        );
    }
    let history = db.dispatch_history(DispatchRange::default()).unwrap();
    assert_eq!(history.len(), 2);
    assert_eq!(history[0].sale.event_id, second.event_id);
    assert_eq!(history[1].sale.event_id, first.event_id);
    assert_eq!(history[1].sale.branch_name.as_deref(), Some("Shop A"));
    assert_eq!(history[1].sale.cartons.pairs(), 7);
    assert_eq!(history[1].sale.loose_pairs.pairs(), 7);
    assert_eq!(history[1].estimated_gross_margin.paisa(), 2_006_031);
    let filtered = db
        .dispatch_history(DispatchRange {
            from_date: Some(FIRST.to_owned()),
            through_date: Some(FIRST.to_owned()),
        })
        .unwrap();
    assert_eq!(filtered.len(), 1);
    assert_eq!(filtered[0].sale.event_id, first.event_id);
    assert!(matches!(
        db.dispatch_history(DispatchRange {
            from_date: Some(SECOND.to_owned()),
            through_date: Some(FIRST.to_owned()),
        }),
        Err(Error::InvalidInput(_))
    ));
    assert_eq!(receipt_state(&db, first.event_id), original);
    let account = db.customer_dispatches(customer).unwrap();
    assert_eq!(account.account.opening_due.paisa(), 5_000_000);
    assert_eq!(account.account.outstanding.paisa(), 18_960_315);
    assert_eq!(account.history.len(), 2);
    assert_eq!(account.history[0].branch_name.as_deref(), Some("Shop B"));
    let customer_payload = serde_json::to_string(&account).unwrap();
    assert!(!customer_payload.contains("estimatedCost"));
    assert!(!customer_payload.contains("estimatedGrossMargin"));
    let by_article = db.article_dispatches(boxed.0).unwrap();
    assert_eq!(by_article.len(), 2);
    assert_eq!(by_article[0].event_id, second.event_id);
    assert_eq!(by_article[1].event_id, first.event_id);
    assert_eq!(by_article[1].customer_id, customer);
    assert_eq!(by_article[1].colours.len(), 2);
    assert_eq!(by_article[1].colours[0].pairs.pairs(), 100);
    assert_eq!(by_article[1].colours[1].colour_id, red.id);
    assert_eq!(by_article[1].colours[1].pairs.pairs(), 25);
    assert_eq!(
        db.article_dispatches(loose.0).unwrap()[0].colours[0]
            .pairs
            .pairs(),
        32
    );
    assert!(db.create_snapshot().is_ok());
}

#[test]
fn ac07_four_postings_use_exactly_ten_zero_zero_one_cartons() {
    let (_dir, db) = fresh();
    let boxed = variant(&db, "boxed");
    let (customer, _) = customer(&db, "000000001");
    open(
        &db,
        vec![
            stock_line(json!({"kind":"material","materialId":BOX,"unitId":UNIT,"quantity":"30"})),
            stock_line(json!({"kind":"material","materialId":LOOSE,"unitId":UNIT,"quantity":"5"})),
        ],
    );
    produce(&db, FIRST, boxed, "210");
    assert_eq!(material(&db, BOX), "20.000000");
    assert_eq!(finished(&db, boxed.1)["quantity"]["unpackedPairs"], "10");
    let dispatch = write(
        &db,
        &request(
            &db,
            draft(SECOND, customer, None, vec![line(boxed, "0", "10")]),
        ),
    )
    .unwrap();
    assert_eq!(material(&db, BOX), "20.000000");
    let state = finished(&db, boxed.1);
    assert_eq!(state["packedCartons"], "10");
    assert_eq!(state["quantity"]["unpackedPairs"], "0");
    assert_eq!(state["history"][1]["kind"], "dispatch");
    assert_eq!(
        state["history"][1]["source"]["posting"]["eventId"],
        dispatch.event_id.to_string()
    );
    produce(&db, THIRD, boxed, "10");
    assert_eq!(material(&db, BOX), "20.000000");
    assert_eq!(finished(&db, boxed.1)["quantity"]["unpackedPairs"], "10");
    produce(&db, FOURTH, boxed, "10");
    assert_eq!(material(&db, BOX), "19.000000");
    assert_eq!(material(&db, LOOSE), "5.000000");
    assert_eq!(finished(&db, boxed.1)["packedCartons"], "11");
    assert_eq!(finished(&db, boxed.1)["sellablePairs"], "220");
    let before = db.status().unwrap().data_revision;
    let review =
        serde_json::to_value(db.preview_dispatch_void_stock(dispatch.event_id).unwrap()).unwrap();
    assert_eq!(
        review["dispatch"]["posting"]["reference"],
        dispatch.reference
    );
    assert_eq!(review["dataRevision"], before);
    assert_eq!(
        review["removedMovements"][0]["before"]["unpackedPairs"],
        "-10"
    );
    let finished_balance = review["stock"]["balances"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["after"]["kind"] == "finished")
        .unwrap();
    assert_eq!(finished_balance["after"]["packedPairs"], "220");
    assert_eq!(finished_balance["after"]["unpackedPairs"], "10");
    let cartons: Vec<_> = review["stock"]["movements"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|row| row["after"]["kind"] == "material")
        .collect();
    assert_eq!(cartons.len(), 2);
    assert_eq!(cartons[0]["businessDate"], THIRD);
    assert_eq!(cartons[0]["before"]["quantity"], "0.000000");
    assert_eq!(cartons[0]["after"]["quantity"], "-1.000000");
    assert_eq!(cartons[1]["businessDate"], FOURTH);
    assert_eq!(cartons[1]["before"]["quantity"], "-1.000000");
    assert_eq!(cartons[1]["after"]["quantity"], "0.000000");
    assert_eq!(db.status().unwrap().data_revision, before);
    assert_eq!(finished(&db, boxed.1)["sellablePairs"], "220");
    assert_eq!(material(&db, BOX), "19.000000");
    let before_void = db.create_snapshot().unwrap();
    let correction = json!({"dispatchId":dispatch.event_id,"operation":"void","reason":"Synthetic historical entry error"});
    let review = db
        .preview_dispatch_cancellation(&decode(&correction))
        .unwrap();
    assert_eq!(review.outstanding_before.paisa(), 950_000);
    assert_eq!(review.outstanding_after.paisa(), 0);
    let input = json!({"requestId":Uuid::new_v4(),"expectedDataRevision":review.stock.data_revision,
        "expectedDispatchRevision":dispatch.revision,"confirmed":true,"draft":correction});
    let voided = db.write_dispatch_cancellation(&decode(&input)).unwrap();
    assert_eq!(voided.event_id, dispatch.event_id);
    assert_eq!(voided.reference, dispatch.reference);
    assert_eq!(
        db.write_dispatch_cancellation(&decode(&input)).unwrap(),
        voided
    );
    assert_eq!(finished(&db, boxed.1)["sellablePairs"], "230");
    assert_eq!(finished(&db, boxed.1)["quantity"]["unpackedPairs"], "10");
    assert_eq!(material(&db, BOX), "19.000000");
    assert!(!db.dispatch_record(dispatch.event_id).unwrap().effective);
    assert_eq!(
        db.customer_account(customer).unwrap().outstanding.paisa(),
        0
    );
    let after_void = db.create_snapshot().unwrap();
    db.restore_snapshot(&before_void.name).unwrap();
    assert_eq!(finished(&db, boxed.1)["sellablePairs"], "220");
    db.restore_snapshot(&after_void.name).unwrap();
    assert_eq!(finished(&db, boxed.1)["sellablePairs"], "230");
}

#[test]
fn ac07_ac13_m08e_return_preserves_shortage_and_replays_later_carton_use() {
    return_before_carton_replay("10", "10.000000", "9.000000");
}

#[test]
fn ac08_ac13_ac15_m08e_confirmed_return_carton_shortage_survives_restore() {
    return_before_carton_replay("0", "0.000000", "-1.000000");
}

fn return_before_carton_replay(
    opening_cartons: &str,
    original_balance: &str,
    replayed_balance: &str,
) {
    let (_dir, db) = fresh();
    let boxed = variant(&db, "boxed");
    let (buyer, _) = customer(&db, "000000001");
    open(
        &db,
        vec![
            stock_line(count(boxed, "0", "15", "0")),
            stock_line(
                json!({"kind":"material","materialId":BOX,"unitId":UNIT,"quantity":opening_cartons}),
            ),
        ],
    );
    let mut shipment = request(&db, draft(FIRST, buyer, None, vec![line(boxed, "0", "20")]));
    shipment["allowStockShortage"] = json!(true);
    let sale = write(&db, &shipment).unwrap();
    assert_eq!(finished(&db, boxed.1)["quantity"]["shortagePairs"], "5");
    let production = produce(&db, THIRD, boxed, "5");
    assert_eq!(material(&db, BOX), original_balance);
    let mut intake = request(
        &db,
        json!({"customerId":buyer,"businessDate":SECOND,
        "source":{"kind":"linked","dispatchId":sale.event_id,"lines":[
            {"position":1,"packedCartons":"0","unpackedPairs":"20","damagedPairs":"0"}
        ]}}),
    );
    intake["confirmed"] = json!(true);
    if opening_cartons == "0" {
        let before = db.status().unwrap().data_revision;
        assert!(matches!(
            db.write_customer_return(&decode(&intake)),
            Err(Error::CartonShortage)
        ));
        assert_eq!(db.status().unwrap().data_revision, before);
        assert_eq!(material(&db, BOX), original_balance);
        intake["allowCartonShortage"] = json!(true);
    }
    let posted = db.write_customer_return(&decode(&intake)).unwrap();
    let at_intake = stock(
        &db,
        json!({"kind":"finished","colourId":boxed.1}),
        Some(SECOND),
    );
    assert_eq!(at_intake["packedCartons"], "0");
    assert_eq!(at_intake["quantity"]["unpackedPairs"], "20");
    assert_eq!(at_intake["quantity"]["shortagePairs"], "5");
    let cartons_at_intake = stock(
        &db,
        json!({"kind":"material","materialId":BOX}),
        Some(SECOND),
    );
    assert_eq!(cartons_at_intake["quantity"]["quantity"], original_balance);
    let current = finished(&db, boxed.1);
    assert_eq!(current["packedCartons"], "1");
    assert_eq!(current["quantity"]["unpackedPairs"], "0");
    assert!(current["quantity"].get("shortagePairs").is_none());
    assert_eq!(material(&db, BOX), replayed_balance);
    let carton = stock(&db, json!({"kind":"material","materialId":BOX}), None);
    let movement = carton["history"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["source"]["posting"]["eventId"] == production.event_id.to_string())
        .unwrap();
    assert_eq!(movement["postedDelta"]["quantity"], "0.000000");
    assert_eq!(movement["effectiveDelta"]["quantity"], "-1.000000");
    assert_eq!(movement["reconciliationRevision"], posted.revision);
    let snapshot = db.create_snapshot().unwrap();
    db.restore_snapshot(&snapshot.name).unwrap();
    assert_eq!(finished(&db, boxed.1)["packedCartons"], "1");
    assert_eq!(material(&db, BOX), replayed_balance);
}

#[test]
fn ac13_reversal_creates_linked_reference_and_rolls_back_if_carton_replay_fails() {
    let (dir, db) = fresh();
    let boxed = variant(&db, "boxed");
    let (customer, _) = customer(&db, "000000001");
    open(&db, vec![stock_line(count(boxed, "1", "10", "0"))]);
    let sale = write(
        &db,
        &request(
            &db,
            draft(FIRST, customer, None, vec![line(boxed, "0", "10")]),
        ),
    )
    .unwrap();
    let correction =
        json!({"dispatchId":sale.event_id,"operation":"reverse","reason":"Synthetic error"});
    let review = db
        .preview_dispatch_cancellation(&decode(&correction))
        .unwrap();
    let input = json!({"requestId":Uuid::new_v4(),"expectedDataRevision":review.stock.data_revision,
        "expectedDispatchRevision":sale.revision,"confirmed":true,"draft":correction});
    let sql = Connection::open(dir.path().join("erp.sqlite3")).unwrap();
    sql.execute_batch(
        "CREATE TRIGGER test_fail_reversal BEFORE UPDATE ON data_state
        BEGIN SELECT RAISE(ABORT, 'synthetic late failure'); END;",
    )
    .unwrap();
    assert!(db.write_dispatch_cancellation(&decode(&input)).is_err());
    assert!(db.dispatch_record(sale.event_id).unwrap().effective);
    assert_eq!(finished(&db, boxed.1)["sellablePairs"], "20");
    assert_eq!(
        db.status().unwrap().data_revision,
        review.stock.data_revision
    );
    sql.execute_batch("DROP TRIGGER test_fail_reversal")
        .unwrap();
    let reverse = db.write_dispatch_cancellation(&decode(&input)).unwrap();
    assert_ne!(reverse.event_id, sale.event_id);
    assert_eq!(reverse.reference, "D-83/0002");
    let target: String = sql
        .query_row(
            "SELECT reverses_event_id FROM posted_events WHERE event_id = ?1",
            [reverse.event_id.to_string()],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(target, sale.event_id.to_string());
    assert_eq!(finished(&db, boxed.1)["sellablePairs"], "30");
    assert!(!db.article_dispatches(boxed.0).unwrap()[0].effective);
    let ledger = db
        .customer_ledger(decode(&json!({"customerId": customer})))
        .unwrap();
    assert_eq!(ledger.closing_balance.outstanding.paisa(), 0);
    assert_eq!(ledger.period.dispatch_revenue.paisa(), 0);
    let row = ledger
        .rows
        .iter()
        .find(|row| row.event_id == reverse.event_id)
        .unwrap();
    assert_eq!(row.original.as_ref().unwrap().event_id, sale.event_id);
    assert_eq!(row.audit.as_ref().unwrap().action, "reverse");
    assert_eq!(
        db.dispatch_record(sale.event_id).unwrap().source.posting,
        sale
    );
    assert!(db.create_snapshot().is_ok());
}

#[test]
fn ac02_ac13_m14b_posts_a_documented_historical_dispatch_and_replays_later_activity() {
    let (_directory, db) = fresh();
    let boxed = variant(&db, "boxed");
    let (buyer, _) = customer(&db, "000000001");
    open(&db, vec![stock_line(count(boxed, "1", "10", "0"))]);
    let sale = |loose| {
        let mut line = line(boxed, "0", loose);
        line["sellingPriceOverride"] = json!("10");
        line["estimatedCostOverride"] = json!("6");
        line
    };
    let later = write(
        &db,
        &request(&db, draft(SECOND, buyer, None, vec![sale("5")])),
    )
    .unwrap();
    let payment = db.write_customer_receipt(&decode(&json!({
        "requestId":Uuid::new_v4(),"expectedDataRevision":db.status().unwrap().data_revision,"allowBackdate":true,
        "draft":{"businessDate":THIRD,"customerId":buyer,"cash":"50","method":"Synthetic bank"}
    }))).unwrap();
    let preserved = db.create_snapshot().unwrap();
    let id = Uuid::new_v4();
    let history_draft = json!({
        "dispatchId":id,"dispatch":draft(FIRST,buyer,None,vec![sale("8")]),
        "evidence":"Synthetic packing slip and customer invoice establish the historical shipment",
    });
    let preview = db
        .preview_historical_dispatch(&decode(&history_draft))
        .unwrap();
    assert_eq!(preview.accounting.outstanding_after.paisa(), 8_000);
    assert_eq!(preview.accounting.advance_after.paisa(), 0);
    assert_eq!(
        preview.stock.dispatch_deductions[0].event_id,
        later.event_id
    );
    let input = json!({
        "requestId":Uuid::new_v4(),"origin":preview.origin,"expectedDataRevision":preview.data_revision,
        "review":preview.review,"confirmed":true,"allowArchivedStock":false,"stockShortages":[],
        "cartonShortages":[],"historicalDispatchShortages":[],"manualReceipts":[],"advanceDispatches":[],
        "draft":history_draft
    });
    let posted = db.write_historical_dispatch(&decode(&input)).unwrap();
    assert_eq!(posted.event_id, id);
    assert_eq!(posted.reference, preview.reference);
    let check = || {
        let account = db.customer_account(buyer).unwrap();
        assert_eq!(account.actual_cash.paisa(), 5_000);
        assert_eq!(account.outstanding.paisa(), 8_000);
        assert_eq!(account.realised_margin.known.paisa(), 2_000);
        let sale = db.dispatch_record(id).unwrap();
        assert_eq!(sale.source.business_date, FIRST);
        assert_eq!(sale.totals.revenue.paisa(), 8_000);
        assert_eq!(sale.account.allocated_cash.paisa(), 5_000);
        let newer = db.dispatch_record(later.event_id).unwrap();
        assert_eq!(newer.account.allocated_cash.paisa(), 0);
        assert_eq!(newer.source.posting.reference, later.reference);
        assert_eq!(
            db.customer_receipt(payment.event_id)
                .unwrap()
                .posting
                .reference,
            payment.reference
        );
        let stock = finished(&db, boxed.1);
        assert_eq!(stock["packedCartons"], "0");
        assert_eq!(stock["quantity"]["unpackedPairs"], "17");
    };
    check();
    let after = db.create_snapshot().unwrap();
    db.restore_snapshot(&preserved.name).unwrap();
    assert_eq!(db.customer_account(buyer).unwrap().outstanding.paisa(), 0);
    assert!(matches!(
        db.write_historical_dispatch(&decode(&input)),
        Err(Error::StaleRevision)
    ));
    db.restore_snapshot(&after.name).unwrap();
    check();
    assert_eq!(
        db.write_historical_dispatch(&decode(&input)).unwrap(),
        posted
    );
}

#[test]
fn ac13_m14b_recalculates_later_dispatch_deductions_and_restores_both_histories() {
    for void in [false, true] {
        let (_directory, db) = fresh();
        let boxed = variant(&db, "boxed");
        let (buyer, _) = customer(&db, "000000001");
        open(&db, vec![stock_line(count(boxed, "1", "10", "0"))]);
        let ship = |date, loose| {
            write(
                &db,
                &request(&db, draft(date, buyer, None, vec![line(boxed, "0", loose)])),
            )
            .unwrap()
        };
        let first = ship(FIRST, "8");
        let later = ship(SECOND, "5");
        let before = db.create_snapshot().unwrap();
        let initial_stock = finished(&db, boxed.1);
        assert_eq!(initial_stock["packedCartons"], "0");
        assert_eq!(initial_stock["quantity"]["unpackedPairs"], "17");
        let corrected = if void {
            let draft = json!({"dispatchId":first.event_id,"reason":"Synthetic duplicate warehouse entry",
                "operation":"void","recalculateDispatchStock":true});
            let preview = db.preview_dispatch_cancellation(&decode(&draft)).unwrap();
            assert_eq!(preview.stock.stock.dispatch_deductions.len(), 1);
            assert_eq!(
                preview.stock.stock.dispatch_deductions[0].event_id,
                later.event_id
            );
            let review = preview.accounting.unwrap();
            db.write_dispatch_cancellation(&decode(&json!({
                "requestId":Uuid::new_v4(),"expectedDataRevision":preview.stock.data_revision,
                "expectedDispatchRevision":first.revision,"confirmed":true,"draft":draft,
                "accountingReview":{"origin":review.origin,"review":review.review,"manualReceipts":[],"cartonShortages":[]}
            }))).unwrap()
        } else {
            let draft = json!({"dispatchId":first.event_id,"expectedDispatchRevision":first.revision,
                "businessDate":FIRST,"reason":"Synthetic shipment note","recalculateDispatchStock":true,
                "lines":[{"priorPosition":1,"line":line(boxed,"0","3")}]
            });
            let preview = db.preview_dispatch_edit(&decode(&draft)).unwrap();
            assert_eq!(preview.stock.dispatch_deductions.len(), 1);
            assert_eq!(
                preview.stock.dispatch_deductions[0].event_id,
                later.event_id
            );
            db.write_dispatch_edit(&decode(&json!({
                "requestId":Uuid::new_v4(),"expectedDataRevision":preview.data_revision,
                "origin":preview.origin,"review":preview.review,"confirmEstimatedCost":false,
                "confirmArchivedStock":false,"stockShortages":[],"cartonShortages":[],"draft":draft
            })))
            .unwrap()
        };
        assert_eq!(corrected.reference, first.reference);
        let check = || {
            let history = finished(&db, boxed.1);
            assert_eq!(history["packedCartons"], "1");
            assert_eq!(
                history["quantity"]["unpackedPairs"],
                if void { "5" } else { "2" }
            );
            let movement = history["history"]
                .as_array()
                .unwrap()
                .iter()
                .find(|row| row["source"]["posting"]["eventId"] == json!(later.event_id))
                .unwrap();
            assert_eq!(movement["postedDelta"]["packedPairs"], "-20");
            assert_eq!(movement["effectiveDelta"]["packedPairs"], "0");
            assert_eq!(movement["effectiveDelta"]["unpackedPairs"], "-5");
            assert_eq!(movement["reconciliationRevision"], corrected.revision);
            assert_eq!(
                db.dispatch_record(later.event_id)
                    .unwrap()
                    .source
                    .posting
                    .reference,
                later.reference
            );
        };
        check();
        let after = db.create_snapshot().unwrap();
        db.restore_snapshot(&before.name).unwrap();
        assert_eq!(finished(&db, boxed.1), initial_stock);
        db.restore_snapshot(&after.name).unwrap();
        check();
    }
}

#[test]
fn ac13_ac16_m14b_requires_consent_for_a_worsened_later_dispatch_shortage() {
    let (_directory, db) = fresh();
    let boxed = variant(&db, "boxed");
    let (buyer, _) = customer(&db, "000000001");
    open(&db, vec![stock_line(count(boxed, "1", "3", "0"))]);
    let ship = |date, loose| {
        write(
            &db,
            &request(&db, draft(date, buyer, None, vec![line(boxed, "0", loose)])),
        )
        .unwrap()
    };
    let first = ship(FIRST, "1");
    let later = ship(SECOND, "22");
    let before = db.status().unwrap().data_revision;
    let draft = json!({"dispatchId":first.event_id,"expectedDispatchRevision":first.revision,
        "businessDate":FIRST,"reason":"Synthetic shipment note","recalculateDispatchStock":true,
        "lines":[{"priorPosition":1,"line":line(boxed,"0","2")}]
    });
    let preview = db.preview_dispatch_edit(&decode(&draft)).unwrap();
    let revised = &preview.stock.dispatch_deductions[0];
    assert_eq!(revised.event_id, later.event_id);
    assert_eq!(revised.resulting_shortage_pairs.pairs(), 1);
    assert!(revised.requires_shortage_confirmation);
    let mut input = json!({
        "requestId":Uuid::new_v4(),"expectedDataRevision":preview.data_revision,
        "origin":preview.origin,"review":preview.review,"confirmEstimatedCost":false,
        "confirmArchivedStock":false,"stockShortages":[],"cartonShortages":[],"draft":draft
    });
    assert!(matches!(
        db.write_dispatch_edit(&decode(&input)),
        Err(Error::DispatchShortage)
    ));
    assert_eq!(db.status().unwrap().data_revision, before);
    input["historicalDispatchShortages"] = json!([{"eventId":later.event_id,"colourId":boxed.1}]);
    db.write_dispatch_edit(&decode(&input)).unwrap();
    assert_eq!(finished(&db, boxed.1)["quantity"]["shortagePairs"], "1");
    let backup = db.create_snapshot().unwrap();
    db.restore_snapshot(&backup.name).unwrap();
    assert_eq!(finished(&db, boxed.1)["quantity"]["shortagePairs"], "1");
}

#[test]
fn ac13_dispatch_void_stock_preview_rejects_changed_later_dispatch_deduction() {
    let (_dir, db) = fresh();
    let boxed = variant(&db, "boxed");
    let (customer, _) = customer(&db, "000000001");
    open(&db, vec![stock_line(count(boxed, "1", "1", "0"))]);
    let ship_loose = |date| {
        write(
            &db,
            &request(
                &db,
                draft(date, customer, None, vec![line(boxed, "0", "1")]),
            ),
        )
        .unwrap()
    };
    let first = ship_loose(FIRST);
    ship_loose(SECOND);
    let before = db.status().unwrap().data_revision;
    assert!(matches!(
        db.preview_dispatch_void_stock(first.event_id),
        Err(Error::StockReconciliation(_))
    ));
    assert_eq!(db.status().unwrap().data_revision, before);
    assert_eq!(finished(&db, boxed.1)["packedCartons"], "0");
    assert_eq!(finished(&db, boxed.1)["quantity"]["unpackedPairs"], "19");
}

#[test]
fn ac09_mixed_dispatch_opens_existing_cartons_and_rejects_packing_mismatch() {
    let (_dir, db) = fresh();
    let boxed = variant(&db, "boxed");
    let loose = variant(&db, "loose");
    let (customer, _) = customer(&db, "000000001");
    open(
        &db,
        vec![
            stock_line(count(boxed, "3", "6", "0")),
            stock_line(count(loose, "0", "30", "2")),
        ],
    );
    let mixed = draft(FIRST, customer, None, vec![line(boxed, "1", "11")]);
    let review = preview(&db, &mixed).unwrap();
    let balance = &review.stock[0].after;
    assert_eq!(balance.packed_cartons.pairs(), 1);
    assert_eq!(balance.unpacked_pairs.pairs(), 15);
    write(&db, &request(&db, mixed)).unwrap();
    assert_eq!(finished(&db, boxed.1)["sellablePairs"], "35");
    assert_eq!(material(&db, BOX), "0.000000");
    let mismatch = draft(FIRST, customer, None, vec![line(loose, "1", "0")]);
    assert!(matches!(
        preview(&db, &mismatch),
        Err(Error::StockReconciliation(_))
    ));
    let mut input = request(&db, mismatch);
    input["allowStockShortage"] = json!(true);
    assert!(matches!(
        write(&db, &input),
        Err(Error::StockReconciliation(_))
    ));
    assert_eq!(finished(&db, loose.1)["sellablePairs"], "30");
}

#[test]
fn ac08_ac09_shortage_requires_confirmation_and_production_clears_it_before_packing() {
    let (_dir, db) = fresh();
    let boxed = variant(&db, "boxed");
    let (customer, _) = customer(&db, "000000001");
    open(
        &db,
        vec![
            stock_line(count(boxed, "1", "3", "99")),
            stock_line(json!({"kind":"material","materialId":BOX,"unitId":UNIT,"quantity":"2"})),
        ],
    );
    let short = draft(FIRST, customer, None, vec![line(boxed, "1", "8")]);
    let before = finished(&db, boxed.1);
    let rev = db.status().unwrap().data_revision;
    let stock = preview(&db, &short).unwrap().stock.remove(0);
    assert!(stock.requires_shortage_confirmation);
    assert_eq!(stock.before.sellable_pairs.pairs(), 23);
    assert_eq!(stock.requested_pairs.pairs(), 28);
    assert_eq!(stock.added_shortage_pairs.pairs(), 5);
    assert_eq!(stock.after.sellable_pairs.pairs(), -5);
    let mut input = request(&db, short);
    assert!(matches!(write(&db, &input), Err(Error::DispatchShortage)));
    assert_eq!(db.status().unwrap().data_revision, rev);
    assert_eq!(finished(&db, boxed.1), before);
    assert_eq!(
        db.customer_dispatch_account(customer)
            .unwrap()
            .outstanding
            .paisa(),
        0
    );
    input["allowStockShortage"] = json!(true);
    let posting = write(&db, &input).unwrap();
    assert_eq!(posting.reference, "D-83/0001");
    assert_eq!(
        finished(&db, boxed.1)["quantity"],
        json!({
            "kind":"finished","packedPairs":"0","unpackedPairs":"0","damagedPairs":"99","shortagePairs":"5"
        })
    );
    let stock_rev = finished(&db, boxed.1)["stockRevision"].clone();
    let posting_count = opening(
        &db,
        SECOND,
        json!({"operation":"count", "expectedStockRevision":stock_rev,
        "reason":"Synthetic recount", "count":count(boxed,"0","0","99")}),
    )
    .unwrap();
    let state = finished(&db, boxed.1);
    assert_eq!(state["sellablePairs"], "0");
    assert_eq!(state["history"][2]["postedDelta"]["shortagePairs"], "-5");
    assert_eq!(
        state["history"][2]["source"]["posting"]["eventId"],
        posting_count.event_id.to_string()
    );
    let another = write(&db, &{
        let mut input = request(
            &db,
            draft(SECOND, customer, None, vec![line(boxed, "0", "5")]),
        );
        input["allowStockShortage"] = json!(true);
        input
    })
    .unwrap();
    assert_eq!(another.reference, "D-83/0002");
    let added = produce(&db, THIRD, boxed, "23");
    assert_eq!(finished(&db, boxed.1)["quantity"]["unpackedPairs"], "18");
    assert_eq!(material(&db, BOX), "2.000000");
    produce(&db, FOURTH, boxed, "2");
    assert_eq!(finished(&db, boxed.1)["packedCartons"], "1");
    assert_eq!(material(&db, BOX), "1.000000");
    assert!(db.create_snapshot().is_ok());
    let rev = db.status().unwrap().data_revision;
    let edit = production(
        &db,
        THIRD,
        json!({"operation":"void","eventId":added.event_id,
        "expectedRevision":added.revision,"reason":"Synthetic production void"}),
    );
    assert!(edit.is_ok()); // A production change after the dispatch can replay safely.
    assert_ne!(db.status().unwrap().data_revision, rev);
    assert_eq!(finished(&db, boxed.1)["quantity"]["shortagePairs"], "3");
}

#[test]
fn ac04_ac12_archived_sell_through_and_zero_total_loss() {
    let (_dir, db) = fresh();
    let boxed = variant(&db, "boxed");
    let loose = variant(&db, "loose");
    let (customer, _) = customer(&db, "000000001");
    open(
        &db,
        vec![
            stock_line(count(boxed, "1", "0", "100")),
            stock_line(count(loose, "1", "0", "0")),
        ],
    );
    for id in [boxed.1, loose.0] {
        let current = db.read_master(id).unwrap();
        master(
            &db,
            json!({"operation":"archive","id":id,"expectedRevision":current.revision}),
        );
    }
    let mut free = line(boxed, "1", "0");
    free["sellingPriceOverride"] = json!("0");
    let sale = draft(FIRST, customer, None, vec![free]);
    assert!(preview(&db, &sale).unwrap().stock[0].archived);
    let mut input = request(&db, sale);
    assert!(matches!(
        write(&db, &input),
        Err(Error::ArchivedDispatchStock)
    ));
    input["allowArchivedStock"] = json!(true);
    let posted = write(&db, &input).unwrap();
    let record = db.dispatch_record(posted.event_id).unwrap();
    assert_eq!(record.totals.revenue.paisa(), 0);
    assert_eq!(record.totals.estimated_gross_margin.paisa(), -1_500_000);
    assert_eq!(
        record.estimated_margin_at_posting.unwrap().paisa(),
        -1_500_000
    );
    assert!(record.archived_stock_confirmed);
    assert_eq!(
        db.customer_dispatch_account(customer)
            .unwrap()
            .outstanding
            .paisa(),
        0
    );
    for variant in [boxed, loose] {
        let mut excess = request(
            &db,
            draft(SECOND, customer, None, vec![line(variant, "2", "0")]),
        );
        excess["allowArchivedStock"] = json!(true);
        excess["allowStockShortage"] = json!(true);
        assert!(matches!(
            write(&db, &excess),
            Err(Error::StockReconciliation(_))
        ));
    }
    assert!(
        preview(
            &db,
            &draft(SECOND, customer, None, vec![line(loose, "1", "0")])
        )
        .unwrap()
        .stock[0]
            .archived
    );
    assert!(db.create_snapshot().is_ok());
}

#[test]
fn ac02_ac03_invalid_backdated_and_stale_requests_leave_no_effects() {
    let (_dir, db) = fresh();
    let boxed = variant(&db, "boxed");
    let loose = variant(&db, "loose");
    let (buyer, _) = customer(&db, "000000001");
    let (other, location) = customer(&db, "000000002");
    let wrong = branch(&db, other, location, "Wrong shop");
    let supplier = create(
        &db,
        json!({"kind":"supplier","name":"Synthetic supplier","supplierType":"business"}),
    );
    assert!(matches!(
        db.customer_dispatch_account(supplier.id),
        Err(Error::MasterUnavailable)
    ));
    open(
        &db,
        vec![
            stock_line(count(boxed, "3", "0", "0")),
            stock_line(json!({"kind":"material","materialId":BOX,"unitId":UNIT,"quantity":"20"})),
        ],
    );
    let source = produce(&db, SECOND, boxed, "20");
    let posted = draft(THIRD, buyer, None, vec![line(boxed, "4", "0")]);
    let mut input = request(&db, posted);
    input["allowBackdate"] = json!(false);
    assert!(matches!(
        write(&db, &input),
        Err(Error::BackdateConfirmation)
    ));
    input["allowBackdate"] = json!(true);
    let first = write(&db, &input).unwrap();
    let rev = db.status().unwrap().data_revision;
    assert_eq!(write(&db, &input).unwrap(), first);
    input["draft"]["lines"][0]["cartons"] = json!("1");
    assert!(matches!(write(&db, &input), Err(Error::RequestConflict)));
    let during = draft(FIRST, other, None, vec![line(boxed, "0", "1")]);
    for rejected in [
        preview(&db, &during).map(|_| ()),
        write(&db, &request(&db, during)).map(|_| ()),
    ] {
        assert!(
            matches!(rejected, Err(Error::StockReconciliation(message)) if message.contains("actual business date") && message.contains("CORR-01"))
        );
    }
    assert_eq!(db.status().unwrap().data_revision, rev);
    let old_ledger = draft(FIRST, buyer, None, vec![line(loose, "0", "1")]);
    assert!(matches!(
        preview(&db, &old_ledger),
        Err(Error::InvalidInput(_))
    ));
    let foreign = draft(THIRD, buyer, Some(wrong), vec![line(boxed, "0", "1")]);
    assert!(matches!(
        preview(&db, &foreign),
        Err(Error::InvalidInput(_))
    ));
    let mut mismatched = line(boxed, "0", "1");
    mismatched["articleId"] = json!(loose.0);
    let mut negative = line(boxed, "0", "1");
    negative["estimatedCostOverride"] = json!("-0.01");
    for invalid in [
        mismatched,
        negative,
        line(boxed, "-1", "2"),
        line(boxed, "0", "0"),
    ] {
        assert!(matches!(
            preview(&db, &draft(FOURTH, buyer, None, vec![invalid])),
            Err(Error::InvalidInput(_))
        ));
    }
    assert!(matches!(
        preview(
            &db,
            &draft(
                FOURTH,
                buyer,
                None,
                vec![line(boxed, "9223372036854775807", "1")]
            )
        ),
        Err(Error::Overflow)
    ));
    assert!(matches!(
        preview(
            &db,
            &draft("2027-04-13", buyer, None, vec![line(boxed, "0", "1")])
        ),
        Err(Error::FutureDate)
    ));
    let correction = production(
        &db,
        SECOND,
        json!({"operation":"void","eventId":source.event_id,
        "expectedRevision":source.revision,"reason":"Synthetic earlier void"}),
    );
    assert!(matches!(correction, Err(Error::StockReconciliation(_))));
    let recount = opening(
        &db,
        SECOND,
        json!({"operation":"count", "expectedStockRevision":rev,
        "reason":"Synthetic earlier count","count":count(boxed,"0","0","0")}),
    );
    assert!(matches!(recount, Err(Error::StockReconciliation(_))));
    assert_eq!(db.status().unwrap().data_revision, rev);
    assert_eq!(finished(&db, boxed.1)["sellablePairs"], "0");
}

#[test]
fn ac03_ac15_late_rollback_concurrent_retry_and_actual_restore() {
    let (dir, db) = fresh();
    let boxed = variant(&db, "boxed");
    let (buyer, _) = customer(&db, "000000001");
    open(
        &db,
        vec![
            stock_line(count(boxed, "10", "0", "0")),
            json!({"kind":"customer","customerId":buyer,"amount":"50000"}),
        ],
    );
    let sale = draft(FIRST, buyer, None, vec![line(boxed, "5", "0")]);
    let input = request(&db, sale);
    let revision = db.status().unwrap().data_revision;
    let conn = Connection::open(dir.path().join("erp.sqlite3")).unwrap();
    conn.execute_batch(
        "CREATE TRIGGER test_late_failure BEFORE INSERT ON dispatch_obligations
        BEGIN SELECT RAISE(ABORT, 'synthetic late failure'); END;",
    )
    .unwrap();
    assert!(matches!(write(&db, &input), Err(Error::Sql(_))));
    assert_eq!(db.status().unwrap().data_revision, revision);
    for table in [
        "dispatches",
        "dispatch_lines",
        "dispatch_obligations",
        "dispatch_stock_movements",
    ] {
        assert_eq!(
            conn.query_row(&format!("SELECT count(*) FROM {table}"), [], |row| row
                .get::<_, i64>(0))
                .unwrap(),
            0
        );
    }
    assert_eq!(finished(&db, boxed.1)["sellablePairs"], "200");
    assert_eq!(
        db.customer_dispatch_account(buyer)
            .unwrap()
            .outstanding
            .paisa(),
        5_000_000
    );
    conn.execute_batch("DROP TRIGGER test_late_failure")
        .unwrap();
    drop(conn);
    let before = db.create_snapshot().unwrap();
    let db = Arc::new(db);
    let barrier = Arc::new(Barrier::new(2));
    let mut stale = input.clone();
    stale["requestId"] = json!(Uuid::new_v4());
    let results: Vec<_> = (0..2)
        .map(|_| {
            let (db, barrier, input) = (db.clone(), barrier.clone(), input.clone());
            std::thread::spawn(move || {
                barrier.wait();
                write(&db, &input).unwrap()
            })
        })
        .collect::<Vec<_>>()
        .into_iter()
        .map(|job| job.join().unwrap())
        .collect();
    assert_eq!(results[0], results[1]);
    assert_eq!(results[0].reference, "D-83/0001");
    assert!(matches!(write(&db, &stale), Err(Error::StaleRevision)));
    let posted = receipt_state(&db, results[0].event_id);
    assert_eq!(
        posted["totals"],
        json!({"pairs":"100","revenue":"95000.00",
        "estimatedCost":"75000.00","estimatedGrossMargin":"20000.00"})
    );
    assert_eq!(
        db.customer_dispatch_account(buyer)
            .unwrap()
            .outstanding
            .paisa(),
        14_500_000
    );
    assert_eq!(finished(&db, boxed.1)["sellablePairs"], "100");
    let after = db.create_snapshot().unwrap();
    drop(db);
    let db = Database::open(dir.path()).unwrap();
    assert_eq!(receipt_state(&db, results[0].event_id), posted);
    db.restore_snapshot(&before.name).unwrap();
    assert!(matches!(
        db.dispatch_record(results[0].event_id),
        Err(Error::EventUnavailable)
    ));
    assert_eq!(finished(&db, boxed.1)["sellablePairs"], "200");
    db.restore_snapshot(&after.name).unwrap();
    assert_eq!(receipt_state(&db, results[0].event_id), posted);
    assert_eq!(write(&db, &input).unwrap(), results[0]);
    assert_eq!(
        db.customer_dispatch_account(buyer)
            .unwrap()
            .outstanding
            .paisa(),
        14_500_000
    );
    assert_eq!(finished(&db, boxed.1)["sellablePairs"], "100");
}

#[test]
fn ac09_ac10_independent_reconciliation_for_all_price_sources() {
    for (preferred, override_price, source, revenue, margin, due) in [
        (None, None, "catalogue", "95000.00", "20000.00", "145000.00"),
        (
            Some("900"),
            None,
            "customer",
            "90000.00",
            "15000.00",
            "140000.00",
        ),
        (
            Some("900"),
            Some("700"),
            "override",
            "70000.00",
            "-5000.00",
            "120000.00",
        ),
    ] {
        let (dir, db) = fresh();
        let boxed = variant(&db, "boxed");
        let (buyer, collection) = customer(&db, "000000021");
        let delivery = create(
            &db,
            json!({"kind":"location","name":"Synthetic West delivery","region":"west"}),
        );
        let shop = branch(&db, buyer, delivery.id, "Synthetic West branch");
        open(
            &db,
            vec![
                stock_line(count(boxed, "10", "0", "3")),
                stock_line(
                    json!({"kind":"material","materialId":BOX,"unitId":UNIT,"quantity":"18"}),
                ),
                json!({"kind":"customer","customerId":buyer,"amount":"50000"}),
            ],
        );

        let agreed = preferred.map(|price| create(&db, json!({
            "kind":"customerPrice","customerId":buyer,"articleId":boxed.0,"sellingPrice":price
        })));
        let mut item = line(boxed, "5", "0");
        if let Some(price) = override_price {
            item["sellingPriceOverride"] = json!(price);
        }
        let sale = draft(FIRST, buyer, Some(shop), vec![item]);
        let before = preview(&db, &sale).unwrap();
        assert_eq!(before.account.outstanding.to_string(), "50000.00");
        assert_eq!(before.resulting_outstanding.to_string(), due);
        assert_eq!(before.stock[0].after.sellable_pairs.pairs(), 100);
        assert_eq!(before.stock[0].after.packed_cartons.pairs(), 5);
        let receipt = write(&db, &request(&db, sale)).unwrap();
        assert_eq!(receipt.reference, "D-83/0001");
        let original = receipt_state(&db, receipt.event_id);
        assert_eq!(original["lines"][0]["priceSource"], source);
        assert_eq!(
            original["totals"],
            json!({
                "pairs":"100","revenue":revenue,"estimatedCost":"75000.00","estimatedGrossMargin":margin,
            })
        );
        assert_eq!(finished(&db, boxed.1)["sellablePairs"], "100");
        assert_eq!(finished(&db, boxed.1)["quantity"]["damagedPairs"], "3");
        assert_eq!(material(&db, BOX), "18.000000");
        let opening = &db.opening_account_history(buyer).unwrap()[0];
        assert_eq!(opening.collection_location_id, Some(collection));
        let account = db.customer_dispatches(buyer).unwrap();
        assert_eq!(account.account.outstanding.to_string(), due);
        assert_eq!(account.history.len(), 1);
        let conn = Connection::open(dir.path().join("erp.sqlite3")).unwrap();
        let effects: (i64, i64, i64, i64) = conn
            .query_row(
                "SELECT (SELECT count(*) FROM posted_events WHERE prefix NOT IN ('OPEN','D')),
                (SELECT count(*) FROM production_stock_movements),
                (SELECT count(*) FROM dispatch_obligations),
                (SELECT face_paisa FROM dispatch_obligations)",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .unwrap();
        assert_eq!(
            effects,
            (
                0,
                0,
                1,
                revenue
                    .parse::<good_luck_footwear_erp::values::Money>()
                    .unwrap()
                    .paisa()
            )
        );
        drop(conn);

        let current = db.read_master(boxed.0).unwrap();
        master(
            &db,
            json!({"operation":"update","id":boxed.0,"expectedRevision":current.revision,
                "data":article_data("boxed","999","1000")
            }),
        );
        if let Some(price) = agreed {
            assert_eq!(
                db.dispatch_pricing(DispatchPricingQuery {
                    customer_id: buyer,
                    colour_id: boxed.1
                })
                .unwrap()
                .selling_price_per_pair
                .to_string(),
                "900.00"
            );
            master(
                &db,
                json!({"operation":"archive","id":price.id,"expectedRevision":price.revision}),
            );
            create(
                &db,
                json!({"kind":"customerPrice","customerId":buyer,
                "articleId":boxed.0,"sellingPrice":"925"}),
            );
        }
        let snapshot = db.create_snapshot().unwrap();
        drop(db);
        let db = Database::open(dir.path()).unwrap();
        db.restore_snapshot(&snapshot.name).unwrap();
        assert_eq!(receipt_state(&db, receipt.event_id), original);
        assert_eq!(
            db.customer_dispatch_account(buyer)
                .unwrap()
                .outstanding
                .to_string(),
            due
        );
        assert_eq!(material(&db, BOX), "18.000000");
    }
}

#[test]
fn ac15_rejects_dispatch_backups_with_inconsistent_audit_or_effects() {
    let (dir, db) = fresh();
    let boxed = variant(&db, "boxed");
    let (buyer, _) = customer(&db, "000000021");
    create(
        &db,
        json!({"kind":"customerPrice","customerId":buyer,
        "articleId":boxed.0,"sellingPrice":"950"}),
    );
    open(&db, vec![stock_line(count(boxed, "3", "6", "2"))]);
    let sale = write(
        &db,
        &request(&db, draft(FIRST, buyer, None, vec![line(boxed, "1", "11")])),
    )
    .unwrap();
    let original = receipt_state(&db, sale.event_id);
    let revision = db.status().unwrap().data_revision;
    for (trigger, statement) in [
        (
            "dispatch_line_no_update",
            "UPDATE dispatch_lines SET price_source = 'catalogue'",
        ),
        (
            "dispatch_stock_no_update",
            "UPDATE dispatch_stock_movements SET unpacked_pairs = 1",
        ),
        (
            "dispatch_obligation_no_delete",
            "DELETE FROM dispatch_obligations",
        ),
    ] {
        let snapshot = db.create_snapshot().unwrap();
        let conn = Connection::open(dir.path().join("backups").join(&snapshot.name)).unwrap();
        let guard: String = conn
            .query_row(
                "SELECT sql FROM sqlite_schema WHERE name = ?1",
                [trigger],
                |row| row.get(0),
            )
            .unwrap();
        assert!(conn.execute(statement, []).is_err());
        conn.execute_batch(&format!("DROP TRIGGER {trigger}"))
            .unwrap();
        assert_eq!(conn.execute(statement, []).unwrap(), 1);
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
        assert!(
            matches!(
                db.restore_snapshot(&snapshot.name),
                Err(Error::InvalidSnapshot)
            ),
            "{trigger}"
        );
        assert_eq!(db.status().unwrap().data_revision, revision);
        assert_eq!(receipt_state(&db, sale.event_id), original);
        assert_eq!(finished(&db, boxed.1)["sellablePairs"], "35");
    }
}

#[test]
fn ac09_missing_carton_shortage_preserves_unrequested_loose_stock() {
    let (_dir, db) = fresh();
    let boxed = variant(&db, "boxed");
    let (buyer, _) = customer(&db, "000000021");
    open(&db, vec![stock_line(count(boxed, "1", "3", "40"))]);
    let sale = draft(FIRST, buyer, None, vec![line(boxed, "2", "1")]);
    let outcome = preview(&db, &sale).unwrap().stock.remove(0);
    assert!(outcome.requires_shortage_confirmation);
    assert_eq!(outcome.before.sellable_pairs.pairs(), 23);
    assert_eq!(outcome.requested_pairs.pairs(), 41);
    assert_eq!(outcome.after.packed_cartons.pairs(), 0);
    assert_eq!(outcome.after.unpacked_pairs.pairs(), 2);
    assert_eq!(outcome.added_shortage_pairs.pairs(), 20);
    assert_eq!(outcome.after.sellable_pairs.pairs(), -18);
    let mut posting = request(&db, sale);
    assert!(matches!(write(&db, &posting), Err(Error::DispatchShortage)));
    posting["allowStockShortage"] = json!(true);
    write(&db, &posting).unwrap();
    produce(&db, SECOND, boxed, "20");
    let after = finished(&db, boxed.1);
    assert_eq!(after["sellablePairs"], "2");
    assert_eq!(after["quantity"]["unpackedPairs"], "2");
    assert_eq!(after["quantity"]["damagedPairs"], "40");
    assert_eq!(material(&db, BOX), "0.000000");
    assert!(db.create_snapshot().is_ok());
}

#[test]
fn ac13_m14b_edits_multiline_dispatch_and_restores_original_and_effective_history() {
    let (directory, db) = fresh();
    // The saved fiscal policy puts the two dispatch dates in adjacent fiscal years.
    db.change_fiscal_policy(Uuid::new_v4(), 1, 4, 3).unwrap();
    let boxed = variant(&db, "boxed");
    let loose = variant(&db, "loose");
    let (buyer, location) = customer(&db, "012345679");
    let old_branch = branch(&db, buyer, location, "Initial delivery");
    let new_branch = branch(&db, buyer, location, "Corrected delivery");
    open(
        &db,
        vec![
            stock_line(json!({"kind":"material","materialId":BOX,"unitId":UNIT,"quantity":"30"})),
            stock_line(count(loose, "1", "0", "0")),
        ],
    );
    produce(&db, FIRST, boxed, "210");
    let mut other = line(loose, "1", "0");
    other["sellingPriceOverride"] = json!("600");
    other["estimatedCostOverride"] = json!("400");
    let original = write(
        &db,
        &request(
            &db,
            draft(
                SECOND,
                buyer,
                Some(old_branch),
                vec![line(boxed, "0", "10"), other],
            ),
        ),
    )
    .unwrap();
    let first_later = produce(&db, THIRD, boxed, "10");
    let second_later = produce(&db, FOURTH, boxed, "10");
    let pre_edit = db.create_snapshot().unwrap();

    let mut corrected = line(boxed, "1", "0");
    corrected["sellingPriceOverride"] = json!("960");
    corrected["estimatedCostOverride"] = json!("760");
    let draft = json!({
        "dispatchId": original.event_id, "expectedDispatchRevision": original.revision,
        "businessDate": FIRST, "branchId": new_branch, "reason": "Checked synthetic delivery note",
        "lines": [
            {"priorPosition": 1, "line": corrected},
            {"priorPosition": 2, "line": line(loose, "1", "0")}
        ]
    });
    let mut bad_branch = draft.clone();
    bad_branch["branchId"] = json!(Uuid::new_v4());
    assert!(db.preview_dispatch_edit(&decode(&bad_branch)).is_err());
    let mut bad_line = draft.clone();
    bad_line["lines"][0]["priorPosition"] = json!(8);
    assert!(db.preview_dispatch_edit(&decode(&bad_line)).is_err());
    let mut bad_cartons = draft.clone();
    bad_cartons["lines"][0]["line"]["cartons"] = json!("11");
    assert!(db.preview_dispatch_edit(&decode(&bad_cartons)).is_err());
    assert_eq!(db.status().unwrap().data_revision, pre_edit.data_revision);
    let preview = db.preview_dispatch_edit(&decode(&draft)).unwrap();
    assert_eq!(preview.outstanding_before.paisa(), 2_750_000);
    assert_eq!(preview.outstanding_after.paisa(), 3_720_000);
    assert_eq!(preview.totals.estimated_gross_margin.paisa(), 1_000_000);
    let movement = serde_json::to_value(&preview.stock.movements).unwrap();
    let carton_movements: Vec<_> = movement
        .as_array()
        .unwrap()
        .iter()
        .filter(|row| row["item"]["kind"] == "material")
        .map(|row| row["eventId"].as_str().unwrap())
        .collect();
    assert_eq!(
        carton_movements,
        vec![
            first_later.event_id.to_string(),
            second_later.event_id.to_string()
        ]
    );

    let mut input = json!({
        "requestId": Uuid::new_v4(), "expectedDataRevision": preview.data_revision,
        "origin": preview.origin, "review": preview.review, "confirmEstimatedCost": false,
        "confirmArchivedStock": false, "stockShortages": [], "cartonShortages": [],
        "draft": draft
    });
    assert!(matches!(
        db.write_dispatch_edit(&decode(&input)),
        Err(Error::InvalidInput(_))
    ));
    assert_eq!(db.status().unwrap().data_revision, pre_edit.data_revision);
    input["confirmEstimatedCost"] = json!(true);

    let sql = Connection::open(directory.path().join("erp.sqlite3")).unwrap();
    sql.execute_batch(
        "CREATE TRIGGER fail_correction AFTER INSERT ON production_stock_movements
         BEGIN SELECT raise(ABORT, 'synthetic late failure'); END;",
    )
    .unwrap();
    assert!(db.write_dispatch_edit(&decode(&input)).is_err());
    assert_eq!(db.status().unwrap().data_revision, pre_edit.data_revision);
    assert_eq!(db.dispatch_versions(original.event_id).unwrap().len(), 1);
    sql.execute_batch("DROP TRIGGER fail_correction;").unwrap();

    let barrier = Barrier::new(2);
    let effective = std::thread::scope(|scope| {
        let retry = scope.spawn(|| {
            barrier.wait();
            db.write_dispatch_edit(&decode(&input)).unwrap()
        });
        barrier.wait();
        let posted = db.write_dispatch_edit(&decode(&input)).unwrap();
        assert_eq!(retry.join().unwrap(), posted);
        posted
    });
    assert_eq!(effective.event_id, original.event_id);
    assert_eq!(effective.reference, original.reference);
    assert_eq!(effective.reference, "D-83/0001");
    assert_eq!(db.write_dispatch_edit(&decode(&input)).unwrap(), effective);
    let mut conflict = input.clone();
    conflict["draft"]["reason"] = json!("Different evidence under the same request identity");
    assert!(matches!(
        db.write_dispatch_edit(&decode(&conflict)),
        Err(Error::RequestConflict)
    ));
    let mut stale = input.clone();
    stale["requestId"] = json!(Uuid::new_v4());
    assert!(matches!(
        db.write_dispatch_edit(&decode(&stale)),
        Err(Error::StaleRevision)
    ));

    let history = db.dispatch_versions(original.event_id).unwrap();
    assert_eq!(history.len(), 2);
    assert_eq!(history[0].totals.revenue.paisa(), 2_750_000);
    assert_eq!(history[0].source.business_date, SECOND);
    assert_eq!(history[1].source.business_date, FIRST);
    assert_eq!(history[1].branch_id, Some(new_branch));
    let reported_sales = |period| {
        db.reporting_summary(period)
            .unwrap()
            .data
            .customer_activity
            .dispatch_revenue
            .paisa()
    };
    assert_eq!(
        reported_sales(ReportPeriod::FiscalYear {
            start_year_bs: 2082,
            through_date: None,
        }),
        3_720_000
    );
    assert_eq!(
        reported_sales(ReportPeriod::FiscalYear {
            start_year_bs: 2083,
            through_date: Some(SECOND.parse().unwrap()),
        }),
        0
    );
    assert!(matches!(
        db.reporting_summary(ReportPeriod::FiscalYear {
            start_year_bs: 2083,
            through_date: None,
        }),
        Err(Error::DateOutOfRange)
    ));
    assert_eq!(history[1].lines[1].selling_price_per_pair.paisa(), 60_000);
    assert_eq!(finished(&db, boxed.1)["packedCartons"], "10");
    assert_eq!(finished(&db, boxed.1)["quantity"]["unpackedPairs"], "10");
    assert_eq!(material(&db, BOX), "19.000000");
    let original_and_effective: (i64, i64) = sql
        .query_row(
            "SELECT prior.revenue_paisa, corrected.revenue_paisa FROM dispatch_edits AS edit
         JOIN dispatches AS prior ON prior.revision = edit.superseded_revision
         JOIN dispatches AS corrected ON corrected.revision = edit.revision",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!(original_and_effective, (2_750_000, 3_720_000));

    let post_edit = db.create_snapshot().unwrap();
    m14e_evidence::preserve(
        directory.path(),
        "dispatch",
        &pre_edit.name,
        &post_edit.name,
    );
    db.restore_snapshot(&pre_edit.name).unwrap();
    assert_eq!(db.dispatch_versions(original.event_id).unwrap().len(), 1);
    assert!(matches!(
        db.write_dispatch_edit(&decode(&input)),
        Err(Error::StaleRevision)
    ));
    db.restore_snapshot(&post_edit.name).unwrap();
    drop(sql);
    drop(db);
    let db = Database::open(directory.path()).unwrap();
    assert_eq!(db.dispatch_versions(original.event_id).unwrap().len(), 2);
    assert_eq!(db.write_dispatch_edit(&decode(&input)).unwrap(), effective);
    let mut next_draft = input["draft"].clone();
    next_draft["expectedDispatchRevision"] = json!(effective.revision);
    next_draft["businessDate"] = json!(THIRD);
    let next_preview = db.preview_dispatch_edit(&decode(&next_draft)).unwrap();
    let next_input = json!({
        "requestId": Uuid::new_v4(), "expectedDataRevision": next_preview.data_revision,
        "origin": next_preview.origin, "review": next_preview.review,
        "confirmEstimatedCost": true, "confirmArchivedStock": false,
        "stockShortages": [], "cartonShortages": [], "draft": next_draft
    });
    db.restore_snapshot(&post_edit.name).unwrap();
    assert_eq!(db.status().unwrap().data_revision, post_edit.data_revision);
    assert!(matches!(
        db.write_dispatch_edit(&decode(&next_input)),
        Err(Error::StaleRevision)
    ));
    assert_eq!(db.dispatch_versions(original.event_id).unwrap().len(), 2);
    assert_eq!(
        db.customer_dispatches(buyer)
            .unwrap()
            .account
            .outstanding
            .paisa(),
        3_720_000
    );
}
