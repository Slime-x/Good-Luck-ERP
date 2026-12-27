use std::sync::{Arc, Barrier};

#[path = "fixtures/m14e_evidence.rs"]
mod m14e_evidence;

use good_luck_footwear_erp::{
    Error,
    db::{Database, opening_inventory::Posting, wages::WageWrite},
};
use rusqlite::Connection;
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use tempfile::{TempDir, tempdir};
use uuid::Uuid;

const FIRST: &str = "2026-07-18";
const SECOND: &str = "2026-07-19";
const THIRD: &str = "2026-07-20";
const FOURTH: &str = "2026-07-21";
const AUGUST: &str = "2026-08-01";

fn decode<T: DeserializeOwned>(value: Value) -> T {
    serde_json::from_value(value).unwrap()
}

fn value(record: impl Serialize) -> Value {
    serde_json::to_value(record).unwrap()
}

fn request(db: &Database, draft: Value) -> Value {
    json!({
        "requestId": Uuid::new_v4(), "expectedDataRevision": db.status().unwrap().data_revision,
        "allowBackdate": true, "confirmed": true, "draft": draft
    })
}

fn wage(date: &str, department: &str, payment_type: &str, amount: &str) -> Value {
    json!({"businessDate":date, "change":{"operation":"payment", "department":department,
        "payment":{"amount":amount,"paymentType":payment_type,"notes":"  Synthetic wages  "}}})
}

fn settle(date: &str, department: &str, selection: Value, payment: Option<Uuid>) -> Value {
    json!({"businessDate":date, "change":{"operation":"settle", "department":department,
        "selection":selection, "paymentId":payment}})
}

fn selected(ids: &[Uuid]) -> Value {
    json!({"mode":"records", "eventIds":ids})
}

fn post(db: &Database, draft: Value) -> Posting {
    db.write_wage(&decode(request(db, draft))).unwrap()
}

fn summary(db: &Database, department: &str, period: Value) -> Value {
    value(
        db.wage_department_summary(decode(json!({"department":department,"period":period})))
            .unwrap(),
    )
}

fn period(from: &str, through: &str) -> Value {
    json!({"fromDate":from, "throughDate":through})
}

fn finances(db: &Database, bounds: Value) -> Value {
    value(db.wage_financial_summary(decode(bounds)).unwrap())
}

fn create(db: &Database, data: Value) -> Uuid {
    db.write_master(&decode(json!({"requestId":Uuid::new_v4(),
        "change":{"operation":"create","data":data}})))
        .unwrap()
        .id
}

struct Fixture {
    dir: TempDir,
    db: Database,
    article: Uuid,
    colour: Uuid,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempdir().unwrap();
        let db = Database::open(dir.path()).unwrap();
        let article = create(
            &db,
            json!({"kind":"article","articleNumber":"Synthetic",
            "sizeRange":"39–43","productionCost":"750","sellingPrice":"950"}),
        );
        let colour = create(
            &db,
            json!({"kind":"colour","articleId":article,"name":"Synthetic white"}),
        );
        let fixture = Self {
            dir,
            db,
            article,
            colour,
        };
        fixture.open(vec![
            json!({"kind":"stock","count":{"kind":"finished","articleId":article,"colourId":colour,
                "packedCartons":"40","unpackedPairs":"0","damagedPairs":"60"}}),
            json!({"kind":"stock","count":{"kind":"material","materialId":"00000000-0000-4000-8000-000000000002",
                "unitId":"00000000-0000-4000-8000-000000000001","quantity":"100"}}),
        ]);
        fixture
    }

    fn open(&self, lines: Vec<Value>) {
        self.db
            .write_opening_inventory(&decode(json!({
                "requestId":Uuid::new_v4(),"businessDate":"2026-07-17","allowBackdate":true,
                "change":{"operation":"open","lines":lines}
            })))
            .unwrap();
    }

    fn lines(&self, pairs: &str) -> Value {
        json!([{"articleId":self.article,"colourId":self.colour,"pairs":pairs}])
    }

    fn production_request(&self, department: &str, date: &str, change: Value) -> Value {
        request(
            &self.db,
            json!({"department":department,"businessDate":date,"change":change}),
        )
        .as_object()
        .map(|obj| {
            let mut obj = obj.clone();
            obj.remove("confirmed");
            Value::Object(obj)
        })
        .unwrap()
    }

    fn produce(&self, department: &str, date: &str, pairs: &str) -> Posting {
        self.db
            .write_production(&decode(self.production_request(
                department,
                date,
                json!({
                    "operation":"post","lines":self.lines(pairs)
                }),
            )))
            .unwrap()
    }

    fn finished(&self) -> Value {
        value(
            self.db
                .inventory_stock(decode(json!({"target":{
            "kind":"finished","colourId":self.colour}})))
                .unwrap(),
        )
    }
}

#[test]
fn ac14_ac16_m14b_carton_shortage_retiming_keeps_production_settlement() {
    let f = Fixture::new();
    let db = &f.db;
    let carton = "00000000-0000-4000-8000-000000000002";
    let other_carton = "00000000-0000-4000-8000-000000000003";
    let unit = "00000000-0000-4000-8000-000000000001";
    let material = |id| {
        db.inventory_stock(decode(
            json!({"target":{"kind":"material","materialId":id}}),
        ))
        .unwrap()
    };
    let initial = material(carton);
    let other = value(material(other_carton))["quantity"].clone();
    db.write_opening_inventory(&decode(json!({
        "requestId":Uuid::new_v4(),"businessDate":FIRST,"allowBackdate":true,
        "change":{"operation":"count","reason":"Synthetic carton count","expectedStockRevision":initial.stock_revision,
            "count":{"kind":"material","materialId":carton,"unitId":unit,"quantity":"10"}}
    }))).unwrap();
    f.produce("shoe", FIRST, "210");
    let location = create(
        db,
        json!({"kind":"location","name":"Synthetic dispatch location"}),
    );
    let buyer = create(
        db,
        json!({"kind":"customer","name":"Synthetic buyer","pan":"000000001","collectionLocationId":location}),
    );
    let sale = db.write_dispatch(&decode(json!({
        "requestId":Uuid::new_v4(),"expectedDataRevision":db.status().unwrap().data_revision,"allowBackdate":true,
        "draft":{"businessDate":SECOND,"customerId":buyer,"lines":[
            {"articleId":f.article,"colourId":f.colour,"cartons":"0","loosePairs":"10"}]}
    }))).unwrap();
    let early_production = f.produce("shoe", THIRD, "10");
    let supplier = create(
        db,
        json!({"kind":"supplier","name":"Synthetic carton supplier","supplierType":"business"}),
    );
    let purchase = db.write_supplier_material(&decode(json!({
        "requestId":Uuid::new_v4(),"expectedDataRevision":db.status().unwrap().data_revision,"allowBackdate":true,
        "draft":{"businessDate":THIRD,"change":{"operation":"post","transaction":{
            "kind":"purchase","supplierId":supplier,"pricing":{"mode":"totalOnly","total":"20"},
            "lines":[{"materialId":carton,"unitId":unit,"quantity":"1"}]
        }}}
    }))).unwrap();
    let late_production = f.produce("shoe", FOURTH, "10");
    let payment = post(db, wage(FOURTH, "shoe", "partial", "125"));
    let settlement = post(
        db,
        settle(
            FOURTH,
            "shoe",
            selected(&[early_production.event_id, late_production.event_id]),
            Some(payment.event_id),
        ),
    );
    let settled = value(db.wage_settlement_record(settlement.event_id).unwrap());
    let before = db.create_snapshot().unwrap();
    let draft = json!({
        "dispatchId":sale.event_id,"operation":"void","reason":"Synthetic duplicate dispatch note",
        "recalculateDispatchStock":true,
    });
    let preview = db
        .preview_dispatch_cancellation(&decode(draft.clone()))
        .unwrap();
    assert_eq!(preview.stock.stock.shortages.len(), 1);
    let shortage = &preview.stock.stock.shortages[0];
    assert_eq!(shortage.reference, early_production.reference);
    assert_eq!(shortage.resulting_quantity.millionths(), -1_000_000);
    let review = preview.accounting.unwrap();
    let mut write = json!({
        "requestId":Uuid::new_v4(),"expectedDataRevision":preview.stock.data_revision,
        "expectedDispatchRevision":sale.revision,"confirmed":true,"allowCartonShortage":true,"draft":draft,
        "accountingReview":{"origin":review.origin,"review":review.review,"manualReceipts":[],"cartonShortages":[]}
    });
    assert!(matches!(
        db.write_dispatch_cancellation(&decode(write.clone())),
        Err(Error::CartonShortage)
    ));
    assert_eq!(db.status().unwrap().data_revision, before.data_revision);
    write["accountingReview"]["cartonShortages"] = value(&preview.stock.stock.shortages);
    let correction = db.write_dispatch_cancellation(&decode(write)).unwrap();
    let check = || {
        assert_eq!(
            value(db.wage_settlement_record(settlement.event_id).unwrap()),
            settled
        );
        assert_eq!(summary(db, "shoe", json!({}))["actualPayments"], "125.00");
        assert_eq!(summary(db, "shoe", json!({}))["settledPairs"], "20");
        let cartons = value(material(carton));
        assert_eq!(cartons["quantity"]["quantity"], "0.000000");
        let entries = cartons["history"].as_array().unwrap();
        let earlier = entries
            .iter()
            .find(|row| row["source"]["posting"]["eventId"] == json!(early_production.event_id))
            .unwrap();
        assert_eq!(earlier["effectiveDelta"]["quantity"], "-1.000000");
        assert_eq!(earlier["reconciliationRevision"], correction.revision);
        assert!(
            entries
                .iter()
                .any(|row| row["source"]["posting"]["eventId"] == json!(purchase.event_id))
        );
        assert_eq!(value(material(other_carton))["quantity"], other);
    };
    check();
    let after = db.create_snapshot().unwrap();
    m14e_evidence::preserve(f.dir.path(), "settlement", &before.name, &after.name);
    db.restore_snapshot(&before.name).unwrap();
    assert_eq!(
        value(db.wage_settlement_record(settlement.event_id).unwrap()),
        settled
    );
    db.restore_snapshot(&after.name).unwrap();
    check();
}

#[test]
fn ac14_explicit_cover_preserves_cash_and_isolates_production_departments() {
    let f = Fixture::new();
    let db = &f.db;
    let first = f.produce("shoe", FIRST, "200");
    let second = f.produce("shoe", SECOND, "300");
    let opening_and_production = f.finished();
    let upper = f.produce("upper", FIRST, "400");
    assert_eq!(f.finished(), opening_and_production);

    let partial = post(db, wage(THIRD, "shoe", "partial", "20000.01"));
    let advance = post(db, wage(THIRD, "upper", "advance", "1100.02"));
    let before = summary(db, "shoe", json!({}));
    assert_eq!(before["totalPairs"], "500");
    assert_eq!(before["unsettledPairs"], "500");
    assert_eq!(before["settledPairs"], "0");
    assert_eq!(before["unsettledDays"], 2);
    assert_eq!(before["actualPayments"], "20000.01");
    assert_eq!(summary(db, "upper", json!({}))["unsettledPairs"], "400");

    for ids in [
        vec![first.event_id, upper.event_id],
        vec![first.event_id, first.event_id],
    ] {
        let draft = settle(THIRD, "shoe", selected(&ids), Some(partial.event_id));
        assert!(matches!(
            db.preview_wage(&decode(draft)),
            Err(Error::InvalidInput(_))
        ));
    }
    let coverage = settle(
        THIRD,
        "shoe",
        selected(&[first.event_id, second.event_id]),
        Some(partial.event_id),
    );
    let preview = value(db.preview_wage(&decode(coverage.clone())).unwrap());
    assert_eq!(preview["effect"]["totalPairs"], "500");
    let mut unconfirmed = request(db, coverage.clone());
    unconfirmed["confirmed"] = json!(false);
    assert!(matches!(
        db.write_wage(&decode(unconfirmed)),
        Err(Error::InvalidInput(_))
    ));
    let input: WageWrite = decode(request(db, coverage.clone()));
    let settled = db.write_wage(&input).unwrap();
    assert_eq!(db.write_wage(&input).unwrap(), settled);
    assert!(matches!(
        db.write_wage(&decode(request(db, coverage))),
        Err(Error::InvalidInput(_))
    ));
    assert_eq!(settled.reference, "WSET-83/0001");
    assert_eq!(partial.reference, "WAGE-83/0001");
    assert_eq!(advance.reference, "WAGE-83/0002");

    // This row was posted after the settlement, although its date falls inside that period.
    f.produce("shoe", THIRD, "250");
    let picked = summary(db, "shoe", period(FIRST, THIRD));
    assert_eq!(picked["totalPairs"], "750");
    assert_eq!(picked["settledPairs"], "500");
    assert_eq!(picked["unsettledPairs"], "250");
    assert_eq!(picked["unsettledDays"], 1);
    assert_eq!(picked["actualPayments"], "20000.01");
    assert_eq!(
        summary(db, "shoe", period(FIRST, SECOND))["actualPayments"],
        "0.00"
    );
    assert_eq!(summary(db, "upper", json!({}))["actualPayments"], "1100.02");

    let period_selection = json!({"mode":"period","period":period(FIRST, THIRD)});
    let upper_wrong_payment = settle(
        THIRD,
        "upper",
        period_selection.clone(),
        Some(partial.event_id),
    );
    assert!(db.preview_wage(&decode(upper_wrong_payment)).is_err());
    post(db, settle(THIRD, "upper", period_selection, None));
    assert_eq!(summary(db, "upper", json!({}))["settledPairs"], "400");

    let rec = db.wage_settlement_record(settled.event_id).unwrap();
    assert_eq!(rec.production.len(), 2);
    assert_eq!(rec.linked_payment.unwrap().source.posting, partial);
    let rec = db.wage_payment_record(partial.event_id).unwrap();
    assert_eq!(
        rec.current.payment.notes.as_deref(),
        Some("Synthetic wages")
    );
    assert_eq!(rec.settlements.len(), 1);
    let settlements = db
        .wage_settlement_history(decode(json!({
            "department":"shoe","period":period(THIRD,THIRD)
        })))
        .unwrap();
    assert_eq!(settlements[0].source.posting, settled);
    assert_eq!(
        db.wage_payment_history(decode(json!({
            "department":"shoe","period":period(THIRD,THIRD)
        })))
        .unwrap()
        .len(),
        1
    );
}

#[test]
fn ac14_corrected_production_requires_warning_and_keeps_original_coverage() {
    let f = Fixture::new();
    let db = &f.db;
    let first = f.produce("shoe", FIRST, "100");
    let third = f.produce("shoe", THIRD, "40");
    let pay = post(db, wage(THIRD, "shoe", "ordinary", "525.01"));
    let settled = post(
        db,
        settle(
            FOURTH,
            "shoe",
            json!({"mode":"period","period":period(FIRST, THIRD)}),
            Some(pay.event_id),
        ),
    );
    f.produce("shoe", SECOND, "30"); // Inside an earlier confirmed range.
    assert_eq!(summary(db, "shoe", json!({}))["unsettledPairs"], "30");
    let edit = json!({"operation":"edit","eventId":first.event_id,"expectedRevision":first.revision,
        "reason":"Corrected synthetic production tally","lines":f.lines("120")});
    let mut input = f.production_request("shoe", FIRST, edit);
    let preview = db
        .preview_production(&decode(input["draft"].clone()))
        .unwrap();
    let warning = preview.settlement_warning.unwrap();
    assert_eq!(warning.settlement.source.posting, settled);
    assert_eq!(warning.covered_production_date.ad, FIRST);
    assert_eq!(warning.covered_pairs.pairs(), 100);
    let before = db.status().unwrap().data_revision;
    assert!(matches!(
        db.write_production(&decode(input.clone())),
        Err(Error::InvalidInput(_))
    ));
    assert_eq!(db.status().unwrap().data_revision, before);
    input["confirmSettledCorrection"] = true.into();
    let edited = db.write_production(&decode(input.clone())).unwrap();
    assert_eq!(db.write_production(&decode(input)).unwrap(), edited);
    assert_eq!(edited.event_id, first.event_id);
    let ledger = value(
        db.production_history(decode(json!({
            "department":"shoe","eventId":first.event_id,"includeHistory":true
        })))
        .unwrap(),
    );
    assert_eq!(ledger["unsettledPairs"], "120");
    assert!(ledger["records"][0]["settlement"].is_null());
    assert_eq!(
        ledger["records"][1]["settlement"]["source"]["posting"]["eventId"],
        json!(settled.event_id)
    );
    assert_eq!(summary(db, "shoe", json!({}))["unsettledPairs"], "150");

    let void = json!({"operation":"void","eventId":third.event_id,"expectedRevision":third.revision,
        "reason":"Duplicate paper tally"});
    let mut input = f.production_request("shoe", THIRD, void);
    assert!(
        db.preview_production(&decode(input["draft"].clone()))
            .unwrap()
            .settlement_warning
            .is_some()
    );
    assert!(db.write_production(&decode(input.clone())).is_err());
    input["confirmSettledCorrection"] = true.into();
    db.write_production(&decode(input)).unwrap();
    let history = db.wage_settlement_record(settled.event_id).unwrap();
    assert_eq!(history.production.len(), 2);
    assert!(history.production.iter().all(|row| !row.current));
    assert_eq!(summary(db, "shoe", json!({}))["totalPairs"], "150");
    assert_eq!(summary(db, "shoe", json!({}))["actualPayments"], "525.01");
    post(
        db,
        settle(FOURTH, "shoe", selected(&[first.event_id]), None),
    );
    assert_eq!(summary(db, "shoe", json!({}))["settledPairs"], "120");
    db.create_snapshot().unwrap();
}

#[test]
fn ac14_packing_adjustment_uses_payment_dates_and_preserves_unknown_margin() {
    let f = Fixture::new();
    let db = &f.db;
    let location = create(db, json!({"kind":"location","name":"Synthetic location"}));
    let customer = create(
        db,
        json!({"kind":"customer","name":"Synthetic buyer","pan":"000000001",
        "collectionLocationId":location}),
    );
    f.open(vec![
        json!({"kind":"customer","customerId":customer,"amount":"500.00"}),
    ]);
    let dispatch = json!({"customerId":customer,"businessDate":FIRST,
        "lines":[{"articleId":f.article,"colourId":f.colour,"cartons":"5","loosePairs":"0"}]});
    db.write_dispatch(&decode(json!({"requestId":Uuid::new_v4(),
        "expectedDataRevision":db.status().unwrap().data_revision,
        "allowBackdate":true,"draft":dispatch})))
        .unwrap();
    db.write_customer_receipt(&decode(json!({"requestId":Uuid::new_v4(),
        "expectedDataRevision":db.status().unwrap().data_revision,
        "allowBackdate":true,"draft":{"customerId":customer,"businessDate":SECOND,
        "cash":"48000.00","method":"Synthetic transfer"}})))
        .unwrap();
    let month = period("2026-07-01", "2026-07-31");
    let baseline = finances(db, month.clone());
    assert_eq!(baseline["salesBasedEstimatedGrossMargin"], "20000.00");
    assert_eq!(
        baseline["realisedEstimatedGrossMargin"],
        json!({"known":"10000.00","unknownCash":"500.00","unknownWaiver":"0.00"})
    );

    post(db, wage(SECOND, "shoe", "ordinary", "60000.01"));
    post(db, wage(SECOND, "upper", "partial", "30000.02"));
    let p = post(db, wage(THIRD, "packing", "ordinary", "5000.01"));
    let mut covered = wage(AUGUST, "packing", "partial", "700.03");
    covered["change"]["payment"]["coveredPeriod"] = month.clone();
    let p2 = post(db, covered);
    post(db, wage(FOURTH, "packing", "partial", "100.01"));
    let july = finances(db, month.clone());
    assert_eq!(
        july["payments"],
        json!({"shoe":"60000.01","upper":"30000.02","packing":"5100.02"})
    );
    assert_eq!(
        july["salesBasedEstimatedGrossMargin"],
        baseline["salesBasedEstimatedGrossMargin"]
    );
    assert_eq!(
        july["realisedEstimatedGrossMargin"],
        baseline["realisedEstimatedGrossMargin"]
    );
    assert_eq!(
        july["realisedEstimatedGrossMarginLessPacking"],
        json!({"known":"4899.98","unknownCash":"500.00","unknownWaiver":"0.00"})
    );
    let august = period(AUGUST, "2026-08-31");
    let july_report = value(
        db.reporting_summary(decode(json!({
            "mode":"range","fromDate":"2026-07-01","throughDate":"2026-07-31"
        })))
        .unwrap(),
    );
    assert_eq!(july_report["data"]["financial"], july);
    assert_eq!(
        july_report["data"]["customerActivity"]["dispatchRevenue"],
        "95000.00"
    );
    assert_eq!(
        july_report["data"]["customerActivity"]["actualCash"],
        "48000.00"
    );
    let august_report = value(
        db.reporting_summary(decode(json!({
            "mode":"range","fromDate":AUGUST,"throughDate":"2026-08-31"
        })))
        .unwrap(),
    );
    assert_eq!(
        august_report["data"]["financial"],
        finances(db, august.clone())
    );
    assert_eq!(
        finances(db, august.clone())["realisedEstimatedGrossMarginLessPacking"]["known"],
        "-700.03"
    );

    let correction = json!({"businessDate":AUGUST,"change":{"operation":"correctPayment","eventId":p.event_id,
        "expectedRevision":p.revision,"reason":"Bank record shows August",
        "payment":{"paymentType":"ordinary","amount":"4500.06"}}});
    let corrected = post(db, correction);
    assert_eq!(corrected.reference, p.reference);
    let reverse = json!({"businessDate":AUGUST,"change":{"operation":"reversePayment","eventId":p2.event_id,
        "expectedRevision":p2.revision,"reason":"Payment was never made"}});
    assert_eq!(post(db, reverse).reference, p2.reference);
    assert_eq!(finances(db, month)["payments"]["packing"], "100.01");
    assert_eq!(finances(db, august)["payments"]["packing"], "4500.06");
    let record = value(db.wage_payment_record(p2.event_id).unwrap());
    assert_eq!(record["history"][0]["payment"]["amount"], "700.03");
    assert_eq!(record["current"]["reversed"], true);
    assert_eq!(
        record["current"]["source"]["reason"],
        "Payment was never made"
    );
    db.create_snapshot().unwrap();
}

#[test]
fn ac14_replay_stale_preview_atomic_failure_and_verified_restore() {
    let f = Fixture::new();
    let first = f.produce("upper", FIRST, "100");
    let stale: WageWrite = decode(request(&f.db, wage(SECOND, "shoe", "advance", "5.01")));
    let concurrent: WageWrite = decode(request(&f.db, wage(SECOND, "upper", "advance", "8.07")));
    let db = Arc::new(f.db);
    let barrier = Barrier::new(2);
    let paid = std::thread::scope(|scope| {
        let other = scope.spawn(|| {
            barrier.wait();
            db.write_wage(&concurrent).unwrap()
        });
        barrier.wait();
        let paid = db.write_wage(&concurrent).unwrap();
        assert_eq!(other.join().unwrap(), paid);
        paid
    });
    assert!(matches!(db.write_wage(&stale), Err(Error::StaleRevision)));
    let mut conflict = value(concurrent);
    conflict["draft"]["change"]["payment"]["amount"] = json!("8.08");
    assert!(matches!(
        db.write_wage(&decode(conflict)),
        Err(Error::RequestConflict)
    ));

    let input: WageWrite = decode(request(
        &db,
        settle(
            SECOND,
            "upper",
            selected(&[first.event_id]),
            Some(paid.event_id),
        ),
    ));
    let external = Connection::open(f.dir.path().join("erp.sqlite3")).unwrap();
    external
        .execute_batch(
            "CREATE TRIGGER synthetic_late_failure BEFORE INSERT ON wage_settlement_coverage
         BEGIN SELECT RAISE(ABORT, 'synthetic failure'); END;",
        )
        .unwrap();
    let before = db.status().unwrap().data_revision;
    assert!(db.write_wage(&input).is_err());
    assert_eq!(db.status().unwrap().data_revision, before);
    assert_eq!(
        external
            .query_row("SELECT count(*) FROM wage_settlements", [], |row| row
                .get::<_, i64>(0))
            .unwrap(),
        0
    );
    external
        .execute_batch("DROP TRIGGER synthetic_late_failure")
        .unwrap();
    let coverage = db.write_wage(&input).unwrap();
    assert_eq!(coverage.reference, "WSET-83/0001");

    let snapshot = db.create_snapshot().unwrap();
    assert_eq!(snapshot.schema_version, 22);
    let corrupt = db.create_snapshot().unwrap();
    let altered = Connection::open(f.dir.path().join("backups").join(&corrupt.name)).unwrap();
    let trigger: String = altered
        .query_row(
            "SELECT sql FROM sqlite_schema WHERE name = 'wage_payment_no_update'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    altered
        .execute_batch(
            "DROP TRIGGER wage_payment_no_update; UPDATE wage_payments SET amount_paisa = 999;",
        )
        .unwrap();
    altered.execute_batch(&trigger).unwrap();
    drop(altered);
    let later = post(&db, wage(THIRD, "upper", "ordinary", "2.01"));
    assert!(matches!(
        db.restore_snapshot(&corrupt.name),
        Err(Error::InvalidSnapshot)
    ));
    assert_eq!(summary(&db, "upper", json!({}))["actualPayments"], "10.08");
    db.restore_snapshot(&snapshot.name).unwrap();
    drop(db);
    let db = Database::open(f.dir.path()).unwrap();
    assert_eq!(
        db.wage_settlement_record(coverage.event_id)
            .unwrap()
            .production[0]
            .source
            .posting,
        first
    );
    assert_eq!(summary(&db, "upper", json!({}))["actualPayments"], "8.07");
    assert_eq!(summary(&db, "upper", json!({}))["settledPairs"], "100");
    assert!(db.wage_payment_record(later.event_id).is_err());
    assert_eq!(
        post(&db, wage(THIRD, "upper", "ordinary", "1.01")).reference,
        "WAGE-83/0003"
    );
}

#[test]
fn ac14_settlement_confirmation_cannot_bypass_dispatch_replay_guard() {
    let f = Fixture::new();
    let db = &f.db;
    let production = f.produce("shoe", FIRST, "100");
    let payment = post(db, wage(FIRST, "shoe", "ordinary", "500.09"));
    let settlement = post(
        db,
        settle(
            FIRST,
            "shoe",
            selected(&[production.event_id]),
            Some(payment.event_id),
        ),
    );
    let location = create(db, json!({"kind":"location","name":"Synthetic location"}));
    let customer = create(
        db,
        json!({"kind":"customer","name":"Synthetic buyer","pan":"000000001",
        "collectionLocationId":location}),
    );
    db.write_dispatch(&decode(json!({"requestId":Uuid::new_v4(),
        "expectedDataRevision":db.status().unwrap().data_revision,
        "allowBackdate":true,"draft":{"customerId":customer,"businessDate":SECOND,
        "lines":[{"articleId":f.article,"colourId":f.colour,"cartons":"45","loosePairs":"0"}]}
    })))
    .unwrap();
    let mut correction = f.production_request(
        "shoe",
        FIRST,
        json!({
            "operation":"void","eventId":production.event_id,"expectedRevision":production.revision,
            "reason":"Synthetic attempted reversal"
        }),
    );
    correction["confirmSettledCorrection"] = true.into();
    let before = db.status().unwrap().data_revision;
    assert!(matches!(
        db.write_production(&decode(correction)),
        Err(Error::StockReconciliation(message)) if message.contains("CORR-01")
    ));
    assert_eq!(db.status().unwrap().data_revision, before);
    assert_eq!(summary(db, "shoe", json!({}))["settledPairs"], "100");
    assert_eq!(summary(db, "shoe", json!({}))["actualPayments"], "500.09");
    assert!(
        db.wage_settlement_record(settlement.event_id)
            .unwrap()
            .production[0]
            .current
    );
}

#[test]
fn ac14_reports_unknown_return_cost_without_treating_returns_as_production() {
    let f = Fixture::new();
    let db = &f.db;
    let production = f.produce("shoe", FIRST, "20");
    let location = create(db, json!({"kind":"location","name":"Synthetic location"}));
    let customer = create(
        db,
        json!({"kind":"customer","name":"Synthetic buyer","pan":"000000001",
        "collectionLocationId":location}),
    );
    f.open(vec![
        json!({"kind":"customer","customerId":customer,"amount":"100.00"}),
    ]);
    let intake = json!({"customerId":customer,"businessDate":SECOND,
        "source":{"kind":"legacy","reason":"Synthetic historical cost unavailable","lines":[
            {"articleId":f.article,"colourId":f.colour,"packedCartons":"0","unpackedPairs":"2",
             "damagedPairs":"1","credit":"30.00"}
        ]}
    });
    db.write_customer_return(&decode(json!({
        "requestId":Uuid::new_v4(),"expectedDataRevision":db.status().unwrap().data_revision,
        "allowBackdate":true,"confirmed":true,"draft":intake,
    })))
    .unwrap();

    // The historical credit reduces known net sale activity by NPR 30. The three
    // returned pairs have no cost and belong to stock, outside wage production.
    let before_return = finances(db, period(FIRST, FIRST));
    assert_eq!(before_return["unknownReturnCostPairs"], "0");
    let return_period = finances(db, period(SECOND, SECOND));
    assert_eq!(return_period["salesBasedEstimatedGrossMargin"], "-30.00");
    assert_eq!(return_period["unknownReturnCostPairs"], "3");
    assert_eq!(
        return_period["realisedEstimatedGrossMargin"]["known"],
        "0.00"
    );
    assert_eq!(summary(db, "shoe", json!({}))["unsettledPairs"], "20");

    let upper = f.produce("upper", SECOND, "5");
    let article = db.read_master(f.article).unwrap();
    db.write_master(&decode(json!({"requestId":Uuid::new_v4(),"change":{
        "operation":"archive","id":f.article,"expectedRevision":article.revision
    }})))
    .unwrap();
    post(
        db,
        settle(SECOND, "shoe", selected(&[production.event_id]), None),
    );
    let wages = summary(db, "shoe", json!({}));
    assert_eq!(wages["totalPairs"], "20");
    assert_eq!(wages["settledPairs"], "20");
    let report = value(db.reporting_summary(decode(json!({"mode":"all"}))).unwrap());
    assert_eq!(report["data"]["shoes"]["settledPairs"], "20");
    assert_eq!(report["data"]["shoes"]["unpaidPairs"], "0");
    assert_eq!(report["data"]["uppers"]["unpaidPairs"], "5");
    assert_eq!(
        report["data"]["customerActivity"]["unknownReturnCostPairs"],
        "3"
    );
    assert_eq!(
        report["data"]["finishedStock"][0]["balance"]["packedPairs"],
        "820"
    );
    assert_eq!(
        report["data"]["finishedStock"][0]["balance"]["unpackedPairs"],
        "2"
    );
    assert_eq!(
        report["data"]["finishedStock"][0]["balance"]["damagedPairs"],
        "61"
    );
    assert_eq!(
        report["data"]["finishedStock"][0]["balance"]["sellablePairs"],
        "822"
    );
    let ledger = value(
        db.reporting_inventory_ledger(decode(json!({
            "target":{"kind":"article","articleId":f.article},
            "period":{"mode":"range","fromDate":SECOND,"throughDate":SECOND}
        })))
        .unwrap(),
    );
    let window = &ledger["data"]["variants"][0]["window"];
    assert_eq!(window["broughtForward"]["packedPairs"], "820");
    assert_eq!(window["periodMovement"]["damagedPairs"], "1");
    assert_eq!(window["closing"]["history"][0]["dates"]["ad"], SECOND);
    assert_eq!(window["closing"]["history"].as_array().unwrap().len(), 1);
    assert_ne!(
        window["closing"]["history"][0]["source"]["posting"]["eventId"],
        json!(upper.event_id)
    );
    assert_eq!(wages["actualPayments"], "0.00");
    db.create_snapshot().unwrap();
}

#[test]
fn ac14_restore_rejects_wage_details_without_a_posted_event() {
    let f = Fixture::new();
    let db = &f.db;
    let damaged = db.create_snapshot().unwrap();
    let altered = Connection::open(f.dir.path().join("backups").join(&damaged.name)).unwrap();
    let trigger: String = altered
        .query_row(
            "SELECT sql FROM sqlite_schema WHERE name = 'wage_payment_source'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    altered
        .execute_batch(
            "DROP TRIGGER wage_payment_source;
         INSERT INTO wage_payments (revision, department, amount_paisa, payment_type, request)
         SELECT revision, 'packing', 100, 'ordinary', '{}' FROM audit_log
         WHERE event_id IS NULL ORDER BY revision LIMIT 1;",
        )
        .unwrap();
    assert_eq!(altered.changes(), 1);
    altered.execute_batch(&trigger).unwrap();
    let integrity: String = altered
        .query_row("PRAGMA integrity_check", [], |row| row.get(0))
        .unwrap();
    assert_eq!(integrity, "ok");
    assert!(
        !altered
            .prepare("PRAGMA foreign_key_check")
            .unwrap()
            .exists([])
            .unwrap()
    );
    drop(altered);

    let paid = post(db, wage(SECOND, "packing", "ordinary", "5.09"));
    assert!(matches!(
        db.restore_snapshot(&damaged.name),
        Err(Error::InvalidSnapshot)
    ));
    assert_eq!(
        db.wage_payment_record(paid.event_id)
            .unwrap()
            .current
            .payment
            .amount
            .paisa(),
        509
    );
}
