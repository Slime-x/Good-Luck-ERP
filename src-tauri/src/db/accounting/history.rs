use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{BusinessDate, CalendarDates, Error, Result};
use crate::{db::opening_inventory::uuid_column, values::Money};

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReceiptHistoryQuery {
    pub customer_id: Option<Uuid>,
    pub from_date: Option<String>,
    pub through_date: Option<String>,
}

impl ReceiptHistoryQuery {
    pub(super) fn validate(&self) -> Result<()> {
        validate_range(self.from_date.as_deref(), self.through_date.as_deref())
    }
}

pub(super) fn validate_range(from: Option<&str>, through: Option<&str>) -> Result<()> {
    let from = from.map(str::parse::<BusinessDate>).transpose()?;
    let through = through.map(str::parse::<BusinessDate>).transpose()?;
    if matches!((from, through), (Some(from), Some(through)) if from > through) {
        return Err(Error::InvalidInput("The date range starts after it ends."));
    }
    Ok(())
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReceiptHistoryRow {
    pub event_id: Uuid,
    pub reference: String,
    pub dates: CalendarDates,
    pub customer_id: Uuid,
    pub customer_name: String,
    pub cash: Money,
    pub effective_cash: Money,
    pub financial_status: Option<&'static str>,
    pub waived: Money,
    pub method: Option<String>,
    pub settlement: bool,
}

pub(super) fn list(db: &Connection, input: ReceiptHistoryQuery) -> Result<Vec<ReceiptHistoryRow>> {
    input.validate()?;
    let allocations = super::ledger::allocations_relation(db)?;
    let correction = if crate::db::migration::version(db)? >= 10 {
        "LEFT JOIN customer_receipt_financial_corrections AS correction ON correction.revision = (
            SELECT max(revision) FROM customer_receipt_financial_corrections WHERE receipt_revision = r.revision
        )"
    } else {
        "LEFT JOIN (SELECT NULL AS cash_paisa, NULL AS is_void) AS correction ON 0"
    };
    let date = super::date_corrections::effective_date_expression(db, "a", "1")?;
    let mut query = db.prepare(&format!(
        "SELECT e.event_id, e.reference, {date} AS effective_date, r.customer_id, c.name,
            r.cash_paisa, m.method, r.mode = 'settlement',
            (SELECT coalesce(sum(waiver_paisa), 0) FROM {allocations} WHERE receipt_revision = r.revision),
            coalesce(correction.cash_paisa, r.cash_paisa), correction.is_void
         FROM customer_receipts AS r JOIN customers AS c ON c.id = r.customer_id
         JOIN audit_log AS a USING (revision) JOIN posted_events AS e USING (event_id)
         JOIN effective_customer_receipt_metadata AS m ON m.receipt_revision = r.revision
         {correction}
         WHERE (?1 IS NULL OR r.customer_id = ?1)
            AND (?2 IS NULL OR {date} >= ?2) AND (?3 IS NULL OR {date} <= ?3)
         ORDER BY effective_date DESC, e.sequence DESC",
    ))?;
    let mut rows = query.query(params![
        input.customer_id.map(|id| id.to_string()),
        input.from_date,
        input.through_date
    ])?;
    let mut history = Vec::new();
    while let Some(row) = rows.next()? {
        let date = row.get::<_, String>(2)?.parse::<BusinessDate>()?;
        history.push(ReceiptHistoryRow {
            event_id: uuid_column(row, 0)?,
            reference: row.get(1)?,
            dates: date.calendars(),
            customer_id: uuid_column(row, 3)?,
            customer_name: row.get(4)?,
            cash: Money::from_paisa(row.get(5)?),
            effective_cash: Money::from_paisa(row.get(9)?),
            financial_status: row
                .get::<_, Option<bool>>(10)?
                .map(|voided| if voided { "voided" } else { "corrected" }),
            method: row.get(6)?,
            settlement: row.get(7)?,
            waived: Money::from_paisa(row.get(8)?),
        });
    }
    Ok(history)
}
