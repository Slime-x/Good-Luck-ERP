use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::posting::posting;
use crate::{
    Error, Result,
    calendar::BusinessDate,
    db::{
        Database, EventAction, EventRequest,
        accounting::{CustomerAccount, dispatch_account},
        opening_inventory::{
            Posting, Source, source,
            stock::{ProductionImpact, preview_return_removal, reconcile_production},
            uuid_column,
        },
        parse_revision, revision,
        write::{append_event, correction_reason, fingerprint, receipt},
    },
    values::{Money, MoneyTotal},
};

const KIND: &str = "customer_return_void";

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReturnVoidDraft {
    pub return_id: Uuid,
    pub reason: String,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReturnVoidWrite {
    pub request_id: Uuid,
    pub expected_data_revision: String,
    pub expected_return_revision: String,
    pub confirmed: bool,
    #[serde(default)]
    pub allow_carton_shortage: bool,
    pub draft: ReturnVoidDraft,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReturnVoidPreview {
    pub data_revision: String,
    pub original: Source,
    pub reason: String,
    pub outstanding_before: Money,
    pub outstanding_after: Money,
    pub advance_before: Money,
    pub advance_after: Money,
    pub realised_margin_change: MoneyTotal,
    pub stock: ProductionImpact,
}

struct Original {
    revision: i64,
    customer: Uuid,
    source: Source,
}

fn eligible(db: &Connection, id: Uuid, before: i64) -> Result<Original> {
    let original = db.query_row(
        "SELECT e.event_id, e.reference, a.revision, a.revision, a.business_date, w.posted_at_utc, a.reason, r.customer_id
         FROM customer_returns AS r JOIN audit_log AS a USING (revision) JOIN posted_events AS e USING (event_id)
         JOIN write_requests AS w USING (revision)
         WHERE a.event_id = ?1 AND r.revision < ?2 AND NOT EXISTS (
            SELECT 1 FROM customer_return_voids WHERE return_revision = r.revision AND revision < ?2
         )",
        params![id.to_string(), before],
        |row| Ok(Original { revision: row.get(2)?, customer: uuid_column(row, 7)?, source: source(row, 0)? }),
    ).optional()?.ok_or(Error::EventUnavailable)?;
    let later = db.query_row(
        "WITH related AS (
            SELECT revision FROM opening_accounts WHERE party_id = ?1
            UNION ALL SELECT revision FROM dispatches WHERE customer_id = ?1
            UNION ALL SELECT revision FROM customer_receipts WHERE customer_id = ?1
            UNION ALL SELECT revision FROM customer_returns WHERE customer_id = ?1
            UNION ALL SELECT v.revision FROM customer_return_voids AS v
                JOIN customer_returns AS r ON r.revision = v.return_revision WHERE r.customer_id = ?1
            UNION ALL SELECT f.revision FROM customer_refunds AS f
                JOIN customer_returns AS r ON r.revision = f.return_revision WHERE r.customer_id = ?1
            UNION ALL SELECT c.revision FROM customer_receipt_financial_corrections AS c
                JOIN customer_receipts AS r ON r.revision = c.receipt_revision WHERE r.customer_id = ?1
            UNION ALL SELECT c.revision FROM dispatch_cancellations AS c
                JOIN dispatches AS d ON d.revision = c.dispatch_revision WHERE d.customer_id = ?1
         )
         SELECT EXISTS (SELECT 1 FROM related WHERE revision > ?2 AND revision < ?3)",
        params![original.customer.to_string(), original.revision, before],
        |row| row.get::<_, bool>(0),
    )?;
    if later {
        return Err(Error::InvalidInput(
            "Later customer activity prevents voiding this return. Keep it as posted and record the return and later payment, dispatch, return or refund references for reconciliation under CORR-01.",
        ));
    }
    Ok(original)
}

fn balances(
    db: &Connection,
    original: &Original,
    current: i64,
) -> Result<(CustomerAccount, CustomerAccount)> {
    Ok((
        dispatch_account(db, original.customer, Some(current))?,
        dispatch_account(db, original.customer, Some(original.revision))?,
    ))
}

impl Database {
    pub fn preview_customer_return_void(
        &self,
        draft: &ReturnVoidDraft,
    ) -> Result<ReturnVoidPreview> {
        let db = self.connection()?;
        let as_of = revision(&db)?;
        let next = as_of.checked_add(1).ok_or(Error::Overflow)?;
        let original = eligible(&db, draft.return_id, next)?;
        let reason = correction_reason(&draft.reason)?.to_owned();
        let (before, after) = balances(&db, &original, next)?;
        Ok(ReturnVoidPreview {
            data_revision: as_of.to_string(),
            original: original.source,
            reason,
            outstanding_before: before.outstanding,
            outstanding_after: after.outstanding,
            advance_before: before.available_advance,
            advance_after: after.available_advance,
            realised_margin_change: MoneyTotal::from_paisa(
                after.realised_margin.known.paisa() - before.realised_margin.known.paisa(),
            ),
            stock: preview_return_removal(&db, as_of, draft.return_id)?,
        })
    }

    pub fn write_customer_return_void(&self, input: &ReturnVoidWrite) -> Result<Posting> {
        if !input.confirmed {
            return Err(Error::InvalidInput("Review and confirm the return void."));
        }
        let expected = parse_revision(&input.expected_data_revision)?;
        let previous = parse_revision(&input.expected_return_revision)?;
        let reason = correction_reason(&input.draft.reason)?.to_owned();
        let written = self.write_and_read(
            input.request_id,
            &(KIND, input),
            chrono::Utc::now,
            |db, revision, _| {
                if revision - 1 != expected {
                    return Err(Error::StaleRevision);
                }
                let original = eligible(db, input.draft.return_id, revision)?;
                if original.revision != previous {
                    return Err(Error::StaleRevision);
                }
                db.execute(
                    "INSERT INTO customer_return_voids VALUES (?1, ?2, ?3)",
                    params![revision, original.revision, serde_json::to_string(input)?],
                )?;
                let date: BusinessDate = original.source.business_date.parse()?;
                append_event(
                    db,
                    revision,
                    &EventRequest {
                        request_id: input.request_id,
                        business_date: date,
                        allow_backdate: true,
                        action: EventAction::Void {
                            event_id: input.draft.return_id,
                            expected_revision: previous,
                            reason,
                        },
                        payload: (),
                    },
                )?;
                reconcile_production(db, revision, Some(input.allow_carton_shortage))?;
                dispatch_account(db, original.customer, None)?;
                Ok(())
            },
            receipt,
        )?;
        posting(written)
    }
}

pub(super) fn verify(db: &Connection) -> Result<()> {
    let mut query = db.prepare(
        "SELECT v.revision, v.return_revision, v.request, original.event_id, a.reason,
                a.event_id = original.event_id AND a.business_date = original.business_date AND a.action = 'void',
                w.request_id, w.fingerprint
         FROM customer_return_voids AS v JOIN audit_log AS original ON original.revision = v.return_revision
         JOIN audit_log AS a ON a.revision = v.revision JOIN write_requests AS w ON w.revision = v.revision",
    )?;
    let mut rows = query.query([])?;
    while let Some(row) = rows.next()? {
        let revision: i64 = row.get(0)?;
        let original: i64 = row.get(1)?;
        let input: ReturnVoidWrite = serde_json::from_str(&row.get::<_, String>(2)?)?;
        let valid = input.confirmed
            && row.get::<_, bool>(5)?
            && input.expected_data_revision == (revision - 1).to_string()
            && input.expected_return_revision == original.to_string()
            && input.draft.return_id == uuid_column(row, 3)?
            && input.request_id == uuid_column(row, 6)?
            && correction_reason(&input.draft.reason)? == row.get::<_, String>(4)?
            && row.get::<_, Vec<u8>>(7)? == fingerprint(&(KIND, &input))?;
        if !valid || eligible(db, input.draft.return_id, revision)?.revision != original {
            return Err(Error::InvalidSnapshot);
        }
    }
    Ok(())
}
