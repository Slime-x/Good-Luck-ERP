use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use crate::{
    Result,
    db::{
        accounting::{self, ActivityRow},
        dispatch::{DispatchHistoryRow, DispatchRange, history as sales},
        production::{Department, ProductionHistory, ProductionQuery, history as production},
        suppliers::{SupplierMaterialRecord, TransactionQuery, records},
        wages::{
            PaymentHistoryQuery, PaymentHistoryRow, SettlementSummary, WageDepartment, WagePeriod,
            WagePeriodQuery, history as wages,
        },
    },
};

use super::{Database, ReportBounds, ReportPeriod, ReportSnapshot, accounts};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LedgerView {
    Sales,
    CustomerActivity,
    SupplierTransactions,
    Shoes,
    Uppers,
    WagePayments,
    PackingPayments,
    WageSettlements,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GlobalLedgerQuery {
    pub view: LedgerView,
    pub period: ReportPeriod,
}

#[derive(Serialize)]
#[serde(tag = "kind", content = "rows", rename_all = "camelCase")]
pub enum GlobalLedger {
    Sales(Vec<DispatchHistoryRow>),
    CustomerActivity(Vec<CustomerActivity>),
    SupplierTransactions(Vec<NamedSupplierTransaction>),
    Production(ProductionHistory),
    WagePayments(Vec<PaymentHistoryRow>),
    WageSettlements(Vec<WageCoverage>),
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomerActivity {
    pub customer_name: String,
    pub customer_id: uuid::Uuid,
    pub entries: Vec<ActivityRow>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NamedSupplierTransaction {
    #[serde(flatten)]
    pub transaction: SupplierMaterialRecord,
    pub supplier_name: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WageCoverage {
    #[serde(flatten)]
    pub settlement: SettlementSummary,
    pub department: Department,
    pub production_records: usize,
    pub covered_pairs: String,
}

pub(in crate::db) fn read(
    db: &Connection,
    bounds: &ReportBounds,
    view: LedgerView,
) -> Result<GlobalLedger> {
    let from_date = bounds.from_date.map(|date| date.to_string());
    let through_date = bounds.through_date.map(|date| date.to_string());
    let wage_period = WagePeriod {
        from_date: bounds.from_date,
        through_date: bounds.through_date,
    };
    Ok(match view {
        LedgerView::Sales => GlobalLedger::Sales(sales::list(
            db,
            DispatchRange {
                from_date,
                through_date,
            },
            None,
        )?),
        LedgerView::CustomerActivity => {
            let mut query = db.prepare(accounts::CUSTOMERS)?;
            let mut customers = Vec::new();
            for customer in query.query_map([], accounts::customer_identity)? {
                let customer = customer?;
                let entries =
                    accounting::activity_rows(db, accounts::customer_query(customer.id, bounds))?;
                if !entries.is_empty() {
                    customers.push(CustomerActivity {
                        customer_name: customer.name,
                        customer_id: customer.id,
                        entries,
                    });
                }
            }
            GlobalLedger::CustomerActivity(customers)
        }
        LedgerView::SupplierTransactions => {
            let mut query = db.prepare("SELECT id, name FROM suppliers")?;
            let names = query
                .query_map([], |row| {
                    Ok((
                        super::super::opening_inventory::uuid_column(row, 0)?,
                        row.get::<_, String>(1)?,
                    ))
                })?
                .collect::<rusqlite::Result<HashMap<_, _>>>()?;
            let transactions = records::transaction_history(
                db,
                TransactionQuery {
                    event_id: None,
                    supplier_id: None,
                    kind: None,
                    from_date: bounds.from_date,
                    through_date: bounds.through_date,
                    include_history: false,
                },
            )?;
            GlobalLedger::SupplierTransactions(
                transactions
                    .into_iter()
                    .map(|transaction| NamedSupplierTransaction {
                        supplier_name: transaction
                            .supplier_id
                            .and_then(|id| names.get(&id).cloned()),
                        transaction,
                    })
                    .collect(),
            )
        }
        LedgerView::Shoes | LedgerView::Uppers => GlobalLedger::Production(production::read(
            db,
            ProductionQuery {
                department: if matches!(view, LedgerView::Shoes) {
                    Department::Shoe
                } else {
                    Department::Upper
                },
                from_date,
                through_date,
                article_id: None,
                colour_id: None,
                event_id: None,
                include_history: false,
            },
        )?),
        LedgerView::WagePayments | LedgerView::PackingPayments => {
            let mut rows = Vec::new();
            let departments: &[WageDepartment] = if matches!(view, LedgerView::PackingPayments) {
                &[WageDepartment::Packing]
            } else {
                &[
                    WageDepartment::Shoe,
                    WageDepartment::Upper,
                    WageDepartment::Packing,
                ]
            };
            for &department in departments {
                rows.extend(wages::payment_history(
                    db,
                    PaymentHistoryQuery {
                        department,
                        period: wage_period.clone(),
                    },
                )?);
            }
            GlobalLedger::WagePayments(rows)
        }
        LedgerView::WageSettlements => {
            let mut coverage = HashMap::<String, (usize, i128)>::new();
            let mut query = db.prepare(
                "SELECT c.settlement_revision, p.total_pairs
                 FROM wage_settlement_coverage AS c JOIN production_writes AS p ON p.revision = c.production_revision
                 JOIN audit_log AS a ON a.revision = c.settlement_revision
                 WHERE (?1 IS NULL OR a.business_date >= ?1) AND (?2 IS NULL OR a.business_date <= ?2)",
            )?;
            let mut details = query.query(rusqlite::params![from_date, through_date])?;
            while let Some(row) = details.next()? {
                let revision = row.get::<_, i64>(0)?.to_string();
                let (records, pairs) = coverage.entry(revision).or_default();
                *records += 1;
                *pairs += i128::from(row.get::<_, i64>(1)?);
            }
            let mut rows = Vec::new();
            for department in [Department::Shoe, Department::Upper] {
                for settlement in wages::settlement_history(
                    db,
                    WagePeriodQuery {
                        department,
                        period: wage_period.clone(),
                    },
                )? {
                    let (production_records, pairs) = coverage
                        .remove(&settlement.source.posting.revision)
                        .ok_or(crate::Error::Storage)?;
                    rows.push(WageCoverage {
                        settlement,
                        department,
                        production_records,
                        covered_pairs: pairs.to_string(),
                    });
                }
            }
            GlobalLedger::WageSettlements(rows)
        }
    })
}

impl Database {
    pub fn reporting_global_ledger(
        &self,
        input: GlobalLedgerQuery,
    ) -> Result<ReportSnapshot<GlobalLedger>> {
        self.report(input.period, |db, _, bounds| read(db, bounds, input.view))
    }
}
