use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{DispatchRecord, DispatchVoidStockPreview, history};
use crate::{
    Error, Result,
    calendar::BusinessDate,
    db::{
        Database, EventAction, EventRequest,
        accounting::{
            AdvanceAmendment, CustomerReplay, DispatchFundingReview, ManualReplacement,
            dispatch_account, record_dispatch_replay, replay_dispatch_cancellation,
            verify_dispatch_replay,
        },
        artifacts::DatabaseOrigin,
        opening_inventory::{
            Posting,
            stock::{
                CartonShortage, HistoricalDispatchShortage, HistoricalMaterialShortage,
                ProductionImpact, preview_dispatch_removal, reconcile_production,
                reconcile_reviewed_dispatch_stock,
            },
            uuid_column,
        },
        parse_revision, revision,
        write::{append_event, correction_reason, fingerprint, receipt},
    },
    values::{Money, Pairs},
};

const KIND: &str = "dispatch_cancellation";
const ZERO: Money = Money::from_paisa(0);

#[derive(Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum DispatchCancellation {
    Void,
    Reverse,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DispatchCancellationDraft {
    pub dispatch_id: Uuid,
    pub operation: DispatchCancellation,
    pub reason: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub manual_replacements: Vec<ManualReplacement>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub advance_amendments: Vec<AdvanceAmendment>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub recalculate_dispatch_stock: bool,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DispatchCancellationWrite {
    pub request_id: Uuid,
    pub expected_data_revision: String,
    pub expected_dispatch_revision: String,
    pub confirmed: bool,
    #[serde(default)]
    pub allow_carton_shortage: bool,
    pub draft: DispatchCancellationDraft,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accounting_review: Option<CancellationConfirmation>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CancellationConfirmation {
    pub origin: DatabaseOrigin,
    pub review: [u8; 32],
    pub manual_receipts: Vec<Uuid>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub confirm_advance_amendments: Vec<Uuid>,
    pub carton_shortages: Vec<CartonShortage>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub historical_dispatch_shortages: Vec<HistoricalDispatchShortage>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub manual_material_shortages: Vec<HistoricalMaterialShortage>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CancellationAccountingReview {
    pub origin: DatabaseOrigin,
    pub review: [u8; 32],
    pub plan: CustomerReplay,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DispatchCancellationPreview {
    pub stock: DispatchVoidStockPreview,
    pub reason: String,
    pub original_pairs: Pairs,
    pub sales_reduction: Money,
    pub estimated_cost_reduction: Money,
    pub outstanding_before: Money,
    pub outstanding_after: Money,
    pub realised_margin_change: Money,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accounting: Option<CancellationAccountingReview>,
}

fn review_fingerprint(
    draft: &DispatchCancellationDraft,
    origin: DatabaseOrigin,
    revision: i64,
    plan: &CustomerReplay,
    stock: &ProductionImpact,
) -> Result<[u8; 32]> {
    if draft.recalculate_dispatch_stock {
        fingerprint(&(KIND, draft, origin, revision, plan, stock.review_values()))
    } else {
        fingerprint(&(KIND, draft, origin, revision, plan, &stock.shortages))
    }
}

impl Database {
    pub fn preview_dispatch_cancellation(
        &self,
        draft: &DispatchCancellationDraft,
    ) -> Result<DispatchCancellationPreview> {
        let db = self.connection()?;
        let original = history::read(&db, draft.dispatch_id)?;
        let as_of = revision(&db)?;
        let original_revision = parse_revision(&original.source.posting.revision)?;
        if !original.effective {
            return Err(Error::EventUnavailable);
        }
        let reason = correction_reason(&draft.reason)?.to_owned();
        let (removed_movements, stock) = preview_dispatch_removal(
            &db,
            as_of,
            draft.dispatch_id,
            draft.recalculate_dispatch_stock,
        )?;
        let accounting = accounting_plan(&db, draft, &original, original_revision, as_of + 1)?
            .map(|plan| {
                let origin = self.artifact_metadata()?.origin;
                let review = review_fingerprint(draft, origin, as_of, &plan, &stock)?;
                Ok::<_, Error>(CancellationAccountingReview {
                    origin,
                    review,
                    plan,
                })
            })
            .transpose()?;
        let before = dispatch_account(&db, original.customer_id, None)?.outstanding;
        Ok(DispatchCancellationPreview {
            stock: DispatchVoidStockPreview {
                data_revision: as_of.to_string(),
                dispatch: original.source,
                removed_movements,
                stock,
            },
            reason,
            original_pairs: original.totals.pairs,
            sales_reduction: original.totals.revenue,
            estimated_cost_reduction: original.totals.estimated_cost,
            outstanding_before: before,
            outstanding_after: match &accounting {
                Some(review) => review.plan.outstanding_after,
                None => before.checked_sub(original.totals.revenue)?,
            },
            realised_margin_change: if original.totals.revenue == ZERO {
                original.totals.estimated_cost
            } else {
                ZERO
            },
            accounting,
        })
    }

    pub fn write_dispatch_cancellation(
        &self,
        input: &DispatchCancellationWrite,
    ) -> Result<Posting> {
        if !input.confirmed {
            return Err(Error::InvalidInput(
                "Review and confirm the dispatch cancellation.",
            ));
        }
        let expected = parse_revision(&input.expected_data_revision)?;
        let original_revision = parse_revision(&input.expected_dispatch_revision)?;
        let reason = correction_reason(&input.draft.reason)?.to_owned();
        let write = self.write_and_read(
            input.request_id,
            &(KIND, input),
            time::OffsetDateTime::now_utc,
            |db, revision, _| {
                if revision - 1 != expected {
                    return Err(Error::StaleRevision);
                }
                let original = history::read(db, input.draft.dispatch_id)?;
                if !original.effective
                    || parse_revision(&original.source.posting.revision)? != original_revision
                {
                    return Err(Error::StaleRevision);
                }
                let plan =
                    accounting_plan(db, &input.draft, &original, original_revision, revision)?;
                let stock_replay = if let Some(plan) = &plan {
                    let confirmed = input
                        .accounting_review
                        .as_ref()
                        .ok_or(Error::StaleRevision)?;
                    let origin = self.artifact_metadata()?.origin;
                    let (_, stock) = preview_dispatch_removal(
                        db,
                        revision - 1,
                        input.draft.dispatch_id,
                        input.draft.recalculate_dispatch_stock,
                    )?;
                    let review =
                        review_fingerprint(&input.draft, origin, revision - 1, plan, &stock)?;
                    if origin != confirmed.origin || review != confirmed.review {
                        return Err(Error::StaleRevision);
                    }
                    if confirmed.manual_receipts != plan.affected_manual_receipts {
                        return Err(Error::InvalidInput(
                            "Confirm each changed manual receipt allocation.",
                        ));
                    }
                    let amendments: Vec<_> = input
                        .draft
                        .advance_amendments
                        .iter()
                        .map(|amendment| amendment.dispatch_id)
                        .collect();
                    if confirmed.confirm_advance_amendments != amendments {
                        return Err(Error::InvalidInput(
                            "Confirm the specific reviewed advance amendments.",
                        ));
                    }
                    if confirmed.carton_shortages != stock.shortages {
                        return Err(Error::CartonShortage);
                    }
                    if confirmed.historical_dispatch_shortages != stock.dispatch_shortages() {
                        return Err(Error::DispatchShortage);
                    }
                    if confirmed.manual_material_shortages != stock.manual_material_shortages {
                        return Err(Error::MaterialShortage);
                    }
                    Some(stock)
                } else if input.accounting_review.is_some() {
                    return Err(Error::StaleRevision);
                } else {
                    None
                };
                db.execute(
                    "INSERT INTO dispatch_cancellations VALUES (?1, ?2, ?3)",
                    params![revision, original_revision, serde_json::to_string(input)?],
                )?;
                let date: BusinessDate = original.source.business_date.parse()?;
                let action = match input.draft.operation {
                    DispatchCancellation::Void => EventAction::Void {
                        event_id: input.draft.dispatch_id,
                        expected_revision: original_revision,
                        reason,
                    },
                    DispatchCancellation::Reverse => EventAction::Reverse {
                        event_id: input.draft.dispatch_id,
                        expected_revision: original_revision,
                        reason,
                    },
                };
                append_event(
                    db,
                    revision,
                    &EventRequest {
                        request_id: input.request_id,
                        business_date: date,
                        allow_backdate: true,
                        action,
                        payload: (),
                    },
                )?;
                if let Some(plan) = &plan {
                    record_dispatch_replay(db, revision, original.customer_id, plan)?;
                }
                if let Some(stock) = &stock_replay {
                    stock.save_dispatch_deductions(db, revision)?;
                }
                if let Some(stock) = &stock_replay
                    && input.draft.recalculate_dispatch_stock
                {
                    if !input.allow_carton_shortage && !stock.shortages.is_empty() {
                        return Err(Error::CartonShortage);
                    }
                    reconcile_reviewed_dispatch_stock(db, revision, stock)?;
                } else {
                    reconcile_production(db, revision, Some(input.allow_carton_shortage))?;
                }
                let account = dispatch_account(db, original.customer_id, None)?;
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
        let event = write.event.ok_or(Error::Storage)?;
        Ok(Posting {
            event_id: event.event_id,
            reference: event.reference,
            revision: write.revision.to_string(),
        })
    }
}

fn accounting_plan(
    db: &Connection,
    draft: &DispatchCancellationDraft,
    original: &DispatchRecord,
    original_revision: i64,
    before: i64,
) -> Result<Option<CustomerReplay>> {
    let eligible = ensure_eligible(db, original_revision, before);
    if crate::db::migration::version(db)? < 14
        || (eligible.is_ok()
            && !draft.recalculate_dispatch_stock
            && draft.manual_replacements.is_empty()
            && draft.advance_amendments.is_empty())
    {
        eligible?;
        return Ok(None);
    }
    let linked_returns: bool = db.query_row(
        "SELECT EXISTS (SELECT 1 FROM customer_returns WHERE dispatch_revision = ?1 AND revision < ?2)",
        params![original_revision, before], |row| row.get(0),
    )?;
    if linked_returns {
        return eligible.map(|()| None);
    }
    // A replay is required only for a validated dependency refusal. Surface storage errors.
    if let Err(error) = eligible
        && !matches!(error, Error::InvalidInput(_))
    {
        return Err(error);
    }
    Ok(Some(replay_dispatch_cancellation(
        db,
        before,
        original_revision,
        original.customer_id,
        DispatchFundingReview {
            manual: &draft.manual_replacements,
            advances: &draft.advance_amendments,
        },
    )?))
}

pub(super) fn ensure_eligible(db: &Connection, original: i64, before: i64) -> Result<()> {
    let affected: bool = db.query_row(
        "SELECT EXISTS (SELECT 1 FROM effective_customer_allocations WHERE dispatch_revision = ?1 AND revision < ?2)
             OR EXISTS (SELECT 1 FROM customer_returns WHERE dispatch_revision = ?1 AND revision < ?2)
             OR EXISTS (SELECT 1 FROM customer_return_obligation_effects WHERE dispatch_revision = ?1 AND revision < ?2)",
        params![original, before], |row| row.get(0),
    )?;
    if affected {
        return Err(Error::InvalidInput(
            "This dispatch has linked allocations, waivers or returns. Keep it as posted and record the dispatch and dependent references for reconciliation under CORR-01.",
        ));
    }
    Ok(())
}

pub(in crate::db) fn verify(db: &Connection) -> Result<()> {
    verify_history(db).map_err(|_| Error::InvalidSnapshot)
}

fn verify_history(db: &Connection) -> Result<()> {
    let unpaired = if crate::db::migration::version(db)? >= 13 {
        db.query_row(
            "SELECT EXISTS (
                SELECT 1 FROM audit_log AS a JOIN posted_events AS e USING (event_id)
                WHERE EXISTS (
                     SELECT 1 FROM dispatches AS d JOIN audit_log AS source USING (revision)
                     WHERE source.event_id = coalesce(e.reverses_event_id, e.event_id)
                ) AND (
                   (a.action = 'edit' AND NOT EXISTS (SELECT 1 FROM dispatch_edits WHERE revision = a.revision))
                   OR (a.action IN ('void', 'reverse') AND NOT EXISTS
                       (SELECT 1 FROM dispatch_cancellations WHERE revision = a.revision))
                )
            )",
            [], |row| row.get::<_, bool>(0),
        )?
    } else {
        db.query_row(
        "SELECT EXISTS (
            SELECT 1 FROM dispatches AS d JOIN audit_log AS a USING (revision)
            JOIN audit_log AS x USING (event_id)
            WHERE x.revision <> d.revision AND NOT EXISTS (
                SELECT 1 FROM dispatch_cancellations WHERE dispatch_revision = d.revision AND revision = x.revision
            )
        ) OR EXISTS (
            SELECT 1 FROM dispatches AS d JOIN audit_log AS original USING (revision)
            JOIN posted_events AS e ON e.reverses_event_id = original.event_id
            WHERE NOT EXISTS (
                SELECT 1 FROM dispatch_cancellations WHERE dispatch_revision = d.revision AND revision = e.created_revision
            )
        )",
        [], |row| row.get::<_, bool>(0),
    )?
    };
    if unpaired {
        return Err(Error::InvalidSnapshot);
    }
    let mut query = db.prepare(
        "SELECT c.revision, c.dispatch_revision, c.request, original.event_id,
                a.reason, a.business_date = original.business_date, w.request_id, w.fingerprint,
                a.action = 'void' AND a.event_id = original.event_id,
                a.action = 'reverse' AND e.reverses_event_id = original.event_id
                   AND e.created_revision = c.revision AND e.prefix = 'D'
         FROM dispatch_cancellations AS c JOIN audit_log AS original ON original.revision = c.dispatch_revision
         JOIN audit_log AS a ON a.revision = c.revision JOIN posted_events AS e ON a.event_id = e.event_id
         JOIN write_requests AS w ON w.revision = c.revision",
    )?;
    let mut rows = query.query([])?;
    while let Some(row) = rows.next()? {
        let revision: i64 = row.get(0)?;
        let original: i64 = row.get(1)?;
        let input: DispatchCancellationWrite = serde_json::from_str(&row.get::<_, String>(2)?)?;
        let matching_operation = match input.draft.operation {
            DispatchCancellation::Void => row.get::<_, bool>(8)?,
            DispatchCancellation::Reverse => row.get::<_, Option<bool>>(9)?.unwrap_or(false),
        };
        if !matching_operation
            || !input.confirmed
            || !row.get::<_, bool>(5)?
            || input.expected_data_revision != (revision - 1).to_string()
            || input.expected_dispatch_revision != original.to_string()
            || input.draft.dispatch_id != uuid_column(row, 3)?
            || input.request_id != uuid_column(row, 6)?
            || correction_reason(&input.draft.reason)? != row.get::<_, String>(4)?
            || row.get::<_, Vec<u8>>(7)? != fingerprint(&(KIND, &input))?
        {
            return Err(Error::InvalidSnapshot);
        }
        if let Some(confirmed) = &input.accounting_review {
            let previous = history::read_at(db, input.draft.dispatch_id, revision)?;
            let plan = accounting_plan(db, &input.draft, &previous, original, revision)?
                .ok_or(Error::InvalidSnapshot)?;
            let (_, stock) = preview_dispatch_removal(
                db,
                revision - 1,
                input.draft.dispatch_id,
                input.draft.recalculate_dispatch_stock,
            )?;
            let expected_review =
                review_fingerprint(&input.draft, confirmed.origin, revision - 1, &plan, &stock)?;
            stock.verify_dispatch_deductions(db, revision)?;
            let amendments: Vec<_> = input
                .draft
                .advance_amendments
                .iter()
                .map(|amendment| amendment.dispatch_id)
                .collect();
            if confirmed.confirm_advance_amendments != amendments
                || confirmed.review != expected_review
                || confirmed.manual_receipts != plan.affected_manual_receipts
                || confirmed.carton_shortages != stock.shortages
                || confirmed.historical_dispatch_shortages != stock.dispatch_shortages()
                || confirmed.manual_material_shortages != stock.manual_material_shortages
            {
                return Err(Error::InvalidSnapshot);
            }
            verify_dispatch_replay(db, revision, previous.customer_id, &plan)?;
        } else {
            if input.draft.recalculate_dispatch_stock {
                return Err(Error::InvalidSnapshot);
            }
            ensure_eligible(db, original, revision)?;
            if crate::db::migration::version(db)? >= 14
                && db.query_row(
                    "SELECT EXISTS (SELECT 1 FROM dispatch_allocation_replay WHERE revision = ?1)
                         OR EXISTS (SELECT 1 FROM dispatch_advance_amendments WHERE revision = ?1)",
                    [revision],
                    |row| row.get::<_, bool>(0),
                )?
            {
                return Err(Error::InvalidSnapshot);
            }
        }
    }
    Ok(())
}
