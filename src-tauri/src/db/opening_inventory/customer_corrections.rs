use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{Posting, uuid_column};
use crate::{
    Error, Result,
    calendar::BusinessDate,
    db::{
        Database, EventAction, EventRequest,
        accounting::{
            AdvanceAmendment, CustomerReplay, DispatchFundingReview, ManualReplacement,
            dispatch_account, record_dispatch_replay, replay_opening, verify_dispatch_replay,
        },
        artifacts::DatabaseOrigin,
        parse_revision, revision,
        write::{append_event, correction_reason, fingerprint, receipt},
    },
    values::Money,
};

const KIND: &str = "customer_opening_reconciliation";

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OpeningCostCorrection {
    pub amount: Money,
    pub reason: String,
    pub evidence: String,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CustomerOpeningCorrectionDraft {
    pub opening_id: Uuid,
    pub customer_id: Uuid,
    pub expected_opening_revision: String,
    pub amount: Money,
    pub reason: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_correction: Option<OpeningCostCorrection>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub manual_replacements: Vec<ManualReplacement>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub advance_amendments: Vec<AdvanceAmendment>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CustomerOpeningCorrectionWrite {
    pub request_id: Uuid,
    pub origin: DatabaseOrigin,
    pub expected_data_revision: String,
    pub review: [u8; 32],
    pub confirmed: bool,
    pub confirm_historical_cost: bool,
    pub manual_receipts: Vec<Uuid>,
    pub advance_dispatches: Vec<Uuid>,
    pub draft: CustomerOpeningCorrectionDraft,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomerOpeningCorrectionPreview {
    pub origin: DatabaseOrigin,
    pub data_revision: String,
    pub review: [u8; 32],
    pub opening_id: Uuid,
    pub customer_id: Uuid,
    pub reference: String,
    pub business_date: BusinessDate,
    pub amount_before: Money,
    pub amount_after: Money,
    pub historical_cost_before: Option<Money>,
    pub historical_cost_after: Option<Money>,
    pub accounting: CustomerReplay,
}

struct Prepared {
    prior_revision: i64,
    batch_revision: i64,
    preview: CustomerOpeningCorrectionPreview,
}

fn prepare(
    db: &Connection,
    draft: &CustomerOpeningCorrectionDraft,
    before: i64,
    origin: DatabaseOrigin,
) -> Result<Prepared> {
    correction_reason(&draft.reason)?;
    let amount = draft.amount.nonnegative()?;
    let (prior_revision, batch_revision, latest_event, prior_amount, prior_cost, date, reference) = db
        .query_row(
            "SELECT o.revision, e.created_revision,
                    (SELECT max(revision) FROM audit_log WHERE event_id = e.event_id AND revision < ?3),
                    o.amount_paisa, o.historical_cost_paisa, a.business_date, e.reference
             FROM opening_accounts AS o JOIN audit_log AS a USING (revision) JOIN posted_events AS e USING (event_id)
             WHERE o.party_id = ?1 AND e.event_id = ?2 AND o.party_kind = 'customer'
                    AND o.balance_kind = 'due' AND o.revision < ?3
             ORDER BY o.revision DESC LIMIT 1",
            params![draft.customer_id.to_string(), draft.opening_id.to_string(), before],
            |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, i64>(2)?,
                    Money::from_paisa(row.get(3)?),
                    row.get::<_, Option<i64>>(4)?.map(Money::from_paisa),
                    row.get::<_, String>(5)?,
                    row.get::<_, String>(6)?,
                ))
            },
        )
        .optional()?
        .ok_or(Error::EventUnavailable)?;
    if latest_event != parse_revision(&draft.expected_opening_revision)? {
        return Err(Error::StaleRevision);
    }
    let cost = match &draft.cost_correction {
        Some(correction) => {
            correction_reason(&correction.reason)?;
            correction_reason(&correction.evidence)?;
            if prior_cost.is_none() {
                return Err(Error::InvalidInput(
                    "Keep this opening's unknown historical cost.",
                ));
            }
            Some(correction.amount.nonnegative()?)
        }
        None => prior_cost,
    };
    if amount == prior_amount && cost == prior_cost {
        return Err(Error::InvalidInput(
            "Change the opening amount or documented historical cost.",
        ));
    }
    let accounting = replay_opening(
        db,
        before,
        prior_revision,
        draft.customer_id,
        amount,
        cost,
        DispatchFundingReview {
            manual: &draft.manual_replacements,
            advances: &draft.advance_amendments,
        },
    )?;
    let mut preview = CustomerOpeningCorrectionPreview {
        origin,
        data_revision: (before - 1).to_string(),
        review: [0; 32],
        opening_id: draft.opening_id,
        customer_id: draft.customer_id,
        reference,
        business_date: date.parse()?,
        amount_before: prior_amount,
        amount_after: amount,
        historical_cost_before: prior_cost,
        historical_cost_after: cost,
        accounting,
    };
    preview.review = fingerprint(&(KIND, draft, &preview))?;
    Ok(Prepared {
        prior_revision,
        batch_revision,
        preview,
    })
}

fn confirm(
    input: &CustomerOpeningCorrectionWrite,
    preview: &CustomerOpeningCorrectionPreview,
) -> Result<()> {
    if input.review != preview.review {
        return Err(Error::StaleRevision);
    }
    if !input.confirmed
        || (preview.historical_cost_before != preview.historical_cost_after
            && !input.confirm_historical_cost)
        || input.manual_receipts != preview.accounting.affected_manual_receipts
        || !input.advance_dispatches.iter().copied().eq(preview
            .accounting
            .approved_advance_changes
            .iter()
            .map(|amendment| amendment.dispatch_id))
    {
        return Err(Error::InvalidInput(
            "Confirm the corrected opening, documented cost and each changed downstream instruction.",
        ));
    }
    Ok(())
}

impl Database {
    pub fn preview_customer_opening_correction(
        &self,
        draft: &CustomerOpeningCorrectionDraft,
    ) -> Result<CustomerOpeningCorrectionPreview> {
        let connection = self.connection()?;
        let before = revision(&connection)?
            .checked_add(1)
            .ok_or(Error::Overflow)?;
        Ok(prepare(&connection, draft, before, self.artifact_metadata()?.origin)?.preview)
    }

    pub fn write_customer_opening_correction(
        &self,
        input: &CustomerOpeningCorrectionWrite,
    ) -> Result<Posting> {
        let expected = parse_revision(&input.expected_data_revision)?;
        let event_revision = parse_revision(&input.draft.expected_opening_revision)?;
        let customer = input.draft.customer_id;
        let written = self.write_and_read(
            input.request_id, &(KIND, input), time::OffsetDateTime::now_utc,
            |db, revision, _| {
                if revision - 1 != expected || self.artifact_metadata()?.origin != input.origin {
                    return Err(Error::StaleRevision);
                }
                let prepared = prepare(db, &input.draft, revision, input.origin)?;
                let preview = prepared.preview;
                confirm(input, &preview)?;
                let before = dispatch_account(db, customer, Some(revision))?;
                append_event(db, revision, &EventRequest {
                    request_id: input.request_id, business_date: preview.business_date, allow_backdate: true,
                    action: EventAction::Edit {
                        event_id: input.draft.opening_id, expected_revision: event_revision,
                        reason: correction_reason(&input.draft.reason)?.to_owned(),
                    },
                    payload: (),
                })?;
                db.execute("INSERT INTO opening_inventory_writes VALUES (?1, 1)", [revision])?;
                db.execute(
                    "INSERT INTO customer_opening_reconciliations VALUES (?1, ?2, ?3, ?4)",
                    params![revision, prepared.prior_revision, customer.to_string(), serde_json::to_string(input)?],
                )?;
                let inserted = db.execute(
                    "INSERT INTO opening_accounts (revision, party_id, party_kind, original_revision, balance_kind,
                       amount_paisa, historical_cost_paisa, collection_location_id)
                     SELECT ?1, party_id, party_kind, revision, balance_kind, ?2, ?3, collection_location_id
                     FROM opening_accounts WHERE revision = ?4 AND party_id = ?5 AND original_revision IS NULL",
                    params![revision, preview.amount_after.paisa(), preview.historical_cost_after.map(Money::paisa),
                        prepared.batch_revision, customer.to_string()],
                )?;
                if inserted != 1 {
                    return Err(Error::Storage);
                }
                record_dispatch_replay(db, revision, customer, &preview.accounting)?;
                let after = dispatch_account(db, customer, None)?;
                if after.outstanding != preview.accounting.outstanding_after
                    || after.available_advance != preview.accounting.advance_after
                    || after.actual_cash != before.actual_cash
                    || after.actual_refunds != before.actual_refunds
                    || after.waived != before.waived
                {
                    return Err(Error::Storage);
                }
                Ok(())
            },
            receipt,
        )?;
        crate::db::accounting::posting(written)
    }
}

pub(super) fn verify(db: &Connection) -> Result<()> {
    if crate::db::migration::version(db)? < 17 {
        return Ok(());
    }
    if db.query_row(
        "SELECT EXISTS (
            SELECT 1 FROM opening_accounts AS o WHERE o.party_kind = 'customer'
            AND (EXISTS (SELECT 1 FROM customer_receipts
                         WHERE customer_id = o.party_id AND revision < o.revision)
                 OR EXISTS (SELECT 1 FROM customer_return_obligation_effects
                            WHERE customer_id = o.party_id AND opening_revision IS NOT NULL AND revision < o.revision))
            AND NOT EXISTS (SELECT 1 FROM customer_opening_reconciliations
                            WHERE revision = o.revision AND customer_id = o.party_id)
         )",
        [],
        |row| row.get::<_, bool>(0),
    )? {
        return Err(Error::InvalidSnapshot);
    }
    let mut query = db.prepare(
        "SELECT c.revision,c.prior_revision,c.customer_id,c.request,a.event_id,a.business_date,a.action,a.reason,
            w.request_id,w.fingerprint,o.original_revision,o.amount_paisa,o.historical_cost_paisa
         FROM customer_opening_reconciliations AS c
         JOIN audit_log AS a USING (revision) JOIN write_requests AS w USING (revision)
         JOIN opening_accounts AS o ON o.revision=c.revision AND o.party_id=c.customer_id
         ORDER BY c.revision",
    )?;
    let mut rows = query.query([])?;
    while let Some(row) = rows.next()? {
        let revision = row.get::<_, i64>(0)?;
        let input: CustomerOpeningCorrectionWrite =
            serde_json::from_str(&row.get::<_, String>(3)?)?;
        let expected = prepare(db, &input.draft, revision, input.origin)?;
        confirm(&input, &expected.preview)?;
        if input.expected_data_revision != (revision - 1).to_string()
            || expected.prior_revision != row.get::<_, i64>(1)?
            || input.draft.customer_id != uuid_column(row, 2)?
            || input.draft.opening_id != uuid_column(row, 4)?
            || expected.preview.business_date.to_string() != row.get::<_, String>(5)?
            || row.get::<_, String>(6)? != "edit"
            || correction_reason(&input.draft.reason)? != row.get::<_, String>(7)?
            || input.request_id != uuid_column(row, 8)?
            || fingerprint(&(KIND, &input))? != row.get::<_, Vec<u8>>(9)?.as_slice()
            || expected.batch_revision != row.get::<_, i64>(10)?
            || expected.preview.amount_after.paisa() != row.get::<_, i64>(11)?
            || expected.preview.historical_cost_after.map(Money::paisa)
                != row.get::<_, Option<i64>>(12)?
        {
            return Err(Error::InvalidSnapshot);
        }
        verify_dispatch_replay(
            db,
            revision,
            input.draft.customer_id,
            &expected.preview.accounting,
        )?;
    }
    Ok(())
}
