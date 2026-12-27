use super::*;
use crate::db::{
    accounting::{
        AdvanceAmendment, CustomerReplay, DispatchFundingReview, ManualReplacement,
        dispatch_account, record_dispatch_replay, replay_new_dispatch, verify_dispatch_replay,
    },
    artifacts::DatabaseOrigin,
    opening_inventory::{
        stock::{
            CartonShortage, DispatchReplacement, HistoricalDispatchShortage,
            HistoricalMaterialShortage, preview_dispatch_replacement,
            reconcile_reviewed_dispatch_stock,
        },
        uuid_column,
    },
    write::{append_event_with_id, correction_reason, fingerprint, receipt},
};

const KIND: &str = "historical_dispatch_post";

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HistoricalDispatchDraft {
    pub dispatch_id: Uuid,
    pub dispatch: DispatchDraft,
    pub evidence: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub manual_replacements: Vec<ManualReplacement>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub advance_amendments: Vec<AdvanceAmendment>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HistoricalDispatchWrite {
    pub request_id: Uuid,
    pub origin: DatabaseOrigin,
    pub expected_data_revision: String,
    pub review: [u8; 32],
    pub confirmed: bool,
    pub allow_archived_stock: bool,
    pub stock_shortages: Vec<Uuid>,
    pub carton_shortages: Vec<CartonShortage>,
    pub historical_dispatch_shortages: Vec<HistoricalDispatchShortage>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub manual_material_shortages: Vec<HistoricalMaterialShortage>,
    pub manual_receipts: Vec<Uuid>,
    pub advance_dispatches: Vec<Uuid>,
    pub draft: HistoricalDispatchDraft,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoricalDispatchPreview {
    pub origin: DatabaseOrigin,
    pub data_revision: String,
    pub review: [u8; 32],
    pub dispatch_id: Uuid,
    pub reference: String,
    pub dates: CalendarDates,
    pub lines: Vec<DispatchLineSnapshot>,
    pub totals: DispatchTotals,
    pub stock: ProductionImpact,
    pub dispatch_stock: Vec<DispatchStockImpact>,
    pub stock_shortages: Vec<Uuid>,
    pub requires_archive_confirmation: bool,
    pub accounting: CustomerReplay,
}

struct Prepared {
    preview: HistoricalDispatchPreview,
    plans: Vec<stock::Plan>,
}

fn prepare(
    db: &Connection,
    input: &HistoricalDispatchDraft,
    revision: i64,
    origin: DatabaseOrigin,
) -> Result<Prepared> {
    correction_reason(&input.evidence)?;
    let draft = &input.dispatch;
    let date: BusinessDate = draft.business_date.parse()?;
    if input.dispatch_id.is_nil() || draft.lines.is_empty() {
        return Err(Error::InvalidInput(
            "Enter a dispatch identity and at least one line.",
        ));
    }
    let (sequence, reference) = db.query_row(
        "SELECT sequence, reference FROM posted_events WHERE event_id = ?1 AND created_revision = ?2",
        params![input.dispatch_id.to_string(), revision],
        |row| Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?)),
    )?;
    let mut lines = Vec::with_capacity(draft.lines.len());
    let mut demand = BTreeMap::<Uuid, stock::Demand>::new();
    let mut pairs = Pairs::from_pairs(0);
    let zero = Money::from_paisa(0);
    let mut revenue = zero;
    let mut cost = zero;
    for line in &draft.lines {
        if line.selling_price_override.is_none() || line.estimated_cost_override.is_none() {
            return Err(Error::InvalidInput(
                "Enter the documented historical selling price and estimated cost on each new line.",
            ));
        }
        let mut snapshot = snapshot_line(db, &draft.customer_id.to_string(), line)?;
        snapshot.archived = db.query_row(
            "SELECT max(json_extract(a.master_record, '$.archived')) FROM audit_log AS a
             WHERE a.master_id IN (?1, ?2) AND a.revision = (
                 SELECT max(revision) FROM audit_log WHERE master_id=a.master_id AND revision < ?3
             )",
            params![
                line.article_id.to_string(),
                line.colour_id.to_string(),
                revision
            ],
            |row| row.get(0),
        )?;
        let variant = demand.entry(line.colour_id).or_insert(stock::Demand {
            cartons: Pairs::from_pairs(0),
            loose_pairs: Pairs::from_pairs(0),
            capacity: snapshot.packing.pairs_per_carton.into(),
            archived: snapshot.archived,
        });
        variant.cartons = variant.cartons.checked_add(line.cartons)?;
        variant.loose_pairs = variant.loose_pairs.checked_add(line.loose_pairs)?;
        pairs = pairs.checked_add(snapshot.totals.pairs)?;
        revenue = revenue.checked_add(snapshot.totals.revenue)?;
        cost = cost.checked_add(snapshot.totals.estimated_cost)?;
        lines.push(snapshot);
    }
    let (plans, stock) = preview_dispatch_replacement(
        db,
        revision - 1,
        DispatchReplacement {
            event_id: input.dispatch_id,
            business_date: &draft.business_date,
            sequence,
            demand,
            recalculate_dispatch_stock: true,
        },
    )?;
    let accounting = replay_new_dispatch(
        db,
        revision,
        draft.customer_id,
        &Obligation {
            event_id: input.dispatch_id,
            reference: reference.clone(),
            business_date: draft.business_date.clone(),
            kind: ObligationKind::Dispatch,
            face: revenue,
            estimated_cost: Some(cost),
            allocated_cash: zero,
            waived: zero,
            outstanding: revenue,
            revision,
        },
        sequence,
        draft.advance_override,
        DispatchFundingReview {
            manual: &input.manual_replacements,
            advances: &input.advance_amendments,
        },
    )?;
    let mut preview = HistoricalDispatchPreview {
        origin,
        data_revision: (revision - 1).to_string(),
        review: [0; 32],
        dispatch_id: input.dispatch_id,
        reference,
        dates: date.calendars(),
        requires_archive_confirmation: lines.iter().any(|line| line.archived),
        lines,
        totals: DispatchTotals::new(pairs, revenue, cost)?,
        stock,
        dispatch_stock: plans.iter().map(|plan| plan.impact.clone()).collect(),
        stock_shortages: plans
            .iter()
            .filter(|plan| plan.impact.requires_shortage_confirmation)
            .map(|plan| plan.impact.colour_id)
            .collect(),
        accounting,
    };
    preview.review = fingerprint(&(
        KIND,
        input,
        origin,
        &preview.data_revision,
        &preview.reference,
        &preview.lines,
        &preview.totals,
        &preview.accounting,
        preview.stock.review_values(),
        &preview.dispatch_stock,
        &preview.stock_shortages,
    ))?;
    Ok(Prepared { preview, plans })
}

fn confirm(input: &HistoricalDispatchWrite, preview: &HistoricalDispatchPreview) -> Result<()> {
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
            "Confirm the historical sale and each reviewed change to a payment instruction.",
        ));
    }
    if preview.requires_archive_confirmation && !input.allow_archived_stock {
        return Err(Error::ArchivedDispatchStock);
    }
    if input.stock_shortages != preview.stock_shortages
        || input.historical_dispatch_shortages != preview.stock.dispatch_shortages()
    {
        return Err(Error::DispatchShortage);
    }
    if input.carton_shortages != preview.stock.shortages {
        return Err(Error::CartonShortage);
    }
    if input.manual_material_shortages != preview.stock.manual_material_shortages {
        return Err(Error::MaterialShortage);
    }
    Ok(())
}

impl Database {
    pub fn preview_historical_dispatch(
        &self,
        input: &HistoricalDispatchDraft,
    ) -> Result<HistoricalDispatchPreview> {
        let origin = self.artifact_metadata()?.origin;
        self.preview_event_with_id(
            &input.dispatch.request(Uuid::nil(), true, ())?,
            Some(input.dispatch_id),
            |db, posting| {
                validate_customer(
                    db,
                    &input.dispatch.customer_id.to_string(),
                    input.dispatch.branch_id,
                )?;
                Ok(prepare(db, input, posting.revision, origin)?.preview)
            },
        )
    }

    pub fn write_historical_dispatch(&self, input: &HistoricalDispatchWrite) -> Result<Posting> {
        let expected = parse_revision(&input.expected_data_revision)?;
        let draft = &input.draft.dispatch;
        let request = draft.request(input.request_id, true, ())?;
        let result = self.write_and_read(
            input.request_id,
            &(KIND, input),
            time::OffsetDateTime::now_utc,
            |db, revision, now| {
                if revision - 1 != expected || self.artifact_metadata()?.origin != input.origin {
                    return Err(Error::StaleRevision);
                }
                request.business_date.validate_posting(now, true)?;
                validate_customer(db, &draft.customer_id.to_string(), draft.branch_id)?;
                append_event_with_id(db, revision, &request, Some(input.draft.dispatch_id))?;
                let Prepared { preview, plans } =
                    prepare(db, &input.draft, revision, input.origin)?;
                confirm(input, &preview)?;
                save(
                    db,
                    revision,
                    &DispatchContents {
                        customer_id: draft.customer_id,
                        branch_id: draft.branch_id,
                        lines: &preview.lines,
                        totals: &preview.totals,
                        archived: preview.requires_archive_confirmation,
                        shortage: !preview.stock_shortages.is_empty(),
                        advance_override: draft.advance_override,
                    },
                    &plans,
                )?;
                db.execute(
                    "INSERT INTO historical_dispatch_posts VALUES (?1, ?2)",
                    params![revision, serde_json::to_string(input)?],
                )?;
                record_dispatch_replay(db, revision, draft.customer_id, &preview.accounting)?;
                preview.stock.save_dispatch_deductions(db, revision)?;
                reconcile_reviewed_dispatch_stock(db, revision, &preview.stock)?;
                let account = dispatch_account(db, draft.customer_id, None)?;
                if account.outstanding != preview.accounting.outstanding_after
                    || account.available_advance != preview.accounting.advance_after
                {
                    return Err(Error::Storage);
                }
                Ok(())
            },
            receipt,
        )?;
        crate::db::accounting::posting(result)
    }
}

pub(super) fn verify(db: &Connection) -> Result<()> {
    if crate::db::migration::version(db)? < 21 {
        return Ok(());
    }
    let mut query = db.prepare(
        "SELECT h.revision,h.request,a.action,a.event_id,a.business_date,w.request_id,w.fingerprint,w.posted_at_utc,
                d.advance_override_paisa
         FROM historical_dispatch_posts AS h JOIN audit_log AS a USING (revision)
         JOIN write_requests AS w USING (revision) JOIN dispatches AS d USING (revision)",
    )?;
    let mut rows = query.query([])?;
    while let Some(row) = rows.next()? {
        let revision = row.get::<_, i64>(0)?;
        let input: HistoricalDispatchWrite = serde_json::from_str(&row.get::<_, String>(1)?)?;
        let expected = prepare(db, &input.draft, revision, input.origin)?;
        let preview = &expected.preview;
        confirm(&input, preview)?;
        let original = history::read_at(db, input.draft.dispatch_id, revision + 1)?;
        let posted = crate::db::timestamps::parse_posted_at(&row.get::<_, String>(7)?)
            .map_err(|_| Error::InvalidSnapshot)?;
        let date: BusinessDate = preview.dates.ad.parse()?;
        date.validate_posting(posted, true)?;
        if input.expected_data_revision != (revision - 1).to_string()
            || row.get::<_, String>(2)? != "post"
            || input.draft.dispatch_id != uuid_column(row, 3)?
            || preview.dates.ad != row.get::<_, String>(4)?
            || input.request_id != uuid_column(row, 5)?
            || fingerprint(&(KIND, &input))? != row.get::<_, Vec<u8>>(6)?.as_slice()
            || input.draft.dispatch.advance_override.map(Money::paisa)
                != row.get::<_, Option<i64>>(8)?
            || original.customer_id != input.draft.dispatch.customer_id
            || original.branch_id != input.draft.dispatch.branch_id
            || original.shortage_confirmed != !preview.stock_shortages.is_empty()
            || serde_json::to_vec(&original.lines)? != serde_json::to_vec(&preview.lines)?
        {
            return Err(Error::InvalidSnapshot);
        }
        preview.stock.verify_dispatch_deductions(db, revision)?;
        verify_dispatch_replay(db, revision, original.customer_id, &preview.accounting)?;
    }
    Ok(())
}
