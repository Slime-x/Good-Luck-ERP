mod history;
mod posting;
pub use history::{ArticleReturnRow, RefundOption, RefundRecord, ReturnHistoryRow, ReturnRecord};
mod refunds;
mod verify;
mod voids;

use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{
    Database, accounting::DispatchAccountEffects, dispatch, migration, opening_inventory::Source,
    parse_revision, revision, write::correction_reason,
};

use crate::{
    Error, Result,
    calendar::{BusinessDate, CalendarDates},
    db::dispatch::DispatchLineSnapshot,
    values::{Money, Pairs},
};
pub use posting::{CustomerReturnDraft, CustomerReturnPreview, CustomerReturnWrite};
pub use refunds::{RefundDraft, RefundPreview, RefundWrite};
pub(super) use verify::verify;
pub use voids::{ReturnVoidDraft, ReturnVoidPreview, ReturnVoidWrite};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LinkedReturnDraft {
    pub dispatch_id: Uuid,
    pub customer_id: Uuid,
    pub business_date: String,
    pub lines: Vec<LinkedReturnLine>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LinkedReturnLine {
    pub position: u32,
    pub packed_cartons: Pairs,
    pub unpacked_pairs: Pairs,
    pub damaged_pairs: Pairs,
    pub price_override: Option<ReturnPriceOverride>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReturnPriceOverride {
    pub credit_per_pair: Money,
    pub reason: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkedReturnQuote {
    pub data_revision: String,
    pub dispatch: Source,
    pub customer_id: Uuid,
    pub dates: CalendarDates,
    pub current_dispatch_account: DispatchAccountEffects,
    pub lines: Vec<LinkedReturnLineQuote>,
    pub requested_credit: Money,
    pub sellable_cost_to_reverse: Money,
    pub damaged_cost_to_retain: Money,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkedReturnLineQuote {
    pub position: u32,
    pub original: DispatchLineSnapshot,
    pub previously_returned_pairs: Pairs,
    pub remaining_pairs_after: Pairs,
    pub packed_cartons: Pairs,
    pub unpacked_pairs: Pairs,
    pub damaged_pairs: Pairs,
    pub total_pairs: Pairs,
    pub credit_per_pair: Money,
    pub override_reason: Option<String>,
    pub requested_credit: Money,
    pub sellable_cost_to_reverse: Money,
    pub damaged_cost_to_retain: Money,
}

impl Database {
    /// Quote physical intake and historical prices for a proposed linked return.
    /// The original quantity is the upper bound for this quote. Posting also requires
    /// effective return history, financial eligibility and a full reconciliation.
    pub fn quote_linked_return(&self, draft: &LinkedReturnDraft) -> Result<LinkedReturnQuote> {
        let date: BusinessDate = draft.business_date.parse()?;
        date.validate_posting(chrono::Utc::now(), true)?;
        let db = self.connection()?;
        let before = revision(&db)?.checked_add(1).ok_or(Error::Overflow)?;
        quote_linked(
            &db,
            draft.customer_id,
            draft.dispatch_id,
            date,
            &draft.lines,
            before,
        )
    }
}

fn quote_linked(
    db: &Connection,
    customer: Uuid,
    dispatch_id: Uuid,
    date: BusinessDate,
    inputs: &[LinkedReturnLine],
    before: i64,
) -> Result<LinkedReturnQuote> {
    let original = dispatch::read(db, dispatch_id)?;
    if original.customer_id != customer {
        return Err(Error::InvalidInput(
            "Select a dispatch from the returning customer's account.",
        ));
    }
    if date < original.source.business_date.parse()? {
        return Err(Error::InvalidInput(
            "The return date must be on or after the original dispatch date.",
        ));
    }
    if inputs.is_empty() || inputs.len() > original.lines.len() {
        return Err(Error::InvalidInput(
            "Select at least one original dispatch line and enter each selected line once.",
        ));
    }
    let mut source_lines: Vec<_> = original.lines.into_iter().map(Some).collect();
    let mut quote = LinkedReturnQuote {
        data_revision: (before - 1).to_string(),
        dispatch: original.source,
        customer_id: original.customer_id,
        dates: date.calendars(),
        current_dispatch_account: original.account,
        lines: Vec::with_capacity(inputs.len()),
        requested_credit: Money::from_paisa(0),
        sellable_cost_to_reverse: Money::from_paisa(0),
        damaged_cost_to_retain: Money::from_paisa(0),
    };
    let dispatch_revision = parse_revision(&quote.dispatch.posting.revision)?;
    if dispatch_revision >= before || !dispatch::is_effective(db, dispatch_revision, before)? {
        return Err(Error::EventUnavailable);
    }
    let has_returns = migration::version(db)? >= 10;
    for input in inputs {
        let index = input.position.checked_sub(1).ok_or(Error::InvalidInput(
            "Select a valid original dispatch line.",
        ))? as usize;
        let original = source_lines
            .get_mut(index)
            .ok_or(Error::InvalidInput(
                "Select a valid original dispatch line.",
            ))?
            .take()
            .ok_or(Error::InvalidInput(
                "Enter each original dispatch line once.",
            ))?;
        let previous = if has_returns {
            db.query_row(
                    "SELECT coalesce(sum(l.packed_pairs + l.unpacked_pairs + l.damaged_pairs), 0)
                     FROM customer_return_lines AS l JOIN customer_returns AS r USING (revision)
                     WHERE r.dispatch_revision = ?1 AND l.dispatch_position = ?2 AND r.revision < ?3
                       AND NOT EXISTS (SELECT 1 FROM customer_return_voids AS v WHERE v.return_revision = r.revision AND v.revision < ?3)",
                    params![dispatch_revision, input.position, before],
                    |row| Ok(Pairs::from_pairs(row.get(0)?)),
                )?
        } else {
            Pairs::from_pairs(0)
        };
        let line = quote_line(input, original, previous)?;
        quote.requested_credit = quote.requested_credit.checked_add(line.requested_credit)?;
        quote.sellable_cost_to_reverse = quote
            .sellable_cost_to_reverse
            .checked_add(line.sellable_cost_to_reverse)?;
        quote.damaged_cost_to_retain = quote
            .damaged_cost_to_retain
            .checked_add(line.damaged_cost_to_retain)?;
        quote.lines.push(line);
    }
    Ok(quote)
}

fn quote_line(
    input: &LinkedReturnLine,
    original: DispatchLineSnapshot,
    previously_returned_pairs: Pairs,
) -> Result<LinkedReturnLineQuote> {
    let packed_pairs = input
        .packed_cartons
        .nonnegative()?
        .pairs()
        .checked_mul(i64::from(original.packing.pairs_per_carton))
        .ok_or(Error::Overflow)?;
    let sellable =
        Pairs::from_pairs(packed_pairs).checked_add(input.unpacked_pairs.nonnegative()?)?;
    let total_pairs = sellable.checked_add(input.damaged_pairs.nonnegative()?)?;
    let available = original
        .totals
        .pairs
        .checked_sub(previously_returned_pairs)?
        .nonnegative()?;
    if total_pairs.pairs() == 0 || total_pairs > available {
        return Err(Error::InvalidInput(
            "Enter a positive return quantity within the remaining quantity on the dispatch line.",
        ));
    }
    let (credit_per_pair, override_reason) = match &input.price_override {
        Some(value) => (
            value.credit_per_pair.nonnegative()?,
            Some(correction_reason(&value.reason)?.to_owned()),
        ),
        None => (original.selling_price_per_pair, None),
    };
    Ok(LinkedReturnLineQuote {
        position: input.position,
        requested_credit: credit_per_pair.checked_times_pairs(total_pairs)?,
        sellable_cost_to_reverse: original
            .estimated_cost_per_pair
            .checked_times_pairs(sellable)?,
        damaged_cost_to_retain: original
            .estimated_cost_per_pair
            .checked_times_pairs(input.damaged_pairs)?,
        original,
        previously_returned_pairs,
        remaining_pairs_after: available.checked_sub(total_pairs)?,
        packed_cartons: input.packed_cartons,
        unpacked_pairs: input.unpacked_pairs,
        damaged_pairs: input.damaged_pairs,
        total_pairs,
        credit_per_pair,
        override_reason,
    })
}
