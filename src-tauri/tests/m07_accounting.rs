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
    let before_opening_correction = f.db.status().unwrap().data_revision;
    assert!(matches!(
        f.db.write_opening_inventory(&decode(&correction)),
        Err(Error::InvalidInput(message)) if message.contains("CORR-01") && message.contains("opening and payment references")
    ));
    assert_eq!(
        f.db.status().unwrap().data_revision,
        before_opening_correction
    );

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

#[test]
fn ac13_linked_return_quote_uses_original_lines_and_physical_intake() {
    let f = Fixture::new();
    let mut sale = f.sale(FIRST, ("5", "0"), "950", "750");
    sale["lines"].as_array_mut().unwrap().push(json!({
        "articleId":f.article,"colourId":f.colour,"cartons":"1","loosePairs":"0",
        "sellingPriceOverride":"1000.01","estimatedCostOverride":"600.01"
    }));
    let sale = f.dispatch(&sale);
    let colour = f.db.read_master(f.colour).unwrap();
    f.db.write_master(&decode(&json!({
        "requestId":Uuid::new_v4(),"change":{"operation":"archive","id":colour.id,
        "expectedRevision":colour.revision}
    })))
    .unwrap();
    let revision = f.db.status().unwrap().data_revision;
    let draft = json!({
        "dispatchId":sale.event_id,"customerId":f.buyer,"businessDate":SECOND,
        "lines":[
            {"position":1,"packedCartons":"0","unpackedPairs":"20","damagedPairs":"0"},
            {"position":2,"packedCartons":"0","unpackedPairs":"1","damagedPairs":"1",
             "priceOverride":{"creditPerPair":"1.01","reason":"  Negotiated credit  "}}
        ]
    });
    let quote = f.db.quote_linked_return(&decode(&draft)).unwrap();
    assert_eq!(quote.dispatch.posting.reference, sale.reference);
    assert_eq!(quote.data_revision, revision);
    assert_eq!(quote.lines[0].original.totals.pairs.pairs(), 100);
    assert_eq!(quote.lines[0].original.packing.pairs_per_carton, 20);
    assert_eq!(quote.lines[0].packed_cartons.pairs(), 0);
    assert_eq!(quote.lines[0].unpacked_pairs.pairs(), 20);
    assert_eq!(quote.lines[0].requested_credit.paisa(), 1_900_000);
    assert_eq!(quote.lines[0].sellable_cost_to_reverse.paisa(), 1_500_000);
    assert_eq!(
        quote.lines[1].original.selling_price_per_pair.paisa(),
        100_001
    );
    assert_eq!(
        quote.lines[1].override_reason.as_deref(),
        Some("Negotiated credit")
    );
    assert_eq!(quote.requested_credit.paisa(), 1_900_202);
    assert_eq!(quote.sellable_cost_to_reverse.paisa(), 1_560_001);
    assert_eq!(quote.damaged_cost_to_retain.paisa(), 60_001);

    for (field, value) in [
        ("/lines/0/unpackedPairs", json!("101")),
        ("/lines/0/damagedPairs", json!("-1")),
        ("/lines/0/position", json!(2)),
        ("/lines/1/priceOverride/reason", json!(" ")),
        ("/customerId", json!(Uuid::new_v4())),
        ("/businessDate", json!(OPEN)),
    ] {
        let mut invalid = draft.clone();
        *invalid.pointer_mut(field).unwrap() = value;
        assert!(
            matches!(
                f.db.quote_linked_return(&decode(&invalid)),
                Err(Error::InvalidInput(_))
            ),
            "{field}"
        );
    }
    let mut packed = draft;
    packed["lines"][0]["packedCartons"] = json!("1");
    packed["lines"][0]["unpackedPairs"] = json!("0");
    let quote = f.db.quote_linked_return(&decode(&packed)).unwrap();
    assert_eq!(quote.lines[0].packed_cartons.pairs(), 1);
    assert_eq!(quote.lines[0].total_pairs.pairs(), 20);
    assert_eq!(quote.lines[0].sellable_cost_to_reverse.paisa(), 1_500_000);
    assert_eq!(f.db.status().unwrap().data_revision, revision);
    assert_eq!(
        f.db.customer_account(f.buyer).unwrap().outstanding.paisa(),
        11_500_020
    );
}

#[test]
fn ac03_ac13_receipt_metadata_correction_preserves_manual_allocations_and_cash() {
    let f = Fixture::new();
    let sale = f.dispatch(&f.sale(FIRST, ("5", "0"), "950", "750"));
    let original = f.receipt(&receipt_draft(
        f.buyer,
        SECOND,
        "47500",
        json!({
            "mode":"manual", "lines":[line(&sale,"47500","0")]
        }),
    ));
    f.receipt(&f.fifo(THIRD, "100"));
    let original_record = f.db.customer_receipt(original.event_id).unwrap();
    let account = || serde_json::to_value(f.db.customer_account(f.buyer).unwrap()).unwrap();
    let prior = account();
    let draft = json!({"eventId":original.event_id,"reason":"  Correct the payment method  ",
        "metadata":{"method":"  Synthetic cash  ","notes":"Synthetic supporting note"}});
    let preview =
        f.db.preview_receipt_metadata_correction(&decode(&draft))
            .unwrap();
    assert_eq!(preview.receipt, original);
    assert_eq!(preview.actual_cash.paisa(), 4_750_000);
    assert_eq!(preview.dates.ad, SECOND);
    assert_eq!(preview.before.method.as_deref(), Some("Synthetic transfer"));
    assert_eq!(preview.after.method.as_deref(), Some("Synthetic cash"));
    assert_eq!(f.db.status().unwrap().data_revision, preview.data_revision);
    let input = json!({"requestId":Uuid::new_v4(),"expectedDataRevision":preview.data_revision,
        "expectedReceiptRevision":preview.receipt.revision,"confirmed":true,"draft":draft});
    let mut unconfirmed = input.clone();
    unconfirmed["confirmed"] = json!(false);
    assert!(matches!(
        f.db.write_receipt_metadata_correction(&decode(&unconfirmed)),
        Err(Error::InvalidInput(_))
    ));

    let sql = Connection::open(f.dir.path().join("erp.sqlite3")).unwrap();
    sql.execute_batch(
        "CREATE TRIGGER test_fail_receipt_edit BEFORE UPDATE ON data_state
                       BEGIN SELECT RAISE(ABORT, 'synthetic late failure'); END;",
    )
    .unwrap();
    assert!(
        f.db.write_receipt_metadata_correction(&decode(&input))
            .is_err()
    );
    assert_eq!(f.db.status().unwrap().data_revision, preview.data_revision);
    assert!(
        f.db.receipt_metadata_history(original.event_id)
            .unwrap()
            .is_empty()
    );
    assert_eq!(account(), prior);
    sql.execute_batch("DROP TRIGGER test_fail_receipt_edit")
        .unwrap();

    let corrected =
        f.db.write_receipt_metadata_correction(&decode(&input))
            .unwrap();
    assert_eq!(corrected.event_id, original.event_id);
    assert_eq!(corrected.reference, original.reference);
    assert_eq!(
        f.db.write_receipt_metadata_correction(&decode(&input))
            .unwrap(),
        corrected
    );
    let mut conflict = input.clone();
    conflict["draft"]["metadata"]["notes"] = json!(null);
    assert!(matches!(
        f.db.write_receipt_metadata_correction(&decode(&conflict)),
        Err(Error::RequestConflict)
    ));
    conflict["requestId"] = json!(Uuid::new_v4());
    assert!(matches!(
        f.db.write_receipt_metadata_correction(&decode(&conflict)),
        Err(Error::StaleRevision)
    ));
    conflict["expectedDataRevision"] = json!(corrected.revision);
    assert!(matches!(
        f.db.write_receipt_metadata_correction(&decode(&conflict)),
        Err(Error::StaleRevision)
    ));
    conflict["expectedReceiptRevision"] = json!(corrected.revision);
    f.db.write_receipt_metadata_correction(&decode(&conflict))
        .unwrap();

    let record = f.db.customer_receipt(original.event_id).unwrap();
    assert_eq!(record.posting, original);
    assert_eq!(record.posted_at_utc, original_record.posted_at_utc);
    assert_eq!(record.method.as_deref(), Some("Synthetic cash"));
    assert!(record.notes.is_none());
    assert_eq!(
        record.accounting.allocations[0].obligation_id,
        sale.event_id
    );
    assert_eq!(record.accounting.allocations[0].cash.paisa(), 4_750_000);
    assert_eq!(account(), prior);
    let history = f.db.receipt_metadata_history(original.event_id).unwrap();
    assert_eq!(history.len(), 2);
    assert_eq!(history[0].reason, "Correct the payment method");
    assert_eq!(history[0].after, history[1].before);
    assert!(history[1].after.notes.is_none());
    let history = f.db.customer_receipt_history(Default::default()).unwrap();
    assert_eq!(history[1].method.as_deref(), Some("Synthetic cash"));
    assert_eq!(history[1].dates.ad, SECOND);
    let count = |query| {
        sql.query_row(query, [], |row| row.get::<_, i64>(0))
            .unwrap()
    };
    assert_eq!(count("SELECT count(*) FROM customer_receipt_audit"), 2);
    assert_eq!(
        count("SELECT count(*) FROM posted_events WHERE prefix = 'P'"),
        2
    );
    assert_eq!(count("SELECT count(*) FROM customer_allocations"), 2);
}

#[test]
fn ac15_receipt_metadata_snapshot_restores_valid_corrections_and_rejects_tampering() {
    let f = Fixture::new();
    let original = f.receipt(&f.fifo(FIRST, "60"));
    let before = f.db.create_snapshot().unwrap();
    let draft = json!({"eventId":original.event_id,"reason":"Synthetic correction",
        "metadata":{"method":"Synthetic cash","notes":null}});
    let input = json!({"requestId":Uuid::new_v4(),"expectedDataRevision":original.revision,
        "expectedReceiptRevision":original.revision,"confirmed":true,"draft":draft});
    f.db.write_receipt_metadata_correction(&decode(&input))
        .unwrap();
    let valid = f.db.create_snapshot().unwrap();
    let invalid = f.db.create_snapshot().unwrap();
    let backup = Connection::open(f.dir.path().join("backups").join(&invalid.name)).unwrap();
    let trigger: String = backup
        .query_row(
            "SELECT sql FROM sqlite_schema WHERE name = 'receipt_metadata_correction_no_update'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    backup.execute_batch("DROP TRIGGER receipt_metadata_correction_no_update;
                         UPDATE customer_receipt_metadata_corrections SET method = 'Modified method';").unwrap();
    backup.execute_batch(&trigger).unwrap();
    drop(backup);

    assert!(matches!(
        f.db.restore_snapshot(&invalid.name),
        Err(Error::InvalidSnapshot)
    ));
    f.db.restore_snapshot(&before.name).unwrap();
    assert!(
        f.db.receipt_metadata_history(original.event_id)
            .unwrap()
            .is_empty()
    );
    f.db.restore_snapshot(&valid.name).unwrap();
    assert_eq!(
        f.db.receipt_metadata_history(original.event_id)
            .unwrap()
            .len(),
        1
    );
    let Fixture { db, dir, .. } = f;
    drop(db);
    let db = Database::open(dir.path()).unwrap();
    let record = db.customer_receipt(original.event_id).unwrap();
    assert_eq!(record.method.as_deref(), Some("Synthetic cash"));
    assert_eq!(record.accounting.actual_cash.paisa(), 6000);
}

fn linked_return(f: &Fixture, sale: &Posting, date: &str, unpacked: &str, damaged: &str) -> Value {
    json!({"customerId":f.buyer,"businessDate":date,
        "source":{"kind":"linked","dispatchId":sale.event_id,"lines":[
            {"position":1,"packedCartons":"0","unpackedPairs":unpacked,"damagedPairs":damaged}
        ]}
    })
}

fn confirmed(db: &Database, draft: &Value) -> Value {
    let mut input = request(db, draft);
    input["confirmed"] = json!(true);
    input
}

#[test]
fn ac13_unpaid_return_restores_stock_and_future_receipt_uses_revised_face_and_cost() {
    let f = Fixture::new();
    let sale = f.dispatch(&f.sale(FIRST, ("5", "0"), "950", "750"));
    let draft = linked_return(&f, &sale, SECOND, "20", "0");
    let preview = f.db.preview_customer_return(&decode(&draft)).unwrap();
    assert_eq!(preview.credit.paisa(), 1_900_000);
    assert_eq!(preview.known_sellable_cost_to_reverse.paisa(), 1_500_000);
    assert_eq!(preview.accounting.outstanding_after.paisa(), 7_600_000);
    assert_eq!(preview.accounting.advance_created.paisa(), 0);
    let input = confirmed(&f.db, &draft);
    let posted = f.db.write_customer_return(&decode(&input)).unwrap();
    assert_eq!(posted.reference, "RET-83/0001");
    assert_eq!(f.db.write_customer_return(&decode(&input)).unwrap(), posted);
    let account = f.db.customer_account(f.buyer).unwrap();
    assert_eq!(account.dispatch_revenue.paisa(), 9_500_000);
    assert_eq!(account.net_sales.paisa(), 7_600_000);
    assert_eq!(account.net_estimated_gross_margin.paisa(), 1_600_000);
    assert_eq!(account.actual_cash.paisa(), 0);
    let stock = f.db.finished_stock_balances(&[f.colour]).unwrap();
    let variant = stock.iter().find(|row| row.colour_id == f.colour).unwrap();
    assert_eq!(variant.sellable_pairs.pairs(), 760);
    assert_eq!(variant.unpacked_pairs.pairs(), 60);
    assert!(
        f.db.preview_customer_return(&decode(&linked_return(&f, &sale, THIRD, "81", "0")))
            .is_err()
    );
    f.receipt(&f.fifo(THIRD, "76000"));
    let account = f.db.customer_account(f.buyer).unwrap();
    assert_eq!(account.outstanding.paisa(), 0);
    assert_eq!(account.realised_margin.known.paisa(), 1_600_000);
    let snapshot = f.db.create_snapshot().unwrap();
    f.db.restore_snapshot(&snapshot.name).unwrap();
}

#[test]
fn ac13_paid_return_cash_refund_and_excess_claim_reconcile() {
    let f = Fixture::new();
    let sale = f.dispatch(&f.sale(FIRST, ("5", "0"), "950", "750"));
    let receipt = f.receipt(&f.fifo(SECOND, "95000"));
    let cancellation = json!({"dispatchId":sale.event_id,"operation":"void","reason":"Synthetic dispatched quantity error"});
    let mut cancellation_write = confirmed(&f.db, &cancellation);
    cancellation_write["expectedDispatchRevision"] = json!(sale.revision);
    cancellation_write
        .as_object_mut()
        .unwrap()
        .remove("allowBackdate");
    let paid_revision = f.db.status().unwrap().data_revision;
    for rejected in [
        f.db.preview_dispatch_cancellation(&decode(&cancellation))
            .map(|_| ()),
        f.db.write_dispatch_cancellation(&decode(&cancellation_write))
            .map(|_| ()),
    ] {
        assert!(
            matches!(rejected, Err(Error::InvalidInput(message)) if message.contains("linked allocations") && message.contains("CORR-01"))
        );
    }
    assert_eq!(f.db.status().unwrap().data_revision, paid_revision);
    assert!(f.db.dispatch_record(sale.event_id).unwrap().effective);
    let before = f.db.create_snapshot().unwrap();
    let draft = linked_return(&f, &sale, THIRD, "20", "0");
    let returns =
        f.db.write_customer_return(&decode(&confirmed(&f.db, &draft)))
            .unwrap();
    let eligible = f.db.refundable_returns(f.buyer).unwrap();
    assert_eq!(eligible[0].return_id, returns.event_id);
    assert_eq!(eligible[0].available.paisa(), 1_900_000);
    let account = f.db.customer_account(f.buyer).unwrap();
    assert_eq!(
        (account.actual_cash.paisa(), account.actual_refunds.paisa()),
        (9_500_000, 0)
    );
    assert_eq!(account.realised_margin.known.paisa(), 1_600_000);
    assert_eq!(account.available_advance.paisa(), 1_900_000);
    let mut refund = json!({"customerId":f.buyer,"returnId":returns.event_id,"businessDate":FOURTH,
        "amount":"19000.01","method":"Synthetic transfer"});
    assert!(f.db.preview_customer_refund(&decode(&refund)).is_err());
    refund["amount"] = json!("19000");
    let input = confirmed(&f.db, &refund);
    let review = f.db.preview_customer_refund(&decode(&refund)).unwrap();
    assert_eq!(review.available_refundable.paisa(), 1_900_000);
    let external = Connection::open(f.dir.path().join("erp.sqlite3")).unwrap();
    external
        .execute_batch(
            "CREATE TRIGGER test_fail_refund BEFORE UPDATE ON data_state
        BEGIN SELECT RAISE(ABORT, 'synthetic late refund failure'); END;",
        )
        .unwrap();
    let revision = f.db.status().unwrap().data_revision;
    assert!(f.db.write_customer_refund(&decode(&input)).is_err());
    assert_eq!(f.db.status().unwrap().data_revision, revision);
    assert_eq!(
        f.db.refundable_returns(f.buyer).unwrap()[0]
            .available
            .paisa(),
        1_900_000
    );
    assert!(
        f.db.customer_refund_history(None, Some(f.buyer))
            .unwrap()
            .is_empty()
    );
    external
        .execute_batch("DROP TRIGGER test_fail_refund")
        .unwrap();
    let refund = f.db.write_customer_refund(&decode(&input)).unwrap();
    assert_eq!(refund.reference, "REF-83/0001");
    assert!(f.db.refundable_returns(f.buyer).unwrap().is_empty());
    let history =
        f.db.customer_refund_history(Some(refund.event_id), Some(f.buyer))
            .unwrap();
    assert_eq!(history[0].return_id, returns.event_id);
    assert_eq!(history[0].cash_out.paisa(), 1_900_000);
    assert_eq!(f.db.write_customer_refund(&decode(&input)).unwrap(), refund);
    let receipt_edit = json!({"receiptId":receipt.event_id,"reason":"Synthetic receipt correction","correctedCash":"94000"});
    let mut receipt_edit_write = confirmed(&f.db, &receipt_edit);
    receipt_edit_write
        .as_object_mut()
        .unwrap()
        .remove("allowBackdate");
    let return_void = json!({"returnId":returns.event_id,"reason":"Synthetic return correction"});
    let mut return_void_write = confirmed(&f.db, &return_void);
    return_void_write["expectedReturnRevision"] = json!(returns.revision);
    return_void_write
        .as_object_mut()
        .unwrap()
        .remove("allowBackdate");
    let refunded_revision = f.db.status().unwrap().data_revision;
    let report = serde_json::to_value(
        f.db.reporting_summary(decode(&json!({
            "mode":"range","fromDate":THIRD,"throughDate":FOURTH
        })))
        .unwrap(),
    )
    .unwrap();
    assert_eq!(report["data"]["customerActivity"]["actualCash"], "0.00");
    assert_eq!(
        report["data"]["customerActivity"]["cashRefunds"],
        "19000.00"
    );
    assert_eq!(
        report["data"]["customerActivity"]["returnCredits"],
        "19000.00"
    );
    assert_eq!(
        report["data"]["customerActivity"]["returnedSellableEstimatedCost"],
        "15000.00"
    );
    assert_eq!(
        report["data"]["financial"]["realisedEstimatedGrossMargin"]["known"],
        "-4000.00"
    );
    for rejected in [
        f.db.preview_receipt_cash_correction(&decode(&receipt_edit))
            .map(|_| ()),
        f.db.write_receipt_cash_correction(&decode(&receipt_edit_write))
            .map(|_| ()),
        f.db.preview_customer_return_void(&decode(&return_void))
            .map(|_| ()),
        f.db.write_customer_return_void(&decode(&return_void_write))
            .map(|_| ()),
    ] {
        assert!(
            matches!(rejected, Err(Error::InvalidInput(message)) if message.contains("CORR-01") && message.contains("refund"))
        );
    }
    assert_eq!(f.db.status().unwrap().data_revision, refunded_revision);
    assert!(
        !f.db
            .customer_return_record(returns.event_id)
            .unwrap()
            .header
            .voided
    );
    let after = f.db.create_snapshot().unwrap();
    let account = f.db.customer_account(f.buyer).unwrap();
    assert_eq!(account.actual_cash.paisa(), 9_500_000);
    assert_eq!(account.actual_refunds.paisa(), 1_900_000);
    assert_eq!(account.net_actual_cash.paisa(), 7_600_000);
    assert_eq!(account.available_advance.paisa(), 0);
    assert_eq!(account.realised_margin.known.paisa(), 1_600_000);
    let ledger =
        f.db.customer_ledger(decode(&json!({"customerId": f.buyer})))
            .unwrap();
    assert_eq!(ledger.period.dispatch_revenue.paisa(), 9_500_000);
    assert_eq!(
        ledger.period.dispatch_estimated_gross_margin.paisa(),
        2_000_000
    );
    assert_eq!(ledger.period.return_credits.paisa(), 1_900_000);
    assert_eq!(ledger.period.net_sales.paisa(), 7_600_000);
    assert_eq!(
        ledger.period.returned_sellable_estimated_cost.paisa(),
        1_500_000
    );
    assert_eq!(ledger.period.estimated_gross_margin.paisa(), 1_600_000);
    assert_eq!(ledger.period.known_realised_margin.paisa(), 1_600_000);
    assert_eq!(ledger.period.actual_cash.paisa(), 9_500_000);
    assert_eq!(ledger.period.cash_refunds.paisa(), 1_900_000);
    assert_eq!(ledger.period.net_actual_cash.paisa(), 7_600_000);
    assert_eq!(ledger.closing_balance.advance.paisa(), 0);
    assert_eq!(ledger.closing_balance.outstanding.paisa(), 0);
    let row = ledger
        .rows
        .iter()
        .find(|row| row.event_id == returns.event_id)
        .unwrap();
    assert_eq!(row.original.as_ref().unwrap().event_id, sale.event_id);
    assert_eq!(row.advance_created.paisa(), 1_900_000);
    assert_eq!(row.cash_received.paisa(), 0);
    assert_eq!(row.realised_margin_change.paisa(), -400_000);
    let row = ledger
        .rows
        .iter()
        .find(|row| row.event_id == refund.event_id)
        .unwrap();
    assert_eq!(row.original.as_ref().unwrap().event_id, returns.event_id);
    assert_eq!(row.cash_refunded.paisa(), 1_900_000);
    assert_eq!(
        f.db.customer_receipt(receipt.event_id)
            .unwrap()
            .accounting
            .actual_cash
            .paisa(),
        9_500_000
    );
    assert!(
        f.db.write_customer_refund(&decode(&confirmed(&f.db, &input["draft"])))
            .is_err()
    );
    f.db.restore_snapshot(&before.name).unwrap();
    assert_eq!(
        f.db.customer_account(f.buyer)
            .unwrap()
            .actual_refunds
            .paisa(),
        0
    );
    f.db.restore_snapshot(&after.name).unwrap();
    assert_eq!(
        f.db.customer_account(f.buyer)
            .unwrap()
            .actual_refunds
            .paisa(),
        1_900_000
    );
    reject_changed_snapshot(
        &f,
        &after.name,
        "customer_refund_sources_no_update",
        "UPDATE customer_refund_sources SET cash_paisa = cash_paisa - 1",
    );
    assert_eq!(
        f.db.customer_account(f.buyer)
            .unwrap()
            .actual_refunds
            .paisa(),
        1_900_000
    );
}

#[test]
fn ac13_linked_paid_damaged_and_legacy_returns_follow_approved_routing() {
    let f = Fixture::new();
    let older = f.dispatch(&f.sale(FIRST, ("0", "1"), "8000", "6000"));
    let sale = f.dispatch(&f.sale(SECOND, ("0", "10"), "1000", "700"));
    f.receipt(&receipt_draft(
        f.buyer,
        THIRD,
        "6000",
        json!({
            "mode":"manual", "lines":[line(&sale,"6000","0")]
        }),
    ));
    let draft = linked_return(&f, &sale, FOURTH, "0", "10");
    let review = f.db.preview_customer_return(&decode(&draft)).unwrap();
    assert_eq!(review.known_damaged_cost_to_retain.paisa(), 700_000);
    assert_eq!(review.known_sellable_cost_to_reverse.paisa(), 0);
    assert_eq!(review.accounting.debt_reduction.paisa(), 1_000_000);
    assert_eq!(review.accounting.outstanding_after.paisa(), 200_000);
    assert_eq!(review.accounting.advance_created.paisa(), 0);
    assert_eq!(
        review.accounting.cash_reallocations[1].obligation_id,
        older.event_id
    );
    assert_eq!(
        review.accounting.cash_reallocations[1].cash.paisa(),
        600_000
    );
    f.db.write_customer_return(&decode(&confirmed(&f.db, &draft)))
        .unwrap();
    let account = f.db.customer_account(f.buyer).unwrap();
    assert_eq!(account.realised_margin.known.paisa(), -550_000);
    let legacy = json!({"customerId":f.buyer,"businessDate":FIFTH,
        "source":{"kind":"legacy","reason":"Synthetic paper sale lost","lines":[
            {"articleId":f.article,"colourId":f.colour,"packedCartons":"1","unpackedPairs":"0",
               "damagedPairs":"0","credit":"1000"}
        ]}
    });
    let plan = f.db.preview_customer_return(&decode(&legacy)).unwrap();
    assert_eq!(plan.pairs_with_unknown_cost.pairs(), 20);
    assert_eq!(plan.accounting.outstanding_after.paisa(), 100_000);
    let posted =
        f.db.write_customer_return(&decode(&confirmed(&f.db, &legacy)))
            .unwrap();
    let invalid_refund = json!({"returnId":posted.event_id,"customerId":f.buyer,"businessDate":FIFTH,
        "amount":"1","method":"Synthetic cash"});
    assert!(
        f.db.preview_customer_refund(&decode(&invalid_refund))
            .is_err()
    );
    assert!(f.db.create_snapshot().is_ok());
    let account = f.db.customer_account(f.buyer).unwrap();
    assert_eq!(account.retained_damaged_estimated_cost.paisa(), 700_000);
    assert_eq!(account.unknown_return_cost_pairs, "20");
    let intake = f.db.article_returns(f.article).unwrap();
    assert_eq!(intake.len(), 2);
    assert_eq!(intake[0].packed_pairs.pairs(), 20);
    assert_eq!(intake[1].damaged_pairs.pairs(), 10);
}

#[test]
fn ac13_m08e_paid_damaged_return_preserves_cost_and_physical_stock() {
    let f = Fixture::new();
    let sale = f.dispatch(&f.sale(FIRST, ("5", "0"), "950", "750"));
    f.receipt(&f.fifo(SECOND, "95000"));
    let draft = linked_return(&f, &sale, THIRD, "0", "20");
    let review = f.db.preview_customer_return(&decode(&draft)).unwrap();
    assert_eq!(review.credit.paisa(), 1_900_000);
    assert_eq!(review.known_damaged_cost_to_retain.paisa(), 1_500_000);
    assert_eq!(review.known_sellable_cost_to_reverse.paisa(), 0);
    assert_eq!(
        review.accounting.known_realised_margin_change.paisa(),
        -1_900_000
    );
    f.db.write_customer_return(&decode(&confirmed(&f.db, &draft)))
        .unwrap();
    let account = f.db.customer_account(f.buyer).unwrap();
    assert_eq!(account.net_sales.paisa(), 7_600_000);
    assert_eq!(account.dispatch_estimated_cost.paisa(), 7_500_000);
    assert_eq!(account.net_estimated_gross_margin.paisa(), 100_000);
    assert_eq!(account.realised_margin.known.paisa(), 100_000);
    assert_eq!(account.available_advance.paisa(), 1_900_000);
    assert_eq!(account.outstanding.paisa(), 0);
    assert_eq!(account.actual_cash.paisa(), 9_500_000);
    assert_eq!(account.actual_refunds.paisa(), 0);
    let stock = f.db.finished_stock_balances(&[f.colour]).unwrap();
    assert_eq!(stock[0].packed_cartons.pairs(), 35);
    assert_eq!(stock[0].unpacked_pairs.pairs(), 40);
    assert_eq!(stock[0].sellable_pairs.pairs(), 740);
    assert_eq!(stock[0].damaged_pairs.pairs(), 20);
}

#[test]
fn ac13_m08e_split_and_single_mixed_returns_reconcile_exactly() {
    for split in [false, true] {
        let f = Fixture::new();
        let sale = f.dispatch(&f.sale(FIRST, ("5", "0"), "1.01", "0.37"));
        f.receipt(&f.fifo(SECOND, "90"));
        // 9000 × (10100 − 3700) / 10100 rounds to 5703 paisa.
        assert_eq!(
            f.db.customer_account(f.buyer)
                .unwrap()
                .realised_margin
                .known
                .paisa(),
            5703
        );
        let intakes = if split {
            vec![(THIRD, "7", "0", 93), (FOURTH, "0", "13", 80)]
        } else {
            vec![(FOURTH, "7", "13", 80)]
        };
        for (date, unpacked, damaged, remaining) in intakes {
            let draft = linked_return(&f, &sale, date, unpacked, damaged);
            f.db.write_customer_return(&decode(&confirmed(&f.db, &draft)))
                .unwrap();
            assert_eq!(
                100 - f.db.return_dispatch_quantities(sale.event_id).unwrap()[0].pairs(),
                remaining
            );
        }
        let excess = linked_return(&f, &sale, FIFTH, "81", "0");
        assert!(matches!(
            f.db.preview_customer_return(&decode(&excess)),
            Err(Error::InvalidInput(_))
        ));
        let ledger =
            f.db.customer_ledger(decode(&json!({"customerId":f.buyer,"fromDate":THIRD})))
                .unwrap();
        assert_eq!(ledger.lifetime.actual_cash.paisa(), 9000);
        assert_eq!(ledger.lifetime.outstanding.paisa(), 0);
        assert_eq!(ledger.period.return_credits.paisa(), 20 * 101);
        assert_eq!(
            ledger.period.returned_sellable_estimated_cost.paisa(),
            7 * 37
        );
        assert_eq!(
            ledger.lifetime.retained_damaged_estimated_cost.paisa(),
            13 * 37
        );
        assert_eq!(ledger.lifetime.net_sales.paisa(), 8080);
        assert_eq!(ledger.lifetime.realised_margin.known.paisa(), 8080 - 3441);
        assert_eq!(ledger.period.known_realised_margin.paisa(), -1064);
        assert_eq!(ledger.closing_balance.advance.paisa(), 920);
        let stock = f.db.finished_stock_balances(&[f.colour]).unwrap();
        assert_eq!(stock[0].unpacked_pairs.pairs(), 47);
        assert_eq!(stock[0].damaged_pairs.pairs(), 13);
        let snapshot = f.db.create_snapshot().unwrap();
        f.db.restore_snapshot(&snapshot.name).unwrap();
    }
}

#[test]
fn ac13_financial_receipt_replay_requires_specific_manual_replacement_and_confirmation() {
    let f = Fixture::new();
    let first = f.dispatch(&f.sale(FIRST, ("0", "1"), "50", "30"));
    let second = f.dispatch(&f.sale(FIRST, ("0", "1"), "50", "25"));
    let third = f.dispatch(&f.sale(FIRST, ("0", "1"), "50", "20"));
    let initial = f.receipt(&f.fifo(SECOND, "60"));
    let selected = f.receipt(&receipt_draft(
        f.buyer,
        THIRD,
        "40",
        json!({
            "mode":"manual", "lines":[line(&second,"40","0")]
        }),
    ));
    let baseline = f.db.customer_account(f.buyer).unwrap();
    assert_eq!(baseline.actual_cash.paisa(), 10_000);
    assert_eq!(baseline.outstanding.paisa(), 5_000);
    let before = f.db.create_snapshot().unwrap();
    let mut draft = json!({"receiptId":initial.event_id,"reason":"Synthetic historic cash correction","correctedCash":"70"});
    assert!(matches!(
        f.db.preview_receipt_cash_correction(&decode(&draft)),
        Err(Error::InvalidInput(_))
    ));
    draft["manualReplacements"] = json!([{"receiptId":selected.event_id,"allocations":[
        line(&second,"30","0"),line(&third,"10","0")
    ]}]);
    let review =
        f.db.preview_receipt_cash_correction(&decode(&draft))
            .unwrap();
    assert_eq!(review.affected_manual_receipts, vec![selected.event_id]);
    assert_eq!(review.outstanding_after.paisa(), 4000);
    assert_eq!(review.estimated_margin_change.paisa(), 600);
    let mut input = confirmed(&f.db, &draft);
    input.as_object_mut().unwrap().remove("allowBackdate");
    assert!(matches!(
        f.db.write_receipt_cash_correction(&decode(&input)),
        Err(Error::InvalidInput(_))
    ));
    input["confirmManualChanges"] = json!(true);
    let posted = f.db.write_receipt_cash_correction(&decode(&input)).unwrap();
    assert_eq!(posted.reference, "COR-83/0001");
    let history = f.db.correction_history(initial.event_id).unwrap();
    assert_eq!(history[0].source.posting, posted);
    assert_eq!(history[0].effective_cash.unwrap().paisa(), 7000);
    assert_eq!(
        f.db.write_receipt_cash_correction(&decode(&input)).unwrap(),
        posted
    );
    let account = f.db.customer_account(f.buyer).unwrap();
    assert_eq!(account.actual_cash.paisa(), 11_000);
    assert_eq!(account.actual_refunds.paisa(), 0);
    assert_eq!(account.outstanding.paisa(), 4000);
    assert_eq!(account.realised_margin.known.paisa(), 5100);
    let ledger =
        f.db.customer_ledger(decode(&json!({"customerId": f.buyer})))
            .unwrap();
    let audit = ledger
        .rows
        .iter()
        .find(|row| row.event_id == posted.event_id)
        .unwrap();
    assert_eq!(audit.original.as_ref().unwrap().event_id, initial.event_id);
    assert_eq!(
        audit.audit.as_ref().unwrap().reason,
        "Synthetic historic cash correction"
    );
    assert_eq!(audit.cash_received.paisa(), 0);
    assert_eq!(ledger.period.actual_cash.paisa(), 11_000);
    assert_eq!(ledger.period.cash_refunds.paisa(), 0);
    assert_eq!(ledger.closing_balance.outstanding.paisa(), 4000);
    let receipts =
        f.db.customer_receipt_history(decode(&json!({"customerId": f.buyer})))
            .unwrap();
    let corrected = receipts
        .iter()
        .find(|row| row.event_id == initial.event_id)
        .unwrap();
    assert_eq!(corrected.cash.paisa(), 6000);
    assert_eq!(corrected.effective_cash.paisa(), 7000);
    assert_eq!(corrected.financial_status, Some("corrected"));
    assert_eq!(
        account
            .obligations
            .iter()
            .find(|row| row.event_id == first.event_id)
            .unwrap()
            .outstanding
            .paisa(),
        0
    );
    let original = f.db.customer_receipt(initial.event_id).unwrap();
    assert_eq!(original.posting, initial);
    assert_eq!(original.accounting.actual_cash.paisa(), 6000);
    let old_manual = f.db.customer_receipt(selected.event_id).unwrap();
    assert_eq!(old_manual.accounting.allocations[0].cash.paisa(), 4000);
    let snapshot = f.db.create_snapshot().unwrap();
    f.db.restore_snapshot(&before.name).unwrap();
    assert_eq!(
        f.db.customer_account(f.buyer).unwrap().actual_cash.paisa(),
        10_000
    );
    f.db.restore_snapshot(&snapshot.name).unwrap();
    assert_eq!(
        f.db.customer_account(f.buyer).unwrap().actual_cash.paisa(),
        11_000
    );
    reject_changed_snapshot(
        &f,
        &snapshot.name,
        "customer_allocation_replay_no_update",
        "UPDATE customer_allocation_replay SET realised_margin_paisa = realised_margin_paisa + 1 WHERE position = 1",
    );
    let projection = f.db.customer_account(f.buyer).unwrap();
    assert_eq!(projection.realised_margin.known.paisa(), 5100);
    assert_eq!(projection.actual_cash.paisa(), 11_000);
}

#[test]
fn ac13_receipt_replay_recomputes_later_advance_application_and_return_refund_source() {
    let f = Fixture::new();
    f.dispatch(&f.sale(FIRST, ("0", "1"), "50", "30"));
    let receipt = f.receipt(&f.fifo(SECOND, "60"));
    let sale = f.dispatch(&f.sale(THIRD, ("0", "1"), "30", "20"));
    let draft =
        json!({"receiptId":receipt.event_id,"reason":"Synthetic cash count","correctedCash":"70"});
    let review =
        f.db.preview_receipt_cash_correction(&decode(&draft))
            .unwrap();
    assert_eq!(review.outstanding_before.paisa(), 2000);
    assert_eq!(review.outstanding_after.paisa(), 1000);
    assert_eq!(
        review.allocation_changes[0].affected_event_id,
        sale.event_id
    );
    let mut input = confirmed(&f.db, &draft);
    input.as_object_mut().unwrap().remove("allowBackdate");
    f.db.write_receipt_cash_correction(&decode(&input)).unwrap();
    let dispatch = f.db.dispatch_record(sale.event_id).unwrap();
    assert_eq!(dispatch.account.allocated_cash.paisa(), 2000);
    let replayed = &dispatch.account.advance_applications[0];
    assert_eq!(replayed.receipt_id, receipt.event_id);
    assert_eq!(replayed.cash.paisa(), 2000);
    // A 30.00 dispatch with a 20.00 cost earns one third of the applied advance.
    assert_eq!(replayed.realised_margin.paisa(), 667);
    let original = &dispatch.account.advance_applications_at_posting.unwrap()[0];
    assert_eq!(original.receipt_id, receipt.event_id);
    assert_eq!(original.cash.paisa(), 1000);
    assert_eq!(original.realised_margin.paisa(), 333);
    let draft = linked_return(&f, &sale, FOURTH, "1", "0");
    let posted =
        f.db.write_customer_return(&decode(&confirmed(&f.db, &draft)))
            .unwrap();
    let refund = json!({"returnId":posted.event_id,"customerId":f.buyer,"businessDate":FIFTH,
        "amount":"20","method":"Synthetic transfer"});
    let review = f.db.preview_customer_refund(&decode(&refund)).unwrap();
    assert_eq!(review.available_refundable.paisa(), 2000);
    f.db.write_customer_refund(&decode(&confirmed(&f.db, &refund)))
        .unwrap();
    let account = f.db.customer_account(f.buyer).unwrap();
    assert_eq!(account.actual_cash.paisa(), 7000);
    assert_eq!(account.actual_refunds.paisa(), 2000);
    assert_eq!(account.outstanding.paisa(), 0);
    assert_eq!(account.available_advance.paisa(), 0);
    assert!(f.db.create_snapshot().is_ok());
}

#[test]
fn ac03_ac13_split_return_replay_accounts_for_spent_advance_and_rolls_back_once() {
    let f = Fixture::new();
    let sale = f.dispatch(&f.sale(FIRST, ("5", "0"), "1.01", "0.37"));
    f.receipt(&f.fifo(SECOND, "101"));
    let first_return = linked_return(&f, &sale, THIRD, "7", "0");
    let first_input = confirmed(&f.db, &first_return);
    let external = Connection::open(f.dir.path().join("erp.sqlite3")).unwrap();
    external
        .execute_batch(
            "CREATE TRIGGER test_fail_return BEFORE UPDATE ON data_state
        BEGIN SELECT RAISE(ABORT, 'synthetic late failure'); END;",
        )
        .unwrap();
    assert!(f.db.write_customer_return(&decode(&first_input)).is_err());
    assert_eq!(
        f.db.customer_account(f.buyer)
            .unwrap()
            .available_advance
            .paisa(),
        0
    );
    external
        .execute_batch("DROP TRIGGER test_fail_return")
        .unwrap();
    let first = f.db.write_customer_return(&decode(&first_input)).unwrap();
    assert_eq!(first.reference, "RET-83/0001");
    let second_return = linked_return(&f, &sale, THIRD, "13", "0");
    let second =
        f.db.write_customer_return(&decode(&confirmed(&f.db, &second_return)))
            .unwrap();
    let account = f.db.customer_account(f.buyer).unwrap();
    assert_eq!(account.return_credits.paisa(), 2020);
    assert_eq!(account.returned_sellable_estimated_cost.paisa(), 740);
    assert_eq!(account.realised_margin.known.paisa(), 5120);
    f.dispatch(&f.sale(FOURTH, ("0", "9"), "1", "0.50"));
    let mut refund = json!({"returnId":first.event_id,"customerId":f.buyer,"businessDate":FIFTH,
        "amount":"0.01","method":"Synthetic transfer"});
    assert!(f.db.preview_customer_refund(&decode(&refund)).is_err());
    refund["returnId"] = json!(second.event_id);
    refund["amount"] = json!("11.20");
    assert_eq!(
        f.db.preview_customer_refund(&decode(&refund))
            .unwrap()
            .available_refundable
            .paisa(),
        1120
    );
    f.db.write_customer_refund(&decode(&confirmed(&f.db, &refund)))
        .unwrap();
    assert_eq!(
        f.db.customer_account(f.buyer)
            .unwrap()
            .available_advance
            .paisa(),
        0
    );
    assert!(f.db.create_snapshot().is_ok());
}

#[test]
fn ac13_void_latest_return_restores_eligibility_stock_and_original_cash_allocation() {
    let f = Fixture::new();
    let sale = f.dispatch(&f.sale(FIRST, ("5", "0"), "950", "750"));
    f.receipt(&f.fifo(SECOND, "95000"));
    let before = f.db.finished_stock_balances(&[f.colour]).unwrap()[0].sellable_pairs;
    let draft = linked_return(&f, &sale, THIRD, "20", "0");
    let posted =
        f.db.write_customer_return(&decode(&confirmed(&f.db, &draft)))
            .unwrap();
    let history = f.db.customer_return_history(Some(f.buyer)).unwrap();
    assert_eq!(history.len(), 1);
    assert_eq!(
        history[0].dispatch_reference.as_deref(),
        Some(sale.reference.as_str())
    );
    assert_eq!(
        f.db.return_dispatch_quantities(sale.event_id).unwrap()[0].pairs(),
        20
    );
    let snapshot = f.db.create_snapshot().unwrap();
    let void = json!({"returnId":posted.event_id,"reason":"Synthetic quantities entered in error"});
    let preview = f.db.preview_customer_return_void(&decode(&void)).unwrap();
    assert_eq!(preview.advance_before.paisa(), 1_900_000);
    assert_eq!(preview.advance_after.paisa(), 0);
    assert_eq!(preview.realised_margin_change.paisa(), 400_000);
    let input = json!({"requestId":Uuid::new_v4(),"expectedDataRevision":preview.data_revision,
        "expectedReturnRevision":posted.revision,"confirmed":true,"draft":void});
    let voided = f.db.write_customer_return_void(&decode(&input)).unwrap();
    assert_eq!(voided.event_id, posted.event_id);
    assert_eq!(voided.reference, posted.reference);
    let record = f.db.customer_return_record(posted.event_id).unwrap();
    assert!(record.header.voided);
    assert_eq!(record.lines[0].unpacked_pairs.pairs(), 20);
    assert_eq!(record.accounting.advance_created.paisa(), 1_900_000);
    assert_eq!(
        f.db.return_dispatch_quantities(sale.event_id).unwrap()[0].pairs(),
        0
    );
    assert_eq!(
        f.db.write_customer_return_void(&decode(&input)).unwrap(),
        voided
    );
    let account = f.db.customer_account(f.buyer).unwrap();
    assert_eq!(account.actual_cash.paisa(), 9_500_000);
    assert_eq!(account.return_credits.paisa(), 0);
    assert_eq!(account.available_advance.paisa(), 0);
    assert_eq!(account.realised_margin.known.paisa(), 2_000_000);
    let intake = f.db.article_returns(f.article).unwrap();
    assert!(intake[0].voided);
    assert_eq!(intake[0].unpacked_pairs.pairs(), 20);
    let ledger =
        f.db.customer_ledger(decode(&json!({"customerId": f.buyer})))
            .unwrap();
    let row = ledger
        .rows
        .iter()
        .find(|row| row.revision == voided.revision)
        .unwrap();
    assert_eq!(row.original.as_ref().unwrap().event_id, posted.event_id);
    assert_eq!(row.audit.as_ref().unwrap().action, "void");
    assert_eq!(ledger.period.return_credits.paisa(), 0);
    assert_eq!(
        f.db.finished_stock_balances(&[f.colour]).unwrap()[0].sellable_pairs,
        before
    );
    assert!(
        f.db.preview_customer_return(&decode(&linked_return(&f, &sale, FOURTH, "100", "0")))
            .is_ok()
    );
    let after = f.db.create_snapshot().unwrap();
    f.db.restore_snapshot(&snapshot.name).unwrap();
    assert_eq!(
        f.db.customer_account(f.buyer)
            .unwrap()
            .available_advance
            .paisa(),
        1_900_000
    );
    f.db.restore_snapshot(&after.name).unwrap();
    assert_eq!(
        f.db.customer_account(f.buyer)
            .unwrap()
            .available_advance
            .paisa(),
        0
    );
}

#[test]
fn ac12_ac13_zero_value_dispatch_sellable_return_reverses_cost_without_manufacturing_credit() {
    let f = Fixture::new();
    let sale = f.dispatch(&f.sale(FIRST, ("0", "2"), "0", "0.37"));
    assert_eq!(
        f.db.customer_account(f.buyer)
            .unwrap()
            .realised_margin
            .known
            .paisa(),
        -74
    );
    let mut draft = linked_return(&f, &sale, SECOND, "1", "0");
    draft["source"]["lines"][0]["priceOverride"] =
        json!({"creditPerPair":"0.01","reason":"Synthetic excess credit"});
    assert!(f.db.preview_customer_return(&decode(&draft)).is_err());
    draft["source"]["lines"][0]
        .as_object_mut()
        .unwrap()
        .remove("priceOverride");
    let review = f.db.preview_customer_return(&decode(&draft)).unwrap();
    assert_eq!(review.credit.paisa(), 0);
    assert_eq!(review.known_sellable_cost_to_reverse.paisa(), 37);
    assert_eq!(review.accounting.known_realised_margin_change.paisa(), 37);
    f.db.write_customer_return(&decode(&confirmed(&f.db, &draft)))
        .unwrap();
    let account = f.db.customer_account(f.buyer).unwrap();
    assert_eq!(account.realised_margin.known.paisa(), -37);
    assert_eq!(account.actual_cash.paisa(), 0);
    assert_eq!(account.available_advance.paisa(), 0);
    assert!(f.db.create_snapshot().is_ok());
}

#[test]
fn ac15_restore_rejects_a_plausible_change_to_return_intake() {
    let f = Fixture::new();
    let sale = f.dispatch(&f.sale(FIRST, ("5", "0"), "950", "750"));
    let draft = linked_return(&f, &sale, SECOND, "20", "0");
    f.db.write_customer_return(&decode(&confirmed(&f.db, &draft)))
        .unwrap();
    let snapshot = f.db.create_snapshot().unwrap();
    reject_changed_snapshot(
        &f,
        &snapshot.name,
        "customer_return_lines_no_update",
        "UPDATE customer_return_lines SET unpacked_pairs = 19, damaged_pairs = 1",
    );
    let account = f.db.customer_account(f.buyer).unwrap();
    assert_eq!(account.outstanding.paisa(), 7_600_000);
    assert_eq!(account.returned_sellable_estimated_cost.paisa(), 1_500_000);
}

fn reject_changed_snapshot(f: &Fixture, snapshot: &str, immutable_trigger: &str, edit: &str) {
    let backup = Connection::open(f.dir.path().join("backups").join(snapshot)).unwrap();
    let trigger: String = backup
        .query_row(
            "SELECT sql FROM sqlite_schema WHERE type = 'trigger' AND name = ?1",
            [immutable_trigger],
            |row| row.get(0),
        )
        .unwrap();
    assert!(backup.execute(edit, []).is_err());
    backup
        .execute_batch(&format!("DROP TRIGGER {immutable_trigger}"))
        .unwrap();
    assert!(backup.execute(edit, []).unwrap() > 0);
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
        f.db.restore_snapshot(snapshot),
        Err(Error::InvalidSnapshot)
    ));
}

#[test]
fn ac13_void_erroneous_cash_receipt_removes_effect_without_a_cash_refund() {
    let f = Fixture::new();
    f.dispatch(&f.sale(FIRST, ("0", "1"), "100", "75"));
    let receipt = f.receipt(&f.fifo(SECOND, "75"));
    let draft = json!({"receiptId":receipt.event_id,"reason":"Duplicate synthetic receipt",
        "correctedCash":"0","voidReceipt":true});
    let review =
        f.db.preview_receipt_cash_correction(&decode(&draft))
            .unwrap();
    assert_eq!(review.outstanding_before.paisa(), 2500);
    assert_eq!(review.outstanding_after.paisa(), 10_000);
    let input = json!({"requestId":Uuid::new_v4(),"expectedDataRevision":review.data_revision,
        "confirmed":true,"draft":draft});
    f.db.write_receipt_cash_correction(&decode(&input)).unwrap();
    let account = f.db.customer_account(f.buyer).unwrap();
    assert_eq!(account.actual_cash.paisa(), 0);
    assert_eq!(account.actual_refunds.paisa(), 0);
    assert_eq!(account.outstanding.paisa(), 10_000);
    assert_eq!(account.realised_margin.known.paisa(), 0);
    assert_eq!(
        f.db.customer_receipt(receipt.event_id)
            .unwrap()
            .accounting
            .actual_cash
            .paisa(),
        7500
    );
    assert!(f.db.create_snapshot().is_ok());
}

#[test]
fn ac17_reporting_uses_the_exact_latest_clearance_and_one_collection_region() {
    let f = Fixture::new();
    let db = &f.db;
    let east = create(
        db,
        json!({"kind":"location","name":"Collection East","region":"east"}),
    );
    let west = create(
        db,
        json!({"kind":"location","name":"Branch West","region":"west"}),
    );
    let customer = create(
        db,
        json!({"kind":"customer","name":"Synthetic retailer","pan":"000000002",
        "collectionLocationId":east}),
    );
    let branch_east = create(
        db,
        json!({"kind":"branch","customerId":customer,"locationId":east,"name":"Shop A"}),
    );
    let branch_west = create(
        db,
        json!({"kind":"branch","customerId":customer,"locationId":west,"name":"Shop B"}),
    );
    opening(
        db,
        OPEN,
        vec![
            json!({"kind":"customer","customerId":customer,"amount":"50"}),
            json!({"kind":"customer","customerId":f.buyer,"amount":"25","historicalCost":"0"}),
        ],
    );
    let sale = |date, branch| {
        let mut draft = f.sale(date, ("0", "1"), "100", "40");
        draft["customerId"] = json!(customer);
        draft["branchId"] = json!(branch);
        f.dispatch(&draft)
    };
    let receive = |date, amount| {
        f.receipt(&receipt_draft(
            customer,
            date,
            amount,
            json!({"mode":"fifo"}),
        ))
    };
    receive(FIRST, "50"); // First clearance, for an opening with unknown cost.
    sale(SECOND, branch_east);
    let clearance = receive(SECOND, "130"); // Latest clearance, including an advance.
    let later_sale = sale(SECOND, branch_west); // Same day, uses the advance without new cash.
    let ledger = |customer, period| {
        serde_json::to_value(
            db.reporting_customer_ledger(decode(&json!({
                "customerId":customer, "period":period
            })))
            .unwrap(),
        )
        .unwrap()
    };

    let current = ledger(customer, json!({"mode":"toCurrent"}));
    assert_eq!(current["period"]["fromDate"], SECOND);
    assert_eq!(current["data"]["startEventId"], json!(clearance.event_id));
    assert_eq!(
        current["data"]["balances"]["broughtForward"],
        json!({"outstanding":"100.00","advance":"0.00"})
    );
    assert_eq!(
        current["data"]["balances"]["closing"],
        json!({"outstanding":"70.00","advance":"0.00"})
    );
    let rows = current["data"]["ledger"]["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["eventId"], json!(clearance.event_id));
    assert_eq!(rows[1]["eventId"], json!(later_sale.event_id));
    assert_eq!(rows[1]["advanceApplied"], "30.00");
    assert_eq!(current["data"]["ledger"]["period"]["actualCash"], "130.00");
    assert_eq!(
        current["data"]["ledger"]["period"]["knownRealisedMargin"],
        "78.00"
    );

    let never_cleared = ledger(f.buyer, json!({"mode":"toCurrent"}));
    assert!(never_cleared["data"]["startEventId"].is_null());
    assert!(never_cleared["period"]["fromDate"].is_null());
    assert_eq!(
        never_cleared["data"]["ledger"]["lifetime"]["obligations"][0]["estimatedCost"],
        "0.00"
    );
    assert_eq!(
        never_cleared["data"]["balances"]["current"]["outstanding"],
        "25.00"
    );

    let range = json!({"mode":"range","fromDate":FIRST,"throughDate":FIRST});
    let dated = ledger(customer, range.clone());
    assert_eq!(
        dated["data"]["balances"]["broughtForward"]["outstanding"],
        "50.00"
    );
    assert_eq!(
        dated["data"]["balances"]["periodMovement"]["outstanding"],
        "-50.00"
    );
    assert_eq!(dated["data"]["balances"]["closing"]["outstanding"], "0.00");
    assert_eq!(dated["data"]["balances"]["current"]["outstanding"], "70.00");
    assert_eq!(dated["data"]["ledger"]["period"]["unknownCash"], "50.00");
    let summary = serde_json::to_value(db.reporting_summary(decode(&range)).unwrap()).unwrap();
    assert_eq!(
        summary["data"]["customerBalances"]["current"]["outstanding"],
        "95.00"
    );
    assert_eq!(summary["data"]["customers"].as_array().unwrap().len(), 2);
    assert_eq!(
        summary["data"]["regions"][0]["balances"]["current"]["outstanding"],
        "70.00"
    );
    assert_eq!(
        summary["data"]["regions"][1]["balances"]["current"]["outstanding"],
        "0.00"
    );
    assert_eq!(summary["data"]["customerActivity"]["actualCash"], "50.00");
    assert_eq!(
        summary["data"]["financial"]["realisedEstimatedGrossMargin"]["unknownCash"],
        "50.00"
    );
}
