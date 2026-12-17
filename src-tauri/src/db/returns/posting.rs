use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{LinkedReturnLine, quote_linked};
use crate::{
    Error, Result,
    calendar::{BusinessDate, CalendarDates},
    db::{
        Database, EventAction, EventRequest, ReferencePrefix, WriteReceipt,
        accounting::{
            self,
            return_effects::{self, ReturnAccounting, ReturnSource},
        },
        opening_inventory::{
            Posting,
            stock::{ProductionImpact, reconcile_production},
        },
        parse_revision,
        write::correction_reason,
    },
    values::{Money, Pairs},
};

pub(super) const PREFIX: &str = "RET";
const ZERO: Money = Money::from_paisa(0);

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CustomerReturnDraft {
    pub customer_id: Uuid,
    pub business_date: String,
    pub notes: Option<String>,
    pub source: ReturnIntake,
}

#[derive(Deserialize, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum ReturnIntake {
    Linked {
        dispatch_id: Uuid,
        lines: Vec<LinkedReturnLine>,
    },
    Legacy {
        reason: String,
        lines: Vec<LegacyLine>,
    },
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LegacyLine {
    pub article_id: Uuid,
    pub colour_id: Uuid,
    pub packed_cartons: Pairs,
    pub unpacked_pairs: Pairs,
    pub damaged_pairs: Pairs,
    pub credit: Money,
    pub historical_cost_per_pair: Option<Money>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CustomerReturnWrite {
    pub request_id: Uuid,
    pub expected_data_revision: String,
    pub confirmed: bool,
    #[serde(default)]
    pub allow_backdate: bool,
    #[serde(default)]
    pub allow_carton_shortage: bool,
    pub draft: CustomerReturnDraft,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReturnLine {
    pub dispatch_position: Option<u32>,
    pub article_id: Uuid,
    pub colour_id: Uuid,
    pub packed_pairs: Pairs,
    pub unpacked_pairs: Pairs,
    pub damaged_pairs: Pairs,
    pub credit: Money,
    pub historical_cost_per_pair: Option<Money>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomerReturnPreview {
    pub data_revision: String,
    pub dates: CalendarDates,
    pub customer_id: Uuid,
    pub dispatch_id: Option<Uuid>,
    pub lines: Vec<ReturnLine>,
    pub credit: Money,
    pub known_sellable_cost_to_reverse: Money,
    pub known_damaged_cost_to_retain: Money,
    pub pairs_with_unknown_cost: Pairs,
    pub accounting: ReturnAccounting,
    pub stock_reconciliation: ProductionImpact,
}

pub(super) struct PreparedReturn {
    pub dispatch_revision: Option<i64>,
    pub lines: Vec<ReturnLine>,
    pub credit: Money,
    pub recovered_cost: Money,
    pub retained_cost: Money,
    pub unknown_cost: Pairs,
    pub accounting: ReturnAccounting,
}

pub(super) fn request<P>(
    request_id: Uuid,
    backdate: bool,
    date: BusinessDate,
    payload: P,
) -> Result<EventRequest<P>> {
    Ok(EventRequest {
        request_id,
        business_date: date,
        allow_backdate: backdate,
        action: EventAction::Post {
            prefix: ReferencePrefix::new(PREFIX)?,
        },
        payload,
    })
}

impl Database {
    pub fn preview_customer_return(
        &self,
        draft: &CustomerReturnDraft,
    ) -> Result<CustomerReturnPreview> {
        let date = draft.business_date.parse()?;
        let request = request(Uuid::nil(), true, date, ())?;
        self.preview_event(&request, |tx, receipt| {
            let plan = prepare(tx, receipt.revision, date, draft)?;
            let review_input = serde_json::to_string(draft)?;
            save(
                tx,
                receipt.revision,
                draft.customer_id,
                &review_input,
                &plan,
            )?;
            let stock_reconciliation = reconcile_production(tx, receipt.revision, None)?;
            let dispatch_id = match draft.source {
                ReturnIntake::Linked { dispatch_id, .. } => Some(dispatch_id),
                ReturnIntake::Legacy { .. } => None,
            };
            Ok(CustomerReturnPreview {
                data_revision: (receipt.revision - 1).to_string(),
                dates: date.calendars(),
                customer_id: draft.customer_id,
                dispatch_id,
                lines: plan.lines,
                credit: plan.credit,
                known_sellable_cost_to_reverse: plan.recovered_cost,
                known_damaged_cost_to_retain: plan.retained_cost,
                pairs_with_unknown_cost: plan.unknown_cost,
                accounting: plan.accounting,
                stock_reconciliation,
            })
        })
    }

    pub fn write_customer_return(&self, input: &CustomerReturnWrite) -> Result<Posting> {
        if !input.confirmed {
            return Err(Error::InvalidInput(
                "Review and confirm the return effects before posting.",
            ));
        }
        let expected = parse_revision(&input.expected_data_revision)?;
        let date = input.draft.business_date.parse()?;
        let request = request(input.request_id, input.allow_backdate, date, input)?;
        let receipt = self.write_event(&request, |tx, receipt, _| {
            if receipt.revision - 1 != expected {
                return Err(Error::StaleRevision);
            }
            let plan = prepare(tx, receipt.revision, date, &input.draft)?;
            save(
                tx,
                receipt.revision,
                input.draft.customer_id,
                &serde_json::to_string(input)?,
                &plan,
            )?;
            reconcile_production(tx, receipt.revision, Some(input.allow_carton_shortage))?;
            accounting::dispatch_account(tx, input.draft.customer_id, None)?;
            Ok(())
        })?;
        posting(receipt)
    }
}

pub(super) fn posting(receipt: WriteReceipt) -> Result<Posting> {
    let event = receipt.event.ok_or(Error::Storage)?;
    Ok(Posting {
        event_id: event.event_id,
        reference: event.reference,
        revision: receipt.revision.to_string(),
    })
}

pub(super) fn prepare(
    db: &Connection,
    revision: i64,
    date: BusinessDate,
    draft: &CustomerReturnDraft,
) -> Result<PreparedReturn> {
    let customer = draft.customer_id;
    accounting::validate_customer(db, customer)?;
    if draft
        .notes
        .as_ref()
        .is_some_and(|notes| notes.chars().count() > 500 || notes.contains('\0'))
    {
        return Err(Error::InvalidInput(
            "Enter return notes of at most 500 characters.",
        ));
    }
    let business_date = date.to_string();
    return_effects::guard_later_activity(db, customer, revision, &business_date)?;
    let (original, lines) = match &draft.source {
        ReturnIntake::Linked { dispatch_id, lines } => {
            let quote = quote_linked(db, customer, *dispatch_id, date, lines, revision)?;
            let dispatch_revision = parse_revision(&quote.dispatch.posting.revision)?;
            let original_cost = db.query_row(
                "SELECT estimated_cost_paisa FROM dispatches WHERE revision = ?1",
                [dispatch_revision],
                |row| Ok(Money::from_paisa(row.get(0)?)),
            )?;
            let original = ReturnSource {
                revision: dispatch_revision,
                event_id: *dispatch_id,
                reference: quote.dispatch.posting.reference,
                date: quote.dispatch.business_date,
                original_cost,
            };
            let lines = quote
                .lines
                .into_iter()
                .map(|line| {
                    let packed_pairs = line
                        .total_pairs
                        .checked_sub(line.unpacked_pairs)?
                        .checked_sub(line.damaged_pairs)?;
                    Ok(ReturnLine {
                        dispatch_position: Some(line.position),
                        article_id: line.original.article_id,
                        colour_id: line.original.colour_id,
                        packed_pairs,
                        unpacked_pairs: line.unpacked_pairs,
                        damaged_pairs: line.damaged_pairs,
                        credit: line.requested_credit,
                        historical_cost_per_pair: Some(line.original.estimated_cost_per_pair),
                    })
                })
                .collect::<Result<Vec<_>>>()?;
            (Some(original), lines)
        }
        ReturnIntake::Legacy { reason, lines } => {
            correction_reason(reason)?;
            if !(1..=1000).contains(&lines.len()) {
                return Err(Error::InvalidInput(
                    "Enter between 1 and 1000 lines for a legacy return.",
                ));
            }
            (
                None,
                lines
                    .iter()
                    .map(|line| legacy_line(db, line))
                    .collect::<Result<Vec<_>>>()?,
            )
        }
    };
    let mut credit = ZERO;
    let mut recovered_cost = ZERO;
    let mut retained_cost = ZERO;
    let mut unknown_cost = Pairs::from_pairs(0);
    for line in &lines {
        let sellable = line.packed_pairs.checked_add(line.unpacked_pairs)?;
        credit = credit.checked_add(line.credit)?;
        if let Some(unit_cost) = line.historical_cost_per_pair {
            recovered_cost =
                recovered_cost.checked_add(unit_cost.checked_times_pairs(sellable)?)?;
            retained_cost =
                retained_cost.checked_add(unit_cost.checked_times_pairs(line.damaged_pairs)?)?;
        } else {
            unknown_cost = unknown_cost.checked_add(sellable.checked_add(line.damaged_pairs)?)?;
        }
    }
    let dispatch_revision = original.as_ref().map(|row| row.revision);
    let accounting = return_effects::plan(
        db,
        customer,
        revision,
        &business_date,
        original,
        credit,
        recovered_cost,
    )?;
    Ok(PreparedReturn {
        dispatch_revision,
        lines,
        credit,
        recovered_cost,
        retained_cost,
        unknown_cost,
        accounting,
    })
}

fn legacy_line(db: &Connection, line: &LegacyLine) -> Result<ReturnLine> {
    let capacity = db.query_row(
        "SELECT a.pairs_per_carton FROM article_colours AS c JOIN articles AS a ON a.id = c.article_id
         WHERE c.id = ?1 AND a.id = ?2",
        params![line.colour_id.to_string(), line.article_id.to_string()],
        |row| row.get::<_, i64>(0),
    ).optional()?.ok_or(Error::MasterUnavailable)?;
    let packed = line
        .packed_cartons
        .nonnegative()?
        .pairs()
        .checked_mul(capacity)
        .ok_or(Error::Overflow)?;
    let packed_pairs = Pairs::from_pairs(packed);
    if packed_pairs
        .checked_add(line.unpacked_pairs.nonnegative()?)?
        .checked_add(line.damaged_pairs.nonnegative()?)?
        .pairs()
        == 0
    {
        return Err(Error::InvalidInput(
            "Enter a positive number of returned pairs.",
        ));
    }
    Ok(ReturnLine {
        dispatch_position: None,
        article_id: line.article_id,
        colour_id: line.colour_id,
        packed_pairs,
        unpacked_pairs: line.unpacked_pairs,
        damaged_pairs: line.damaged_pairs,
        credit: line.credit.nonnegative()?,
        historical_cost_per_pair: line
            .historical_cost_per_pair
            .map(Money::nonnegative)
            .transpose()?,
    })
}

fn save(
    db: &Connection,
    revision: i64,
    customer: Uuid,
    input: &str,
    plan: &PreparedReturn,
) -> Result<()> {
    db.execute(
        "INSERT INTO customer_returns VALUES (?1, ?2, ?3, ?4)",
        params![
            revision,
            customer.to_string(),
            plan.dispatch_revision,
            input
        ],
    )?;
    let mut insert = db
        .prepare("INSERT INTO customer_return_lines VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)")?;
    for (index, line) in plan.lines.iter().enumerate() {
        insert.execute(params![
            revision,
            i64::try_from(index + 1).map_err(|_| Error::Overflow)?,
            line.dispatch_position,
            line.colour_id.to_string(),
            line.packed_pairs.pairs(),
            line.unpacked_pairs.pairs(),
            line.damaged_pairs.pairs(),
            line.credit.paisa(),
            line.historical_cost_per_pair.map(Money::paisa)
        ])?;
    }
    return_effects::save(db, revision, customer, &plan.accounting)
}
