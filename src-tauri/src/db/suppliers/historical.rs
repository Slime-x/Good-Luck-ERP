use std::collections::BTreeMap;

use rusqlite::params;

use super::*;
use crate::db::{
    artifacts::DatabaseOrigin,
    opening_inventory::{
        stock::{
            CartonShortage, HistoricalMaterialImpact, HistoricalMaterialShortage,
            historical_material_impact,
        },
        uuid_column,
    },
    write::fingerprint,
};

const RECONCILIATION: &str = "historical_supplier_reconciliation";

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HistoricalSupplierDraft {
    pub transaction: SupplierMaterialDraft,
    pub evidence: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub manual_replacements: Vec<SupplierManualReplacement>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HistoricalSupplierWrite {
    pub request_id: Uuid,
    pub origin: DatabaseOrigin,
    pub expected_data_revision: String,
    pub review: [u8; 32],
    pub confirmed: bool,
    pub confirm_historical_price: bool,
    pub confirm_cash_entry_error: bool,
    pub manual_payments: Vec<Uuid>,
    pub manual_shortages: Vec<HistoricalMaterialShortage>,
    pub carton_shortages: Vec<CartonShortage>,
    pub draft: HistoricalSupplierDraft,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoricalSupplierPreview {
    pub origin: DatabaseOrigin,
    pub data_revision: String,
    pub review: [u8; 32],
    pub previous_date: BusinessDate,
    pub transaction: SupplierMaterialRecord,
    pub accounting: Option<SupplierReplay>,
    pub stock: HistoricalMaterialImpact,
    pub requires_historical_price_confirmation: bool,
    pub requires_cash_entry_confirmation: bool,
}

fn selected(draft: &HistoricalSupplierDraft) -> Result<(Uuid, i64)> {
    correction_reason(&draft.evidence)?;
    match &draft.transaction.change {
        Change::Correct {
            event_id,
            expected_revision,
            ..
        }
        | Change::Void {
            event_id,
            expected_revision,
            ..
        } => Ok((*event_id, parse_revision(expected_revision)?)),
        Change::Post { .. } => Err(Error::InvalidInput(
            "Choose a posted supplier or material record to correct.",
        )),
    }
}

fn stage(
    db: &Connection,
    draft: &HistoricalSupplierDraft,
    revision: i64,
    id: Uuid,
    sequence: i64,
) -> Result<()> {
    let effect = prepare_material(db, &draft.transaction, revision, id, sequence, true)?;
    records::save(
        db,
        revision,
        &effect,
        &serde_json::json!({ "draft": &draft.transaction }).to_string(),
    )
}

fn prepare(
    db: &Connection,
    draft: &HistoricalSupplierDraft,
    revision: i64,
    origin: DatabaseOrigin,
) -> Result<HistoricalSupplierPreview> {
    let (id, prior) = selected(draft)?;
    let previous = records::current(db, id, revision - 1)?;
    if parse_revision(&previous.source.posting.revision)? != prior {
        return Err(Error::StaleRevision);
    }
    let mut transaction = records::at_revision(db, revision)?;
    transaction.source.posted_at_utc = previous.source.posted_at_utc;
    transaction.source.event_revision = revision.to_string();
    transaction.effective = transaction.action != "void";
    if transaction.kind == Kind::Payment {
        if transaction.effective && transaction.allocation_mode != previous.allocation_mode {
            return Err(Error::SupplierDependency(
                "Preserve the original payment allocation mode and review any replacement manual instructions.",
            ));
        }
        transaction
            .allocation_mode
            .clone_from(&previous.allocation_mode);
        if let Some(Transaction::Payment {
            allocation: AllocationMode::Manual { allocations },
            ..
        }) = draft.transaction.change.replacement()
        {
            let proposed: BTreeMap<_, _> = allocations
                .iter()
                .map(|line| (line.obligation_id, line.amount))
                .collect();
            let approved = draft
                .manual_replacements
                .iter()
                .find(|review| review.payment_id == id);
            let expected: BTreeMap<_, _> = match approved {
                Some(review) => review
                    .allocations
                    .iter()
                    .map(|line| (line.obligation_id, line.amount))
                    .collect(),
                None => records::effective_allocations(db, prior, revision - 1)?
                    .into_iter()
                    .map(|line| (line.obligation_id, line.amount))
                    .collect(),
            };
            if allocations.len() != proposed.len() || proposed != expected {
                return Err(Error::SupplierDependency(
                    "Use the effective manual allocations or include their exact reviewed replacement.",
                ));
            }
        }
    }
    let accounting = transaction
        .supplier_id
        .map(|supplier| {
            ledger::replay::historical(
                db,
                revision,
                prior,
                supplier,
                &transaction,
                &draft.manual_replacements,
            )
        })
        .transpose()?;
    if accounting.is_none() && !draft.manual_replacements.is_empty() {
        return Err(Error::InvalidInput(
            "Choose a supplier transaction to review payment allocations.",
        ));
    }
    let stock = historical_material_impact(db, revision, false)?;
    let requires_historical_price_confirmation = transaction.kind == Kind::Purchase
        && transaction.effective
        && (transaction.pricing != previous.pricing
            || (transaction.pricing.as_deref() == Some("totalOnly")
                && transaction.amount != previous.amount)
            || transaction.lines.iter().any(|line| {
                line.unit_price.is_some()
                    && !previous.lines.iter().any(|old| {
                        old.material_id == line.material_id && old.unit_price == line.unit_price
                    })
            }));
    let requires_cash_entry_confirmation =
        transaction.kind == Kind::Payment && transaction.amount != previous.amount;
    let mut preview = HistoricalSupplierPreview {
        origin,
        data_revision: (revision - 1).to_string(),
        review: [0; 32],
        previous_date: previous.source.business_date.parse()?,
        transaction,
        accounting,
        stock,
        requires_historical_price_confirmation,
        requires_cash_entry_confirmation,
    };
    preview.review = fingerprint(&(
        RECONCILIATION,
        draft,
        origin,
        &preview.data_revision,
        preview.previous_date,
        &preview.transaction,
        &preview.accounting,
        preview.stock.review_values(),
        preview.requires_historical_price_confirmation,
        preview.requires_cash_entry_confirmation,
    ))?;
    Ok(preview)
}

fn confirm(input: &HistoricalSupplierWrite, preview: &HistoricalSupplierPreview) -> Result<()> {
    if input.review != preview.review {
        return Err(Error::StaleRevision);
    }
    let manual_payments = preview
        .accounting
        .as_ref()
        .map(|plan| plan.changed_manual_payments.as_slice())
        .unwrap_or_default();
    if !input.confirmed
        || input.manual_payments != manual_payments
        || preview.requires_cash_entry_confirmation && !input.confirm_cash_entry_error
        || preview.requires_historical_price_confirmation && !input.confirm_historical_price
    {
        return Err(Error::InvalidInput(
            "Confirm the documented supplier correction and each cash, price or manual allocation change.",
        ));
    }
    if input.manual_shortages != preview.stock.manual_shortages {
        return Err(Error::MaterialShortage);
    }
    if input.carton_shortages != preview.stock.production.shortages {
        return Err(Error::CartonShortage);
    }
    Ok(())
}

impl Database {
    pub fn preview_historical_supplier_correction(
        &self,
        draft: &HistoricalSupplierDraft,
    ) -> Result<HistoricalSupplierPreview> {
        let (id, _) = selected(draft)?;
        let origin = self.artifact_metadata()?.origin;
        let request = event_request(&draft.transaction, Uuid::nil(), true)?;
        self.preview_event(&request, |db, posted| {
            let sequence = posted.event.as_ref().ok_or(Error::Storage)?.sequence;
            stage(db, draft, posted.revision, id, sequence)?;
            prepare(db, draft, posted.revision, origin)
        })
    }

    pub fn write_historical_supplier_correction(
        &self,
        input: &HistoricalSupplierWrite,
    ) -> Result<Posting> {
        let (id, prior) = selected(&input.draft)?;
        let expected = parse_revision(&input.expected_data_revision)?;
        let request = event_request(&input.draft.transaction, input.request_id, true)?;
        let posted = self.write_and_read(
            input.request_id,
            &(RECONCILIATION, input),
            OffsetDateTime::now_utc,
            |db, revision, now| {
                if revision - 1 != expected || self.artifact_metadata()?.origin != input.origin {
                    return Err(Error::StaleRevision);
                }
                request.business_date.validate_posting(now, true)?;
                append_event(db, revision, &request)?;
                let sequence = receipt(db, revision)?.event.ok_or(Error::Storage)?.sequence;
                stage(db, &input.draft, revision, id, sequence)?;
                let preview = prepare(db, &input.draft, revision, input.origin)?;
                confirm(input, &preview)?;
                db.execute(
                    "INSERT INTO historical_supplier_writes VALUES (?1, ?2, ?3)",
                    params![revision, prior, serde_json::to_string(input)?],
                )?;
                if let Some(plan) = &preview.accounting {
                    let supplier = plan.after.supplier_id;
                    ledger::replay::save(db, revision, supplier, plan)?;
                    let actual = ledger::load(db, supplier, revision, None, None)?.summary()?;
                    if actual.outstanding != plan.after.outstanding
                        || actual.advance != plan.after.advance
                        || actual.actual_cash_paid != plan.after.actual_cash_paid
                    {
                        return Err(Error::Storage);
                    }
                }
                historical_material_impact(db, revision, true)?;
                Ok(())
            },
            receipt,
        )?;
        posting(posted)
    }
}

pub(super) fn verify(
    db: &Connection,
    revision: i64,
    original: i64,
    event_id: Uuid,
    input: HistoricalSupplierWrite,
) -> Result<()> {
    let (id, prior) = selected(&input.draft)?;
    let (sequence, date, action, reason, request_id, digest, timestamp, recorded_request) = db.query_row(
        "SELECT e.sequence,a.business_date,a.action,a.reason,w.request_id,w.fingerprint,w.posted_at_utc,s.request
         FROM audit_log AS a JOIN posted_events AS e USING (event_id)
         JOIN write_requests AS w USING (revision) JOIN supplier_material_writes AS s USING (revision)
         WHERE a.revision=?1",
        [revision],
        |row| Ok((row.get::<_, i64>(0)?,row.get::<_, String>(1)?,row.get::<_, String>(2)?,
            row.get::<_, String>(3)?,uuid_column(row,4)?,row.get::<_, Vec<u8>>(5)?,
            row.get::<_, String>(6)?,row.get::<_, String>(7)?)),
    )?;
    let posted =
        crate::db::timestamps::parse_posted_at(&timestamp).map_err(|_| Error::InvalidSnapshot)?;
    input
        .draft
        .transaction
        .business_date
        .validate_posting(posted, true)?;
    let (expected_action, expected_reason) = match input.draft.transaction.change.action()? {
        EventAction::Edit { reason, .. } => ("edit", reason),
        EventAction::Void { reason, .. } => ("void", reason),
        _ => return Err(Error::InvalidSnapshot),
    };
    if id != event_id
        || prior != original
        || input.expected_data_revision != (revision - 1).to_string()
        || input.draft.transaction.business_date.to_string() != date
        || expected_action != action
        || expected_reason != reason
        || input.request_id != request_id
        || fingerprint(&(RECONCILIATION, &input))? != digest.as_slice()
        || serde_json::json!({"draft": &input.draft.transaction})
            != serde_json::from_str::<serde_json::Value>(&recorded_request)?
    {
        return Err(Error::InvalidSnapshot);
    }
    let expected = prepare_material(db, &input.draft.transaction, revision, id, sequence, true)?;
    let actual = records::at_revision(db, revision)?;
    if expected.kind != actual.kind
        || expected.supplier != actual.supplier_id
        || expected.amount != actual.amount
        || expected.pricing != actual.pricing.as_deref()
        || expected.method != actual.method
        || expected.notes != actual.notes
        || expected.lines != actual.lines
        || !actual.allocations.is_empty()
    {
        return Err(Error::InvalidSnapshot);
    }
    let preview = prepare(db, &input.draft, revision, input.origin)?;
    confirm(&input, &preview)?;
    if let Some(plan) = &preview.accounting {
        ledger::replay::verify(db, revision, plan)?;
    }
    Ok(())
}
