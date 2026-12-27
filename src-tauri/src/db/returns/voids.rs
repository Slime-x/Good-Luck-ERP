use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::posting::posting;
use crate::{
    Error, Result,
    calendar::BusinessDate,
    db::{
        Database, EventAction, EventRequest,
        accounting::{
            CustomerAccount, CustomerReplay, ManualReplacement, dispatch_account,
            record_dispatch_replay, replay_return_void, verify_dispatch_replay,
        },
        artifacts::DatabaseOrigin,
        opening_inventory::{
            Posting, Source, source,
            stock::{
                CartonShortage, ProductionImpact, preview_return_removal, reconcile_production,
            },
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
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub manual_replacements: Vec<ManualReplacement>,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accounting_review: Option<ReturnVoidConfirmation>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReturnVoidConfirmation {
    pub origin: DatabaseOrigin,
    pub review: [u8; 32],
    pub manual_receipts: Vec<Uuid>,
    pub carton_shortages: Vec<CartonShortage>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReturnVoidAccounting {
    pub origin: DatabaseOrigin,
    pub review: [u8; 32],
    pub plan: CustomerReplay,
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
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accounting: Option<ReturnVoidAccounting>,
}

struct Original {
    revision: i64,
    customer: Uuid,
    source: Source,
    needs_replay: bool,
}

fn eligible(db: &Connection, id: Uuid, before: i64) -> Result<Original> {
    let mut original = db.query_row(
        "SELECT e.event_id, e.reference, a.revision, a.revision, a.business_date, w.posted_at_utc, a.reason, r.customer_id
         FROM customer_returns AS r JOIN audit_log AS a USING (revision) JOIN posted_events AS e USING (event_id)
         JOIN write_requests AS w USING (revision)
         WHERE a.event_id = ?1 AND r.revision < ?2 AND NOT EXISTS (
            SELECT 1 FROM customer_return_voids WHERE return_revision = r.revision AND revision < ?2
         )",
        params![id.to_string(), before],
        |row| Ok(Original { revision: row.get(2)?, customer: uuid_column(row, 7)?, source: source(row, 0)?, needs_replay: false }),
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
    if later && crate::db::migration::version(db)? < 15 {
        return Err(Error::InvalidInput(
            "Later customer activity prevents voiding this return. Keep it as posted and record the return and later payment, dispatch, return or refund references for reconciliation under CORR-01.",
        ));
    }
    original.needs_replay = later;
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

fn accounting_plan(
    db: &Connection,
    original: &Original,
    revision: i64,
    draft: &ReturnVoidDraft,
) -> Result<Option<CustomerReplay>> {
    if original.needs_replay || !draft.manual_replacements.is_empty() {
        return Ok(Some(replay_return_void(
            db,
            revision,
            original.revision,
            original.customer,
            &draft.manual_replacements,
        )?));
    }
    Ok(None)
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
        let plan = accounting_plan(&db, &original, next, draft)?;
        let (before, after) = balances(&db, &original, next)?;
        let stock = preview_return_removal(&db, as_of, draft.return_id)?;
        let (outstanding_after, advance_after, realised_margin_change) = match &plan {
            Some(plan) => (
                plan.outstanding_after,
                plan.advance_after,
                plan.estimated_margin_change,
            ),
            None => (
                after.outstanding,
                after.available_advance,
                MoneyTotal::from_paisa(
                    after.realised_margin.known.paisa() - before.realised_margin.known.paisa(),
                ),
            ),
        };
        let accounting = plan
            .map(|plan| {
                let origin = self.artifact_metadata()?.origin;
                let review = fingerprint(&(KIND, draft, origin, as_of, &plan, &stock.shortages))?;
                Ok::<_, Error>(ReturnVoidAccounting {
                    origin,
                    review,
                    plan,
                })
            })
            .transpose()?;
        Ok(ReturnVoidPreview {
            data_revision: as_of.to_string(),
            original: original.source,
            reason,
            outstanding_before: before.outstanding,
            outstanding_after,
            advance_before: before.available_advance,
            advance_after,
            realised_margin_change,
            stock,
            accounting,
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
            time::OffsetDateTime::now_utc,
            |db, revision, _| {
                if revision - 1 != expected {
                    return Err(Error::StaleRevision);
                }
                let original = eligible(db, input.draft.return_id, revision)?;
                if original.revision != previous {
                    return Err(Error::StaleRevision);
                }
                let plan = accounting_plan(db, &original, revision, &input.draft)?;
                if let Some(plan) = &plan {
                    let confirmed = input
                        .accounting_review
                        .as_ref()
                        .ok_or(Error::StaleRevision)?;
                    let origin = self.artifact_metadata()?.origin;
                    let stock = preview_return_removal(db, revision - 1, input.draft.return_id)?;
                    let review = fingerprint(&(
                        KIND,
                        &input.draft,
                        origin,
                        revision - 1,
                        plan,
                        &stock.shortages,
                    ))?;
                    if origin != confirmed.origin || review != confirmed.review {
                        return Err(Error::StaleRevision);
                    }
                    if confirmed.manual_receipts != plan.affected_manual_receipts {
                        return Err(Error::InvalidInput(
                            "Confirm each changed manual receipt allocation.",
                        ));
                    }
                    if confirmed.carton_shortages != stock.shortages {
                        return Err(Error::CartonShortage);
                    }
                } else if input.accounting_review.is_some() {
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
                if let Some(plan) = &plan {
                    record_dispatch_replay(db, revision, original.customer, plan)?;
                }
                reconcile_production(db, revision, Some(input.allow_carton_shortage))?;
                let account = dispatch_account(db, original.customer, None)?;
                if let Some(plan) = &plan
                    && (account.outstanding != plan.outstanding_after
                        || account.available_advance != plan.advance_after)
                {
                    return Err(Error::Storage);
                }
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
        let returned = eligible(db, input.draft.return_id, revision)?;
        if !valid || returned.revision != original {
            return Err(Error::InvalidSnapshot);
        }
        if let Some(confirmed) = input.accounting_review {
            let plan = accounting_plan(db, &returned, revision, &input.draft)?
                .ok_or(Error::InvalidSnapshot)?;
            let stock = preview_return_removal(db, revision - 1, input.draft.return_id)?;
            let review = fingerprint(&(
                KIND,
                &input.draft,
                confirmed.origin,
                revision - 1,
                &plan,
                &stock.shortages,
            ))?;
            if review != confirmed.review
                || confirmed.manual_receipts != plan.affected_manual_receipts
                || confirmed.carton_shortages != stock.shortages
            {
                return Err(Error::InvalidSnapshot);
            }
            verify_dispatch_replay(db, revision, returned.customer, &plan)?;
        } else if returned.needs_replay {
            return Err(Error::InvalidSnapshot);
        }
    }
    Ok(())
}
