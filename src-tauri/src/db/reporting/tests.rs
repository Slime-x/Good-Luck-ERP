use super::*;
use serde_json::json;
use tempfile::tempdir;
use uuid::Uuid;

#[test]
fn ac17_reports_pin_a_read_only_snapshot_even_during_a_write() {
    let dir = tempdir().unwrap();
    let db = Database::open(dir.path()).unwrap();
    let prior = db.status().unwrap();
    let snapshot = db
        .report(ReportPeriod::All, |view, at, _| {
            assert!(
                view.execute("UPDATE data_state SET revision = 999", [])
                    .is_err()
            );
            // The app writer can commit while a WAL report holds the old read view.
            db.change_fiscal_policy(Uuid::new_v4(), 1, 5, 1)?;
            let same_snapshot = latest_policy(view)?;
            assert_eq!(same_snapshot, (1, 4, 1));
            assert_eq!(revision(view)?, at);
            Ok(same_snapshot.0)
        })
        .unwrap();
    assert_eq!(snapshot.contract_version, 1);
    assert_eq!(snapshot.schema_version, 22);
    assert_eq!(snapshot.data_revision, prior.data_revision);
    assert_eq!(snapshot.data, 1);
    assert_ne!(db.status().unwrap().data_revision, snapshot.data_revision);
    assert_eq!(db.fiscal_policy().unwrap().start_month, 5);
}

#[test]
fn ac02_ac17_reports_resolve_fiscal_boundaries_from_the_snapshot_policy() {
    let dir = tempdir().unwrap();
    let db = Database::open(dir.path()).unwrap();
    let fiscal = || ReportPeriod::FiscalYear {
        start_year_bs: 2082,
        through_date: None,
    };
    let standard = db.reporting_summary(fiscal()).unwrap();
    assert_eq!(standard.from_dates.unwrap().bs, "2082-04-01");
    assert_eq!(standard.through_dates.unwrap().ad, "2026-07-16");
    assert_eq!(standard.period.fiscal_year.unwrap().policy.version, "1");
    assert!(standard.data.customers.is_empty());
    assert!(standard.data.suppliers.is_empty());
    assert!(standard.data.finished_stock.is_empty());
    assert_eq!(standard.data.regions.len(), 4);
    assert_eq!(standard.data.customer_activity.dispatch_revenue.paisa(), 0);
    assert_eq!(standard.data.financial.payments.packing.paisa(), 0);

    db.change_fiscal_policy(Uuid::new_v4(), 1, 5, 2).unwrap();
    let custom = db.reporting_summary(fiscal()).unwrap();
    assert_eq!(custom.from_dates.unwrap().bs, "2082-05-02");
    assert_eq!(custom.through_dates.unwrap().bs, "2083-05-01");
    assert_eq!(custom.period.fiscal_year.unwrap().policy.version, "2");
    assert!(matches!(
        db.reporting_summary(ReportPeriod::FiscalYear {
            start_year_bs: 2083,
            through_date: None,
        }),
        Err(Error::DateOutOfRange)
    ));
    assert!(matches!(
        db.reporting_summary(
            serde_json::from_value(json!({
                "mode":"range", "fromDate":"2026-07-19", "throughDate":"2026-07-18"
            }))
            .unwrap()
        ),
        Err(Error::InvalidInput(_))
    ));
    let fiscal_to_date = db
        .reporting_summary(
            serde_json::from_value(json!({
                "mode":"fiscalYear", "startYearBs":2083, "throughDate":"2026-12-20"
            }))
            .unwrap(),
        )
        .unwrap();
    assert_eq!(fiscal_to_date.from_dates.unwrap().bs, "2083-05-02");
    assert_eq!(fiscal_to_date.through_dates.unwrap().ad, "2026-12-20");
    assert!(matches!(
        db.reporting_summary(
            serde_json::from_value(json!({
                "mode":"fiscalYear", "startYearBs":2083, "throughDate":"2026-07-18"
            }))
            .unwrap()
        ),
        Err(Error::InvalidInput(_))
    ));
    assert!(matches!(
        db.reporting_summary(ReportPeriod::ToCurrent),
        Err(Error::InvalidInput(_))
    ));
}

#[test]
fn ac17_current_fiscal_year_uses_the_policy_of_the_reporting_snapshot() {
    let dir = tempdir().unwrap();
    let db = Database::open(dir.path()).unwrap();
    let today = || ReportPeriod::FiscalToDate {
        through_date: "2026-07-25".parse().unwrap(),
    };
    let first = db.reporting_summary(today()).unwrap();
    assert_eq!(first.from_dates.unwrap().ad, "2026-07-17");
    // This boundary moves July 25 into the previous fiscal year.
    db.change_fiscal_policy(Uuid::new_v4(), 1, 5, 2).unwrap();
    let second = db.reporting_summary(today()).unwrap();
    assert_eq!(second.from_dates.unwrap().bs, "2082-05-02");
    let fiscal = second.period.fiscal_year.unwrap();
    assert_eq!(
        (fiscal.start_year_bs, fiscal.policy.version.as_str()),
        (2082, "2")
    );
    assert_ne!(first.data_revision, second.data_revision);
}

#[test]
fn ac17_global_ledgers_share_resolved_fiscal_bounds_and_revision() {
    use super::global::{GlobalLedger, GlobalLedgerQuery, LedgerView};

    let dir = tempdir().unwrap();
    let db = Database::open(dir.path()).unwrap();
    for view in [
        LedgerView::Sales,
        LedgerView::CustomerActivity,
        LedgerView::SupplierTransactions,
        LedgerView::Shoes,
        LedgerView::Uppers,
        LedgerView::WagePayments,
        LedgerView::WageSettlements,
    ] {
        let report = db
            .reporting_global_ledger(GlobalLedgerQuery {
                view,
                period: ReportPeriod::FiscalYear {
                    start_year_bs: 2082,
                    through_date: None,
                },
            })
            .unwrap();
        assert_eq!(report.from_dates.unwrap().bs, "2082-04-01");
        assert_eq!(report.data_revision, db.status().unwrap().data_revision);
        assert!(match report.data {
            GlobalLedger::Sales(rows) => rows.is_empty(),
            GlobalLedger::CustomerActivity(rows) => rows.is_empty(),
            GlobalLedger::SupplierTransactions(rows) => rows.is_empty(),
            GlobalLedger::Production(data) => data.records.is_empty(),
            GlobalLedger::WagePayments(rows) => rows.is_empty(),
            GlobalLedger::WageSettlements(rows) => rows.is_empty(),
        });
    }
}
