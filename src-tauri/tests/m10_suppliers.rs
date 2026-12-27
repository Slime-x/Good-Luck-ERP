use std::sync::{Arc, Barrier};

#[path = "fixtures/m14e_evidence.rs"]
mod m14e_evidence;

use good_luck_footwear_erp::{
    Error,
    db::{Database, opening_inventory::Posting},
};
use rusqlite::Connection;
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use tempfile::{TempDir, tempdir};
use uuid::Uuid;

const OPEN: &str = "2026-07-18";
const FIRST: &str = "2026-07-19";
const SECOND: &str = "2026-07-20";
const THIRD: &str = "2026-07-21";
const FOURTH: &str = "2026-07-22";
const BOXED: &str = "00000000-0000-4000-8000-000000000002";
const LOOSE: &str = "00000000-0000-4000-8000-000000000003";
const CARTON: &str = "00000000-0000-4000-8000-000000000001";

fn decode<T: DeserializeOwned>(value: Value) -> T {
    serde_json::from_value(value).unwrap()
}
fn value(value: impl Serialize) -> Value {
    serde_json::to_value(value).unwrap()
}

fn create(db: &Database, data: Value) -> Uuid {
    db.write_master(&decode(
        json!({"requestId":Uuid::new_v4(),"change":{"operation":"create","data":data}}),
    ))
    .unwrap()
    .id
}

fn draft(date: &str, transaction: Value) -> Value {
    json!({"businessDate":date,"change":{"operation":"post","transaction":transaction}})
}

fn correction(date: &str, posting: &Posting, replacement: Option<Value>) -> Value {
    let mut change = json!({"operation":"void","eventId":posting.event_id,
        "expectedRevision":posting.revision,"reason":"Synthetic correction"});
    if let Some(transaction) = replacement {
        change["operation"] = json!("correct");
        change["transaction"] = transaction;
    }
    json!({"businessDate":date,"change":change})
}

fn request(db: &Database, draft: Value, confirm: bool) -> Value {
    json!({"requestId":Uuid::new_v4(),"expectedDataRevision":db.status().unwrap().data_revision,
        "allowBackdate":true,"confirmShortage":confirm,"draft":draft})
}

fn post(db: &Database, draft: Value) -> Posting {
    db.write_supplier_material(&decode(request(db, draft, false)))
        .unwrap()
}

fn payment(supplier: Uuid, amount: &str, allocation: Value) -> Value {
    json!({"kind":"payment","supplierId":supplier,"amount":amount,"method":" Cash ","allocation":allocation})
}

fn fifo(supplier: Uuid, amount: &str) -> Value {
    payment(supplier, amount, json!({"mode":"fifo"}))
}

fn balance(db: &Database, supplier: Uuid, date: Option<&str>) -> Value {
    value(
        db.supplier_balance(decode(json!({"supplierId":supplier,"throughDate":date})))
            .unwrap(),
    )
}

fn expected_balance(
    db: &Database,
    supplier: Uuid,
    date: Option<&str>,
    due: &str,
    advance: &str,
    cash: &str,
) {
    let account = balance(db, supplier, date);
    assert_eq!(account["outstanding"], due);
    assert_eq!(account["advance"], advance);
    assert_eq!(account["actualCashPaid"], cash);
}

fn count(material: impl Serialize, unit: impl Serialize, quantity: &str) -> Value {
    json!({"kind":"material","materialId":material,"unitId":unit,"quantity":quantity})
}

fn stock(db: &Database, material: impl Serialize) -> Value {
    value(
        db.inventory_stock(decode(
            json!({"target":{"kind":"material","materialId":material}}),
        ))
        .unwrap(),
    )
}

fn history(db: &Database, id: Uuid) -> Vec<Value> {
    db.supplier_material_history(decode(json!({"eventId":id,"includeHistory":true})))
        .unwrap()
        .into_iter()
        .map(value)
        .collect()
}

struct Fixture {
    dir: TempDir,
    db: Database,
    supplier: Uuid,
    unit: Uuid,
    tape: Uuid,
    paper: Uuid,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempdir().unwrap();
        let db = Database::open(dir.path()).unwrap();
        let supplier = create(
            &db,
            json!({"kind":"supplier","name":"Synthetic supply","supplierType":"miscellaneous"}),
        );
        let unit = create(&db, json!({"kind":"unit","name":"Synthetic custom unit"}));
        let tape = create(
            &db,
            json!({"kind":"material","name":"Synthetic tape","unitId":unit,"minimumStock":"10"}),
        );
        let paper = create(
            &db,
            json!({"kind":"material","name":"Synthetic paper","unitId":unit,"minimumStock":"0"}),
        );
        Self {
            dir,
            db,
            supplier,
            unit,
            tape,
            paper,
        }
    }

    fn opening(&self, lines: Vec<Value>) -> Posting {
        self.db
            .write_opening_inventory(&decode(
                json!({"requestId":Uuid::new_v4(),"businessDate":OPEN,
            "allowBackdate":true,"change":{"operation":"open","lines":lines}}),
            ))
            .unwrap()
    }

    fn line(&self, material: Uuid, amount: &str) -> Value {
        json!({"materialId":material,"unitId":self.unit,"quantity":amount})
    }

    fn purchase(&self, total: &str, lines: Vec<Value>) -> Value {
        json!({"kind":"purchase","supplierId":self.supplier,"pricing":{"mode":"totalOnly","total":total},"lines":lines})
    }

    fn consume(&self, quantity: &str) -> Value {
        json!({"kind":"consumption","lines":[self.line(self.tape,quantity)],"notes":"Synthetic use"})
    }
}

#[test]
fn ac02_ac16_m14b_replays_supplier_date_corrections_and_exact_material_shortages() {
    let f = Fixture::new();
    let (db, supplier) = (&f.db, f.supplier);
    f.opening(vec![
        json!({"kind":"supplier","supplierId":supplier,"amount":"50"}),
        json!({"kind":"stock","count":count(f.tape, f.unit,"0.20")}),
        json!({"kind":"stock","count":count(f.paper, f.unit,"2")}),
    ]);
    let buy = f.purchase("30", vec![f.line(f.tape, "1.25")]);
    let purchase = post(db, draft(FIRST, buy.clone()));
    let use_tape = f.consume("0.30");
    let consumption = post(db, draft(SECOND, use_tape.clone()));
    let cash = post(db, draft(THIRD, fifo(supplier, "95")));
    let later = post(
        db,
        draft(FOURTH, f.purchase("20", vec![f.line(f.paper, "1")])),
    );
    let application = post(
        db,
        draft(
            "2026-07-23",
            json!({
                "kind":"advanceApplication","supplierId":supplier,"paymentId":cash.event_id,"purchaseId":later.event_id,"amount":"15"
            }),
        ),
    );
    let before = db.create_snapshot().unwrap();
    let historical = |date, original: &Posting, transaction| {
        json!({
            "transaction":correction(date,original,Some(transaction)),
            "evidence":"Synthetic dated bank and warehouse records",
        })
    };
    let prepare = |draft: Value| {
        let preview = db
            .preview_historical_supplier_correction(&decode(draft.clone()))
            .unwrap();
        json!({
            "requestId":Uuid::new_v4(),"origin":preview.origin,"expectedDataRevision":preview.data_revision,
            "review":preview.review,"confirmed":true,"confirmHistoricalPrice":false,
            "confirmCashEntryError":false,"manualPayments":[],"manualShortages":preview.stock.manual_shortages,
            "cartonShortages":preview.stock.production.shortages,"draft":draft,
        })
    };
    let mut costly = buy.clone();
    costly["pricing"]["total"] = json!("31");
    assert!(matches!(
        db.preview_historical_supplier_correction(&decode(historical(THIRD, &purchase, costly))),
        Err(Error::SupplierDependency(_))
    ));
    let moved_purchase = historical(THIRD, &purchase, buy);
    let preview = db
        .preview_historical_supplier_correction(&decode(moved_purchase.clone()))
        .unwrap();
    assert_eq!(preview.stock.manual_shortages.len(), 1);
    assert_eq!(
        preview.stock.manual_shortages[0].event_id,
        consumption.event_id
    );
    assert_eq!(
        preview.stock.manual_shortages[0]
            .resulting_quantity
            .millionths(),
        -100_000
    );
    assert_eq!(preview.accounting.unwrap().after.outstanding.paisa(), 500);
    let mut input = prepare(moved_purchase);
    let reviewed = input["manualShortages"].clone();
    input["manualShortages"] = json!([]);
    assert!(matches!(
        db.write_historical_supplier_correction(&decode(input.clone())),
        Err(Error::MaterialShortage)
    ));
    assert_eq!(db.status().unwrap().data_revision, before.data_revision);
    input["manualShortages"] = reviewed;
    let corrected = db
        .write_historical_supplier_correction(&decode(input.clone()))
        .unwrap();
    assert_eq!(corrected.event_id, purchase.event_id);
    assert_eq!(corrected.reference, purchase.reference);
    let corrected_history = history(db, purchase.event_id);
    let effective = corrected_history
        .iter()
        .find(|row| row["effective"] == true)
        .unwrap();
    assert_eq!(effective["shortageConfirmed"], true);
    assert_eq!(effective["historicalEvidence"], input["draft"]["evidence"]);
    assert_eq!(
        db.write_historical_supplier_correction(&decode(input.clone()))
            .unwrap(),
        corrected
    );
    assert_eq!(stock(db, f.tape)["quantity"]["quantity"], "1.150000");
    let interim = db
        .inventory_stock(decode(json!({
            "target":{"kind":"material","materialId":f.tape},"throughDate":SECOND
        })))
        .unwrap();
    assert_eq!(value(interim)["quantity"]["quantity"], "-0.100000");
    assert_eq!(stock(db, f.paper)["quantity"]["quantity"], "3.000000");
    expected_balance(db, supplier, None, "5.00", "0.00", "95.00");

    let moved_cash = prepare(historical(SECOND, &cash, fifo(supplier, "95")));
    let payment = db
        .write_historical_supplier_correction(&decode(moved_cash))
        .unwrap();
    assert_eq!(payment.reference, cash.reference);
    expected_balance(db, supplier, None, "35.00", "30.00", "95.00");
    let current = db
        .supplier_material_history(decode(json!({"eventId":application.event_id})))
        .unwrap();
    assert_eq!(current[0].allocations[0].payment_id, cash.event_id);
    assert_eq!(current[0].allocations[0].obligation_id, later.event_id);
    assert_eq!(current[0].allocations[0].amount.paisa(), 1500);
    let final_snapshot = db.create_snapshot().unwrap();
    m14e_evidence::preserve(
        f.dir.path(),
        "supplier-material",
        &before.name,
        &final_snapshot.name,
    );
    db.restore_snapshot(&before.name).unwrap();
    expected_balance(db, supplier, None, "5.00", "0.00", "95.00");
    assert_eq!(history(db, purchase.event_id).len(), 1);
    assert!(matches!(
        db.write_historical_supplier_correction(&decode(input)),
        Err(Error::StaleRevision)
    ));
    db.restore_snapshot(&final_snapshot.name).unwrap();
    expected_balance(db, supplier, None, "35.00", "30.00", "95.00");
    let history = history(db, purchase.event_id);
    assert_eq!(history[0]["source"]["businessDate"], THIRD);
    assert_eq!(history[1]["source"]["businessDate"], FIRST);
    assert!(history[0]["lines"][0]["unitPrice"].is_null());
    assert_eq!(stock(db, f.tape)["quantity"]["quantity"], "1.150000");
    let moved_consumption = prepare(historical(FOURTH, &consumption, use_tape));
    let moved = db
        .write_historical_supplier_correction(&decode(moved_consumption))
        .unwrap();
    assert_eq!(moved.reference, consumption.reference);
    let interim = db
        .inventory_stock(decode(json!({
            "target":{"kind":"material","materialId":f.tape},"throughDate":SECOND
        })))
        .unwrap();
    assert_eq!(value(interim)["quantity"]["quantity"], "0.200000");
    assert_eq!(stock(db, f.tape)["quantity"]["quantity"], "1.150000");
    let mut cash_amount = prepare(historical(SECOND, &payment, fifo(supplier, "96")));
    assert!(matches!(
        db.write_historical_supplier_correction(&decode(cash_amount.clone())),
        Err(Error::InvalidInput(_))
    ));
    cash_amount["confirmCashEntryError"] = json!(true);
    let corrected_payment = db
        .write_historical_supplier_correction(&decode(cash_amount))
        .unwrap();
    assert_eq!(corrected_payment.reference, cash.reference);
    expected_balance(db, supplier, None, "35.00", "31.00", "96.00");
    let saved = db.create_snapshot().unwrap();
    db.restore_snapshot(&saved.name).unwrap();
    expected_balance(db, supplier, None, "35.00", "31.00", "96.00");
    assert_eq!(stock(db, f.tape)["quantity"]["quantity"], "1.150000");
}

#[test]
fn ac06_ac16_m14b_reconciles_supplier_openings_and_preserves_named_advance() {
    for manual in [false, true] {
        let f = Fixture::new();
        let (db, supplier) = (&f.db, f.supplier);
        let opening = f.opening(vec![
            json!({"kind":"supplier","supplierId":supplier,"amount":"50"}),
        ]);
        let first = post(
            db,
            draft(FIRST, f.purchase("30", vec![f.line(f.tape, "1.25")])),
        );
        let allocations = vec![
            json!({"obligationId":opening.event_id,"amount":"50"}),
            json!({"obligationId":first.event_id,"amount":"30"}),
        ];
        let instructions = if manual {
            json!({"mode":"manual","allocations":allocations})
        } else {
            json!({"mode":"fifo"})
        };
        let cash = post(db, draft(SECOND, payment(supplier, "95", instructions)));
        let next = post(
            db,
            draft(THIRD, f.purchase("20", vec![f.line(f.tape, "0.3")])),
        );
        let apply = post(
            db,
            draft(
                FOURTH,
                json!({
                    "kind":"advanceApplication","supplierId":supplier,"paymentId":cash.event_id,
                    "purchaseId":next.event_id,"amount":"15"
                }),
            ),
        );
        expected_balance(db, supplier, None, "5.00", "0.00", "95.00");
        let before = db.create_snapshot().unwrap();
        let material = stock(db, f.tape);
        let mut draft = json!({
            "openingId":opening.event_id,"expectedOpeningRevision":opening.revision,
            "supplierId":supplier,"amount":"40","reason":"Reconciled synthetic outstanding invoice register"
        });
        let mut wrong = draft.clone();
        wrong["supplierId"] = json!(Uuid::new_v4());
        assert!(
            db.preview_supplier_opening_correction(&decode(wrong))
                .is_err()
        );
        if manual {
            assert!(matches!(
                db.preview_supplier_opening_correction(&decode(draft.clone())),
                Err(Error::SupplierDependency(_))
            ));
            draft["manualReplacements"] = json!([{"paymentId":cash.event_id,"allocations":[
                {"obligationId":opening.event_id,"amount":"40"},{"obligationId":first.event_id,"amount":"30"}
            ]}]);
        } else {
            let mut unfunded = draft.clone();
            unfunded["amount"] = json!("70");
            assert!(matches!(
                db.preview_supplier_opening_correction(&decode(unfunded)),
                Err(Error::SupplierDependency(_))
            ));
        }
        let preview = db
            .preview_supplier_opening_correction(&decode(draft.clone()))
            .unwrap();
        assert_eq!(preview.accounting.after.outstanding.paisa(), 500);
        assert_eq!(preview.accounting.after.advance.paisa(), 1000);
        assert_eq!(preview.accounting.after.actual_cash_paid.paisa(), 9500);
        assert_eq!(
            preview.accounting.changed_manual_payments,
            if manual { vec![cash.event_id] } else { vec![] }
        );
        let mut write = json!({
            "requestId":Uuid::new_v4(),"origin":preview.origin,"expectedDataRevision":preview.data_revision,
            "review":preview.review,"confirmed":true,"manualPayments":preview.accounting.changed_manual_payments,"draft":draft
        });
        if manual {
            let mut unchecked = write.clone();
            unchecked["manualPayments"] = json!([]);
            assert!(
                db.write_supplier_opening_correction(&decode(unchecked))
                    .is_err()
            );
        }
        let debug = Connection::open(f.dir.path().join("erp.sqlite3")).unwrap();
        debug.execute_batch(
            "CREATE TRIGGER synthetic_late_supplier_opening AFTER INSERT ON supplier_allocation_replay
            BEGIN SELECT RAISE(ABORT, 'synthetic late supplier opening failure'); END;",
        ).unwrap();
        assert!(
            db.write_supplier_opening_correction(&decode(write.clone()))
                .is_err()
        );
        assert_eq!(db.status().unwrap().data_revision, before.data_revision);
        debug
            .execute_batch("DROP TRIGGER synthetic_late_supplier_opening;")
            .unwrap();
        drop(debug);
        let corrected = db
            .write_supplier_opening_correction(&decode(write.clone()))
            .unwrap();
        assert_eq!(corrected.reference, opening.reference);
        assert_eq!(corrected.event_id, opening.event_id);
        assert_eq!(
            db.write_supplier_opening_correction(&decode(write.clone()))
                .unwrap(),
            corrected
        );
        let check = || {
            expected_balance(db, supplier, Some(SECOND), "0.00", "25.00", "95.00");
            expected_balance(db, supplier, None, "5.00", "10.00", "95.00");
            let current = |id| {
                db.supplier_material_history(decode(json!({"eventId":id})))
                    .unwrap()
            };
            let paid = current(cash.event_id).pop().unwrap();
            assert_eq!(paid.amount.unwrap().paisa(), 9_500);
            assert_eq!(paid.source.posting.reference, cash.reference);
            assert_eq!(paid.allocations[0].amount.paisa(), 4_000);
            assert_eq!(paid.allocations[0].obligation_id, opening.event_id);
            assert_eq!(
                history(db, cash.event_id)[0]["allocations"][0]["amount"],
                "50.00"
            );
            let application = current(apply.event_id).pop().unwrap();
            assert_eq!(application.allocations[0].payment_id, cash.event_id);
            assert_eq!(application.allocations[0].obligation_id, next.event_id);
            assert_eq!(application.allocations[0].amount.paisa(), 1_500);
            let original = db.opening_account_history(supplier).unwrap();
            assert_eq!(original[0].amount.paisa(), 4_000);
            assert_eq!(original[0].source.business_date, OPEN);
            assert_eq!(original[1].amount.paisa(), 5_000);
            assert_eq!(stock(db, f.tape)["quantity"], material["quantity"]);
            assert_eq!(
                current(first.event_id)[0].pricing.as_deref(),
                Some("totalOnly")
            );
            assert!(current(first.event_id)[0].lines[0].unit_price.is_none());
        };
        check();
        let saved = db.create_snapshot().unwrap();
        m14e_evidence::preserve(
            f.dir.path(),
            if manual {
                "supplier-opening-manual"
            } else {
                "supplier-opening-fifo"
            },
            &before.name,
            &saved.name,
        );
        db.restore_snapshot(&before.name).unwrap();
        expected_balance(db, supplier, None, "5.00", "0.00", "95.00");
        assert!(matches!(
            db.write_supplier_opening_correction(&decode(write.clone())),
            Err(Error::StaleRevision)
        ));
        db.restore_snapshot(&saved.name).unwrap();
        check();
        write["draft"]["amount"] = json!("42");
        assert!(matches!(
            db.write_supplier_opening_correction(&decode(write)),
            Err(Error::RequestConflict)
        ));
    }
}

#[test]
fn ac06_ac16_m10_supplier_fifo_and_explicit_advances_preserve_actual_cash_and_history() {
    let f = Fixture::new();
    let (db, supplier) = (&f.db, f.supplier);
    let opening = f.opening(vec![
        json!({"kind":"supplier","supplierId":supplier,"amount":"50000"}),
    ]);
    expected_balance(db, supplier, None, "50000.00", "0.00", "0.00");
    let purchase = post(
        db,
        draft(
            FIRST,
            f.purchase(
                "30000",
                vec![f.line(f.tape, "100"), f.line(f.paper, "1.25")],
            ),
        ),
    );
    expected_balance(db, supplier, None, "80000.00", "0.00", "0.00");
    let first_pay = post(
        db,
        draft(
            SECOND,
            json!({
                "kind":"payment","supplierId":supplier,"amount":"25000","method":"Cash"
            }),
        ),
    );
    expected_balance(db, supplier, None, "55000.00", "0.00", "25000.00");
    let first_rows = history(db, first_pay.event_id);
    assert_eq!(
        first_rows[0]["allocations"][0]["obligationId"],
        json!(opening.event_id)
    );
    assert_eq!(first_rows[0]["allocations"][0]["opening"], true);
    let second_pay = post(db, draft(THIRD, fifo(supplier, "70000")));
    expected_balance(db, supplier, None, "0.00", "15000.00", "95000.00");
    let later = post(
        db,
        draft(FOURTH, f.purchase("20000", vec![f.line(f.tape, "1.01")])),
    );
    expected_balance(db, supplier, None, "20000.00", "15000.00", "95000.00");
    let apply = |amount| {
        json!({"kind":"advanceApplication","supplierId":supplier,"paymentId":second_pay.event_id,
        "purchaseId":later.event_id,"amount":amount})
    };
    let applied = post(db, draft(FOURTH, apply("15000")));
    expected_balance(db, supplier, None, "5000.00", "0.00", "95000.00");
    expected_balance(db, supplier, Some(THIRD), "0.00", "15000.00", "95000.00");
    let report_period = json!({"mode":"range","fromDate":FOURTH,"throughDate":FOURTH});
    let report = value(
        db.reporting_supplier_ledger(decode(json!({
            "supplierId":supplier,"period":report_period
        })))
        .unwrap(),
    );
    let report = &report["data"];
    assert_eq!(
        report["balances"]["broughtForward"],
        json!({"outstanding":"0.00","advance":"15000.00"})
    );
    assert_eq!(
        report["balances"]["periodMovement"],
        json!({"outstanding":"5000.00","advance":"-15000.00"})
    );
    assert_eq!(report["balances"]["closing"], report["balances"]["current"]);
    assert_eq!(report["actualCashPaid"], "0.00");
    assert_eq!(report["purchases"], "20000.00");
    assert_eq!(report["allocated"], "15000.00");
    assert_eq!(
        report["rows"][1]["source"]["posting"]["eventId"],
        json!(applied.event_id)
    );
    let stock_report = value(
        db.reporting_inventory_ledger(decode(json!({
            "target":{"kind":"material","materialId":f.tape},"period":report_period
        })))
        .unwrap(),
    );
    let window = &stock_report["data"]["window"];
    assert_eq!(window["broughtForward"]["quantity"], "100.000000");
    assert_eq!(window["periodMovement"]["quantity"], "1.010000");
    assert_eq!(window["closing"]["quantity"]["quantity"], "101.010000");
    assert_eq!(window["closing"]["history"].as_array().unwrap().len(), 1);
    let report = value(db.reporting_summary(decode(report_period)).unwrap());
    assert_eq!(
        report["data"]["supplierBalances"],
        report["data"]["suppliers"][0]["balances"]
    );
    assert_eq!(report["data"]["actualSupplierPayments"], "0.00");
    assert_eq!(report["data"]["supplierPurchases"], "20000.00");
    let unrelated = create(
        db,
        json!({"kind":"supplier","name":"Synthetic other supplier","supplierType":"business"}),
    );
    f.opening(vec![
        json!({"kind":"supplier","supplierId":unrelated,"amount":"100"}),
    ]);
    post(db, draft(FIRST, fifo(unrelated, "125")));
    let overview = db.materials_overview().unwrap();
    assert_eq!(overview.data_revision, db.status().unwrap().data_revision);
    assert_eq!(overview.supplier_outstanding.paisa(), 500_000);
    assert_eq!(overview.supplier_advances.paisa(), 2_500);
    assert_eq!(
        overview
            .stock
            .iter()
            .find(|row| row.material_id == f.tape)
            .unwrap()
            .quantity
            .millionths(),
        101_010_000
    );
    let recorded = history(db, applied.event_id);
    assert_eq!(
        recorded[0]["allocations"][0]["paymentRevision"],
        second_pay.revision
    );
    assert_eq!(
        recorded[0]["allocations"][0]["obligationRevision"],
        later.revision
    );
    let (prior_revision, forecast) = (
        db.status().unwrap().data_revision,
        history(db, purchase.event_id),
    );
    assert!(matches!(
        db.preview_supplier_material(&decode(correction(FIRST, &purchase, None))),
        Err(Error::SupplierDependency(_))
    ));
    assert!(matches!(
        db.preview_supplier_material(&decode(correction(
            THIRD,
            &second_pay,
            Some(fifo(supplier, "69000"))
        ))),
        Err(Error::SupplierDependency(_))
    ));
    assert!(matches!(db.write_opening_inventory(&decode(json!({"requestId":Uuid::new_v4(),"businessDate":OPEN,
        "allowBackdate":true,"change":{"operation":"correctOpening","eventId":opening.event_id,"expectedRevision":opening.revision,
        "reason":"Synthetic review","line":{"kind":"supplier","supplierId":supplier,"amount":"49999"}}}))),Err(Error::SupplierDependency(_))));
    assert_eq!(db.status().unwrap().data_revision, prior_revision);
    assert_eq!(forecast[0]["lines"][0]["unitPrice"], Value::Null);
    assert_eq!(forecast[0]["lines"][1]["lineAmount"], Value::Null);
    let corrected = post(db, correction(FOURTH, &applied, Some(apply("14000"))));
    expected_balance(db, supplier, None, "6000.00", "1000.00", "95000.00");
    assert_eq!(corrected.reference, applied.reference);
    post(db, correction(FOURTH, &corrected, None));
    expected_balance(db, supplier, None, "20000.00", "15000.00", "95000.00");
    assert_eq!(history(db, applied.event_id).len(), 3);
    assert_eq!(history(db, first_pay.event_id), first_rows);
    assert_eq!(db.create_snapshot().unwrap().schema_version, 22);
}

#[test]
fn ac03_ac13_ac16_m10_exact_pricing_stock_shortage_and_audited_corrections() {
    let f = Fixture::new();
    let db = &f.db;
    f.opening(vec![
        json!({"kind":"stock","count":count(f.tape,f.unit,"3.000001")}),
    ]);
    let mut first = f.line(f.tape, "1.005");
    first["unitPrice"] = json!("1.00");
    let mut second = f.line(f.paper, "1.000001");
    second["unitPrice"] = json!("0.50");
    let individual = json!({"kind":"purchase","supplierId":f.supplier,"pricing":{"mode":"individual"},"lines":[first,second]});
    let buying = draft(FIRST, individual);
    let preview = value(
        db.preview_supplier_material(&decode(buying.clone()))
            .unwrap(),
    );
    let material_impact = |preview: Value| {
        preview["stock"]["balances"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["item"]["materialId"] == json!(f.tape))
            .unwrap()
            .clone()
    };
    assert_eq!(material_impact(preview)["before"], "3.000001");
    let purchase = post(db, buying);
    let void_preview = value(
        db.preview_supplier_material(&decode(correction(FIRST, &purchase, None)))
            .unwrap(),
    );
    assert_eq!(material_impact(void_preview)["after"], "3.000001");
    let records = history(db, purchase.event_id);
    assert_eq!(records[0]["amount"], "1.51");
    assert_eq!(records[0]["lines"][0]["lineAmount"], "1.01");
    assert_eq!(records[0]["lines"][1]["lineAmount"], "0.50");

    let use_some = draft(SECOND, f.consume("1.000001"));
    let preview = value(
        db.preview_supplier_material(&decode(use_some.clone()))
            .unwrap(),
    );
    assert_eq!(preview["stock"]["balances"][0]["after"], "3.005000");
    assert_eq!(preview["stock"]["balances"][0]["belowMinimum"], true);
    assert_eq!(preview["stock"]["shortages"], json!([]));
    let consumed = post(db, use_some);
    let shortage = draft(THIRD, f.consume("3.015001"));
    let before = db.status().unwrap().data_revision;
    let preview = value(
        db.preview_supplier_material(&decode(shortage.clone()))
            .unwrap(),
    );
    assert_eq!(preview["stock"]["shortages"][0]["after"], "-0.010001");
    let rejected = request(db, shortage.clone(), false);
    assert!(matches!(
        db.write_supplier_material(&decode(rejected)),
        Err(Error::MaterialShortage)
    ));
    assert_eq!(db.status().unwrap().data_revision, before);
    let confirmed = request(db, shortage, true);
    let used = db
        .write_supplier_material(&decode(confirmed.clone()))
        .unwrap();
    assert_eq!(
        db.write_supplier_material(&decode(confirmed)).unwrap(),
        used
    );
    assert_eq!(history(db, used.event_id)[0]["shortageConfirmed"], true);
    assert_eq!(stock(db, f.tape)["quantity"]["quantity"], "-0.010001");
    assert!(matches!(
        db.preview_supplier_material(&decode(correction(FIRST, &purchase, None))),
        Err(Error::StockReconciliation(_))
    ));
    let prev = stock(db, f.tape)["stockRevision"].clone();
    let corrected = post(db, correction(SECOND, &consumed, Some(f.consume("0.5"))));
    assert_eq!(corrected.event_id, consumed.event_id);
    assert_eq!(stock(db, f.tape)["quantity"]["quantity"], "0.490000");
    assert!(matches!(db.write_opening_inventory(&decode(json!({"requestId":Uuid::new_v4(),"businessDate":FOURTH,
        "allowBackdate":true,"change":{"operation":"count","expectedStockRevision":prev,"reason":"Synthetic count",
        "count":count(f.tape,f.unit,"7.123456")}}))),Err(Error::StaleRevision)));
    let snapshot = db.create_snapshot().unwrap();
    post(db, correction(THIRD, &used, None));
    let balance = stock(db, f.tape);
    assert_eq!(balance["quantity"]["quantity"], "3.505001");
    db.write_opening_inventory(&decode(json!({"requestId":Uuid::new_v4(),"businessDate":FOURTH,
        "allowBackdate":true,"change":{"operation":"count","expectedStockRevision":balance["stockRevision"],"reason":"Synthetic count",
        "count":count(f.tape,f.unit,"7.123456")}}))).unwrap();
    assert_eq!(stock(db, f.tape)["quantity"]["quantity"], "7.123456");
    db.restore_snapshot(&snapshot.name).unwrap();
    assert_eq!(stock(db, f.tape)["quantity"]["quantity"], "0.490000");
    assert_eq!(history(db, used.event_id).len(), 1);
    drop(f.db);
    let reopened = Database::open(f.dir.path()).unwrap();
    assert_eq!(stock(&reopened, f.tape)["quantity"]["quantity"], "0.490000");
}

#[test]
fn ac03_ac15_ac16_m10_manual_validation_retry_and_late_rollback() {
    let f = Fixture::new();
    let supplier = f.supplier;
    let older = post(
        &f.db,
        draft(FIRST, f.purchase("80", vec![f.line(f.tape, "4")])),
    );
    let recent = post(
        &f.db,
        draft(SECOND, f.purchase("50", vec![f.line(f.paper, "3")])),
    );
    let foreign = create(
        &f.db,
        json!({"kind":"supplier","name":"Other synthetic","supplierType":"individual"}),
    );
    let foreign_due = post(
        &f.db,
        draft(
            FIRST,
            json!({"kind":"purchase","supplierId":foreign,
        "pricing":{"mode":"totalOnly","total":"100"},"lines":[f.line(f.paper,"1")]}),
        ),
    );
    let db = Arc::new(f.db);
    let manual = |id, amount| {
        payment(
            supplier,
            "30",
            json!({"mode":"manual","allocations":[{"obligationId":id,"amount":amount}]}),
        )
    };
    for invalid in [
        manual(recent.event_id, "29"),
        manual(recent.event_id, "31"),
        manual(foreign_due.event_id, "30"),
    ] {
        assert!(matches!(
            db.preview_supplier_material(&decode(draft(THIRD, invalid))),
            Err(Error::InvalidInput(_))
        ));
    }
    assert!(matches!(
        db.preview_supplier_material(&decode(draft(FIRST, manual(recent.event_id, "30")))),
        Err(Error::InvalidInput(_))
    ));
    let input = request(&db, draft(THIRD, manual(recent.event_id, "30")), false);
    let stale = request(&db, draft(FOURTH, fifo(supplier, "10")), false);
    let barrier = Arc::new(Barrier::new(2));
    std::thread::scope(|scope| {
        let one = scope.spawn(|| {
            barrier.wait();
            db.write_supplier_material(&decode(input.clone())).unwrap()
        });
        barrier.wait();
        let posted = db.write_supplier_material(&decode(input.clone())).unwrap();
        assert_eq!(posted, one.join().unwrap());
        let rows = history(&db, posted.event_id);
        assert_eq!(
            rows[0]["allocations"][0]["obligationId"],
            json!(recent.event_id)
        );
        assert_eq!(rows[0]["method"], "Cash");
        let mut conflict = input.clone();
        conflict["draft"]["change"]["transaction"]["amount"] = json!("31");
        assert!(matches!(
            db.write_supplier_material(&decode(conflict)),
            Err(Error::RequestConflict)
        ));
        let revised = post(&db, correction(THIRD, &posted, Some(fifo(supplier, "35"))));
        assert_eq!(
            history(&db, revised.event_id)[0]["allocations"][0]["obligationId"],
            json!(older.event_id)
        );
        post(&db, correction(THIRD, &revised, None));
    });
    expected_balance(&db, supplier, None, "130.00", "0.00", "0.00");
    assert!(matches!(
        db.write_supplier_material(&decode(stale)),
        Err(Error::StaleRevision)
    ));
    let input = request(&db, draft(FOURTH, fifo(supplier, "30")), false);
    let revision = db.status().unwrap().data_revision;
    let conn = Connection::open(f.dir.path().join("erp.sqlite3")).unwrap();
    conn.execute_batch(
        "CREATE TRIGGER synthetic_failure BEFORE INSERT ON supplier_allocations
        BEGIN SELECT RAISE(ABORT,'Late synthetic failure'); END;",
    )
    .unwrap();
    assert!(matches!(
        db.write_supplier_material(&decode(input.clone())),
        Err(Error::Sql(_))
    ));
    assert_eq!(db.status().unwrap().data_revision, revision);
    assert_eq!(
        conn.query_row(
            "SELECT last_number FROM reference_counters WHERE prefix = 'SPAY'",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        1
    );
    conn.execute_batch("DROP TRIGGER synthetic_failure;")
        .unwrap();
    assert!(
        db.write_supplier_material(&decode(input))
            .unwrap()
            .reference
            .ends_with("/0002")
    );
    let good = db.create_snapshot().unwrap();
    let latest = post(&db, draft(FOURTH, fifo(supplier, "1")));
    let bad = db.create_snapshot().unwrap();
    let image = Connection::open(f.dir.path().join("backups").join(&bad.name)).unwrap();
    let trigger: String = image
        .query_row(
            "SELECT sql FROM sqlite_schema WHERE name='supplier_allocation_no_update'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    image.execute_batch("DROP TRIGGER supplier_allocation_no_update; UPDATE supplier_allocations SET amount_paisa = amount_paisa - 1 WHERE revision = (SELECT max(revision) FROM supplier_allocations);").unwrap();
    image.execute_batch(&trigger).unwrap();
    drop(image);
    let active = db.status().unwrap().data_revision;
    assert!(matches!(
        db.restore_snapshot(&bad.name),
        Err(Error::InvalidSnapshot)
    ));
    assert_eq!(db.status().unwrap().data_revision, active);
    db.restore_snapshot(&good.name).unwrap();
    assert!(history(&db, latest.event_id).is_empty());
}

#[test]
fn ac07_ac16_m10_cartons_and_legacy_margin_share_the_existing_projections() {
    let f = Fixture::new();
    let db = &f.db;
    let article = create(
        db,
        json!({"kind":"article","articleNumber":"Synthetic boxed","sizeRange":"39–43",
        "productionCost":"10","sellingPrice":"20"}),
    );
    let colour = create(
        db,
        json!({"kind":"colour","articleId":article,"name":"Synthetic white"}),
    );
    let finances = || value(db.wage_financial_summary(decode(json!({}))).unwrap());
    let before = finances();
    let buying = post(
        db,
        draft(
            FIRST,
            f.purchase(
                "10",
                vec![
                    json!({"materialId":BOXED,"unitId":CARTON,"quantity":"2"}),
                    json!({"materialId":LOOSE,"unitId":CARTON,"quantity":"3"}),
                ],
            ),
        ),
    );
    db.write_production(&decode(json!({"requestId":Uuid::new_v4(),"expectedDataRevision":db.status().unwrap().data_revision,
        "allowBackdate":true,"draft":{"department":"shoe","businessDate":SECOND,"change":{"operation":"post",
            "lines":[{"articleId":article,"colourId":colour,"pairs":"40"}]}}}))).unwrap();
    assert_eq!(stock(db, BOXED)["quantity"]["quantity"], "0.000000");
    assert_eq!(stock(db, LOOSE)["quantity"]["quantity"], "3.000000");
    assert!(matches!(
        db.preview_supplier_material(&decode(correction(FIRST, &buying, None))),
        Err(Error::StockReconciliation(_))
    ));
    post(db, draft(THIRD, fifo(f.supplier, "10")));
    assert_eq!(finances(), before);
    assert_eq!(db.create_snapshot().unwrap().schema_version, 22);
}

#[test]
fn ac03_m10e_second_purchase_line_failure_rolls_back_stock_payable_and_counter() {
    let f = Fixture::new();
    let db = &f.db;
    let before_revision = db.status().unwrap().data_revision;
    let input = request(
        db,
        draft(
            FIRST,
            f.purchase("25", vec![f.line(f.tape, "2"), f.line(f.paper, "3")]),
        ),
        false,
    );
    let file = Connection::open(f.dir.path().join("erp.sqlite3")).unwrap();
    file.execute_batch(
        "CREATE TRIGGER fail_second_purchase_line BEFORE INSERT ON material_transaction_lines
         WHEN NEW.position = 1 BEGIN SELECT RAISE(ABORT, 'synthetic late line failure'); END;",
    )
    .unwrap();
    assert!(matches!(
        db.write_supplier_material(&decode(input.clone())),
        Err(Error::Sql(_))
    ));
    assert_eq!(db.status().unwrap().data_revision, before_revision);
    for table in [
        "supplier_material_writes",
        "material_transaction_lines",
        "posted_events",
    ] {
        assert_eq!(
            file.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            0
        );
    }
    assert_eq!(
        file.query_row(
            "SELECT count(*) FROM reference_counters WHERE prefix = 'MPUR'",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        0
    );
    assert_eq!(
        file.query_row(
            "SELECT count(*) FROM write_requests WHERE request_id = ?1",
            [input["requestId"].as_str().unwrap()],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        0
    );
    expected_balance(db, f.supplier, None, "0.00", "0.00", "0.00");
    assert_eq!(stock(db, f.tape)["quantity"]["quantity"], "0.000000");
    assert_eq!(stock(db, f.paper)["quantity"]["quantity"], "0.000000");

    file.execute_batch("DROP TRIGGER fail_second_purchase_line")
        .unwrap();
    let posted = db.write_supplier_material(&decode(input.clone())).unwrap();
    assert!(posted.reference.ends_with("/0001"));
    assert_eq!(db.write_supplier_material(&decode(input)).unwrap(), posted);
    assert_eq!(stock(db, f.tape)["quantity"]["quantity"], "2.000000");
    assert_eq!(stock(db, f.paper)["quantity"]["quantity"], "3.000000");
    expected_balance(db, f.supplier, None, "25.00", "0.00", "0.00");
}

#[test]
fn ac15_m10e_complete_supplier_and_stock_history_survives_restore_and_restart() {
    let f = Fixture::new();
    let db = &f.db;
    f.opening(vec![
        json!({"kind":"supplier","supplierId":f.supplier,"amount":"100"}),
        json!({"kind":"stock","count":count(f.tape,f.unit,"1.25")}),
    ]);
    let first = post(
        db,
        draft(
            FIRST,
            f.purchase("25", vec![f.line(f.tape, "2"), f.line(f.paper, "0.1")]),
        ),
    );
    let cash = post(db, draft(SECOND, fifo(f.supplier, "150")));
    let later = post(
        db,
        draft(THIRD, f.purchase("30", vec![f.line(f.paper, "0.2")])),
    );
    let application = post(
        db,
        draft(
            THIRD,
            json!({"kind":"advanceApplication","supplierId":f.supplier,
        "paymentId":cash.event_id,"purchaseId":later.event_id,"amount":"25"}),
        ),
    );
    let use_posting = db
        .write_supplier_material(&decode(request(
            db,
            draft(FOURTH, f.consume("3.250001")),
            true,
        )))
        .unwrap();
    db.write_opening_inventory(&decode(json!({
        "requestId":Uuid::new_v4(), "businessDate":"2026-07-23","allowBackdate":true,
        "change":{"operation":"count","expectedStockRevision":use_posting.revision,
            "reason":"Synthetic observed count","count":count(f.tape,f.unit,"1.125")}
    })))
    .unwrap();

    let assert_restored = |db: &Database| {
        expected_balance(db, f.supplier, None, "5.00", "0.00", "150.00");
        assert_eq!(stock(db, f.tape)["quantity"]["quantity"], "1.125000");
        assert_eq!(stock(db, f.paper)["quantity"]["quantity"], "0.300000");
        let row = &history(db, application.event_id)[0];
        assert_eq!(row["allocations"][0]["paymentRevision"], cash.revision);
        assert_eq!(row["allocations"][0]["obligationRevision"], later.revision);
        assert_eq!(row["source"]["businessDate"], THIRD);
        assert_eq!(
            history(db, first.event_id)[0]["lines"][1]["lineAmount"],
            Value::Null
        );
        assert_eq!(
            history(db, use_posting.event_id)[0]["shortageConfirmed"],
            true
        );
    };
    assert_restored(db);
    let tape_before = stock(db, f.tape);
    let snapshot = db.create_snapshot().unwrap();
    let backups = f.dir.path().join("backups");
    let source = backups.join(&snapshot.name);
    let image = Connection::open(&source).unwrap();
    let counted: (i64, i64) = image.query_row(
        "SELECT previous_material_millionths, material_millionths FROM inventory_movements WHERE kind = 'count'",
        [], |row| Ok((row.get(0)?, row.get(1)?)),
    ).unwrap();
    assert_eq!(counted, (-1, 1_125_000));
    drop(image);

    let subsequent = post(db, draft("2026-07-24", fifo(f.supplier, "5")));
    let current_revision = db.status().unwrap().data_revision;
    for (trigger, change) in [
        ("material_transaction_line_no_update",
         "UPDATE material_transaction_lines SET unit_price_paisa = 1, line_amount_paisa = 1
          WHERE revision = (SELECT min(revision) FROM material_transaction_lines)"),
        ("supplier_material_no_update",
         "UPDATE supplier_material_writes SET request = json_set(request, '$.confirmShortage', json('false'))
          WHERE kind = 'consumption'"),
    ] {
        let bad = format!("erp-v0022-r{}-{}.sqlite3", snapshot.data_revision, Uuid::new_v4());
        std::fs::copy(&source, backups.join(&bad)).unwrap();
        let image = Connection::open(backups.join(&bad)).unwrap();
        let sql: String = image.query_row(
            "SELECT sql FROM sqlite_schema WHERE name = ?1", [trigger], |row| row.get(0),
        ).unwrap();
        image.execute_batch(&format!("DROP TRIGGER {trigger}; {change}; {sql}")).unwrap();
        assert_eq!(image.query_row("PRAGMA integrity_check", [], |row| row.get::<_, String>(0)).unwrap(), "ok");
        assert_eq!(image.query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |row| row.get::<_, i64>(0)).unwrap(), 0);
        drop(image);
        assert!(matches!(db.restore_snapshot(&bad), Err(Error::InvalidSnapshot)));
        assert_eq!(db.status().unwrap().data_revision, current_revision);
        expected_balance(db, f.supplier, None, "0.00", "0.00", "155.00");
    }

    db.restore_snapshot(&snapshot.name).unwrap();
    assert_eq!(db.status().unwrap().data_revision, snapshot.data_revision);
    assert_restored(db);
    assert_eq!(stock(db, f.tape), tape_before);
    assert!(history(db, subsequent.event_id).is_empty());
    let live = Connection::open_with_flags(
        f.dir.path().join("erp.sqlite3"),
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    )
    .unwrap();
    live.execute("ATTACH DATABASE ?1 AS expected", [source.to_str().unwrap()])
        .unwrap();
    for table in [
        "supplier_material_writes",
        "material_transaction_lines",
        "supplier_allocations",
        "inventory_movements",
    ] {
        let matches: bool = live
            .query_row(
                &format!(
            "SELECT NOT EXISTS (SELECT * FROM main.{table} EXCEPT SELECT * FROM expected.{table})
                AND NOT EXISTS (SELECT * FROM expected.{table} EXCEPT SELECT * FROM main.{table})"
        ),
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert!(matches, "Restored {table} must match the snapshot");
    }
    drop(live);
    drop(f.db);
    let db = Database::open(f.dir.path()).unwrap();
    assert_restored(&db);
    let next = post(&db, draft("2026-07-24", fifo(f.supplier, "5")));
    assert!(
        next.reference.ends_with("/0003"),
        "Restore must retain the issued payment counter"
    );
}

#[test]
fn ac17_material_report_movement_can_exceed_the_balance_range() {
    let f = Fixture::new();
    let amount = "9223372036854.775807";
    f.opening(vec![json!({
        "kind":"stock","count":count(f.tape, f.unit, amount)
    })]);
    post(&f.db, draft(FIRST, f.consume(amount)));
    f.db.write_supplier_material(&decode(request(
        &f.db,
        draft(SECOND, f.consume(amount)),
        true,
    )))
    .unwrap();
    let report = value(
        f.db.reporting_inventory_ledger(decode(json!({
            "target":{"kind":"material","materialId":f.tape},
            "period":{"mode":"range","fromDate":FIRST,"throughDate":SECOND}
        })))
        .unwrap(),
    );
    let window = &report["data"]["window"];
    assert_eq!(window["broughtForward"]["quantity"], amount);
    assert_eq!(
        window["periodMovement"]["quantity"],
        "-18446744073709.551614"
    );
    assert_eq!(
        window["closing"]["quantity"]["quantity"],
        "-9223372036854.775807"
    );
    let summary = value(
        f.db.reporting_summary(decode(json!({"mode":"all"})))
            .unwrap(),
    );
    let level = &summary["data"]["materialStock"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["level"]["materialId"] == json!(f.tape))
        .unwrap()["level"];
    assert_eq!(level["negative"], true);
    assert_eq!(level["belowMinimum"], true);
}
