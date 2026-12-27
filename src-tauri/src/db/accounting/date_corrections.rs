use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{
    AdvanceAmendment, CustomerReplay, DispatchFundingReview, ManualReplacement, dispatch_account,
    financial_corrections::replay_receipt_date, posting, record_dispatch_replay,
    verify_dispatch_replay,
};
use crate::{
    Error, Result,
    calendar::BusinessDate,
    db::{
        Database, EventAction, EventRequest,
        artifacts::DatabaseOrigin,
        opening_inventory::{Posting, uuid_column},
        parse_revision, revision,
        write::{append_event, correction_reason, fingerprint, receipt},
    },
};

const KIND: &str = "receipt_date_correction";

pub(in crate::db) fn effective_date_expression(
    db: &Connection,
    original: &str,
    cutoff: &str,
) -> Result<String> {
    Ok(if crate::db::migration::version(db)? >= 20 {
        format!("coalesce((SELECT change.business_date FROM customer_receipt_date_corrections AS c
                 JOIN audit_log AS change USING (revision)
                 WHERE c.receipt_revision = {original}.revision AND {cutoff} ORDER BY c.revision DESC LIMIT 1),
                 {original}.business_date)")
    } else {
        format!("{original}.business_date")
    })
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReceiptDateCorrectionDraft {
    pub receipt_id: Uuid,
    pub expected_receipt_revision: String,
    pub business_date: BusinessDate,
    pub reason: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub manual_replacements: Vec<ManualReplacement>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub advance_amendments: Vec<AdvanceAmendment>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReceiptDateCorrectionWrite {
    pub request_id: Uuid,
    pub origin: DatabaseOrigin,
    pub expected_data_revision: String,
    pub review: [u8; 32],
    pub confirmed: bool,
    pub manual_receipts: Vec<Uuid>,
    pub advance_dispatches: Vec<Uuid>,
    pub draft: ReceiptDateCorrectionDraft,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReceiptDateCorrectionPreview {
    pub origin: DatabaseOrigin,
    pub data_revision: String,
    pub review: [u8; 32],
    pub receipt_id: Uuid,
    pub reference: String,
    pub original_business_date: BusinessDate,
    pub previous_business_date: BusinessDate,
    pub corrected_business_date: BusinessDate,
    pub accounting: CustomerReplay,
}

struct Prepared {
    receipt_revision: i64,
    customer: Uuid,
    preview: ReceiptDateCorrectionPreview,
}

fn prepare(
    db: &Connection,
    input: &ReceiptDateCorrectionDraft,
    before: i64,
    origin: DatabaseOrigin,
) -> Result<Prepared> {
    correction_reason(&input.reason)?;
    let date = effective_date_expression(db, "a", "c.revision < ?2")?;
    let (original, customer, reference, original_date, prior_date, latest) = db
        .query_row(
            &format!(
                "SELECT r.revision, r.customer_id, e.reference, a.business_date, {date},
                   (SELECT max(revision) FROM audit_log WHERE event_id=e.event_id AND revision < ?2)
                  FROM customer_receipts AS r JOIN audit_log AS a USING (revision)
                  JOIN posted_events AS e USING (event_id)
                  WHERE a.event_id = ?1 AND r.revision < ?2"
            ),
            params![input.receipt_id.to_string(), before],
            |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    uuid_column(row, 1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, i64>(5)?,
                ))
            },
        )
        .optional()?
        .ok_or(Error::EventUnavailable)?;
    if latest != parse_revision(&input.expected_receipt_revision)? {
        return Err(Error::StaleRevision);
    }
    let previous_business_date = prior_date.parse()?;
    if previous_business_date == input.business_date {
        return Err(Error::InvalidInput(
            "Enter the documented corrected receipt date.",
        ));
    }
    let accounting = replay_receipt_date(
        db,
        before,
        original,
        customer,
        input.business_date,
        DispatchFundingReview {
            manual: &input.manual_replacements,
            advances: &input.advance_amendments,
        },
    )?;
    let mut preview = ReceiptDateCorrectionPreview {
        origin,
        data_revision: (before - 1).to_string(),
        review: [0; 32],
        receipt_id: input.receipt_id,
        reference,
        original_business_date: original_date.parse()?,
        previous_business_date,
        corrected_business_date: input.business_date,
        accounting,
    };
    preview.review = fingerprint(&(KIND, input, &preview))?;
    Ok(Prepared {
        receipt_revision: original,
        customer,
        preview,
    })
}

fn confirm(
    input: &ReceiptDateCorrectionWrite,
    preview: &ReceiptDateCorrectionPreview,
) -> Result<()> {
    if input.review != preview.review {
        return Err(Error::StaleRevision);
    }
    if !input.confirmed
        || input.manual_receipts != preview.accounting.affected_manual_receipts
        || !input.advance_dispatches.iter().copied().eq(preview
            .accounting
            .approved_advance_changes
            .iter()
            .map(|advance| advance.dispatch_id))
    {
        return Err(Error::InvalidInput(
            "Confirm the corrected date and each reviewed manual allocation or advance amendment.",
        ));
    }
    Ok(())
}

impl Database {
    pub fn preview_receipt_date_correction(
        &self,
        draft: &ReceiptDateCorrectionDraft,
    ) -> Result<ReceiptDateCorrectionPreview> {
        draft
            .business_date
            .validate_posting(time::OffsetDateTime::now_utc(), true)?;
        let connection = self.connection()?;
        let before = revision(&connection)?
            .checked_add(1)
            .ok_or(Error::Overflow)?;
        Ok(prepare(&connection, draft, before, self.artifact_metadata()?.origin)?.preview)
    }

    pub fn write_receipt_date_correction(
        &self,
        input: &ReceiptDateCorrectionWrite,
    ) -> Result<Posting> {
        let expected = parse_revision(&input.expected_data_revision)?;
        let event_revision = parse_revision(&input.draft.expected_receipt_revision)?;
        let written = self.write_and_read(
            input.request_id,
            &(KIND, input),
            time::OffsetDateTime::now_utc,
            |db, revision, now| {
                if revision - 1 != expected || self.artifact_metadata()?.origin != input.origin {
                    return Err(Error::StaleRevision);
                }
                input.draft.business_date.validate_posting(now, true)?;
                let prepared = prepare(db, &input.draft, revision, input.origin)?;
                confirm(input, &prepared.preview)?;
                let before = dispatch_account(db, prepared.customer, Some(revision))?;
                db.execute(
                    "INSERT INTO customer_receipt_date_corrections VALUES (?1, ?2, ?3)",
                    params![
                        revision,
                        prepared.receipt_revision,
                        serde_json::to_string(input)?
                    ],
                )?;
                append_event(
                    db,
                    revision,
                    &EventRequest {
                        request_id: input.request_id,
                        business_date: input.draft.business_date,
                        allow_backdate: true,
                        action: EventAction::Edit {
                            event_id: input.draft.receipt_id,
                            expected_revision: event_revision,
                            reason: correction_reason(&input.draft.reason)?.to_owned(),
                        },
                        payload: (),
                    },
                )?;
                let plan = &prepared.preview.accounting;
                record_dispatch_replay(db, revision, prepared.customer, plan)?;
                let after = dispatch_account(db, prepared.customer, None)?;
                if after.outstanding != plan.outstanding_after
                    || after.available_advance != plan.advance_after
                    || after.actual_cash != before.actual_cash
                    || after.waived != before.waived
                    || after.actual_refunds != before.actual_refunds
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
    if crate::db::migration::version(db)? < 20 {
        return Ok(());
    }
    let mut query = db.prepare(
        "SELECT c.revision,c.receipt_revision,c.request,a.event_id,a.business_date,a.action,a.reason,
                w.request_id,w.fingerprint,w.posted_at_utc
         FROM customer_receipt_date_corrections AS c JOIN audit_log AS a USING (revision)
         JOIN write_requests AS w USING (revision) ORDER BY c.revision",
    )?;
    let mut rows = query.query([])?;
    while let Some(row) = rows.next()? {
        let revision = row.get::<_, i64>(0)?;
        let input: ReceiptDateCorrectionWrite = serde_json::from_str(&row.get::<_, String>(2)?)?;
        let expected = prepare(db, &input.draft, revision, input.origin)?;
        confirm(&input, &expected.preview)?;
        let posted = crate::db::timestamps::parse_posted_at(&row.get::<_, String>(9)?)
            .map_err(|_| Error::InvalidSnapshot)?;
        input.draft.business_date.validate_posting(posted, true)?;
        if input.expected_data_revision != (revision - 1).to_string()
            || expected.receipt_revision != row.get::<_, i64>(1)?
            || input.draft.receipt_id != uuid_column(row, 3)?
            || input.draft.business_date.to_string() != row.get::<_, String>(4)?
            || row.get::<_, String>(5)? != "edit"
            || correction_reason(&input.draft.reason)? != row.get::<_, String>(6)?
            || input.request_id != uuid_column(row, 7)?
            || fingerprint(&(KIND, &input))? != row.get::<_, Vec<u8>>(8)?.as_slice()
        {
            return Err(Error::InvalidSnapshot);
        }
        verify_dispatch_replay(
            db,
            revision,
            expected.customer,
            &expected.preview.accounting,
        )?;
    }
    Ok(())
}
