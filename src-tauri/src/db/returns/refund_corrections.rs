use std::collections::BTreeMap;

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    Error, Result,
    calendar::BusinessDate,
    db::{
        Database, EventAction, EventRequest,
        accounting::{
            AdvanceSource, CustomerReplay, DispatchFundingReview, ManualReplacement,
            dispatch_account, record_dispatch_replay, replay_refund_correction,
            verify_dispatch_replay,
        },
        artifacts::DatabaseOrigin,
        opening_inventory::{Posting, uuid_column},
        parse_revision, revision,
        write::{append_event, correction_reason, fingerprint, receipt},
    },
    values::{Money, MoneyTotal},
};

const KIND: &str = "mistaken_refund_correction";
const ZERO: Money = Money::from_paisa(0);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RefundCorrectionSource {
    pub receipt_id: Uuid,
    pub reference: String,
    pub original: Money,
    pub effective: Money,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RefundCorrectionDraft {
    pub refund_id: Uuid,
    pub expected_refund_revision: String,
    pub corrected_cash_out: Money,
    pub reason: String,
    pub evidence: String,
    pub sources: Vec<AdvanceSource>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub manual_replacements: Vec<ManualReplacement>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RefundCorrectionWrite {
    pub request_id: Uuid,
    pub origin: DatabaseOrigin,
    pub expected_data_revision: String,
    pub review: [u8; 32],
    pub confirmed_entry_error: bool,
    pub manual_receipts: Vec<Uuid>,
    pub draft: RefundCorrectionDraft,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RefundCorrectionPreview {
    pub origin: DatabaseOrigin,
    pub data_revision: String,
    pub review: [u8; 32],
    pub refund_id: Uuid,
    pub refund_reference: String,
    pub business_date: BusinessDate,
    pub originally_recorded_cash_out: Money,
    pub previously_effective_cash_out: Money,
    pub corrected_cash_out: Money,
    pub effective_account_cash_out_after: MoneyTotal,
    pub accounting: CustomerReplay,
}

struct Prepared {
    original_revision: i64,
    customer_id: Uuid,
    sources: BTreeMap<i64, Money>,
    preview: RefundCorrectionPreview,
}

fn prepare(
    db: &Connection,
    draft: &RefundCorrectionDraft,
    before: i64,
    origin: DatabaseOrigin,
) -> Result<Prepared> {
    correction_reason(&draft.reason)?;
    correction_reason(&draft.evidence)?;
    draft.corrected_cash_out.nonnegative()?;
    let (original_revision, actual, date, reference, customer_id, latest) = db
        .query_row(
            "SELECT f.revision, f.cash_paisa, a.business_date, e.reference, r.customer_id,
            (SELECT max(revision) FROM audit_log WHERE event_id = e.event_id AND revision < ?2)
         FROM customer_refunds AS f JOIN customer_returns AS r ON r.revision = f.return_revision
         JOIN audit_log AS a ON a.revision = f.revision JOIN posted_events AS e USING (event_id)
         WHERE e.event_id = ?1 AND f.revision < ?2",
            params![draft.refund_id.to_string(), before],
            |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    Money::from_paisa(row.get(1)?),
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    uuid_column(row, 4)?,
                    row.get::<_, i64>(5)?,
                ))
            },
        )
        .optional()?
        .ok_or(Error::EventUnavailable)?;
    if latest != parse_revision(&draft.expected_refund_revision)? {
        return Err(Error::StaleRevision);
    }
    let previous = super::refunds::amount_at(db, original_revision, before)?;
    if previous == ZERO || previous == draft.corrected_cash_out {
        return Err(Error::InvalidInput(
            "Enter the documented correction to a recorded refund amount.",
        ));
    }
    let original_sources =
        super::refunds::sources_at(db, original_revision, original_revision + 1)?;
    let mut sources = BTreeMap::new();
    for source in &draft.sources {
        let receipt = db
            .query_row(
                "SELECT r.revision FROM customer_receipts AS r JOIN audit_log AS a USING (revision)
             WHERE a.event_id = ?1 AND r.customer_id = ?2",
                params![source.receipt_id.to_string(), customer_id.to_string()],
                |row| row.get::<_, i64>(0),
            )
            .optional()?
            .ok_or(Error::InvalidInput(
                "Select a documented original refund receipt.",
            ))?;
        if !original_sources.contains_key(&receipt)
            || source.amount <= ZERO
            || sources.insert(receipt, source.amount).is_some()
        {
            return Err(Error::InvalidInput(
                "Enter one positive amount per documented original refund receipt.",
            ));
        }
    }
    let total = sources
        .values()
        .try_fold(ZERO, |sum, amount| sum.checked_add(*amount))?;
    if total != draft.corrected_cash_out {
        return Err(Error::InvalidInput(
            "The named refund sources must add up to the documented outflow.",
        ));
    }
    let accounting = replay_refund_correction(
        db,
        before,
        original_revision,
        customer_id,
        &sources,
        DispatchFundingReview {
            manual: &draft.manual_replacements,
            advances: &[],
        },
    )?;
    let overall = dispatch_account(db, customer_id, Some(before))?;
    let mut preview = RefundCorrectionPreview {
        origin,
        data_revision: (before - 1).to_string(),
        review: [0; 32],
        refund_id: draft.refund_id,
        refund_reference: reference,
        business_date: date.parse()?,
        originally_recorded_cash_out: actual,
        previously_effective_cash_out: previous,
        corrected_cash_out: total,
        effective_account_cash_out_after: MoneyTotal::from_paisa(
            overall.actual_refunds.paisa() - i128::from(previous.paisa())
                + i128::from(total.paisa()),
        ),
        accounting,
    };
    preview.review = fingerprint(&(KIND, draft, &preview))?;
    Ok(Prepared {
        original_revision,
        customer_id,
        sources,
        preview,
    })
}

impl Database {
    pub fn refund_correction_sources(&self, event_id: Uuid) -> Result<Vec<RefundCorrectionSource>> {
        let db = self.connection()?;
        let original: i64 = db
            .query_row(
                "SELECT f.revision FROM customer_refunds AS f JOIN audit_log AS a USING (revision)
             WHERE a.event_id = ?1",
                [event_id.to_string()],
                |row| row.get(0),
            )
            .optional()?
            .ok_or(Error::EventUnavailable)?;
        let effective = super::refunds::sources_at(&db, original, i64::MAX)?;
        let mut statement = db.prepare(
            "SELECT s.receipt_revision, e.event_id, e.reference, s.cash_paisa
             FROM customer_refund_sources AS s JOIN posted_events AS e ON e.created_revision = s.receipt_revision
             WHERE s.revision = ?1 ORDER BY e.sequence",
        )?;
        Ok(statement
            .query_map([original], |row| {
                Ok(RefundCorrectionSource {
                    receipt_id: uuid_column(row, 1)?,
                    reference: row.get(2)?,
                    original: Money::from_paisa(row.get(3)?),
                    effective: effective
                        .get(&row.get::<_, i64>(0)?)
                        .copied()
                        .unwrap_or(ZERO),
                })
            })?
            .collect::<rusqlite::Result<_>>()?)
    }

    pub fn preview_refund_correction(
        &self,
        draft: &RefundCorrectionDraft,
    ) -> Result<RefundCorrectionPreview> {
        let connection = self.connection()?;
        let before = revision(&connection)?
            .checked_add(1)
            .ok_or(Error::Overflow)?;
        Ok(prepare(&connection, draft, before, self.artifact_metadata()?.origin)?.preview)
    }

    pub fn write_refund_correction(&self, input: &RefundCorrectionWrite) -> Result<Posting> {
        if !input.confirmed_entry_error {
            return Err(Error::InvalidInput(
                "Confirm this was an entry error and review the evidence of actual cash paid.",
            ));
        }
        let expected = parse_revision(&input.expected_data_revision)?;
        let prior = parse_revision(&input.draft.expected_refund_revision)?;
        let written = self.write_and_read(
            input.request_id,
            &(KIND, input),
            time::OffsetDateTime::now_utc,
            |db, revision, _| {
                if revision - 1 != expected || self.artifact_metadata()?.origin != input.origin {
                    return Err(Error::StaleRevision);
                }
                let prepared = prepare(db, &input.draft, revision, input.origin)?;
                if prepared.preview.review != input.review {
                    return Err(Error::StaleRevision);
                }
                if input.manual_receipts != prepared.preview.accounting.affected_manual_receipts {
                    return Err(Error::InvalidInput(
                        "Confirm each changed manual receipt allocation.",
                    ));
                }
                db.execute(
                    "INSERT INTO customer_refund_corrections VALUES (?1, ?2, ?3, ?4)",
                    params![
                        revision,
                        prepared.original_revision,
                        input.draft.corrected_cash_out.paisa(),
                        serde_json::to_string(input)?
                    ],
                )?;
                let reason = correction_reason(&input.draft.reason)?.to_owned();
                let event_id = input.draft.refund_id;
                let action = if input.draft.corrected_cash_out == ZERO {
                    EventAction::Void {
                        event_id,
                        expected_revision: prior,
                        reason,
                    }
                } else {
                    EventAction::Edit {
                        event_id,
                        expected_revision: prior,
                        reason,
                    }
                };
                append_event(
                    db,
                    revision,
                    &EventRequest {
                        request_id: input.request_id,
                        business_date: prepared.preview.business_date,
                        allow_backdate: true,
                        action,
                        payload: (),
                    },
                )?;
                let mut insert = db.prepare(
                    "INSERT INTO customer_refund_correction_sources VALUES (?1, ?2, ?3)",
                )?;
                for (receipt, amount) in &prepared.sources {
                    insert.execute(params![revision, receipt, amount.paisa()])?;
                }
                record_dispatch_replay(
                    db,
                    revision,
                    prepared.customer_id,
                    &prepared.preview.accounting,
                )?;
                let account = dispatch_account(db, prepared.customer_id, None)?;
                if account.actual_refunds != prepared.preview.effective_account_cash_out_after
                    || account.outstanding != prepared.preview.accounting.outstanding_after
                    || account.available_advance != prepared.preview.accounting.advance_after
                {
                    return Err(Error::Storage);
                }
                Ok(())
            },
            receipt,
        )?;
        super::posting::posting(written)
    }
}

pub(super) fn verify(db: &Connection) -> Result<()> {
    if crate::db::migration::version(db)? < 16 {
        return Ok(());
    }
    if db.query_row(
        "SELECT EXISTS (
            SELECT 1 FROM audit_log AS a JOIN posted_events AS e USING (event_id)
            WHERE e.prefix='REF' AND a.revision <> e.created_revision
              AND NOT EXISTS (SELECT 1 FROM customer_refund_corrections WHERE revision=a.revision)
        )",
        [],
        |row| row.get::<_, bool>(0),
    )? {
        return Err(Error::InvalidSnapshot);
    }
    let mut query = db.prepare(
        "SELECT c.revision,c.refund_revision,c.cash_paisa,c.request,a.event_id,a.business_date,a.action,a.reason,
            w.request_id,w.fingerprint FROM customer_refund_corrections AS c
         JOIN audit_log AS a USING (revision) JOIN write_requests AS w USING (revision)
         ORDER BY c.revision",
    )?;
    let mut rows = query.query([])?;
    while let Some(row) = rows.next()? {
        let revision = row.get::<_, i64>(0)?;
        let input: RefundCorrectionWrite = serde_json::from_str(&row.get::<_, String>(3)?)?;
        let expected = prepare(db, &input.draft, revision, input.origin)?;
        let action = if input.draft.corrected_cash_out == ZERO {
            "void"
        } else {
            "edit"
        };
        if !input.confirmed_entry_error
            || input.expected_data_revision != (revision - 1).to_string()
            || input.review != expected.preview.review
            || expected.original_revision != row.get::<_, i64>(1)?
            || input.draft.corrected_cash_out.paisa() != row.get::<_, i64>(2)?
            || input.draft.refund_id != uuid_column(row, 4)?
            || expected.preview.business_date.to_string() != row.get::<_, String>(5)?
            || action != row.get::<_, String>(6)?
            || correction_reason(&input.draft.reason)? != row.get::<_, String>(7)?
            || input.request_id != uuid_column(row, 8)?
            || fingerprint(&(KIND, &input))? != row.get::<_, Vec<u8>>(9)?.as_slice()
            || input.manual_receipts != expected.preview.accounting.affected_manual_receipts
            || expected.sources
                != super::refunds::sources_at(db, expected.original_revision, revision + 1)?
        {
            return Err(Error::InvalidSnapshot);
        }
        verify_dispatch_replay(
            db,
            revision,
            expected.customer_id,
            &expected.preview.accounting,
        )?;
    }
    Ok(())
}
