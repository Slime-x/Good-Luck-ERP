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
    pub waived: Money,
    pub method: Option<String>,
    pub settlement: bool,
}

pub(super) fn list(db: &Connection, input: ReceiptHistoryQuery) -> Result<Vec<ReceiptHistoryRow>> {
    input.validate()?;
    let mut query = db.prepare(
        "SELECT e.event_id, e.reference, a.business_date, r.customer_id, c.name,
            r.cash_paisa, r.method, r.mode = 'settlement',
            (SELECT coalesce(sum(waiver_paisa), 0) FROM customer_allocations WHERE revision = r.revision)
         FROM customer_receipts AS r JOIN customers AS c ON c.id = r.customer_id
         JOIN audit_log AS a USING (revision) JOIN posted_events AS e USING (event_id)
         WHERE (?1 IS NULL OR r.customer_id = ?1)
            AND (?2 IS NULL OR a.business_date >= ?2) AND (?3 IS NULL OR a.business_date <= ?3)
         ORDER BY a.business_date DESC, e.sequence DESC",
    )?;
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
            method: row.get(6)?,
            settlement: row.get(7)?,
            waived: Money::from_paisa(row.get(8)?),
        });
    }
    Ok(history)
}
