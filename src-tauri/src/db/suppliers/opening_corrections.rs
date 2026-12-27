use rusqlite::{OptionalExtension, params};

use super::{ledger::replay, *};
use crate::db::{
    artifacts::DatabaseOrigin, opening_inventory::uuid_column, revision, write::fingerprint,
};

const RECONCILIATION: &str = "supplier_opening_reconciliation";

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SupplierOpeningCorrectionDraft {
    pub opening_id: Uuid,
    pub supplier_id: Uuid,
    pub expected_opening_revision: String,
    pub amount: Money,
    pub reason: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub manual_replacements: Vec<SupplierManualReplacement>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SupplierOpeningCorrectionWrite {
    pub request_id: Uuid,
    pub origin: DatabaseOrigin,
    pub expected_data_revision: String,
    pub review: [u8; 32],
    pub confirmed: bool,
    pub manual_payments: Vec<Uuid>,
    pub draft: SupplierOpeningCorrectionDraft,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SupplierOpeningCorrectionPreview {
    pub origin: DatabaseOrigin,
    pub data_revision: String,
    pub review: [u8; 32],
    pub opening_id: Uuid,
    pub supplier_id: Uuid,
    pub reference: String,
    pub business_date: BusinessDate,
    pub amount_before: Money,
    pub amount_after: Money,
    pub accounting: SupplierReplay,
}

struct Prepared {
    prior: i64,
    batch: i64,
    preview: SupplierOpeningCorrectionPreview,
}

fn prepare(
    db: &Connection,
    input: &SupplierOpeningCorrectionDraft,
    before: i64,
    origin: DatabaseOrigin,
) -> Result<Prepared> {
    correction_reason(&input.reason)?;
    let amount = input.amount.nonnegative()?;
    let (prior, batch, event_revision, previous, date, reference) = db.query_row(
        "SELECT o.revision, e.created_revision,
                (SELECT max(revision) FROM audit_log WHERE event_id = e.event_id AND revision < ?3),
                o.amount_paisa, a.business_date, e.reference
         FROM opening_accounts AS o JOIN audit_log AS a USING (revision) JOIN posted_events AS e USING (event_id)
         WHERE o.party_id = ?1 AND e.event_id = ?2 AND o.party_kind = 'supplier'
                AND o.balance_kind = 'due' AND o.revision < ?3
         ORDER BY o.revision DESC LIMIT 1",
        params![input.supplier_id.to_string(), input.opening_id.to_string(), before],
        |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?, row.get::<_, i64>(2)?,
            Money::from_paisa(row.get(3)?), row.get::<_, String>(4)?, row.get::<_, String>(5)?)),
    ).optional()?.ok_or(Error::EventUnavailable)?;
    if event_revision != parse_revision(&input.expected_opening_revision)? {
        return Err(Error::StaleRevision);
    }
    if amount == previous {
        return Err(Error::InvalidInput(
            "Enter the corrected supplier opening amount.",
        ));
    }
    let accounting = replay::opening(
        db,
        before,
        input.supplier_id,
        prior,
        amount,
        &input.manual_replacements,
    )?;
    let mut preview = SupplierOpeningCorrectionPreview {
        origin,
        data_revision: (before - 1).to_string(),
        review: [0; 32],
        opening_id: input.opening_id,
        supplier_id: input.supplier_id,
        reference,
        business_date: date.parse()?,
        amount_before: previous,
        amount_after: amount,
        accounting,
    };
    preview.review = fingerprint(&(RECONCILIATION, input, &preview))?;
    Ok(Prepared {
        prior,
        batch,
        preview,
    })
}

fn confirm(
    input: &SupplierOpeningCorrectionWrite,
    preview: &SupplierOpeningCorrectionPreview,
) -> Result<()> {
    if preview.review != input.review {
        return Err(Error::StaleRevision);
    }
    if !input.confirmed || input.manual_payments != preview.accounting.changed_manual_payments {
        return Err(Error::InvalidInput(
            "Confirm the supplier opening and each changed manual payment allocation.",
        ));
    }
    Ok(())
}

impl Database {
    pub fn preview_supplier_opening_correction(
        &self,
        draft: &SupplierOpeningCorrectionDraft,
    ) -> Result<SupplierOpeningCorrectionPreview> {
        let connection = self.connection()?;
        let before = revision(&connection)?
            .checked_add(1)
            .ok_or(Error::Overflow)?;
        Ok(prepare(&connection, draft, before, self.artifact_metadata()?.origin)?.preview)
    }

    pub fn write_supplier_opening_correction(
        &self,
        input: &SupplierOpeningCorrectionWrite,
    ) -> Result<Posting> {
        let expected = parse_revision(&input.expected_data_revision)?;
        let event_revision = parse_revision(&input.draft.expected_opening_revision)?;
        let supplier = input.draft.supplier_id;
        let written = self.write_and_read(
            input.request_id, &(RECONCILIATION, input), time::OffsetDateTime::now_utc,
            |db, revision, _| {
                if revision - 1 != expected || self.artifact_metadata()?.origin != input.origin {
                    return Err(Error::StaleRevision);
                }
                let prepared = prepare(db, &input.draft, revision, input.origin)?;
                let preview = prepared.preview;
                confirm(input, &preview)?;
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
                    "INSERT INTO supplier_opening_reconciliations VALUES (?1, ?2, ?3, ?4)",
                    params![revision, prepared.prior, supplier.to_string(), serde_json::to_string(input)?],
                )?;
                let inserted = db.execute(
                    "INSERT INTO opening_accounts (revision, party_id, party_kind, original_revision,
                       balance_kind, amount_paisa, historical_cost_paisa, collection_location_id)
                     SELECT ?1, party_id, party_kind, revision, balance_kind, ?2, NULL, NULL
                     FROM opening_accounts WHERE revision = ?3 AND party_id = ?4 AND original_revision IS NULL",
                    params![revision, preview.amount_after.paisa(), prepared.batch, supplier.to_string()],
                )?;
                if inserted != 1 {
                    return Err(Error::Storage);
                }
                replay::save(db, revision, supplier, &preview.accounting)?;
                let account = ledger::load(db, supplier, revision, None, None)?.summary()?;
                let after = &preview.accounting.after;
                if account.outstanding != after.outstanding
                    || account.advance != after.advance
                    || account.actual_cash_paid != after.actual_cash_paid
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
    if crate::db::migration::version(db)? < 18 {
        return Ok(());
    }
    let material_source = if crate::db::migration::version(db)? >= 22 {
        "AND NOT EXISTS (SELECT 1 FROM historical_supplier_writes AS h JOIN supplier_material_writes AS w USING (revision)
                         WHERE h.revision=v.revision AND w.supplier_id=v.supplier_id)"
    } else {
        ""
    };
    if db.query_row(
        &format!(
            "SELECT EXISTS (SELECT 1 FROM supplier_allocation_versions AS v
            WHERE NOT EXISTS (SELECT 1 FROM supplier_opening_reconciliations
                              WHERE revision=v.revision AND supplier_id=v.supplier_id)
            {material_source})"
        ),
        [],
        |row| row.get::<_, bool>(0),
    )? {
        return Err(Error::InvalidSnapshot);
    }
    let mut query = db.prepare(
        "SELECT c.revision,c.prior_revision,c.supplier_id,c.request,a.event_id,a.business_date,a.action,a.reason,
            w.request_id,w.fingerprint,o.original_revision,o.amount_paisa
         FROM supplier_opening_reconciliations AS c
         JOIN audit_log AS a USING (revision) JOIN write_requests AS w USING (revision)
         JOIN opening_accounts AS o ON o.revision=c.revision AND o.party_id=c.supplier_id
         ORDER BY c.revision",
    )?;
    let mut rows = query.query([])?;
    while let Some(row) = rows.next()? {
        let revision = row.get::<_, i64>(0)?;
        let input: SupplierOpeningCorrectionWrite =
            serde_json::from_str(&row.get::<_, String>(3)?)?;
        let expected = prepare(db, &input.draft, revision, input.origin)?;
        confirm(&input, &expected.preview)?;
        if input.expected_data_revision != (revision - 1).to_string()
            || expected.prior != row.get::<_, i64>(1)?
            || input.draft.supplier_id != uuid_column(row, 2)?
            || input.draft.opening_id != uuid_column(row, 4)?
            || expected.preview.business_date.to_string() != row.get::<_, String>(5)?
            || row.get::<_, String>(6)? != "edit"
            || correction_reason(&input.draft.reason)? != row.get::<_, String>(7)?
            || input.request_id != uuid_column(row, 8)?
            || fingerprint(&(RECONCILIATION, &input))? != row.get::<_, Vec<u8>>(9)?.as_slice()
            || expected.batch != row.get::<_, i64>(10)?
            || expected.preview.amount_after.paisa() != row.get::<_, i64>(11)?
        {
            return Err(Error::InvalidSnapshot);
        }
        replay::verify(db, revision, &expected.preview.accounting)?;
    }
    Ok(())
}
