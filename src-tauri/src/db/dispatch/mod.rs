mod corrections;
mod edits;
mod historical_posts;
pub(super) mod history;

use std::collections::BTreeMap;

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{
    Database, EventAction, EventRequest, ReferencePrefix, WriteReceipt,
    accounting::{self, AdvanceApplication, DispatchAdvances, Obligation, ObligationKind},
    master::Packing,
    opening_inventory::{
        Posting, Source,
        stock::{
            InventoryTarget, MovementChange, ProductionImpact, StockItem, dispatch as stock,
            preview_dispatch_removal,
        },
    },
    parse_revision, revision,
};
use crate::{
    Error, Result,
    calendar::{BusinessDate, CalendarDates},
    values::{Money, MoneyTotal, Pairs, cumulative_estimated_margin},
};

pub(super) use corrections::verify as verify_cancellations;
pub use corrections::{
    DispatchCancellationDraft, DispatchCancellationPreview, DispatchCancellationWrite,
};
pub use edits::{DispatchEditDraft, DispatchEditLine, DispatchEditPreview, DispatchEditWrite};
pub use historical_posts::{
    HistoricalDispatchDraft, HistoricalDispatchPreview, HistoricalDispatchWrite,
};
pub use history::{
    ArticleDispatch, ArticleDispatchColour, DispatchHistoryRow, DispatchRange, DispatchRecord,
    DispatchSale,
};
pub use stock::{DispatchStockBalance, DispatchStockImpact};

const PREFIX: &str = "D";

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DispatchDraft {
    pub business_date: String,
    pub customer_id: Uuid,
    pub branch_id: Option<Uuid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub advance_override: Option<Money>,
    pub lines: Vec<DispatchLine>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DispatchLine {
    pub article_id: Uuid,
    pub colour_id: Uuid,
    pub cartons: Pairs,
    pub loose_pairs: Pairs,
    pub selling_price_override: Option<Money>,
    pub estimated_cost_override: Option<Money>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DispatchWrite {
    pub request_id: Uuid,
    pub expected_data_revision: String,
    #[serde(default)]
    pub allow_backdate: bool,
    #[serde(default)]
    pub allow_archived_stock: bool,
    #[serde(default)]
    pub allow_stock_shortage: bool,
    pub draft: DispatchDraft,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DispatchPricingQuery {
    pub customer_id: Uuid,
    pub colour_id: Uuid,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DispatchPricing {
    pub selling_price_per_pair: Money,
    pub estimated_cost_per_pair: Money,
    pub price_source: String,
    pub cost_source: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DispatchPreview {
    pub data_revision: String,
    pub dates: CalendarDates,
    pub customer_id: Uuid,
    pub branch_id: Option<Uuid>,
    pub lines: Vec<DispatchLineSnapshot>,
    pub totals: DispatchTotals,
    pub estimated_margin_at_posting: Option<Money>,
    pub stock: Vec<DispatchStockImpact>,
    pub account: CustomerDispatchAccount,
    pub resulting_outstanding: Money,
    pub applied_advance: Money,
    pub remaining_advance: Money,
    pub advance_applications: Vec<AdvanceApplication>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DispatchLineSnapshot {
    pub article_id: Uuid,
    pub colour_id: Uuid,
    pub packing: Packing,
    pub cartons: Pairs,
    pub loose_pairs: Pairs,
    pub selling_price_per_pair: Money,
    pub estimated_cost_per_pair: Money,
    pub price_source: String,
    pub cost_source: String,
    pub archived: bool,
    pub totals: DispatchTotals,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DispatchTotals {
    pub pairs: Pairs,
    pub revenue: Money,
    pub estimated_cost: Money,
    pub estimated_gross_margin: Money,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DispatchVoidStockPreview {
    pub data_revision: String,
    pub dispatch: Source,
    pub removed_movements: Vec<MovementChange>,
    pub stock: ProductionImpact,
}

impl DispatchTotals {
    fn new(pairs: Pairs, revenue: Money, estimated_cost: Money) -> Result<Self> {
        Ok(Self {
            pairs,
            revenue,
            estimated_cost,
            estimated_gross_margin: revenue.checked_sub(estimated_cost)?,
        })
    }

    fn at_posting_loss(&self) -> Result<Option<Money>> {
        if self.revenue.paisa() != 0 {
            return Ok(None);
        }
        cumulative_estimated_margin(
            self.revenue,
            Some(self.estimated_cost),
            Money::from_paisa(0),
            Money::from_paisa(0),
        )
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomerDispatchAccount {
    pub opening_due: Money,
    pub opening_advance: Money,
    pub available_advance: Money,
    pub opening_outstanding: Money,
    pub dispatch_outstanding: Money,
    pub dispatch_due: MoneyTotal,
    pub outstanding: Money,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomerDispatchView {
    pub account: CustomerDispatchAccount,
    pub history: Vec<DispatchSale>,
}

impl DispatchDraft {
    fn request<P>(
        &self,
        request_id: Uuid,
        allow_backdate: bool,
        payload: P,
    ) -> Result<EventRequest<P>> {
        Ok(EventRequest {
            request_id,
            business_date: self.business_date.parse()?,
            allow_backdate,
            action: EventAction::Post {
                prefix: ReferencePrefix::new(PREFIX)?,
            },
            payload,
        })
    }
}

impl Database {
    pub fn preview_dispatch(&self, draft: &DispatchDraft) -> Result<DispatchPreview> {
        let request = draft.request(Uuid::nil(), true, ())?;
        self.preview_event(&request, |tx, receipt| {
            let (mut preview, plans, mut advances) =
                prepare(tx, receipt, request.business_date, draft)?;
            let archived = plans.iter().any(|plan| plan.impact.archived);
            let shortage = plans
                .iter()
                .any(|plan| plan.impact.requires_shortage_confirmation);
            save(
                tx,
                receipt.revision,
                &preview.contents(archived, shortage, draft.advance_override),
                &plans,
            )?;
            advances.save(tx, receipt.revision, draft.customer_id)?;
            preview.advance_applications = std::mem::take(&mut advances.applications);
            preview.stock = plans.into_iter().map(|plan| plan.impact).collect();
            Ok(preview)
        })
    }

    pub fn write_dispatch(&self, input: &DispatchWrite) -> Result<Posting> {
        let expected = parse_revision(&input.expected_data_revision)?;
        let request = input
            .draft
            .request(input.request_id, input.allow_backdate, input)?;
        let receipt = self.write_event(&request, |tx, receipt, request| {
            if receipt.revision - 1 != expected {
                return Err(Error::StaleRevision);
            }
            let (preview, plans, advances) =
                prepare(tx, receipt, request.business_date, &input.draft)?;
            let archived = plans.iter().any(|plan| plan.impact.archived);
            let shortage = plans
                .iter()
                .any(|plan| plan.impact.requires_shortage_confirmation);
            if archived && !input.allow_archived_stock {
                return Err(Error::ArchivedDispatchStock);
            }
            if shortage && !input.allow_stock_shortage {
                return Err(Error::DispatchShortage);
            }
            save(
                tx,
                receipt.revision,
                &preview.contents(archived, shortage, input.draft.advance_override),
                &plans,
            )?;
            advances.save(tx, receipt.revision, input.draft.customer_id)
        })?;
        let event = receipt.event.ok_or(Error::Storage)?;
        Ok(Posting {
            event_id: event.event_id,
            reference: event.reference,
            revision: receipt.revision.to_string(),
        })
    }

    pub fn dispatch_pricing(&self, input: DispatchPricingQuery) -> Result<DispatchPricing> {
        let db = self.connection()?;
        let customer = input.customer_id.to_string();
        validate_customer(&db, &customer, None)?;
        pricing(&db, &customer, input.colour_id, None, None)
    }

    pub fn dispatch_history(&self, input: DispatchRange) -> Result<Vec<DispatchHistoryRow>> {
        let db = self.connection()?;
        history::list(&db, input, None)
    }

    pub fn dispatch_record(&self, event_id: Uuid) -> Result<DispatchRecord> {
        let db = self.connection()?;
        history::read(&db, event_id)
    }

    pub fn preview_dispatch_void_stock(&self, event_id: Uuid) -> Result<DispatchVoidStockPreview> {
        let db = self.connection()?;
        let original = history::read(&db, event_id)?;
        if !original.effective {
            return Err(Error::EventUnavailable);
        }
        let dispatch = original.source;
        let revision = revision(&db)?;
        let (removed_movements, stock) = preview_dispatch_removal(&db, revision, event_id, false)?;
        Ok(DispatchVoidStockPreview {
            data_revision: revision.to_string(),
            dispatch,
            removed_movements,
            stock,
        })
    }

    pub fn customer_dispatch_account(&self, customer_id: Uuid) -> Result<CustomerDispatchAccount> {
        let db = self.connection()?;
        read_customer_account(&db, customer_id)
    }

    pub fn customer_dispatches(&self, customer_id: Uuid) -> Result<CustomerDispatchView> {
        let db = self.connection()?;
        let account = read_customer_account(&db, customer_id)?;
        let history = history::list(&db, DispatchRange::default(), Some(customer_id))?
            .into_iter()
            .map(|row| row.sale)
            .collect();
        Ok(CustomerDispatchView { account, history })
    }

    pub fn article_dispatches(&self, article_id: Uuid) -> Result<Vec<ArticleDispatch>> {
        let db = self.connection()?;
        history::article(&db, article_id)
    }
}

pub(super) fn is_effective(db: &Connection, original: i64, before: i64) -> Result<bool> {
    let Some(ends) = revision_ends(db)? else {
        return Ok(true);
    };
    Ok(db.query_row(
        &format!("SELECT NOT EXISTS (SELECT 1 FROM {ends} WHERE dispatch_revision = ?1 AND revision < ?2)"),
        params![original, before], |row| row.get(0),
    )?)
}

pub(in crate::db) fn revision_ends(db: &Connection) -> Result<Option<&'static str>> {
    Ok(match super::migration::version(db)? {
        0..=9 => None,
        10..=12 => Some("dispatch_cancellations"),
        _ => Some("dispatch_revision_ends"),
    })
}

fn read_customer_account(db: &Connection, customer_id: Uuid) -> Result<CustomerDispatchAccount> {
    let exists: bool = db.query_row(
        "SELECT EXISTS (SELECT 1 FROM customers WHERE id = ?1)",
        [customer_id.to_string()],
        |row| row.get(0),
    )?;
    if !exists {
        return Err(Error::MasterUnavailable);
    }
    Ok(accounting::dispatch_account(db, customer_id, None)?.into())
}

fn prepare(
    db: &Connection,
    receipt: &WriteReceipt,
    date: BusinessDate,
    draft: &DispatchDraft,
) -> Result<(DispatchPreview, Vec<stock::Plan>, DispatchAdvances)> {
    if draft.lines.is_empty() {
        return Err(Error::InvalidInput("Enter at least one dispatch line."));
    }
    let customer_id = draft.customer_id.to_string();
    validate_customer(db, &customer_id, draft.branch_id)?;
    let dates = date.calendars();
    let account = accounting::dispatch_account(db, draft.customer_id, Some(receipt.revision))?;
    let mut lines = Vec::with_capacity(draft.lines.len());
    let mut demand = BTreeMap::<Uuid, stock::Demand>::new();
    let mut pairs = Pairs::from_pairs(0);
    let mut revenue = Money::from_paisa(0);
    let mut estimated_cost = Money::from_paisa(0);
    for line in &draft.lines {
        let snapshot = snapshot_line(db, &customer_id, line)?;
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
        estimated_cost = estimated_cost.checked_add(snapshot.totals.estimated_cost)?;
        lines.push(snapshot);
    }
    let plans: Vec<_> = demand
        .into_iter()
        .map(|(id, requested)| stock::plan(db, id, requested, receipt.revision - 1, &dates.ad))
        .collect::<Result<_>>()?;
    let event = receipt.event.as_ref().ok_or(Error::Storage)?;
    let zero = Money::from_paisa(0);
    let advances = accounting::dispatch_advances(
        db,
        draft.customer_id,
        Obligation {
            event_id: event.event_id,
            reference: event.reference.clone(),
            revision: receipt.revision,
            business_date: dates.ad.clone(),
            kind: ObligationKind::Dispatch,
            face: revenue,
            estimated_cost: Some(estimated_cost),
            allocated_cash: zero,
            waived: zero,
            outstanding: revenue,
        },
        draft.advance_override,
    )?;
    let resulting_outstanding = account
        .outstanding
        .checked_add(revenue.checked_sub(advances.applied)?)?;
    let totals = DispatchTotals::new(pairs, revenue, estimated_cost)?;
    let preview = DispatchPreview {
        data_revision: (receipt.revision - 1).to_string(),
        dates,
        customer_id: draft.customer_id,
        branch_id: draft.branch_id,
        lines,
        estimated_margin_at_posting: totals.at_posting_loss()?,
        totals,
        stock: Vec::new(),
        account: account.into(),
        resulting_outstanding,
        applied_advance: advances.applied,
        remaining_advance: advances.remaining,
        advance_applications: Vec::new(),
    };
    Ok((preview, plans, advances))
}

fn validate_customer(db: &Connection, customer_id: &str, branch_id: Option<Uuid>) -> Result<()> {
    if !db.query_row(
        "SELECT EXISTS (
             SELECT 1 FROM customers AS c JOIN master_entities AS e USING (id)
             WHERE c.id = ?1 AND e.archived = 0
         )",
        [customer_id],
        |row| row.get::<_, bool>(0),
    )? {
        return Err(Error::MasterUnavailable);
    }
    if let Some(branch_id) = branch_id
        && !db.query_row(
            "SELECT EXISTS (
                 SELECT 1 FROM customer_branches AS b JOIN master_entities AS e USING (id)
                 WHERE b.id = ?1 AND b.customer_id = ?2 AND e.archived = 0
             )",
            params![branch_id.to_string(), customer_id],
            |row| row.get::<_, bool>(0),
        )?
    {
        return Err(Error::InvalidInput(
            "Select an active delivery branch belonging to this customer.",
        ));
    }
    Ok(())
}

impl From<accounting::CustomerAccount> for CustomerDispatchAccount {
    fn from(account: accounting::CustomerAccount) -> Self {
        Self {
            opening_due: account.opening_due,
            opening_advance: Money::from_paisa(0),
            available_advance: account.available_advance,
            opening_outstanding: account.opening_outstanding,
            dispatch_outstanding: account.dispatch_outstanding,
            dispatch_due: account.dispatch_revenue,
            outstanding: account.outstanding,
        }
    }
}

// Schema 6 snapshots are checked before migration 0007 creates the accounting tables.
pub(super) fn legacy_account(db: &Connection, customer: Uuid) -> Result<()> {
    let (opening, dispatch): (i64, i64) = db.query_row(
        "SELECT coalesce((SELECT amount_paisa FROM opening_accounts
                         WHERE party_id = ?1 ORDER BY revision DESC LIMIT 1), 0),
                coalesce((SELECT sum(face_paisa) FROM dispatch_obligations WHERE customer_id = ?1), 0)",
        [customer.to_string()],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    Money::from_paisa(opening).checked_add(Money::from_paisa(dispatch))?;
    Ok(())
}

fn snapshot_line(
    db: &Connection,
    customer: &str,
    line: &DispatchLine,
) -> Result<DispatchLineSnapshot> {
    let (item, archived) = InventoryTarget::Finished {
        colour_id: line.colour_id,
    }
    .resolve(db)?;
    let StockItem::Finished {
        article_id,
        packing,
        ..
    } = item
    else {
        return Err(Error::Storage);
    };
    if article_id != line.article_id {
        return Err(Error::InvalidInput(
            "Select a colour belonging to the selected article.",
        ));
    }
    let pairs = stock::Demand {
        cartons: line.cartons,
        loose_pairs: line.loose_pairs,
        capacity: packing.pairs_per_carton.into(),
        archived,
    }
    .total_pairs()?;
    if pairs.pairs() == 0 {
        return Err(Error::InvalidInput(
            "Enter a positive quantity on every dispatch line.",
        ));
    }
    let DispatchPricing {
        selling_price_per_pair: selling_price,
        estimated_cost_per_pair: cost,
        price_source,
        cost_source,
    } = pricing(
        db,
        customer,
        line.colour_id,
        line.selling_price_override,
        line.estimated_cost_override,
    )?;
    Ok(DispatchLineSnapshot {
        article_id,
        colour_id: line.colour_id,
        packing,
        cartons: line.cartons,
        loose_pairs: line.loose_pairs,
        selling_price_per_pair: selling_price,
        estimated_cost_per_pair: cost,
        price_source,
        cost_source,
        archived,
        totals: DispatchTotals::new(
            pairs,
            selling_price.checked_times_pairs(pairs)?,
            cost.checked_times_pairs(pairs)?,
        )?,
    })
}

fn pricing(
    db: &Connection,
    customer: &str,
    colour_id: Uuid,
    selling_override: Option<Money>,
    cost_override: Option<Money>,
) -> Result<DispatchPricing> {
    let (catalogue_price, catalogue_cost, colour_cost, customer_price): (
        i64,
        i64,
        Option<i64>,
        Option<i64>,
    ) = db
        .query_row(
            "SELECT a.selling_price_paisa, a.production_cost_paisa, c.production_cost_paisa, (
             SELECT p.selling_price_paisa FROM customer_article_prices AS p
             JOIN master_entities AS price USING (id)
             WHERE p.article_id = a.id AND p.customer_id = ?1 AND price.archived = 0
         )
         FROM article_colours AS c JOIN articles AS a ON a.id = c.article_id
         WHERE c.id = ?2",
            params![customer, colour_id.to_string()],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .optional()?
        .ok_or(Error::MasterUnavailable)?;
    let (selling_price, price_source) = unit_amount(
        selling_override,
        customer_price,
        catalogue_price,
        "customer",
    )?;
    let (cost, cost_source) = unit_amount(cost_override, colour_cost, catalogue_cost, "colour")?;
    Ok(DispatchPricing {
        selling_price_per_pair: selling_price,
        estimated_cost_per_pair: cost,
        price_source,
        cost_source,
    })
}

fn unit_amount(
    override_amount: Option<Money>,
    preferred: Option<i64>,
    catalogue: i64,
    preferred_source: &str,
) -> Result<(Money, String)> {
    let (amount, source) = match (override_amount, preferred) {
        (Some(amount), _) => (amount, "override"),
        (None, Some(amount)) => (Money::from_paisa(amount), preferred_source),
        (None, None) => (Money::from_paisa(catalogue), "catalogue"),
    };
    Ok((amount.nonnegative()?, source.to_owned()))
}

struct DispatchContents<'a> {
    customer_id: Uuid,
    branch_id: Option<Uuid>,
    lines: &'a [DispatchLineSnapshot],
    totals: &'a DispatchTotals,
    archived: bool,
    shortage: bool,
    advance_override: Option<Money>,
}

impl DispatchPreview {
    fn contents(
        &self,
        archived: bool,
        shortage: bool,
        advance_override: Option<Money>,
    ) -> DispatchContents<'_> {
        DispatchContents {
            customer_id: self.customer_id,
            branch_id: self.branch_id,
            lines: &self.lines,
            totals: &self.totals,
            archived,
            shortage,
            advance_override,
        }
    }
}

fn save(
    db: &Connection,
    revision: i64,
    contents: &DispatchContents<'_>,
    plans: &[stock::Plan],
) -> Result<()> {
    let customer = contents.customer_id.to_string();
    let totals = &contents.totals;
    db.execute(
        "INSERT INTO dispatches
            (revision, customer_id, branch_id, line_count, total_pairs, revenue_paisa,
             estimated_cost_paisa, archived_stock_confirmed, shortage_confirmed, advance_override_paisa)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            revision,
            customer,
            contents.branch_id.map(|id| id.to_string()),
            i64::try_from(contents.lines.len()).map_err(|_| Error::Overflow)?,
            totals.pairs.pairs(),
            totals.revenue.paisa(),
            totals.estimated_cost.paisa(),
            contents.archived,
            contents.shortage,
            contents.advance_override.map(Money::paisa)
        ],
    )?;
    let mut insert = db.prepare(
        "INSERT INTO dispatch_lines
            (revision, position, article_id, colour_id, pairs_per_carton, carton_material_id,
             cartons, loose_pairs, selling_price_paisa, estimated_cost_paisa, price_source,
             cost_source, archived_variant)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
    )?;
    for (index, line) in contents.lines.iter().enumerate() {
        insert.execute(params![
            revision,
            i64::try_from(index + 1).map_err(|_| Error::Overflow)?,
            line.article_id.to_string(),
            line.colour_id.to_string(),
            line.packing.pairs_per_carton,
            line.packing.carton_material_id.to_string(),
            line.cartons.pairs(),
            line.loose_pairs.pairs(),
            line.selling_price_per_pair.paisa(),
            line.estimated_cost_per_pair.paisa(),
            line.price_source,
            line.cost_source,
            line.archived
        ])?;
    }
    for plan in plans {
        plan.record(db, revision)?;
    }
    if totals.revenue.paisa() > 0 {
        db.execute(
            "INSERT INTO dispatch_obligations (dispatch_revision, customer_id, face_paisa)
             VALUES (?1, ?2, ?3)",
            params![revision, customer, totals.revenue.paisa()],
        )?;
    }
    Ok(())
}

pub(super) fn verify_state(db: &Connection) -> Result<()> {
    history::verify(db)?;
    if super::migration::version(db)? >= 13 {
        edits::verify(db)?;
    }
    historical_posts::verify(db)?;
    Ok(())
}
