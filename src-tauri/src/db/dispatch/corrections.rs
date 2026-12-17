use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{DispatchVoidStockPreview, history};
use crate::{
    Error, Result,
    calendar::BusinessDate,
    db::{
        Database, EventAction, EventRequest,
        accounting::dispatch_account,
        opening_inventory::{
            Posting,
            stock::{preview_dispatch_removal, reconcile_production},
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
        ensure_eligible(&db, original_revision)?;
        if !original.effective {
            return Err(Error::EventUnavailable);
        }
        let reason = correction_reason(&draft.reason)?.to_owned();
        let (removed_movements, stock) = preview_dispatch_removal(&db, as_of, draft.dispatch_id)?;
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
            outstanding_after: before.checked_sub(original.totals.revenue)?,
            realised_margin_change: if original.totals.revenue == ZERO {
                original.totals.estimated_cost
            } else {
                ZERO
            },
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
            chrono::Utc::now,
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
                ensure_eligible(db, original_revision)?;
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
                reconcile_production(db, revision, Some(input.allow_carton_shortage))?;
                dispatch_account(db, original.customer_id, None)?;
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

fn ensure_eligible(db: &Connection, original: i64) -> Result<()> {
    let affected: bool = db.query_row(
        "SELECT EXISTS (SELECT 1 FROM effective_customer_allocations WHERE dispatch_revision = ?1)
             OR EXISTS (SELECT 1 FROM customer_returns WHERE dispatch_revision = ?1)
             OR EXISTS (SELECT 1 FROM customer_return_obligation_effects WHERE dispatch_revision = ?1)",
        [original], |row| row.get(0),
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
    let unpaired = db.query_row(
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
    )?;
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
        ensure_eligible(db, original)?;
    }
    Ok(())
}
