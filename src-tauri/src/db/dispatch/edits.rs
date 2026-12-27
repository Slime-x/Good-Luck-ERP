use std::collections::{BTreeMap, BTreeSet};

use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{
    DispatchContents, DispatchLine, DispatchLineSnapshot, DispatchRecord, DispatchTotals, history,
    snapshot_line, stock, validate_customer,
};
use crate::{
    Error, Result,
    calendar::{BusinessDate, CalendarDates},
    db::{
        Database, EventAction, EventRequest,
        accounting::{
            AdvanceAmendment, CustomerReplay, DispatchFundingReview, ManualReplacement,
            ReturnCreditAmendment, RevisedDispatch, dispatch_account, record_dispatch_replay,
            replay_dispatch, verify_dispatch_replay,
        },
        artifacts::DatabaseOrigin,
        opening_inventory::{
            Posting,
            stock::{
                CartonShortage, DispatchReplacement, HistoricalDispatchShortage,
                HistoricalMaterialShortage, InventoryTarget, ProductionImpact, StockItem,
                preview_dispatch_replacement, reconcile_production,
                reconcile_reviewed_dispatch_stock,
            },
            uuid_column,
        },
        parse_revision, revision,
        write::{append_event, correction_reason, fingerprint, receipt},
    },
    values::{Money, Pairs},
};

const KIND: &str = "dispatch_edit";

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DispatchEditLine {
    pub prior_position: Option<usize>,
    pub line: DispatchLine,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DispatchEditDraft {
    pub dispatch_id: Uuid,
    pub expected_dispatch_revision: String,
    pub business_date: BusinessDate,
    pub branch_id: Option<Uuid>,
    pub reason: String,
    pub lines: Vec<DispatchEditLine>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub manual_replacements: Vec<ManualReplacement>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub advance_amendments: Vec<AdvanceAmendment>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub return_credits: Vec<ReturnCreditAmendment>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub recalculate_dispatch_stock: bool,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DispatchEditWrite {
    pub request_id: Uuid,
    pub origin: DatabaseOrigin,
    pub expected_data_revision: String,
    pub review: [u8; 32],
    pub confirm_estimated_cost: bool,
    pub confirm_archived_stock: bool,
    pub stock_shortages: Vec<Uuid>,
    pub carton_shortages: Vec<CartonShortage>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub manual_receipts: Vec<Uuid>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub confirm_advance_amendments: Vec<Uuid>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub confirm_return_credits: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub historical_dispatch_shortages: Vec<HistoricalDispatchShortage>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub manual_material_shortages: Vec<HistoricalMaterialShortage>,
    pub draft: DispatchEditDraft,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DispatchEditPreview {
    pub origin: DatabaseOrigin,
    pub data_revision: String,
    pub review: [u8; 32],
    pub previous: DispatchRecord,
    pub dates: CalendarDates,
    pub branch_id: Option<Uuid>,
    pub lines: Vec<DispatchLineSnapshot>,
    pub totals: DispatchTotals,
    pub stock: ProductionImpact,
    pub dispatch_stock: Vec<stock::DispatchStockImpact>,
    pub outstanding_before: Money,
    pub outstanding_after: Money,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accounting: Option<CustomerReplay>,
    pub requires_cost_confirmation: bool,
    pub requires_archive_confirmation: bool,
    pub stock_shortages: Vec<Uuid>,
}

struct Proposal {
    lines: Vec<DispatchLineSnapshot>,
    totals: DispatchTotals,
    demand: BTreeMap<Uuid, stock::Demand>,
    cost_changed: bool,
}

impl DispatchEditDraft {
    fn prepare_lines(
        &self,
        db: &Connection,
        previous: &DispatchRecord,
        before: i64,
    ) -> Result<Proposal> {
        if self.lines.is_empty() {
            return Err(Error::InvalidInput("Enter at least one dispatch line."));
        }
        let mut lines = Vec::with_capacity(self.lines.len());
        let mut positions = BTreeSet::new();
        let mut demand = BTreeMap::new();
        let mut pairs = Pairs::from_pairs(0);
        let mut revenue = Money::from_paisa(0);
        let mut cost = Money::from_paisa(0);
        let mut cost_changed = false;
        for requested in &self.lines {
            let line = &requested.line;
            let saved = requested.prior_position.map(|position| {
                if !positions.insert(position) {
                    return Err(Error::InvalidInput("Use each prior dispatch line at most once."));
                }
                position.checked_sub(1).and_then(|index| previous.lines.get(index))
                    .filter(|row| row.colour_id == line.colour_id && row.article_id == line.article_id)
                    .ok_or(Error::InvalidInput("Choose the matching prior dispatch line, or enter a new line with documented price and cost."))
            }).transpose()?;
            let mut snapshot = if let Some(saved) = saved {
                let mut snapshot = saved.clone();
                snapshot.cartons = line.cartons;
                snapshot.loose_pairs = line.loose_pairs;
                if let Some(price) = line.selling_price_override {
                    snapshot.selling_price_per_pair = price.nonnegative()?;
                    snapshot.price_source = "override".into();
                }
                if let Some(cost) = line.estimated_cost_override {
                    snapshot.estimated_cost_per_pair = cost.nonnegative()?;
                    snapshot.cost_source = "override".into();
                    cost_changed |=
                        snapshot.estimated_cost_per_pair != saved.estimated_cost_per_pair;
                }
                snapshot
            } else {
                if line.selling_price_override.is_none() || line.estimated_cost_override.is_none() {
                    return Err(Error::InvalidInput(
                        "A new historical line requires its documented selling price and cost.",
                    ));
                }
                cost_changed = true;
                snapshot_line(db, &previous.customer_id.to_string(), line)?
            };
            snapshot.archived = archived_at(db, &snapshot, before)?;
            let requested = stock::Demand {
                cartons: line.cartons,
                loose_pairs: line.loose_pairs,
                capacity: snapshot.packing.pairs_per_carton.into(),
                archived: snapshot.archived,
            };
            let line_pairs = requested.total_pairs()?;
            if line_pairs.pairs() == 0 {
                return Err(Error::InvalidInput(
                    "Enter a positive quantity on every dispatch line.",
                ));
            }
            let line_revenue = snapshot
                .selling_price_per_pair
                .checked_times_pairs(line_pairs)?;
            let line_cost = snapshot
                .estimated_cost_per_pair
                .checked_times_pairs(line_pairs)?;
            snapshot.totals = DispatchTotals::new(line_pairs, line_revenue, line_cost)?;
            let variant = demand.entry(line.colour_id).or_insert(stock::Demand {
                cartons: Pairs::from_pairs(0),
                loose_pairs: Pairs::from_pairs(0),
                ..requested
            });
            variant.cartons = variant.cartons.checked_add(line.cartons)?;
            variant.loose_pairs = variant.loose_pairs.checked_add(line.loose_pairs)?;
            pairs = pairs.checked_add(line_pairs)?;
            revenue = revenue.checked_add(line_revenue)?;
            cost = cost.checked_add(line_cost)?;
            lines.push(snapshot);
        }
        Ok(Proposal {
            lines,
            totals: DispatchTotals::new(pairs, revenue, cost)?,
            demand,
            cost_changed,
        })
    }
}

fn archived_at(db: &Connection, line: &DispatchLineSnapshot, before: i64) -> Result<bool> {
    let mut query = db.prepare_cached(
        "SELECT json_extract(master_record, '$.archived') FROM audit_log
         WHERE master_id = ?1 AND revision < ?2 ORDER BY revision DESC LIMIT 1",
    )?;
    let article: bool = query.query_row(params![line.article_id.to_string(), before], |row| {
        row.get(0)
    })?;
    let colour: bool = query.query_row(params![line.colour_id.to_string(), before], |row| {
        row.get(0)
    })?;
    Ok(article || colour)
}

fn prepare(
    db: &Connection,
    draft: &DispatchEditDraft,
    before: i64,
) -> Result<(DispatchRecord, Proposal, Vec<stock::Plan>, ProductionImpact)> {
    correction_reason(&draft.reason)?;
    let previous = history::read_at(db, draft.dispatch_id, before)?;
    if !previous.effective
        || parse_revision(&previous.source.posting.revision)?
            != parse_revision(&draft.expected_dispatch_revision)?
    {
        return Err(Error::StaleRevision);
    }
    if crate::db::migration::version(db)? < 15 && db.query_row(
        "SELECT EXISTS (SELECT 1 FROM customer_returns WHERE customer_id = ?1 AND revision < ?2)",
        params![previous.customer_id.to_string(), before],
        |row| row.get(0),
    )? {
        return Err(Error::InvalidInput(
            "Review dependent customer returns before correcting this dispatch.",
        ));
    }
    let mut proposed = draft.prepare_lines(db, &previous, before)?;
    let sequence = db.query_row(
        "SELECT sequence FROM posted_events WHERE event_id = ?1",
        [draft.dispatch_id.to_string()],
        |row| row.get(0),
    )?;
    let (plans, stock) = preview_dispatch_replacement(
        db,
        before - 1,
        DispatchReplacement {
            event_id: draft.dispatch_id,
            business_date: &draft.business_date.to_string(),
            sequence,
            demand: std::mem::take(&mut proposed.demand),
            recalculate_dispatch_stock: draft.recalculate_dispatch_stock,
        },
    )?;
    Ok((previous, proposed, plans, stock))
}

fn make_preview(
    db: &Connection,
    draft: &DispatchEditDraft,
    before: i64,
    origin: DatabaseOrigin,
) -> Result<(DispatchEditPreview, Vec<stock::Plan>)> {
    let (previous, proposed, plans, stock) = prepare(db, draft, before)?;
    let accounting = plan_accounting(db, draft, before, &previous, &proposed)?;
    let outstanding_before = dispatch_account(db, previous.customer_id, Some(before))?.outstanding;
    let outstanding_after = match &accounting {
        Some(plan) => plan.outstanding_after,
        None => outstanding_before
            .checked_sub(previous.totals.revenue)?
            .checked_add(proposed.totals.revenue)?,
    };
    let stock_shortages = plans
        .iter()
        .filter(|plan| plan.impact.requires_shortage_confirmation)
        .map(|plan| plan.impact.colour_id)
        .collect();
    let requires_archive_confirmation = proposed.lines.iter().any(|line| line.archived);
    let mut preview = DispatchEditPreview {
        origin,
        data_revision: (before - 1).to_string(),
        review: [0; 32],
        previous,
        dates: draft.business_date.calendars(),
        branch_id: draft.branch_id,
        lines: proposed.lines,
        totals: proposed.totals,
        stock,
        dispatch_stock: plans.iter().map(|plan| plan.impact.clone()).collect(),
        outstanding_before,
        outstanding_after,
        accounting,
        requires_cost_confirmation: proposed.cost_changed,
        requires_archive_confirmation,
        stock_shortages,
    };
    preview.review = fingerprint(&(KIND, draft, &preview))?;
    Ok((preview, plans))
}

fn plan_accounting(
    db: &Connection,
    draft: &DispatchEditDraft,
    revision: i64,
    previous: &DispatchRecord,
    proposed: &Proposal,
) -> Result<Option<CustomerReplay>> {
    let prior = parse_revision(&previous.source.posting.revision)?;
    let has_receipts: bool = db.query_row(
        "SELECT EXISTS (SELECT 1 FROM customer_receipts WHERE customer_id = ?1 AND revision < ?2)
             OR EXISTS (SELECT 1 FROM customer_returns WHERE customer_id = ?1 AND revision < ?2)",
        params![previous.customer_id.to_string(), revision],
        |row| row.get(0),
    )?;
    if !has_receipts && draft.manual_replacements.is_empty() && draft.advance_amendments.is_empty()
    {
        return Ok(None);
    }
    if crate::db::migration::version(db)? < 14 {
        return Err(Error::InvalidInput(
            "Review dependent customer payments before correcting this dispatch.",
        ));
    }
    let prior_positions = draft
        .lines
        .iter()
        .map(|line| line.prior_position)
        .collect::<Vec<_>>();
    Ok(Some(replay_dispatch(
        db,
        revision,
        prior,
        draft.business_date,
        &proposed.totals,
        Some(RevisedDispatch {
            event_id: draft.dispatch_id,
            prior_revision: prior,
            lines: &proposed.lines,
            prior_positions: &prior_positions,
            return_credits: &draft.return_credits,
        }),
        DispatchFundingReview {
            manual: &draft.manual_replacements,
            advances: &draft.advance_amendments,
        },
    )?))
}

impl Database {
    pub fn preview_dispatch_edit(&self, draft: &DispatchEditDraft) -> Result<DispatchEditPreview> {
        let db = self.connection()?;
        let before = revision(&db)?.checked_add(1).ok_or(Error::Overflow)?;
        draft
            .business_date
            .validate_posting(time::OffsetDateTime::now_utc(), true)?;
        let (preview, _) = make_preview(&db, draft, before, self.artifact_metadata()?.origin)?;
        validate_customer(
            &db,
            &preview.previous.customer_id.to_string(),
            draft.branch_id,
        )?;
        Ok(preview)
    }

    pub fn dispatch_versions(&self, dispatch_id: Uuid) -> Result<Vec<DispatchRecord>> {
        let db = self.connection()?;
        let mut query = db.prepare(
            "SELECT d.revision FROM dispatches AS d JOIN audit_log AS a USING (revision)
             WHERE a.event_id = ?1 ORDER BY d.revision",
        )?;
        let versions = query.query_map([dispatch_id.to_string()], |row| row.get::<_, i64>(0))?;
        let mut records = Vec::new();
        for version in versions {
            let before = version?.checked_add(1).ok_or(Error::Overflow)?;
            let mut historical = history::read_at(&db, dispatch_id, before)?;
            historical.effective = false;
            records.push(historical);
        }
        if records.is_empty() {
            return Err(Error::EventUnavailable);
        }
        let last = records.last_mut().ok_or(Error::Storage)?;
        *last = history::read(&db, dispatch_id)?;
        Ok(records)
    }

    pub fn write_dispatch_edit(&self, input: &DispatchEditWrite) -> Result<Posting> {
        let expected = parse_revision(&input.expected_data_revision)?;
        let superseded = parse_revision(&input.draft.expected_dispatch_revision)?;
        let reason = correction_reason(&input.draft.reason)?.to_owned();
        let result = self.write_and_read(
            input.request_id, &(KIND, input), time::OffsetDateTime::now_utc,
            |db, revision, now| {
                if revision - 1 != expected || self.artifact_metadata()?.origin != input.origin {
                    return Err(Error::StaleRevision);
                }
                input.draft.business_date.validate_posting(now, true)?;
                let (preview, plans) = make_preview(db, &input.draft, revision, input.origin)?;
                if preview.review != input.review {
                    return Err(Error::StaleRevision);
                }
                confirm(input, &preview)?;
                let customer_id = preview.previous.customer_id;
                validate_customer(db, &customer_id.to_string(), input.draft.branch_id)?;
                let advance_override = db.query_row(
                    "SELECT advance_override_paisa FROM dispatches WHERE revision = ?1",
                    [superseded], |row| row.get::<_, Option<i64>>(0),
                )?.map(Money::from_paisa);
                db.execute(
                    "INSERT INTO dispatch_edits (revision, superseded_revision, request) VALUES (?1, ?2, ?3)",
                    params![revision, superseded, serde_json::to_string(input)?],
                )?;
                append_event(db, revision, &EventRequest {
                    request_id: input.request_id,
                    business_date: input.draft.business_date,
                    allow_backdate: true,
                    action: EventAction::Edit {
                        event_id: input.draft.dispatch_id,
                        expected_revision: superseded,
                        reason,
                    },
                    payload: (),
                })?;
                super::save(db, revision, &DispatchContents {
                    customer_id,
                    branch_id: input.draft.branch_id,
                    lines: &preview.lines,
                    totals: &preview.totals,
                    archived: preview.requires_archive_confirmation,
                    shortage: !preview.stock_shortages.is_empty(),
                    advance_override,
                }, &plans)?;
                if let Some(accounting) = &preview.accounting {
                    record_dispatch_replay(db, revision, customer_id, accounting)?;
                }
                preview.stock.save_dispatch_deductions(db, revision)?;
                if input.draft.recalculate_dispatch_stock {
                    reconcile_reviewed_dispatch_stock(db, revision, &preview.stock)?;
                } else {
                    reconcile_production(db, revision, Some(true))?;
                }
                let account = dispatch_account(db, customer_id, None)?;
                if account.outstanding != preview.outstanding_after
                    || preview.accounting.as_ref().is_some_and(|plan| account.available_advance != plan.advance_after)
                {
                    return Err(Error::Storage);
                }
                Ok(())
            },
            receipt,
        )?;
        let event = result.event.ok_or(Error::Storage)?;
        Ok(Posting {
            event_id: event.event_id,
            reference: event.reference,
            revision: result.revision.to_string(),
        })
    }
}

fn confirm(input: &DispatchEditWrite, preview: &DispatchEditPreview) -> Result<()> {
    if preview.requires_cost_confirmation && !input.confirm_estimated_cost {
        return Err(Error::InvalidInput(
            "Confirm the documented historical cost changes.",
        ));
    }
    if preview.requires_archive_confirmation && !input.confirm_archived_stock {
        return Err(Error::ArchivedDispatchStock);
    }
    if input.stock_shortages != preview.stock_shortages
        || input.historical_dispatch_shortages != preview.stock.dispatch_shortages()
    {
        return Err(Error::DispatchShortage);
    }
    let manual = preview
        .accounting
        .as_ref()
        .map(|plan| plan.affected_manual_receipts.as_slice())
        .unwrap_or_default();
    if input.manual_receipts != manual {
        return Err(Error::InvalidInput(
            "Confirm the specific changed manual receipt allocations.",
        ));
    }
    let ids: Vec<_> = input
        .draft
        .advance_amendments
        .iter()
        .map(|amendment| amendment.dispatch_id)
        .collect();
    if input.confirm_advance_amendments != ids {
        return Err(Error::InvalidInput(
            "Confirm the specific reviewed advance amendments.",
        ));
    }
    if !input.draft.return_credits.is_empty() && !input.confirm_return_credits {
        return Err(Error::InvalidInput(
            "Confirm the documented return credit changes.",
        ));
    }
    if input.carton_shortages != preview.stock.shortages {
        return Err(Error::CartonShortage);
    }
    if input.manual_material_shortages != preview.stock.manual_material_shortages {
        return Err(Error::MaterialShortage);
    }
    Ok(())
}

pub(super) fn verify(db: &Connection) -> Result<()> {
    let result = (|| {
        let mut query = db.prepare(
            "SELECT d.revision, d.superseded_revision, d.request, a.event_id, a.action,
                    a.business_date, a.reason, w.request_id, w.fingerprint, prior.event_id
             FROM dispatch_edits AS d JOIN audit_log AS a USING (revision)
             JOIN write_requests AS w USING (revision)
             JOIN audit_log AS prior ON prior.revision = d.superseded_revision
             ORDER BY d.revision",
        )?;
        let mut rows = query.query([])?;
        while let Some(row) = rows.next()? {
            let revision = row.get::<_, i64>(0)?;
            let prior = row.get::<_, i64>(1)?;
            let input: DispatchEditWrite = serde_json::from_str(&row.get::<_, String>(2)?)?;
            let event = uuid_column(row, 3)?;
            if input.draft.dispatch_id != event
                || uuid_column(row, 9)? != event
                || row.get::<_, String>(4)? != "edit"
                || row.get::<_, String>(5)? != input.draft.business_date.to_string()
                || row.get::<_, String>(6)? != correction_reason(&input.draft.reason)?
                || uuid_column(row, 7)? != input.request_id
                || row.get::<_, Vec<u8>>(8)? != fingerprint(&(KIND, &input))?
                || parse_revision(&input.expected_data_revision)? != revision - 1
                || parse_revision(&input.draft.expected_dispatch_revision)? != prior
            {
                return Err(Error::InvalidSnapshot);
            }
            let (previous, proposed, plans, stock) = prepare(db, &input.draft, revision)?;
            stock.verify_dispatch_deductions(db, revision)?;
            let actual = history::read_at(db, event, revision + 1)?;
            if previous.customer_id != actual.customer_id
                || input.draft.branch_id != actual.branch_id
                || serde_json::to_vec(&proposed.lines)? != serde_json::to_vec(&actual.lines)?
                || (proposed.cost_changed && !input.confirm_estimated_cost)
                || (actual.archived_stock_confirmed && !input.confirm_archived_stock)
                || (!input.draft.return_credits.is_empty() && !input.confirm_return_credits)
                || input.carton_shortages != stock.shortages
                || input.historical_dispatch_shortages != stock.dispatch_shortages()
                || input.manual_material_shortages != stock.manual_material_shortages
            {
                return Err(Error::InvalidSnapshot);
            }
            let accounting = plan_accounting(db, &input.draft, revision, &previous, &proposed)?;
            if let Some(accounting) = accounting {
                if input.manual_receipts != accounting.affected_manual_receipts {
                    return Err(Error::InvalidSnapshot);
                }
                verify_dispatch_replay(db, revision, previous.customer_id, &accounting)?;
            } else if !input.manual_receipts.is_empty()
                || (crate::db::migration::version(db)? >= 14 && db.query_row(
                    "SELECT EXISTS (SELECT 1 FROM dispatch_allocation_replay WHERE revision = ?1)
                            OR EXISTS (SELECT 1 FROM dispatch_advance_amendments WHERE revision = ?1)", [revision], |row| row.get(0)
                )?)
            {
                return Err(Error::InvalidSnapshot);
            }
            let shortages: Vec<_> = plans
                .iter()
                .filter(|plan| plan.impact.requires_shortage_confirmation)
                .map(|plan| plan.impact.colour_id)
                .collect();
            if input.stock_shortages != shortages
                || actual.shortage_confirmed != !shortages.is_empty()
            {
                return Err(Error::InvalidSnapshot);
            }
            for line in proposed.lines {
                let (item, _) = InventoryTarget::Finished {
                    colour_id: line.colour_id,
                }
                .resolve(db)?;
                if !matches!(item, StockItem::Finished { packing, .. } if packing == line.packing) {
                    return Err(Error::InvalidSnapshot);
                }
            }
        }
        Ok(())
    })();
    result.map_err(|_: Error| Error::InvalidSnapshot)
}
