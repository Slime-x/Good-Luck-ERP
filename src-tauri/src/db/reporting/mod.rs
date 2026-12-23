mod accounts;
mod global;
mod inventory;
pub(super) use accounts::supplier as project_supplier;
pub use global::{GlobalLedger, GlobalLedgerQuery};
pub(super) use global::{LedgerView, read as project_ledger};

use rusqlite::{Connection, OpenFlags, TransactionBehavior};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    Error, Result,
    calendar::{BusinessDate, CalendarDates},
    values::{MoneyTotal, Pairs},
};

use super::{
    DATABASE_FILE, Database, FiscalPolicy,
    accounting::PeriodTotals,
    migration, open_connection,
    production::Department,
    revision,
    wages::{DepartmentCash, DepartmentSummary, FinancialSummary, WagePeriod},
    write::latest_policy,
};

pub use accounts::{
    AccountWindow, CustomerReport, CustomerReportQuery, CustomerRow, RegionRow, SupplierReport,
    SupplierReportQuery, SupplierRow,
};
pub use inventory::{
    FinishedStockRow, InventoryReport, InventoryReportQuery, InventoryReportTarget,
    MaterialStockRow,
};

const CONTRACT_VERSION: u32 = 1;

#[derive(Debug, Deserialize)]
#[serde(
    tag = "mode",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum ReportPeriod {
    All,
    Range {
        from_date: Option<BusinessDate>,
        through_date: Option<BusinessDate>,
    },
    FiscalYear {
        start_year_bs: u32,
        through_date: Option<BusinessDate>,
    },
    FiscalToDate {
        through_date: BusinessDate,
    },
    ToCurrent,
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportBounds {
    pub from_date: Option<BusinessDate>,
    pub through_date: Option<BusinessDate>,
    pub fiscal_year: Option<FiscalYear>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FiscalYear {
    pub start_year_bs: u32,
    pub policy: FiscalPolicy,
}

impl ReportPeriod {
    fn resolve(self, connection: &Connection) -> Result<ReportBounds> {
        match self {
            Self::All => Ok(ReportBounds::default()),
            Self::Range {
                from_date,
                through_date,
            } => {
                if matches!((from_date, through_date), (Some(from), Some(through)) if from > through)
                {
                    return Err(Error::InvalidInput("The start date is after the end date."));
                }
                Ok(ReportBounds {
                    from_date,
                    through_date,
                    fiscal_year: None,
                })
            }
            Self::FiscalYear {
                start_year_bs,
                through_date,
            } => Self::fiscal_bounds(connection, Some(start_year_bs), through_date),
            Self::FiscalToDate { through_date } => {
                Self::fiscal_bounds(connection, None, Some(through_date))
            }
            Self::ToCurrent => Err(Error::InvalidInput(
                "Choose a customer account for To current.",
            )),
        }
    }
    fn fiscal_bounds(
        connection: &Connection,
        year: Option<u32>,
        through: Option<BusinessDate>,
    ) -> Result<ReportBounds> {
        let (version, start_month, start_day) = latest_policy(connection)?;
        let start_year_bs = match year {
            Some(year) => year,
            None => u32::try_from(
                through
                    .ok_or(Error::Storage)?
                    .fiscal_start_year(start_month, start_day)?,
            )
            .map_err(|_| Error::DateOutOfRange)?,
        };
        let (from, through) =
            BusinessDate::fiscal_period(start_year_bs, start_month, start_day, through)?;
        Ok(ReportBounds {
            from_date: Some(from),
            through_date: Some(through),
            fiscal_year: Some(FiscalYear {
                start_year_bs,
                policy: FiscalPolicy {
                    version: version.to_string(),
                    start_month,
                    start_day,
                },
            }),
        })
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportSnapshot<T> {
    pub contract_version: u32,
    pub schema_version: u32,
    pub data_revision: String,
    pub period: ReportBounds,
    pub from_dates: Option<CalendarDates>,
    pub through_dates: Option<CalendarDates>,
    pub data: T,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportSummary {
    pub customer_balances: AccountWindow,
    pub supplier_balances: AccountWindow,
    pub customers: Vec<CustomerRow>,
    pub suppliers: Vec<SupplierRow>,
    pub regions: Vec<RegionRow>,
    pub customer_activity: PeriodTotals,
    pub supplier_purchases: MoneyTotal,
    pub actual_supplier_payments: MoneyTotal,
    pub financial: FinancialSummary,
    pub shoes: ProductionTotals,
    pub uppers: ProductionTotals,
    pub finished_stock: Vec<FinishedStockRow>,
    pub material_stock: Vec<MaterialStockRow>,
    pub recent_activity: Vec<RecentActivity>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProductionTotals {
    pub total_pairs: Pairs,
    pub settled_pairs: Pairs,
    pub unpaid_pairs: Pairs,
    pub unpaid_days: usize,
}

impl From<DepartmentSummary> for ProductionTotals {
    fn from(summary: DepartmentSummary) -> Self {
        Self {
            total_pairs: summary.total_pairs,
            settled_pairs: summary.settled_pairs,
            unpaid_pairs: summary.unsettled_pairs,
            unpaid_days: summary.unsettled_days,
        }
    }
}

impl Database {
    pub fn reporting_summary(&self, period: ReportPeriod) -> Result<ReportSnapshot<ReportSummary>> {
        self.report(period, |db, at, bounds| project_summary(db, at, bounds))
    }

    pub fn reporting_customer_ledger(
        &self,
        input: CustomerReportQuery,
    ) -> Result<ReportSnapshot<CustomerReport>> {
        let to_current = matches!(input.period, ReportPeriod::ToCurrent);
        let period = if to_current {
            ReportPeriod::All
        } else {
            input.period
        };
        self.report(period, |db, _at, bounds| {
            accounts::customer(db, input.customer_id, bounds, to_current)
        })
    }

    pub fn reporting_supplier_ledger(
        &self,
        input: SupplierReportQuery,
    ) -> Result<ReportSnapshot<SupplierReport>> {
        self.report(input.period, |db, at, bounds| {
            accounts::supplier(db, input.supplier_id, at, bounds)
        })
    }

    pub fn reporting_inventory_ledger(
        &self,
        input: InventoryReportQuery,
    ) -> Result<ReportSnapshot<InventoryReport>> {
        self.report(input.period, |db, _at, bounds| {
            inventory::ledger(db, input.target, bounds)
        })
    }

    fn report<T>(
        &self,
        period: ReportPeriod,
        project: impl FnOnce(&Connection, i64, &mut ReportBounds) -> Result<T>,
    ) -> Result<ReportSnapshot<T>> {
        let mut connection = open_connection(
            &self.directory.join(DATABASE_FILE),
            OpenFlags::SQLITE_OPEN_READ_ONLY,
        )?;
        let view = connection.transaction_with_behavior(TransactionBehavior::Deferred)?;
        let at = revision(&view)?;
        let schema_version = migration::version(&view)?;
        let mut bounds = period.resolve(&view)?;
        let data = project(&view, at, &mut bounds)?;
        Ok(ReportSnapshot {
            contract_version: CONTRACT_VERSION,
            schema_version,
            data_revision: at.to_string(),
            from_dates: bounds.from_date.map(BusinessDate::calendars),
            through_dates: bounds.through_date.map(BusinessDate::calendars),
            period: bounds,
            data,
        })
    }
}

pub(super) fn project_summary(
    db: &Connection,
    at: i64,
    bounds: &ReportBounds,
) -> Result<ReportSummary> {
    let accounts = accounts::summary(db, at, bounds)?;
    let wage_period = WagePeriod {
        from_date: bounds.from_date,
        through_date: bounds.through_date,
    };
    let payments = DepartmentCash::read(db, &wage_period)?;
    let shoes = DepartmentSummary::read(db, Department::Shoe, &wage_period, at, &payments)?.into();
    let uppers =
        DepartmentSummary::read(db, Department::Upper, &wage_period, at, &payments)?.into();
    Ok(ReportSummary {
        customer_balances: accounts.customer_balances,
        supplier_balances: accounts.supplier_balances,
        customers: accounts.customers,
        suppliers: accounts.suppliers,
        regions: accounts.regions,
        financial: FinancialSummary::from_period(payments, &accounts.customer_activity),
        customer_activity: accounts.customer_activity,
        supplier_purchases: accounts.supplier_purchases,
        actual_supplier_payments: accounts.actual_supplier_payments,
        shoes,
        uppers,
        finished_stock: inventory::finished_stock(db)?,
        material_stock: inventory::material_stock(db)?,
        recent_activity: recent_activity(db)?,
    })
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecentActivity {
    pub event_id: Uuid,
    pub reference: String,
    pub prefix: String,
    pub action: String,
    pub dates: CalendarDates,
}

fn recent_activity(db: &Connection) -> Result<Vec<RecentActivity>> {
    let mut query = db.prepare(
        "SELECT e.event_id, e.reference, e.prefix, a.action, a.business_date
         FROM audit_log AS a JOIN posted_events AS e USING (event_id)
         WHERE e.prefix IN ('D','P','RET','REF','SHOE','UPPER','MPUR','SPAY','SADV','MUSE','WAGE','WSET','COUNT','OPEN','COR')
           AND a.revision = (SELECT max(revision) FROM audit_log WHERE event_id = e.event_id)
         ORDER BY a.business_date DESC, e.sequence DESC LIMIT 8",
    )?;
    let mut rows = query.query([])?;
    let mut activity = Vec::new();
    while let Some(row) = rows.next()? {
        activity.push(RecentActivity {
            event_id: super::opening_inventory::uuid_column(row, 0)?,
            reference: row.get(1)?,
            prefix: row.get(2)?,
            action: row.get(3)?,
            dates: row
                .get::<_, String>(4)?
                .parse::<BusinessDate>()?
                .calendars(),
        });
    }
    Ok(activity)
}

#[cfg(test)]
mod tests;
