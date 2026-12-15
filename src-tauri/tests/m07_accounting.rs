use good_luck_footwear_erp::{
    Error,
    db::{
        Database, EventAction, EventRequest, accounting::ReceiptPreview, dispatch::DispatchPreview,
        opening_inventory::Posting,
    },
};
use rusqlite::{Connection, params};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use tempfile::{TempDir, tempdir};
use uuid::Uuid;

const OPEN: &str = "2026-07-17";
const FIRST: &str = "2026-07-18";
const SECOND: &str = "2026-07-19";
const THIRD: &str = "2026-07-20";
const FOURTH: &str = "2026-07-21";
const FIFTH: &str = "2026-07-22";

fn decode<T: DeserializeOwned>(value: &Value) -> T {
    serde_json::from_value(value.clone()).unwrap()
}

fn create(db: &Database, data: Value) -> Uuid {
    db.write_master(&decode(&json!({
        "requestId": Uuid::new_v4(), "change": {"operation": "create", "data": data}
    })))
    .unwrap()
    .id
}

fn customer(db: &Database, pan: &str) -> (Uuid, Uuid) {
    let location = create(
        db,
        json!({"kind":"location","name":format!("Synthetic {pan}")}),
    );
    let id = create(
        db,
        json!({"kind":"customer","name":"Synthetic customer","pan":pan,
                  "collectionLocationId":location}),
    );
    (id, location)
}

fn opening(db: &Database, date: &str, lines: Vec<Value>) -> Posting {
    db.write_opening_inventory(&decode(&json!({
        "requestId":Uuid::new_v4(), "businessDate":date, "allowBackdate":true,
        "change":{"operation":"open","lines":lines}
    })))
    .unwrap()
}

struct Fixture {
    db: Database,
    dir: TempDir,
    buyer: Uuid,
    location: Uuid,
    article: Uuid,
    colour: Uuid,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempdir().unwrap();
        let db = Database::open(dir.path()).unwrap();
        let (buyer, location) = customer(&db, "000000001");
        let article = create(
            &db,
            json!({
                "kind":"article","articleNumber":"Synthetic 557","sizeRange":"39–43",
                "productionCost":"750","sellingPrice":"950"
            }),
        );
        let colour = create(
            &db,
            json!({"kind":"colour","articleId":article,"name":"Synthetic white"}),
        );
        opening(
            &db,
            OPEN,
            vec![json!({
                "kind":"stock","count":{"kind":"finished","colourId":colour,"articleId":article,
                  "packedCartons":"40","unpackedPairs":"40","damagedPairs":"0"}
            })],
        );
        Self {
            db,
            dir,
            buyer,
            location,
            article,
            colour,
        }
    }

    fn due(&self, date: &str, face: &str, cost: Option<&str>) -> Posting {
        opening(
            &self.db,
            date,
            vec![json!({
                "kind":"customer","customerId":self.buyer,"amount":face,"historicalCost":cost
            })],
        )
    }

    fn sale(&self, date: &str, pairs: (&str, &str), price: &str, cost: &str) -> Value {
        json!({
            "businessDate":date,"customerId":self.buyer,
            "lines":[{"articleId":self.article,"colourId":self.colour,"cartons":pairs.0,
            "loosePairs":pairs.1,"sellingPriceOverride":price,"estimatedCostOverride":cost}]
        })
    }

    fn dispatch_preview(&self, draft: &Value) -> Result<DispatchPreview, Error> {
        self.db.preview_dispatch(&decode(draft))
    }

    fn dispatch(&self, draft: &Value) -> Posting {
        self.db
            .write_dispatch(&decode(&request(&self.db, draft)))
            .unwrap()
    }

    fn fifo(&self, date: &str, cash: &str) -> Value {
        receipt_draft(self.buyer, date, cash, json!({"mode":"fifo"}))
    }

    fn preview(&self, draft: &Value) -> Result<ReceiptPreview, Error> {
        self.db.preview_customer_receipt(&decode(draft))
    }

    fn receipt(&self, draft: &Value) -> Posting {
        let mut input = request(&self.db, draft);
        input["confirmWaiver"] = json!(true);
        self.db.write_customer_receipt(&decode(&input)).unwrap()
    }
}

fn request(db: &Database, draft: &Value) -> Value {
    json!({"requestId":Uuid::new_v4(), "expectedDataRevision":db.status().unwrap().data_revision,
           "allowBackdate":true, "draft":draft})
}

fn receipt_draft(customer: Uuid, date: &str, cash: &str, allocation: Value) -> Value {
    json!({"customerId":customer,"businessDate":date,"cash":cash,
           "method":(cash != "0").then_some("Synthetic transfer"),"allocation":allocation})
}

fn line(event: &Posting, cash: &str, waiver: &str) -> Value {
    json!({"obligationId":event.event_id,"cash":cash,"waiver":waiver})
}

#[test]
fn ac11_partial_and_full_payment_match_the_original_margin_and_replay() {
    let f = Fixture::new();
    let sale = f.dispatch(&f.sale(FIRST, ("5", "0"), "950", "750"));
    let mut draft = f.fifo(SECOND, "47500");
    draft.as_object_mut().unwrap().remove("allocation");
    let preview = f.preview(&draft).unwrap();
    assert_eq!(preview.outstanding_before.paisa(), 9_500_000);
    assert_eq!(preview.outstanding_after.paisa(), 4_750_000);
    assert_eq!(preview.realised_margin.known.paisa(), 1_000_000);
    assert_eq!(preview.allocations[0].obligation_id, sale.event_id);
    let input = request(&f.db, &draft);
    let first = f.db.write_customer_receipt(&decode(&input)).unwrap();
    assert_eq!(first.reference, "P-83/0001");
    let second = f.receipt(&f.fifo(THIRD, "47500"));
    assert_eq!(second.reference, "P-83/0002");
    assert_eq!(f.db.write_customer_receipt(&decode(&input)).unwrap(), first);
    let mut conflict = input;
    conflict["draft"]["cash"] = json!("1");
    assert!(matches!(
        f.db.write_customer_receipt(&decode(&conflict)),
        Err(Error::RequestConflict)
    ));
    let account = f.db.customer_account(f.buyer).unwrap();
    assert_eq!(account.outstanding.paisa(), 0);
    assert_eq!(account.actual_cash.paisa(), 9_500_000);
    assert_eq!(account.allocated_cash.paisa(), 9_500_000);
    assert_eq!(account.dispatch_estimated_gross_margin.paisa(), 2_000_000);
    assert_eq!(account.realised_margin.known.paisa(), 2_000_000);
    let historical = f.db.customer_receipt(first.event_id).unwrap();
    assert_eq!(historical.accounting.outstanding_after.paisa(), 4_750_000);
    assert_eq!(historical.accounting.dates.ad, SECOND);
    assert_eq!(
        f.db.customer_dispatch_account(f.buyer)
            .unwrap()
            .outstanding
            .paisa(),
        0
    );
}

#[test]
fn ac11_fifo_uses_business_date_then_sequence_across_branches_and_manual_can_choose_other_debt() {
    let f = Fixture::new();
    let location = f.location;
    let a = create(
        &f.db,
        json!({"kind":"branch","customerId":f.buyer,"locationId":location,"name":"Synthetic A"}),
    );
    let b = create(
        &f.db,
        json!({"kind":"branch","customerId":f.buyer,"locationId":location,"name":"Synthetic B"}),
    );
    let mut draft = f.sale(SECOND, ("0", "1"), "100", "40");
    draft["branchId"] = json!(a);
    let first = f.dispatch(&draft);
    let opening = f.due(FIRST, "50", Some("25"));
    draft["branchId"] = json!(b);
    let second = f.dispatch(&draft);
    let fifo = f.preview(&f.fifo(THIRD, "175")).unwrap();
    assert_eq!(
        fifo.allocations
            .iter()
            .map(|row| (row.obligation_id, row.cash.paisa()))
            .collect::<Vec<_>>(),
        [
            (opening.event_id, 5_000),
            (first.event_id, 10_000),
            (second.event_id, 2_500)
        ]
    );
    let manual = receipt_draft(
        f.buyer,
        THIRD,
        "75",
        json!({"mode":"manual","lines":[line(&second,"75","0")]}),
    );
    f.receipt(&manual);
    let account = f.db.customer_account(f.buyer).unwrap();
    assert_eq!(account.opening_outstanding.paisa(), 5_000);
    assert_eq!(account.dispatch_outstanding.paisa(), 12_500);
    assert_eq!(account.available_advance.paisa(), 0);

    let (different, _) = customer(&f.db, "000000002");
    let foreign = receipt_draft(different, THIRD, "75", manual["allocation"].clone());
    assert!(matches!(f.preview(&foreign), Err(Error::InvalidInput(_))));
    for amounts in [
        [("26", "0"), ("0", "0")],
        [("5", "1"), ("0", "0")],
        [("5", "0"), ("5", "0")],
    ] {
        let mut invalid = manual.clone();
        invalid["allocation"]["lines"] = json!([line(&second, amounts[0].0, amounts[0].1)]);
        if amounts[1].0 != "0" {
            invalid["allocation"]["lines"]
                .as_array_mut()
                .unwrap()
                .push(line(&second, amounts[1].0, amounts[1].1));
        }
        assert!(matches!(f.preview(&invalid), Err(Error::InvalidInput(_))));
    }
    let underallocated = receipt_draft(
        f.buyer,
        THIRD,
        "10",
        json!({"mode":"manual","lines":[line(&second,"5","0")]}),
    );
    assert!(matches!(
        f.preview(&underallocated),
        Err(Error::InvalidInput(_))
    ));
}

#[test]
fn ac11_multiple_advances_fifo_manual_override_and_dates_never_duplicate_cash() {
    let f = Fixture::new();
    f.dispatch(&f.sale(FIRST, ("0", "1"), "40000", "35000"));
    let draft = f.fifo(SECOND, "60000");
    let preview = f.preview(&draft).unwrap();
    assert_eq!(preview.new_advance.paisa(), 2_000_000);
    assert_eq!(preview.outstanding_after.paisa(), 0);
    let first = f.receipt(&draft);
    let second = f.receipt(&f.fifo(SECOND, "10000"));
    let mut held = f.sale(THIRD, ("0", "1"), "5000", "4000");
    held["advanceOverride"] = json!("0");
    assert_eq!(
        f.dispatch_preview(&held).unwrap().applied_advance.paisa(),
        0
    );
    f.dispatch(&held);

    let mut sale = f.sale(FOURTH, ("0", "1"), "30000", "24000");
    sale["advanceOverride"] = json!("25000");
    let partial = f.dispatch_preview(&sale).unwrap();
    assert_eq!(partial.applied_advance.paisa(), 2_500_000);
    assert_eq!(partial.resulting_outstanding.paisa(), 1_000_000);
    assert_eq!(partial.remaining_advance.paisa(), 500_000);
    let sources = &partial.advance_applications;
    assert_eq!(
        (sources[0].receipt_id, sources[0].cash.paisa()),
        (first.event_id, 2_000_000)
    );
    assert_eq!(
        (sources[1].receipt_id, sources[1].cash.paisa()),
        (second.event_id, 500_000)
    );
    assert_eq!(sources[0].receipt_date, SECOND);
    assert_eq!(sources[0].realised_margin.paisa(), 400_000);
    assert_eq!(sources[1].realised_margin.paisa(), 100_000);
    f.dispatch(&sale);
    let automatic = f.sale(FIFTH, ("0", "1"), "8000", "4000");
    let preview = f.dispatch_preview(&automatic).unwrap();
    assert_eq!(preview.applied_advance.paisa(), 500_000);
    f.dispatch(&automatic);

    let account = f.db.customer_account(f.buyer).unwrap();
    assert_eq!(account.actual_cash.paisa(), 7_000_000);
    assert_eq!(account.allocated_cash.paisa(), 7_000_000);
    assert_eq!(account.available_advance.paisa(), 0);
    assert_eq!(account.outstanding.paisa(), 1_300_000);
    assert_eq!(account.realised_margin.known.paisa(), 1_250_000);
    let sql = Connection::open(f.dir.path().join("erp.sqlite3")).unwrap();
    let date: String = sql.query_row(
        "SELECT a.business_date FROM customer_allocations AS x JOIN audit_log AS a USING (revision)
         JOIN posted_events AS e USING (event_id) WHERE x.receipt_revision = ?1 ORDER BY x.revision DESC LIMIT 1",
        [first.revision.parse::<i64>().unwrap()], |row| row.get(0),
    ).unwrap();
    assert_eq!(date, FOURTH);
    let snapshot = f.db.create_snapshot().unwrap();
    f.receipt(&f.fifo(FIFTH, "500"));
    f.db.restore_snapshot(&snapshot.name).unwrap();
    let restored = f.db.customer_account(f.buyer).unwrap();
    assert_eq!(restored.actual_cash.paisa(), 7_000_000);
    assert_eq!(restored.outstanding.paisa(), 1_300_000);
    assert_eq!(restored.realised_margin.known.paisa(), 1_250_000);
}

#[test]
fn ac12_waiver_is_separate_and_negative_margin_is_preserved() {
    let f = Fixture::new();
    let sale = f.dispatch(&f.sale(FIRST, ("5", "0"), "950", "750"));
    let draft = receipt_draft(
        f.buyer,
        SECOND,
        "90000",
        json!({"mode":"settlement","lines":[line(&sale,"90000","5000")]}),
    );
    let preview = f.preview(&draft).unwrap();
    assert_eq!(preview.actual_cash.paisa(), 9_000_000);
    assert_eq!(preview.waived.paisa(), 500_000);
    assert_eq!(preview.outstanding_after.paisa(), 0);
    assert_eq!(preview.realised_margin.known.paisa(), 1_500_000);
    assert_eq!(preview.waiver_margin_effect.paisa(), -394_737);
    let unconfirmed = request(&f.db, &draft);
    assert!(matches!(
        f.db.write_customer_receipt(&decode(&unconfirmed)),
        Err(Error::InvalidInput(_))
    ));
    assert_eq!(
        f.db.status().unwrap().data_revision,
        unconfirmed["expectedDataRevision"]
    );
    let receipt = f.receipt(&draft);
    assert_eq!(receipt.reference, "P-83/0001");
    let loss = f.dispatch(&f.sale(THIRD, ("0", "1"), "25", "40"));
    let waived = f.receipt(&receipt_draft(
        f.buyer,
        FOURTH,
        "0",
        json!({"mode":"settlement","lines":[line(&loss,"0","25")]}),
    ));
    assert_eq!(
        f.db.customer_receipt(waived.event_id)
            .unwrap()
            .accounting
            .realised_margin
            .known
            .paisa(),
        -4_000
    );
    let zero = f.dispatch(&f.sale(FOURTH, ("0", "1"), "0", "75"));
    assert_eq!(
        f.db.dispatch_record(zero.event_id)
            .unwrap()
            .estimated_margin_at_posting
            .unwrap()
            .paisa(),
        -7_500
    );
    let account = f.db.customer_account(f.buyer).unwrap();
    assert_eq!(account.actual_cash.paisa(), 9_000_000);
    assert_eq!(account.waived.paisa(), 502_500);
    assert_eq!(account.realised_margin.known.paisa(), 1_488_500);
    assert_eq!(account.obligations.len(), 2);
    f.db.create_snapshot().unwrap();
}

#[test]
fn ac12_split_rounding_matches_single_and_unknown_cost_is_separate() {
    let f = Fixture::new();
    let opening = f.due(OPEN, "0.04", None);
    let first = f.receipt(&f.fifo(FIRST, "0.02"));
    assert!(
        f.db.customer_receipt(first.event_id)
            .unwrap()
            .accounting
            .allocations[0]
            .realised_margin
            .is_none()
    );
    f.receipt(&receipt_draft(
        f.buyer,
        FIRST,
        "0.01",
        json!({"mode":"settlement","lines":[line(&opening,"0.01","0.01")]}),
    ));
    for (index, expected) in [1, 0, 1, 0].into_iter().enumerate() {
        if index == 0 {
            f.dispatch(&f.sale(SECOND, ("0", "1"), "0.04", "0.02"));
        }
        let preview = f.preview(&f.fifo(THIRD, "0.01")).unwrap();
        assert_eq!(preview.realised_margin.known.paisa(), expected);
        f.receipt(&f.fifo(THIRD, "0.01"));
    }
    let split = f.db.customer_account(f.buyer).unwrap();
    assert_eq!(split.realised_margin.known.paisa(), 2);
    assert_eq!(split.realised_margin.unknown_cash.paisa(), 3);
    assert_eq!(split.realised_margin.unknown_waiver.paisa(), 1);
    f.dispatch(&f.sale(FOURTH, ("0", "1"), "0.04", "0.02"));
    let single = f.preview(&f.fifo(FIFTH, "0.04")).unwrap();
    assert_eq!(
        single.realised_margin.known.paisa(),
        split.realised_margin.known.paisa()
    );

    f.receipt(&f.fifo(FIFTH, "0.04"));
    f.dispatch(&f.sale(FIFTH, ("0", "1"), "0.04", "0.06"));
    let loss = f.preview(&f.fifo(FIFTH, "0.01")).unwrap();
    assert_eq!(loss.realised_margin.known.paisa(), -1);
}

#[test]
fn ac03_stale_rejected_and_transaction_failure_rolls_back_every_effect() {
    let f = Fixture::new();
    let sale = f.dispatch(&f.sale(FIRST, ("0", "1"), "20", "15"));
    let draft = f.fifo(SECOND, "10");
    let stale = request(&f.db, &draft);
    let (_, _) = customer(&f.db, "000000002");
    assert!(matches!(
        f.db.write_customer_receipt(&decode(&stale)),
        Err(Error::StaleRevision)
    ));
    let input = request(&f.db, &draft);
    let external = Connection::open(f.dir.path().join("erp.sqlite3")).unwrap();
    external
        .execute_batch(
            "CREATE TRIGGER test_fail BEFORE UPDATE ON data_state
         BEGIN SELECT RAISE(ABORT, 'synthetic commit-stage failure'); END;",
        )
        .unwrap();
    assert!(matches!(
        f.db.write_customer_receipt(&decode(&input)),
        Err(Error::Sql(_))
    ));
    external.execute_batch("DROP TRIGGER test_fail;").unwrap();
    for table in [
        "customer_receipts",
        "customer_allocations",
        "customer_receipt_audit",
    ] {
        assert_eq!(
            external
                .query_row(&format!("SELECT count(*) FROM {table}"), [], |row| row
                    .get::<_, i64>(0))
                .unwrap(),
            0
        );
    }
    assert_eq!(
        f.db.status().unwrap().data_revision,
        input["expectedDataRevision"]
    );
    let posted = f.db.write_customer_receipt(&decode(&input)).unwrap();
    assert_eq!(posted.reference, "P-83/0001");
    assert_eq!(
        f.db.customer_account(f.buyer).unwrap().outstanding.paisa(),
        1_000
    );

    let edit = EventRequest {
        request_id: Uuid::new_v4(),
        business_date: THIRD.parse().unwrap(),
        allow_backdate: true,
        action: EventAction::Void {
            event_id: posted.event_id,
            expected_revision: posted.revision.parse().unwrap(),
            reason: "Synthetic correction".into(),
        },
        payload: (),
    };
    assert!(f.db.write_event(&edit, |_, _, _| Ok(())).is_err());
    assert_eq!(
        f.db.dispatch_record(sale.event_id)
            .unwrap()
            .totals
            .revenue
            .paisa(),
        2_000
    );
}

#[test]
fn ac02_dates_guard_unsafe_changes_and_references_survive_actual_restore() {
    let f = Fixture::new();
    let opening = f.due(OPEN, "100", Some("50"));
    let future = f.dispatch(&f.sale(THIRD, ("0", "1"), "75", "40"));
    let invalid = receipt_draft(
        f.buyer,
        SECOND,
        "1",
        json!({"mode":"manual","lines":[line(&future,"1","0")]}),
    );
    assert!(matches!(f.preview(&invalid), Err(Error::InvalidInput(_))));
    assert!(matches!(
        f.preview(&f.fifo(SECOND, "101")),
        Err(Error::InvalidInput(_))
    ));
    let safe = f.fifo(SECOND, "25");
    assert_eq!(f.preview(&safe).unwrap().outstanding_before.paisa(), 10_000);
    let first = f.receipt(&safe);
    let unsafe_receipt = f.fifo(FIRST, "1");
    assert!(matches!(
        f.preview(&unsafe_receipt),
        Err(Error::InvalidInput(_))
    ));
    let other_colour = create(
        &f.db,
        json!({"kind":"colour","articleId":f.article,"name":"Synthetic black"}),
    );
    let mut unsafe_dispatch = f.sale(FIRST, ("0", "1"), "1", "1");
    unsafe_dispatch["lines"][0]["colourId"] = json!(other_colour);
    let error = f.dispatch_preview(&unsafe_dispatch).unwrap_err();
    assert!(error.to_string().contains("later customer accounting"));
    let correction = json!({"requestId":Uuid::new_v4(),"businessDate":OPEN,"allowBackdate":true,
        "change":{"operation":"correctOpening","eventId":opening.event_id,"expectedRevision":opening.revision,
                  "reason":"Synthetic correction","line":{"kind":"customer","customerId":f.buyer,"amount":"90"}}});
    assert!(matches!(
        f.db.write_opening_inventory(&decode(&correction)),
        Err(Error::InvalidInput(_))
    ));

    let snapshot = f.db.create_snapshot().unwrap();
    let discarded = f.receipt(&f.fifo(FOURTH, "5"));
    f.db.restore_snapshot(&snapshot.name).unwrap();
    assert!(matches!(
        f.db.customer_receipt(discarded.event_id),
        Err(Error::EventUnavailable)
    ));
    assert_eq!(
        f.db.customer_receipt(first.event_id)
            .unwrap()
            .accounting
            .actual_cash
            .paisa(),
        2_500
    );
    let next = f.receipt(&f.fifo(FOURTH, "5"));
    assert_eq!(next.reference, "P-83/0003");
    let Fixture { db, dir, buyer, .. } = f;
    drop(db);
    let reopened = Database::open(dir.path()).unwrap();
    let account = reopened.customer_account(buyer).unwrap();
    assert_eq!(account.actual_cash.paisa(), 3_000);
    assert_eq!(account.outstanding.paisa(), 14_500);
    let sql = Connection::open(dir.path().join("erp.sqlite3")).unwrap();
    assert_eq!(
        sql.query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0))
            .unwrap(),
        "ok"
    );
    assert!(
        !sql.prepare("PRAGMA foreign_key_check")
            .unwrap()
            .exists([])
            .unwrap()
    );
}

#[test]
fn ac15_snapshot_rejects_an_altered_margin_and_preserves_active_financial_records() {
    let f = Fixture::new();
    f.due(OPEN, "100", Some("40"));
    let receipt = f.receipt(&f.fifo(FIRST, "50"));
    let snapshot = f.db.create_snapshot().unwrap();
    let sql = Connection::open(f.dir.path().join("backups").join(&snapshot.name)).unwrap();
    let trigger: String = sql
        .query_row(
            "SELECT sql FROM sqlite_schema WHERE name = 'customer_allocation_no_update'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert!(
        sql.execute(
            "UPDATE customer_allocations SET realised_margin_paisa = 1",
            []
        )
        .is_err()
    );
    sql.execute_batch("DROP TRIGGER customer_allocation_no_update;")
        .unwrap();
    sql.execute(
        "UPDATE customer_allocations SET realised_margin_paisa = ?1",
        params![2000],
    )
    .unwrap();
    sql.execute_batch(&trigger).unwrap();
    drop(sql);
    assert!(matches!(
        f.db.restore_snapshot(&snapshot.name),
        Err(Error::InvalidSnapshot)
    ));
    assert_eq!(
        f.db.customer_receipt(receipt.event_id)
            .unwrap()
            .accounting
            .realised_margin
            .known
            .paisa(),
        3000
    );
}

#[test]
fn ac11_bounds_reject_advance_overflow_and_keep_wide_lifetime_costs_exact() {
    let f = Fixture::new();
    f.receipt(&f.fifo(FIRST, "92233720368547758.07"));
    let revision = f.db.status().unwrap().data_revision;
    assert!(matches!(
        f.preview(&f.fifo(SECOND, "0.01")),
        Err(Error::Overflow)
    ));
    assert_eq!(f.db.status().unwrap().data_revision, revision);
    for _ in 0..2 {
        f.dispatch(&f.sale(SECOND, ("0", "1"), "0", "92233720368547758.07"));
    }
    let account = f.db.customer_account(f.buyer).unwrap();
    assert_eq!(
        account.dispatch_estimated_cost.to_string(),
        "184467440737095516.14"
    );
    assert_eq!(
        account.realised_margin.known.to_string(),
        "-184467440737095516.14"
    );
    f.db.create_snapshot().unwrap();
}

#[test]
fn ac02_receipt_fiscal_year_has_its_own_number_sequence() {
    let f = Fixture::new();
    let previous = f.receipt(&f.fifo("2026-07-16", "1"));
    let next = f.receipt(&f.fifo(OPEN, "1"));
    assert_eq!(previous.reference, "P-82/0001");
    assert_eq!(next.reference, "P-83/0001");
}

#[test]
fn ac03_dispatch_failure_preserves_available_advance_and_stock() {
    let f = Fixture::new();
    let advance = f.receipt(&f.fifo(FIRST, "20"));
    let draft = f.sale(SECOND, ("0", "1"), "30", "24");
    let input = request(&f.db, &draft);
    let external = Connection::open(f.dir.path().join("erp.sqlite3")).unwrap();
    external
        .execute_batch(
            "CREATE TRIGGER test_fail BEFORE UPDATE ON data_state
         BEGIN SELECT RAISE(ABORT, 'synthetic dispatch commit-stage failure'); END;",
        )
        .unwrap();
    assert!(matches!(
        f.db.write_dispatch(&decode(&input)),
        Err(Error::Sql(_))
    ));
    external.execute_batch("DROP TRIGGER test_fail;").unwrap();
    let counts = external.query_row(
        "SELECT (SELECT count(*) FROM dispatches), (SELECT count(*) FROM dispatch_stock_movements),
                (SELECT count(*) FROM dispatch_obligations), (SELECT count(*) FROM customer_allocations)",
        [], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?, row.get::<_, i64>(2)?, row.get::<_, i64>(3)?)),
    ).unwrap();
    assert_eq!(counts, (0, 0, 0, 0));
    assert_eq!(
        f.db.status().unwrap().data_revision,
        input["expectedDataRevision"]
    );
    let preview = f.dispatch_preview(&draft).unwrap();
    assert_eq!(preview.advance_applications[0].receipt_id, advance.event_id);
    assert_eq!(preview.applied_advance.paisa(), 2_000);
    let posted = f.db.write_dispatch(&decode(&input)).unwrap();
    assert_eq!(posted.reference, "D-83/0001");
    let account = f.db.customer_account(f.buyer).unwrap();
    assert_eq!(account.actual_cash.paisa(), 2_000);
    assert_eq!(account.available_advance.paisa(), 0);
    assert_eq!(account.realised_margin.known.paisa(), 400);
}

#[test]
fn ac12_partial_settlement_spans_known_and_unknown_obligations_after_archive() {
    let f = Fixture::new();
    let opening = f.due(OPEN, "100", None);
    let sale = f.dispatch(&f.sale(FIRST, ("0", "1"), "100", "60"));
    let current = f.db.read_master(f.buyer).unwrap();
    f.db.write_master(&decode(&json!({
        "requestId":Uuid::new_v4(), "change":{"operation":"archive","id":f.buyer,
        "expectedRevision":current.revision}
    })))
    .unwrap();
    let draft = receipt_draft(
        f.buyer,
        SECOND,
        "60",
        json!({
            "mode":"settlement","lines":[line(&opening,"20","5"),line(&sale,"40","10")]
        }),
    );
    let preview = f.preview(&draft).unwrap();
    assert_eq!(preview.outstanding_before.paisa(), 20_000);
    assert_eq!(preview.outstanding_after.paisa(), 12_500);
    assert_eq!(preview.realised_margin.unknown_cash.paisa(), 2_000);
    assert_eq!(preview.realised_margin.unknown_waiver.paisa(), 500);
    assert_eq!(preview.realised_margin.known.paisa(), 1_000);
    let posted = f.receipt(&draft);
    let later = f.receipt(&f.fifo(THIRD, "125"));
    assert_ne!(posted.event_id, later.event_id);
    let account = f.db.customer_account(f.buyer).unwrap();
    assert_eq!(account.outstanding.paisa(), 0);
    assert_eq!(account.actual_cash.paisa(), 18_500);
    assert_eq!(account.waived.paisa(), 1_500);
    assert_eq!(account.realised_margin.known.paisa(), 3_000);
    assert_eq!(account.realised_margin.unknown_cash.paisa(), 9_500);
    f.db.create_snapshot().unwrap();
}

#[test]
fn ac11_ac12_combined_ledger_preserves_dates_running_balances_and_margin() {
    let f = Fixture::new();
    let opening = f.due(OPEN, "40", None);
    let sale = f.dispatch(&f.sale(FIRST, ("0", "1"), "60", "45"));
    let payment = f.receipt(&f.fifo(SECOND, "120"));
    let advanced = f.dispatch(&f.sale(THIRD, ("0", "1"), "30", "24"));
    let settlement = f.receipt(&receipt_draft(
        f.buyer,
        FOURTH,
        "7",
        json!({"mode":"settlement","lines":[line(&advanced,"7","3")]}),
    ));
    let zero = f.dispatch(&f.sale(FOURTH, ("0", "1"), "0", "2"));
    let query = |from: Option<&str>, to: Option<&str>| {
        decode(&json!({
            "customerId": f.buyer, "fromDate": from, "throughDate": to,
        }))
    };

    let all = f.db.customer_ledger(query(None, None)).unwrap();
    assert_eq!(
        all.rows.iter().map(|row| row.event_id).collect::<Vec<_>>(),
        [
            opening.event_id,
            sale.event_id,
            payment.event_id,
            advanced.event_id,
            settlement.event_id,
            zero.event_id
        ]
    );
    assert_eq!(
        all.rows
            .iter()
            .map(|row| (row.balance.outstanding.paisa(), row.balance.advance.paisa()))
            .collect::<Vec<_>>(),
        [(4000, 0), (10000, 0), (0, 2000), (1000, 0), (0, 0), (0, 0)]
    );
    assert_eq!(all.lifetime.realised_margin.known.paisa(), 1600);
    assert_eq!(
        all.period.known_realised_margin,
        all.lifetime.realised_margin.known
    );
    assert_eq!(all.period.dispatch_revenue, all.lifetime.dispatch_revenue);
    assert_eq!(all.period.unknown_cash.paisa(), 4000);

    let filtered =
        f.db.customer_ledger(query(Some(THIRD), Some(FOURTH)))
            .unwrap();
    assert_eq!(filtered.brought_forward.outstanding.paisa(), 0);
    assert_eq!(filtered.brought_forward.advance.paisa(), 2000);
    assert_eq!(filtered.closing_balance.outstanding.paisa(), 0);
    assert_eq!(filtered.closing_balance.advance.paisa(), 0);
    assert_eq!(filtered.period.dispatch_revenue.paisa(), 3000);
    assert_eq!(filtered.period.actual_cash.paisa(), 700);
    assert_eq!(filtered.period.waived.paisa(), 300);
    assert_eq!(filtered.period.estimated_gross_margin.paisa(), 400);
    assert_eq!(filtered.period.known_realised_margin.paisa(), 100);
    assert_eq!(filtered.period.unknown_cash.paisa(), 0);
    assert_eq!(filtered.rows[0].cash_received.paisa(), 0);
    assert_eq!(filtered.rows[0].advance_applied.paisa(), 2000);
    assert_eq!(filtered.rows[1].waived.paisa(), 300);

    let earlier =
        f.db.customer_ledger(query(Some(SECOND), Some(SECOND)))
            .unwrap();
    assert_eq!(earlier.brought_forward.outstanding.paisa(), 10000);
    assert_eq!(earlier.closing_balance.advance.paisa(), 2000);
    assert_eq!(earlier.period.actual_cash.paisa(), 12000);
    assert_eq!(earlier.period.known_realised_margin.paisa(), 1500);
    assert_eq!(earlier.period.unknown_cash.paisa(), 4000);
    assert!(matches!(
        f.db.customer_ledger(query(Some(FOURTH), Some(THIRD))),
        Err(Error::InvalidInput(_))
    ));

    let history =
        f.db.customer_receipt_history(decode(&json!({
            "customerId":f.buyer, "fromDate":FOURTH, "throughDate":FOURTH,
        })))
        .unwrap();
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].event_id, settlement.event_id);
    assert_eq!(history[0].waived.paisa(), 300);
    let detail = f.db.dispatch_record(advanced.event_id).unwrap();
    assert_eq!(detail.account.estimated_realised_margin.paisa(), 300);
    assert_eq!(
        detail.account.advance_applications[0].receipt_id,
        payment.event_id
    );
    assert_eq!(detail.account.advance_applications[0].receipt_date, SECOND);
}

#[test]
fn ac12_zero_opening_never_recognises_legacy_cost_as_a_dispatch_loss() {
    let f = Fixture::new();
    f.due(OPEN, "0", Some("27"));
    assert_eq!(
        f.db.customer_account(f.buyer)
            .unwrap()
            .realised_margin
            .known
            .paisa(),
        0
    );
    f.dispatch(&f.sale(FIRST, ("0", "1"), "0", "8"));
    let ledger =
        f.db.customer_ledger(decode(&json!({"customerId": f.buyer})))
            .unwrap();
    assert_eq!(ledger.lifetime.realised_margin.known.paisa(), -800);
    assert_eq!(ledger.period.known_realised_margin.paisa(), -800);
    assert_eq!(ledger.lifetime.outstanding.paisa(), 0);
}

#[test]
fn ac15_restore_rejects_plausible_change_to_original_receipt_cash() {
    let f = Fixture::new();
    let original = f.receipt(&f.fifo(FIRST, "60"));
    let snapshot = f.db.create_snapshot().unwrap();
    let backup = Connection::open(f.dir.path().join("backups").join(&snapshot.name)).unwrap();
    let trigger: String = backup
        .query_row(
            "SELECT sql FROM sqlite_schema WHERE name = 'customer_receipt_no_update'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    backup
        .execute_batch("DROP TRIGGER customer_receipt_no_update")
        .unwrap();
    backup
        .execute("UPDATE customer_receipts SET cash_paisa = 6500", [])
        .unwrap();
    backup.execute_batch(&trigger).unwrap();
    let integrity: String = backup
        .query_row("PRAGMA integrity_check", [], |row| row.get(0))
        .unwrap();
    assert_eq!(integrity, "ok");
    assert!(
        !backup
            .prepare("PRAGMA foreign_key_check")
            .unwrap()
            .exists([])
            .unwrap()
    );
    drop(backup);

    assert!(matches!(
        f.db.restore_snapshot(&snapshot.name),
        Err(Error::InvalidSnapshot)
    ));
    assert_eq!(
        f.db.customer_receipt(original.event_id)
            .unwrap()
            .accounting
            .actual_cash
            .paisa(),
        6000
    );
    assert_eq!(
        f.db.customer_account(f.buyer)
            .unwrap()
            .available_advance
            .paisa(),
        6000
    );
}

#[test]
fn ac15_restore_rejects_manual_reallocation_with_the_same_cash_and_margin() {
    let f = Fixture::new();
    let first = f.dispatch(&f.sale(FIRST, ("0", "1"), "40", "30"));
    let second = f.dispatch(&f.sale(FIRST, ("0", "1"), "40", "30"));
    let posted = f.receipt(&receipt_draft(
        f.buyer,
        SECOND,
        "20",
        json!({
            "mode":"manual", "lines":[line(&first,"20","0")]
        }),
    ));
    let snapshot = f.db.create_snapshot().unwrap();
    let backup = Connection::open(f.dir.path().join("backups").join(&snapshot.name)).unwrap();
    let trigger: String = backup
        .query_row(
            "SELECT sql FROM sqlite_schema WHERE name = 'customer_allocation_no_update'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    backup
        .execute_batch("DROP TRIGGER customer_allocation_no_update")
        .unwrap();
    backup
        .execute(
            "UPDATE customer_allocations SET dispatch_revision = ?1",
            [second.revision.parse::<i64>().unwrap()],
        )
        .unwrap();
    backup.execute_batch(&trigger).unwrap();
    drop(backup);

    assert!(matches!(
        f.db.restore_snapshot(&snapshot.name),
        Err(Error::InvalidSnapshot)
    ));
    let record = f.db.customer_receipt(posted.event_id).unwrap();
    assert_eq!(
        record.accounting.allocations[0].obligation_id,
        first.event_id
    );
    assert_eq!(record.accounting.realised_margin.known.paisa(), 500);
}

#[test]
fn ac03_concurrent_receipt_replay_creates_one_cash_entry_and_one_audit_snapshot() {
    let f = Fixture::new();
    let input = request(&f.db, &f.fifo(FIRST, "60"));
    let post = || f.db.write_customer_receipt(&decode(&input)).unwrap();
    let (first, repeat) = std::thread::scope(|threads| {
        let first = threads.spawn(post);
        let repeat = threads.spawn(post);
        (first.join().unwrap(), repeat.join().unwrap())
    });
    assert_eq!(first, repeat);
    assert_eq!(first.reference, "P-83/0001");
    assert_eq!(
        f.db.customer_account(f.buyer).unwrap().actual_cash.paisa(),
        6000
    );
    let sql = Connection::open(f.dir.path().join("erp.sqlite3")).unwrap();
    assert_eq!(
        sql.query_row("SELECT count(*) FROM customer_receipt_audit", [], |row| row
            .get::<_, i64>(0))
            .unwrap(),
        1
    );
}
