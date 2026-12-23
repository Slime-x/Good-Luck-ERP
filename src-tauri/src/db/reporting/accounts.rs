use rusqlite::{Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{Error, Result, values::MoneyTotal};

use super::{ReportBounds, ReportPeriod};
use crate::db::{
    accounting::{self, Balance, CustomerLedger, CustomerLedgerQuery, PeriodSums, PeriodTotals},
    master::Region,
    opening_inventory::{optional_uuid_column, uuid_column},
    suppliers::ledger::{self, SupplierActivity},
};

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountWindow {
    pub current: Balance,
    pub brought_forward: Balance,
    pub period_movement: Balance,
    pub closing: Balance,
}

impl AccountWindow {
    fn new(current: Balance, brought_forward: Balance, closing: Balance) -> Self {
        Self {
            current,
            brought_forward,
            period_movement: Balance::from_paisa(
                closing.outstanding.paisa() - brought_forward.outstanding.paisa(),
                closing.advance.paisa() - brought_forward.advance.paisa(),
            ),
            closing,
        }
    }

    fn add(self, other: Self) -> Self {
        let sum = |lhs: Balance, rhs: Balance| {
            Balance::from_paisa(
                lhs.outstanding.paisa() + rhs.outstanding.paisa(),
                lhs.advance.paisa() + rhs.advance.paisa(),
            )
        };
        Self::new(
            sum(self.current, other.current),
            sum(self.brought_forward, other.brought_forward),
            sum(self.closing, other.closing),
        )
    }
}

impl Default for AccountWindow {
    fn default() -> Self {
        let zero = Balance::from_paisa(0, 0);
        Self::new(zero, zero, zero)
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CollectionLocation {
    pub id: Uuid,
    pub name: String,
    pub region: Region,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomerIdentity {
    pub id: Uuid,
    pub name: String,
    pub archived: bool,
    pub collection_location: CollectionLocation,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SupplierIdentity {
    pub id: Uuid,
    pub name: String,
    pub archived: bool,
    pub location_id: Option<Uuid>,
    pub location_name: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomerRow {
    pub customer: CustomerIdentity,
    pub balances: AccountWindow,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SupplierRow {
    pub supplier: SupplierIdentity,
    pub balances: AccountWindow,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RegionRow {
    pub region: Region,
    pub balances: AccountWindow,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CustomerReportQuery {
    pub customer_id: Uuid,
    pub period: ReportPeriod,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomerReport {
    pub customer: CustomerIdentity,
    pub balances: AccountWindow,
    pub start_event_id: Option<Uuid>,
    pub ledger: CustomerLedger,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SupplierReportQuery {
    pub supplier_id: Uuid,
    pub period: ReportPeriod,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SupplierReport {
    pub supplier: SupplierIdentity,
    pub balances: AccountWindow,
    pub purchases: MoneyTotal,
    pub actual_cash_paid: MoneyTotal,
    pub allocated: MoneyTotal,
    pub rows: Vec<SupplierActivity>,
}

pub(super) const CUSTOMERS: &str = "SELECT c.id, c.name, e.archived, l.id, l.name, l.region
     FROM customers AS c JOIN master_entities AS e USING (id)
     JOIN locations AS l ON l.id = c.collection_location_id";
const SUPPLIERS: &str = "SELECT s.id, s.name, e.archived, l.id, l.name
     FROM suppliers AS s JOIN master_entities AS e USING (id)
     LEFT JOIN locations AS l ON l.id = s.location_id";

pub(super) fn customer_identity(row: &Row<'_>) -> rusqlite::Result<CustomerIdentity> {
    let region = match row.get_ref(5)?.as_str()? {
        "east" => Region::East,
        "west" => Region::West,
        "others" => Region::Others,
        "notGiven" => Region::NotGiven,
        _ => return Err(rusqlite::Error::InvalidQuery),
    };
    Ok(CustomerIdentity {
        id: uuid_column(row, 0)?,
        name: row.get(1)?,
        archived: row.get(2)?,
        collection_location: CollectionLocation {
            id: uuid_column(row, 3)?,
            name: row.get(4)?,
            region,
        },
    })
}

fn supplier_identity(row: &Row<'_>) -> rusqlite::Result<SupplierIdentity> {
    Ok(SupplierIdentity {
        id: uuid_column(row, 0)?,
        name: row.get(1)?,
        archived: row.get(2)?,
        location_id: optional_uuid_column(row, 3)?,
        location_name: row.get(4)?,
    })
}

pub(super) fn customer_query(customer_id: Uuid, bounds: &ReportBounds) -> CustomerLedgerQuery {
    CustomerLedgerQuery {
        customer_id,
        from_date: bounds.from_date.map(|date| date.to_string()),
        through_date: bounds.through_date.map(|date| date.to_string()),
    }
}

pub(super) fn customer(
    db: &Connection,
    customer_id: Uuid,
    bounds: &mut ReportBounds,
    to_current: bool,
) -> Result<CustomerReport> {
    let customer = db
        .query_row(
            &format!("{CUSTOMERS} WHERE c.id = ?1"),
            [customer_id.to_string()],
            customer_identity,
        )
        .optional()?
        .ok_or(Error::InvalidInput("Choose an existing customer."))?;
    let (ledger, start_event_id) =
        accounting::read_report(db, customer_query(customer_id, bounds), to_current)?;
    if start_event_id.is_some() {
        bounds.from_date = Some(
            ledger
                .rows
                .first()
                .ok_or(Error::Storage)?
                .dates
                .ad
                .parse()?,
        );
    }
    let current = Balance::from_paisa(
        i128::from(ledger.lifetime.outstanding.paisa()),
        i128::from(ledger.lifetime.available_advance.paisa()),
    );
    let balances = AccountWindow::new(current, ledger.brought_forward, ledger.closing_balance);
    Ok(CustomerReport {
        customer,
        balances,
        start_event_id,
        ledger,
    })
}

pub(in crate::db) fn supplier(
    db: &Connection,
    supplier_id: Uuid,
    at: i64,
    bounds: &ReportBounds,
) -> Result<SupplierReport> {
    let supplier = db
        .query_row(
            &format!("{SUPPLIERS} WHERE s.id = ?1"),
            [supplier_id.to_string()],
            supplier_identity,
        )
        .optional()?
        .ok_or(Error::InvalidInput("Choose an existing supplier."))?;
    let from = bounds.from_date.map(|date| date.to_string());
    let through = bounds.through_date.map(|date| date.to_string());
    let period = ledger::report_period(
        db,
        supplier_id,
        at,
        from.as_deref(),
        through.as_deref(),
        true,
    )?;
    Ok(SupplierReport {
        supplier,
        balances: AccountWindow::new(period.current, period.brought_forward, period.closing),
        purchases: period.purchases,
        actual_cash_paid: period.actual_cash_paid,
        allocated: period.allocated,
        rows: period.rows,
    })
}

pub(super) struct AccountSummary {
    pub customer_balances: AccountWindow,
    pub supplier_balances: AccountWindow,
    pub customers: Vec<CustomerRow>,
    pub suppliers: Vec<SupplierRow>,
    pub regions: Vec<RegionRow>,
    pub customer_activity: PeriodTotals,
    pub supplier_purchases: MoneyTotal,
    pub actual_supplier_payments: MoneyTotal,
}

pub(super) fn summary(db: &Connection, at: i64, bounds: &ReportBounds) -> Result<AccountSummary> {
    let mut regions =
        [Region::East, Region::West, Region::Others, Region::NotGiven].map(|region| RegionRow {
            region,
            balances: AccountWindow::default(),
        });
    let (mut customer_balances, mut supplier_balances) =
        (AccountWindow::default(), AccountWindow::default());
    let mut totals = PeriodSums::default();
    let mut customers = Vec::new();
    let mut customer_query_stmt =
        db.prepare(&format!("{CUSTOMERS} ORDER BY c.name COLLATE NOCASE, c.id"))?;
    for customer in customer_query_stmt.query_map([], customer_identity)? {
        let customer = customer?;
        let activity = accounting::report_period(db, customer_query(customer.id, bounds))?;
        totals.add(activity.totals);
        let balances = AccountWindow::new(
            activity.current_balance,
            activity.brought_forward,
            activity.closing_balance,
        );
        let region = &mut regions[match customer.collection_location.region {
            Region::East => 0,
            Region::West => 1,
            Region::Others => 2,
            Region::NotGiven => 3,
        }];
        region.balances = region.balances.add(balances);
        customer_balances = customer_balances.add(balances);
        customers.push(CustomerRow { customer, balances });
    }

    let from = bounds.from_date.map(|date| date.to_string());
    let through = bounds.through_date.map(|date| date.to_string());
    let (mut purchases, mut cash) = (0_i128, 0_i128);
    let mut suppliers = Vec::new();
    let mut query = db.prepare(&format!("{SUPPLIERS} ORDER BY s.name COLLATE NOCASE, s.id"))?;
    for supplier in query.query_map([], supplier_identity)? {
        let supplier = supplier?;
        let period = ledger::report_period(
            db,
            supplier.id,
            at,
            from.as_deref(),
            through.as_deref(),
            false,
        )?;
        purchases += period.purchases.paisa();
        cash += period.actual_cash_paid.paisa();
        let balances = AccountWindow::new(period.current, period.brought_forward, period.closing);
        supplier_balances = supplier_balances.add(balances);
        suppliers.push(SupplierRow { supplier, balances });
    }

    Ok(AccountSummary {
        customer_balances,
        supplier_balances,
        customers,
        suppliers,
        regions: regions.into(),
        customer_activity: totals.into(),
        supplier_purchases: MoneyTotal::from_paisa(purchases),
        actual_supplier_payments: MoneyTotal::from_paisa(cash),
    })
}
