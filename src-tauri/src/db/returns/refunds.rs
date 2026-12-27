use std::collections::BTreeMap;

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::posting::posting;
use crate::{
    Error, Result,
    calendar::{BusinessDate, CalendarDates},
    db::{
        Database, EventAction, EventRequest, ReferencePrefix,
        accounting::{self, return_effects::guard_later_activity},
        opening_inventory::Posting,
        parse_revision,
    },
    values::Money,
};

pub(super) const PREFIX: &str = "REF";
const ZERO: Money = Money::from_paisa(0);

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RefundDraft {
    pub return_id: Uuid,
    pub customer_id: Uuid,
    pub business_date: String,
    pub amount: Money,
    pub method: String,
    pub notes: Option<String>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RefundWrite {
    pub request_id: Uuid,
    pub expected_data_revision: String,
    pub confirmed: bool,
    #[serde(default)]
    pub allow_backdate: bool,
    pub draft: RefundDraft,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RefundPreview {
    pub data_revision: String,
    pub return_id: Uuid,
    pub return_reference: String,
    pub customer_id: Uuid,
    pub dates: CalendarDates,
    pub available_refundable: Money,
    pub cash_out: Money,
    pub refundable_after: Money,
    pub outstanding: Money,
    pub advance_after: Money,
}

pub(super) struct RefundPlan {
    pub return_revision: i64,
    pub sources: Vec<(i64, Money)>,
    pub preview: RefundPreview,
}

pub(super) fn request<P>(
    id: Uuid,
    backdate: bool,
    date: BusinessDate,
    payload: P,
) -> Result<EventRequest<P>> {
    Ok(EventRequest {
        request_id: id,
        business_date: date,
        allow_backdate: backdate,
        action: EventAction::Post {
            prefix: ReferencePrefix::new(PREFIX)?,
        },
        payload,
    })
}

impl Database {
    pub fn preview_customer_refund(&self, draft: &RefundDraft) -> Result<RefundPreview> {
        let date = draft.business_date.parse()?;
        self.preview_event(&request(Uuid::nil(), true, date, ())?, |db, receipt| {
            Ok(prepare(db, receipt.revision, date, draft)?.preview)
        })
    }

    pub fn write_customer_refund(&self, input: &RefundWrite) -> Result<Posting> {
        if !input.confirmed {
            return Err(Error::InvalidInput(
                "Review and confirm the actual cash refund.",
            ));
        }
        let expected = parse_revision(&input.expected_data_revision)?;
        let date = input.draft.business_date.parse()?;
        let request = request(input.request_id, input.allow_backdate, date, input)?;
        let receipt = self.write_event(&request, |db, receipt, _| {
            if receipt.revision - 1 != expected {
                return Err(Error::StaleRevision);
            }
            let plan = prepare(db, receipt.revision, date, &input.draft)?;
            db.execute(
                "INSERT INTO customer_refunds VALUES (?1, ?2, ?3, ?4)",
                params![
                    receipt.revision,
                    plan.return_revision,
                    input.draft.amount.paisa(),
                    serde_json::to_string(input)?
                ],
            )?;
            for (source, amount) in plan.sources {
                db.execute(
                    "INSERT INTO customer_refund_sources VALUES (?1, ?2, ?3)",
                    params![receipt.revision, source, amount.paisa()],
                )?;
            }
            accounting::dispatch_account(db, input.draft.customer_id, None)?;
            Ok(())
        })?;
        posting(receipt)
    }
}

pub(super) fn prepare(
    db: &Connection,
    revision: i64,
    date: BusinessDate,
    draft: &RefundDraft,
) -> Result<RefundPlan> {
    if draft.amount <= ZERO {
        return Err(Error::InvalidInput(
            "Enter a positive actual refund amount.",
        ));
    }
    if accounting::normalized_text(Some(&draft.method), 80)?.is_none() {
        return Err(Error::InvalidInput(
            "Enter the method used to issue the refund.",
        ));
    }
    accounting::normalized_text(draft.notes.as_deref(), 500)?;
    let ad = date.to_string();
    guard_later_activity(db, draft.customer_id, revision, &ad)?;
    let (return_revision, reference, return_date) = db
        .query_row(
            "SELECT r.revision, e.reference, a.business_date FROM customer_returns AS r
         JOIN audit_log AS a USING (revision) JOIN posted_events AS e USING (event_id)
         WHERE a.event_id = ?1 AND r.customer_id = ?2 AND r.revision < ?3
             AND NOT EXISTS (SELECT 1 FROM customer_return_voids AS v WHERE v.return_revision = r.revision AND v.revision < ?3)",
            params![
                draft.return_id.to_string(),
                draft.customer_id.to_string(),
                revision
            ],
            |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                ))
            },
        )
        .optional()?
        .ok_or(Error::InvalidInput(
            "Select an eligible return on this customer's account.",
        ))?;
    if return_date > ad {
        return Err(Error::InvalidInput(
            "Date the refund on or after the source return.",
        ));
    }
    let account = accounting::dispatch_account(db, draft.customer_id, Some(revision))?;
    let mut available = ZERO;
    let mut left = draft.amount;
    let mut sources = Vec::new();
    for receipt in funding_sources(db, return_revision, revision)? {
        let lot = available_lot(db, receipt, return_revision, revision)?;
        available = available.checked_add(lot)?;
        let amount = left.min(lot);
        if amount > ZERO {
            sources.push((receipt, amount));
            left = left.checked_sub(amount)?;
        }
    }
    if left > ZERO || draft.amount > account.available_advance {
        return Err(Error::InvalidInput(
            "Reduce the refund to the unused cash-backed advance created by this return.",
        ));
    }
    Ok(RefundPlan {
        return_revision,
        sources,
        preview: RefundPreview {
            data_revision: (revision - 1).to_string(),
            return_id: draft.return_id,
            return_reference: reference,
            customer_id: draft.customer_id,
            dates: date.calendars(),
            available_refundable: available,
            cash_out: draft.amount,
            refundable_after: available.checked_sub(draft.amount)?,
            outstanding: account.outstanding,
            advance_after: account.available_advance.checked_sub(draft.amount)?,
        },
    })
}

pub(in crate::db) fn amount_at(db: &Connection, refund: i64, before: i64) -> Result<Money> {
    let amount = amount_expression(db, "f", "(?2 IS NULL OR v.revision < ?2)")?;
    Ok(db.query_row(
        &format!(
            "SELECT {amount} FROM customer_refunds AS f WHERE f.revision = ?1 AND ?2 IS NOT NULL"
        ),
        params![refund, before],
        |row| Ok(Money::from_paisa(row.get(0)?)),
    )?)
}

pub(in crate::db) fn amount_expression(
    db: &Connection,
    alias: &str,
    cutoff: &str,
) -> Result<String> {
    Ok(if crate::db::migration::version(db)? >= 16 {
        format!("coalesce((SELECT v.cash_paisa FROM customer_refund_versions AS v
             WHERE v.refund_revision = {alias}.revision AND {cutoff} ORDER BY v.revision DESC LIMIT 1), {alias}.cash_paisa)")
    } else {
        format!("{alias}.cash_paisa")
    })
}

pub(in crate::db) fn sources_at(
    db: &Connection,
    refund: i64,
    before: i64,
) -> Result<BTreeMap<i64, Money>> {
    let sql = if crate::db::migration::version(db)? >= 16 {
        "SELECT receipt_revision, cash_paisa FROM customer_refund_funding_versions
         WHERE refund_revision = ?1 AND revision = (
            SELECT max(revision) FROM customer_refund_versions WHERE refund_revision = ?1 AND revision < ?2
         )"
    } else {
        "SELECT receipt_revision, cash_paisa FROM customer_refund_sources WHERE revision = ?1 AND revision < ?2"
    };
    let mut query = db.prepare(sql)?;
    Ok(query
        .query_map(params![refund, before], |row| {
            Ok((row.get(0)?, Money::from_paisa(row.get(1)?)))
        })?
        .collect::<rusqlite::Result<_>>()?)
}

fn replay_advance_rows(db: &Connection, receipt_filter: &str) -> Result<String> {
    Ok(if crate::db::migration::version(db)? >= 15 {
        format!("UNION ALL SELECT return_revision, receipt_revision, amount_paisa FROM customer_return_replay
            WHERE kind = 'advance' AND revision < ?2 AND {receipt_filter}")
    } else {
        String::new()
    })
}

pub(super) fn funding_sources(db: &Connection, returned: i64, before: i64) -> Result<Vec<i64>> {
    let replay = replay_advance_rows(db, "return_revision = ?1")?;
    let mut query = db.prepare(&format!(
        "WITH advances AS (
            SELECT revision AS return_revision, receipt_revision, cash_paisa FROM customer_return_advances
            WHERE revision = ?1 AND revision < ?2
            {replay}
        )
        SELECT a.receipt_revision FROM advances AS a
        JOIN audit_log AS posted ON posted.revision = a.receipt_revision
        JOIN posted_events AS e USING (event_id)
        GROUP BY a.receipt_revision HAVING sum(cash_paisa) > 0 ORDER BY posted.business_date, e.sequence",
    ))?;
    Ok(query
        .query_map(params![returned, before], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}

pub(super) fn available_lot(
    db: &Connection,
    receipt: i64,
    selected_return: i64,
    before: i64,
) -> Result<Money> {
    let replay = crate::db::accounting::replay_relation(db)?;
    let initial = db.query_row(
        &format!("SELECT coalesce((SELECT cash_paisa FROM customer_receipt_financial_corrections
             WHERE receipt_revision = r.revision AND revision < ?2 ORDER BY revision DESC LIMIT 1), r.cash_paisa)
           - coalesce((SELECT sum(cash_paisa) FROM customer_allocations
               WHERE receipt_revision = r.revision AND revision = r.revision), 0)
           - coalesce((SELECT sum(cash_paisa) FROM {replay}
               WHERE receipt_revision = r.revision AND event_revision = r.revision AND revision < ?2), 0)
         FROM customer_receipts AS r WHERE r.revision = ?1"),
        params![receipt, before],
        |row| Ok(Money::from_paisa(row.get(0)?)),
    )?;
    let mut lots = BTreeMap::from([(receipt, initial.nonnegative()?)]);
    let advance_replay = replay_advance_rows(db, "receipt_revision = ?1")?;
    let refunds = if crate::db::migration::version(db)? >= 16 {
        "SELECT f.revision, 'refund', f.return_revision, s.cash_paisa
         FROM customer_refund_funding_versions AS s JOIN customer_refunds AS f ON f.revision = s.refund_revision
         WHERE s.receipt_revision = ?1 AND s.revision = (
            SELECT max(v.revision) FROM customer_refund_versions AS v
             WHERE v.refund_revision = f.revision AND v.revision < ?2
         )"
    } else {
        "SELECT s.revision, 'refund', f.return_revision, s.cash_paisa FROM customer_refund_sources AS s
         JOIN customer_refunds AS f USING (revision) WHERE s.receipt_revision = ?1 AND s.revision < ?2"
    };
    let mut query = db.prepare(&format!(
        "WITH allocations AS (
            SELECT revision AS event_revision, cash_paisa FROM customer_allocations
                WHERE receipt_revision = ?1 AND revision > ?1 AND revision < ?2
            UNION ALL SELECT event_revision, cash_paisa FROM {replay}
                WHERE receipt_revision = ?1 AND event_revision <> ?1 AND revision < ?2
         ), advances AS (
            SELECT revision AS return_revision, receipt_revision, cash_paisa FROM customer_return_advances
                WHERE receipt_revision = ?1 AND revision < ?2
            {advance_replay}
         )
         SELECT return_revision AS revision, 'create' AS kind, return_revision AS source, sum(cash_paisa)
            FROM advances
            WHERE NOT EXISTS (SELECT 1 FROM customer_return_voids AS v
                WHERE v.return_revision = advances.return_revision AND v.revision < ?2)
            GROUP BY return_revision HAVING sum(cash_paisa) > 0
         UNION ALL
         SELECT event_revision, 'allocate', 0, sum(cash_paisa) FROM allocations
            GROUP BY event_revision HAVING sum(cash_paisa) > 0
         UNION ALL
         {refunds}
         ORDER BY revision",
    ))?;
    let mut rows = query.query(params![receipt, before])?;
    while let Some(row) = rows.next()? {
        let source: i64 = row.get(2)?;
        let cash = Money::from_paisa(row.get(3)?);
        match row.get::<_, String>(1)?.as_str() {
            "create" => {
                lots.insert(source, cash);
            }
            "allocate" => {
                let mut left = cash;
                for amount in lots.values_mut() {
                    let applied = left.min(*amount);
                    *amount = amount.checked_sub(applied)?;
                    left = left.checked_sub(applied)?;
                    if left == ZERO {
                        break;
                    }
                }
                if left > ZERO {
                    return Err(Error::InvalidSnapshot);
                }
            }
            "refund" => {
                let lot = lots.get_mut(&source).ok_or(Error::InvalidSnapshot)?;
                *lot = lot.checked_sub(cash)?.nonnegative()?;
            }
            _ => return Err(Error::InvalidSnapshot),
        }
    }
    Ok(lots.get(&selected_return).copied().unwrap_or(ZERO))
}
