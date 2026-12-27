use rusqlite::{OptionalExtension, params};
use serde::Serialize;
use uuid::Uuid;

use super::posting::{self, CustomerReturnWrite, ReturnIntake, ReturnLine};
use crate::{
    Error, Result,
    calendar::{BusinessDate, CalendarDates},
    db::{
        Database,
        accounting::return_effects::ReturnAccounting,
        opening_inventory::{Source, source, uuid_column},
    },
    values::{Money, Pairs},
};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReturnHistoryRow {
    pub source: Source,
    pub dates: CalendarDates,
    pub customer_id: Uuid,
    pub customer_name: String,
    pub dispatch_id: Option<Uuid>,
    pub dispatch_reference: Option<String>,
    pub credit: Money,
    pub voided: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReturnRecord {
    #[serde(flatten)]
    pub header: ReturnHistoryRow,
    pub lines: Vec<ReturnLine>,
    pub notes: Option<String>,
    pub legacy_reason: Option<String>,
    pub known_sellable_cost_to_reverse: Money,
    pub known_damaged_cost_to_retain: Money,
    pub pairs_with_unknown_cost: Pairs,
    pub accounting: ReturnAccounting,
    pub original_credit: Money,
    pub effective_sellable_cost_to_reverse: Money,
    pub effective_damaged_cost_to_retain: Money,
}

const RETURN_HEADERS: &str = "
SELECT e.event_id, e.reference, a.revision, coalesce(v.revision,a.revision),
       a.business_date, w.posted_at_utc, va.reason,
       r.customer_id, c.name, de.event_id, de.reference,
       (SELECT sum(credit_paisa) FROM effective_return_lines WHERE revision = r.revision),
       v.revision IS NOT NULL, r.request
FROM customer_returns AS r JOIN audit_log AS a USING (revision)
JOIN write_requests AS w USING (revision) JOIN posted_events AS e USING (event_id)
JOIN customers AS c ON c.id = r.customer_id
LEFT JOIN audit_log AS da ON da.revision = r.dispatch_revision
LEFT JOIN posted_events AS de ON de.event_id = da.event_id
LEFT JOIN customer_return_voids AS v ON v.return_revision = r.revision
LEFT JOIN audit_log AS va ON va.revision = v.revision";

fn header(row: &rusqlite::Row<'_>) -> Result<ReturnHistoryRow> {
    let source = source(row, 0)?;
    let date: BusinessDate = source.business_date.parse()?;
    Ok(ReturnHistoryRow {
        source,
        dates: date.calendars(),
        customer_id: uuid_column(row, 7)?,
        customer_name: row.get(8)?,
        dispatch_id: crate::db::opening_inventory::optional_uuid_column(row, 9)?,
        dispatch_reference: row.get(10)?,
        credit: Money::from_paisa(row.get(11)?),
        voided: row.get(12)?,
    })
}

impl Database {
    pub fn customer_return_history(
        &self,
        customer_id: Option<Uuid>,
    ) -> Result<Vec<ReturnHistoryRow>> {
        let db = self.connection()?;
        let mut query = db.prepare(&format!(
            "{RETURN_HEADERS} WHERE (?1 IS NULL OR r.customer_id = ?1)
             ORDER BY a.business_date DESC, e.sequence DESC"
        ))?;
        let mut rows = query.query([customer_id.map(|id| id.to_string())])?;
        let mut history = Vec::new();
        while let Some(row) = rows.next()? {
            history.push(header(row)?);
        }
        Ok(history)
    }

    pub fn customer_return_record(&self, event_id: Uuid) -> Result<ReturnRecord> {
        let db = self.connection()?;
        let mut query = db.prepare(&format!("{RETURN_HEADERS} WHERE a.event_id = ?1"))?;
        let mut rows = query.query([event_id.to_string()])?;
        let row = rows.next()?.ok_or(Error::EventUnavailable)?;
        let revision = row.get(2)?;
        let header = header(row)?;
        let input: CustomerReturnWrite = serde_json::from_str(&row.get::<_, String>(13)?)?;
        let plan = posting::prepare(
            &db,
            revision,
            header.source.business_date.parse()?,
            &input.draft,
        )?;
        let (sellable_cost, damaged_cost) = db.query_row(
            "SELECT coalesce(sum(cost_per_pair_paisa * (packed_pairs + unpacked_pairs)),0),
                    coalesce(sum(cost_per_pair_paisa * damaged_pairs),0)
             FROM effective_return_lines WHERE revision = ?1",
            [revision],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        let legacy_reason = match input.draft.source {
            ReturnIntake::Legacy { reason, .. } => Some(reason),
            ReturnIntake::Linked { .. } => None,
        };
        Ok(ReturnRecord {
            header,
            lines: plan.lines,
            notes: input.draft.notes,
            legacy_reason,
            known_sellable_cost_to_reverse: plan.recovered_cost,
            known_damaged_cost_to_retain: plan.retained_cost,
            pairs_with_unknown_cost: plan.unknown_cost,
            accounting: plan.accounting,
            original_credit: plan.credit,
            effective_sellable_cost_to_reverse: Money::from_paisa(sellable_cost),
            effective_damaged_cost_to_retain: Money::from_paisa(damaged_cost),
        })
    }

    pub fn return_dispatch_quantities(&self, event_id: Uuid) -> Result<Vec<Pairs>> {
        let db = self.connection()?;
        let original: i64 = db
            .query_row(
                "SELECT d.revision FROM dispatches AS d JOIN audit_log AS a USING (revision)
             WHERE a.event_id = ?1 ORDER BY d.revision DESC LIMIT 1",
                [event_id.to_string()],
                |row| row.get(0),
            )
            .optional()?
            .ok_or(Error::EventUnavailable)?;
        if !crate::db::dispatch::is_effective(&db, original, i64::MAX)? {
            return Err(Error::EventUnavailable);
        }
        let returned = crate::db::dispatch::history::previously_returned(&db, original, i64::MAX)?;
        let lines: i64 = db.query_row(
            "SELECT line_count FROM dispatches WHERE revision = ?1",
            [original],
            |row| row.get(0),
        )?;
        Ok((1..=lines)
            .map(|position| {
                returned
                    .get(&position)
                    .copied()
                    .unwrap_or(Pairs::from_pairs(0))
            })
            .collect())
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RefundOption {
    pub return_id: Uuid,
    pub reference: String,
    pub dates: CalendarDates,
    pub available: Money,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RefundRecord {
    pub source: Source,
    pub dates: CalendarDates,
    pub return_id: Uuid,
    pub return_reference: String,
    pub customer_id: Uuid,
    pub customer_name: String,
    pub cash_out: Money,
    pub originally_recorded_cash_out: Money,
    pub method: String,
    pub notes: Option<String>,
}

impl Database {
    pub fn refundable_returns(&self, customer: Uuid) -> Result<Vec<RefundOption>> {
        let db = self.connection()?;
        let before = crate::db::revision(&db)?
            .checked_add(1)
            .ok_or(Error::Overflow)?;
        let mut query = db.prepare(
            "SELECT r.revision, a.event_id, e.reference, a.business_date
             FROM customer_returns AS r JOIN audit_log AS a USING (revision)
             JOIN posted_events AS e USING (event_id)
             WHERE r.customer_id = ?1
               AND NOT EXISTS (SELECT 1 FROM customer_return_voids WHERE return_revision = r.revision)
             ORDER BY a.business_date DESC, e.sequence DESC",
        )?;
        let mut rows = query.query([customer.to_string()])?;
        let mut options = Vec::new();
        while let Some(row) = rows.next()? {
            let revision = row.get(0)?;
            let mut available = Money::from_paisa(0);
            for receipt in super::refunds::funding_sources(&db, revision, before)? {
                available = available.checked_add(super::refunds::available_lot(
                    &db, receipt, revision, before,
                )?)?;
            }
            if available.paisa() > 0 {
                let date: BusinessDate = row.get::<_, String>(3)?.parse()?;
                options.push(RefundOption {
                    return_id: uuid_column(row, 1)?,
                    reference: row.get(2)?,
                    dates: date.calendars(),
                    available,
                });
            }
        }
        Ok(options)
    }

    pub fn customer_refund_history(
        &self,
        event_id: Option<Uuid>,
        customer: Option<Uuid>,
    ) -> Result<Vec<RefundRecord>> {
        let db = self.connection()?;
        let amount = super::refunds::amount_expression(&db, "f", "1")?;
        let mut query = db.prepare(&format!(
            "SELECT e.event_id, e.reference, a.revision,
                (SELECT max(revision) FROM audit_log WHERE event_id = e.event_id), a.business_date,
                w.posted_at_utc, a.reason, ra.event_id, re.reference, r.customer_id,
                c.name, {amount}, f.request, f.cash_paisa
             FROM customer_refunds AS f JOIN audit_log AS a USING (revision)
             JOIN write_requests AS w USING (revision) JOIN posted_events AS e USING (event_id)
             JOIN customer_returns AS r ON r.revision = f.return_revision
             JOIN audit_log AS ra ON ra.revision = r.revision
             JOIN posted_events AS re ON re.event_id = ra.event_id
             JOIN customers AS c ON c.id = r.customer_id
             WHERE (?1 IS NULL OR a.event_id = ?1) AND (?2 IS NULL OR c.id = ?2)
             ORDER BY a.business_date DESC, e.sequence DESC",
        ))?;
        let mut rows = query.query(params![
            event_id.map(|id| id.to_string()),
            customer.map(|id| id.to_string())
        ])?;
        let mut history = Vec::new();
        while let Some(row) = rows.next()? {
            let source = source(row, 0)?;
            let date: BusinessDate = source.business_date.parse()?;
            let refund: super::refunds::RefundWrite =
                serde_json::from_str(&row.get::<_, String>(12)?)?;
            history.push(RefundRecord {
                source,
                dates: date.calendars(),
                return_id: uuid_column(row, 7)?,
                return_reference: row.get(8)?,
                customer_id: uuid_column(row, 9)?,
                customer_name: row.get(10)?,
                cash_out: Money::from_paisa(row.get(11)?),
                originally_recorded_cash_out: Money::from_paisa(row.get(13)?),
                method: refund.draft.method,
                notes: refund.draft.notes,
            });
        }
        Ok(history)
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArticleReturnRow {
    pub source: Source,
    pub dates: CalendarDates,
    pub colour_id: Uuid,
    pub packed_pairs: Pairs,
    pub unpacked_pairs: Pairs,
    pub damaged_pairs: Pairs,
    pub voided: bool,
}

impl Database {
    pub fn article_returns(&self, article_id: Uuid) -> Result<Vec<ArticleReturnRow>> {
        let db = self.connection()?;
        let mut query = db.prepare(
            "SELECT e.event_id, e.reference, a.revision, coalesce(v.revision, a.revision),
              a.business_date, w.posted_at_utc, va.reason, l.colour_id, sum(l.packed_pairs),
              sum(l.unpacked_pairs), sum(l.damaged_pairs), v.revision IS NOT NULL
             FROM customer_return_lines AS l JOIN article_colours AS c ON c.id = l.colour_id
             JOIN audit_log AS a ON a.revision = l.revision JOIN write_requests AS w ON w.revision = l.revision
             JOIN posted_events AS e ON e.event_id = a.event_id
             LEFT JOIN customer_return_voids AS v ON v.return_revision = l.revision
             LEFT JOIN audit_log AS va ON va.revision = v.revision
             WHERE c.article_id = ?1 GROUP BY l.revision, l.colour_id
             ORDER BY a.business_date DESC, e.sequence DESC, min(l.position)",
        )?;
        let mut rows = query.query([article_id.to_string()])?;
        let mut history = Vec::new();
        while let Some(row) = rows.next()? {
            let source = source(row, 0)?;
            let date: BusinessDate = source.business_date.parse()?;
            history.push(ArticleReturnRow {
                source,
                dates: date.calendars(),
                colour_id: uuid_column(row, 7)?,
                packed_pairs: Pairs::from_pairs(row.get(8)?),
                unpacked_pairs: Pairs::from_pairs(row.get(9)?),
                damaged_pairs: Pairs::from_pairs(row.get(10)?),
                voided: row.get(11)?,
            });
        }
        Ok(history)
    }
}
