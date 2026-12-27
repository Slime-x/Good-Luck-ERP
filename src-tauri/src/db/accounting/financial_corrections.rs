mod returns;

use std::collections::{BTreeMap, BTreeSet};

pub use returns::ReturnCreditAmendment;
pub(in crate::db) use returns::RevisedDispatch;
use returns::{Effects as ReturnEffects, FundingLot, ReplayedReturns, ReturnChange, ReturnStep};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use uuid::Uuid;

use super::{
    Allocation, AllocationInput, Obligation, ObligationKind, ZERO, fifo, ledger, manual, posting,
};
use crate::{
    Error, Result,
    calendar::BusinessDate,
    db::{
        Database, EventAction, EventRequest, ReferencePrefix,
        opening_inventory::{Posting, uuid_column},
        parse_revision,
        write::{correction_reason, fingerprint},
    },
    values::{Money, MoneyTotal},
};

const PREFIX: &str = "COR";

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReceiptCashCorrectionDraft {
    pub receipt_id: Uuid,
    pub reason: String,
    pub corrected_cash: Money,
    #[serde(default)]
    pub void_receipt: bool,
    #[serde(default)]
    pub manual_replacements: Vec<ManualReplacement>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ManualReplacement {
    pub receipt_id: Uuid,
    pub allocations: Vec<AllocationInput>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdvanceAmendment {
    pub dispatch_id: Uuid,
    pub reason: String,
    pub sources: Vec<AdvanceSource>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AdvanceSource {
    pub receipt_id: Uuid,
    pub amount: Money,
}

pub(in crate::db) struct DispatchFundingReview<'a> {
    pub manual: &'a [ManualReplacement],
    pub advances: &'a [AdvanceAmendment],
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReceiptCashCorrectionWrite {
    pub request_id: Uuid,
    pub expected_data_revision: String,
    pub confirmed: bool,
    #[serde(default)]
    pub confirm_manual_changes: bool,
    pub draft: ReceiptCashCorrectionDraft,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReceiptCashCorrectionPreview {
    pub data_revision: String,
    pub receipt_id: Uuid,
    pub receipt_reference: String,
    pub business_date: String,
    pub original_cash: Money,
    pub corrected_cash: Money,
    pub outstanding_before: Money,
    pub outstanding_after: Money,
    pub advance_before: Money,
    pub advance_after: Money,
    pub estimated_margin_change: MoneyTotal,
    pub affected_manual_receipts: Vec<Uuid>,
    pub allocation_changes: Vec<ReplayLine>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    affected_returns: Vec<ReturnChange>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
struct AllocationKey {
    event_revision: i64,
    receipt_revision: Option<i64>,
    opening_revision: Option<i64>,
    dispatch_revision: Option<i64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Amounts {
    cash: Money,
    waiver: Money,
    margin: Option<Money>,
}

impl Default for Amounts {
    fn default() -> Self {
        Self {
            cash: ZERO,
            waiver: ZERO,
            margin: None,
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReplayLine {
    #[serde(skip)]
    key: AllocationKey,
    pub affected_event_id: Uuid,
    pub affected_reference: String,
    pub receipt_id: Option<Uuid>,
    pub obligation_id: Uuid,
    pub obligation_reference: String,
    pub cash_change: Money,
    pub waiver_change: Money,
    pub estimated_margin_change: Option<Money>,
}

struct Plan {
    receipt_revision: i64,
    customer: Uuid,
    date: BusinessDate,
    preview: ReceiptCashCorrectionPreview,
    return_replay: ReturnEffects,
}

#[derive(Clone)]
struct ReplayEntry {
    revision: i64,
    id: Uuid,
    reference: String,
    date: String,
    kind: String,
    face: Money,
    cost: Option<Money>,
    cash: Money,
    advance: Option<Money>,
    voided: bool,
    sequence: i64,
}

fn request<P>(id: Uuid, date: BusinessDate, payload: P) -> Result<EventRequest<P>> {
    Ok(EventRequest {
        request_id: id,
        business_date: date,
        allow_backdate: true,
        action: EventAction::Post {
            prefix: ReferencePrefix::new(PREFIX)?,
        },
        payload,
    })
}

impl Database {
    pub fn preview_receipt_cash_correction(
        &self,
        draft: &ReceiptCashCorrectionDraft,
    ) -> Result<ReceiptCashCorrectionPreview> {
        let db = self.connection()?;
        let next = crate::db::revision(&db)?
            .checked_add(1)
            .ok_or(Error::Overflow)?;
        Ok(prepare(&db, next, draft)?.preview)
    }

    pub fn write_receipt_cash_correction(
        &self,
        input: &ReceiptCashCorrectionWrite,
    ) -> Result<Posting> {
        if !input.confirmed {
            return Err(Error::InvalidInput(
                "Review and confirm the historical receipt correction.",
            ));
        }
        let expected = parse_revision(&input.expected_data_revision)?;
        let written = self.write_and_read(
            input.request_id, &(PREFIX, input), time::OffsetDateTime::now_utc,
            |db, revision, _| {
                if revision - 1 != expected { return Err(Error::StaleRevision); }
                let plan = prepare(db, revision, &input.draft)?;
                if !input.confirm_manual_changes && !plan.preview.affected_manual_receipts.is_empty() {
                    return Err(Error::InvalidInput("Confirm each changed manual receipt allocation in the correction review."));
                }
                crate::db::write::append_event(db, revision, &request(input.request_id, plan.date, ())?)?;
                db.execute("INSERT INTO customer_receipt_financial_corrections VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![revision, plan.receipt_revision, input.draft.corrected_cash.paisa(),
                        input.draft.void_receipt, serde_json::to_string(input)?])?;
                let mut insert = db.prepare("INSERT INTO customer_allocation_replay VALUES
                    (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)")?;
                for (index, line) in plan.preview.allocation_changes.iter().enumerate() {
                    insert.execute(params![revision, i64::try_from(index + 1).map_err(|_| Error::Overflow)?,
                        line.key.event_revision, plan.customer.to_string(), line.key.receipt_revision,
                        line.key.opening_revision, line.key.dispatch_revision, line.cash_change.paisa(),
                        line.waiver_change.paisa(), line.estimated_margin_change.map(Money::paisa)])?;
                }
                if !plan.return_replay.is_empty() {
                    returns::save(db, revision, &plan.return_replay)?;
                }
                let account = ledger::account(db, plan.customer, None)?;
                if account.outstanding != plan.preview.outstanding_after || account.available_advance != plan.preview.advance_after {
                    return Err(Error::Storage);
                }
                Ok(())
            },
            crate::db::write::receipt,
        )?;
        posting(written)
    }
}

fn prepare(db: &Connection, revision: i64, draft: &ReceiptCashCorrectionDraft) -> Result<Plan> {
    correction_reason(&draft.reason)?;
    draft.corrected_cash.nonnegative()?;
    let effective_date =
        super::date_corrections::effective_date_expression(db, "a", "c.revision < ?2")?;
    let (receipt_revision, customer, date, reference) = db.query_row(
        &format!("SELECT r.revision, r.customer_id, {effective_date}, e.reference
         FROM customer_receipts AS r JOIN audit_log AS a USING (revision) JOIN posted_events AS e USING (event_id)
         WHERE e.event_id = ?1 AND r.revision < ?2"),
        params![draft.receipt_id.to_string(), revision],
        |row| Ok((row.get::<_, i64>(0)?, uuid_column(row, 1)?, row.get::<_, String>(2)?, row.get::<_, String>(3)?)),
    ).optional()?.ok_or(Error::EventUnavailable)?;
    let result = replay(
        db,
        revision,
        customer,
        ReplayChange::Receipt {
            revision: receipt_revision,
            cash: draft.corrected_cash,
            voided: draft.void_receipt,
        },
        DispatchFundingReview {
            manual: &draft.manual_replacements,
            advances: &[],
        },
    )?;
    if result.original_cash == draft.corrected_cash
        && result.allocation_changes.is_empty()
        && !draft.void_receipt
    {
        return Err(Error::InvalidInput(
            "Change the receipt amount or its reviewed allocations before confirming.",
        ));
    }
    Ok(Plan {
        receipt_revision,
        customer,
        date: date.parse()?,
        return_replay: result.return_replay,
        preview: ReceiptCashCorrectionPreview {
            data_revision: (revision - 1).to_string(),
            receipt_id: draft.receipt_id,
            receipt_reference: reference,
            business_date: date,
            original_cash: result.original_cash,
            corrected_cash: draft.corrected_cash,
            outstanding_before: result.outstanding_before,
            outstanding_after: result.outstanding_after,
            advance_before: result.advance_before,
            advance_after: result.advance_after,
            estimated_margin_change: result.estimated_margin_change,
            affected_manual_receipts: result.affected_manual_receipts,
            allocation_changes: result.allocation_changes,
            affected_returns: result.affected_returns,
        },
    })
}

enum ReplayChange<'a> {
    Receipt {
        revision: i64,
        cash: Money,
        voided: bool,
    },
    ReceiptDate {
        revision: i64,
        date: BusinessDate,
    },
    Refund {
        revision: i64,
        sources: &'a BTreeMap<i64, Money>,
    },
    ReturnVoid {
        revision: i64,
    },
    NewDispatch(Box<ReplayEntry>),
    Obligation {
        prior: i64,
        replacement: Option<Box<ReplayEntry>>,
        lines: Option<RevisedDispatch<'a>>,
    },
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomerReplay {
    #[serde(skip)]
    original_cash: Money,
    pub outstanding_before: Money,
    pub outstanding_after: Money,
    pub advance_before: Money,
    pub advance_after: Money,
    pub estimated_margin_change: MoneyTotal,
    pub affected_manual_receipts: Vec<Uuid>,
    pub approved_advance_changes: Vec<AdvanceAmendment>,
    #[serde(skip)]
    return_replay: ReturnEffects,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    affected_returns: Vec<ReturnChange>,
    pub allocation_changes: Vec<ReplayLine>,
}

fn replay(
    db: &Connection,
    revision: i64,
    customer: Uuid,
    change: ReplayChange<'_>,
    review: DispatchFundingReview<'_>,
) -> Result<CustomerReplay> {
    let return_activity = db.query_row(
        "SELECT EXISTS (SELECT 1 FROM customer_returns WHERE customer_id = ?1 AND revision < ?2)",
        params![customer.to_string(), revision],
        |row| row.get::<_, bool>(0),
    )?;
    if return_activity && crate::db::migration::version(db)? < 15 {
        return Err(Error::InvalidInput(
            "This account has return activity. Keep the receipt as posted and record the receipt, return and any refund references for reconciliation under CORR-01.",
        ));
    }
    let before = ledger::account(db, customer, Some(revision))?;
    let baseline = baseline_allocations(db, customer, revision)?;
    let mut replacement = BTreeMap::new();
    for entry in review.manual {
        if replacement
            .insert(entry.receipt_id, &entry.allocations)
            .is_some()
        {
            return Err(Error::InvalidInput(
                "Enter one replacement allocation per receipt.",
            ));
        }
    }

    let mut amendments = BTreeMap::new();
    for amendment in review.advances {
        correction_reason(&amendment.reason)?;
        if amendments
            .insert(amendment.dispatch_id, amendment)
            .is_some()
        {
            return Err(Error::InvalidInput(
                "Review each explicit advance amendment once.",
            ));
        }
    }

    let mut obligations = Vec::<Obligation>::new();
    let mut funds = Vec::<FundingLot>::new();
    let mut proposed = BTreeMap::<AllocationKey, Amounts>::new();
    let mut manuals = BTreeMap::new();
    let mut original_cash = ZERO;
    let mut inputs = entries(db, customer, revision)?;
    if return_activity {
        inputs.extend(returns::events(db, customer, revision)?);
        inputs
            .sort_by(|left, right| (&left.date, left.sequence).cmp(&(&right.date, right.sequence)));
    }
    let mut return_replay = ReplayedReturns::default();
    let mut ordering = inputs
        .iter()
        .map(|entry| {
            (
                entry.revision,
                (
                    entry.date.clone(),
                    entry.sequence,
                    entry.id,
                    entry.reference.clone(),
                ),
            )
        })
        .collect::<BTreeMap<_, _>>();
    let prior_receipt_order = if let ReplayChange::ReceiptDate { revision, date } = change {
        let entry = inputs
            .iter_mut()
            .find(|entry| entry.revision == revision)
            .ok_or(Error::EventUnavailable)?;
        if entry.voided {
            return Err(Error::EventUnavailable);
        }
        entry.date = date.to_string();
        let (previous_date, sequence, _, _) = ordering.get_mut(&revision).ok_or(Error::Storage)?;
        Some((
            std::mem::replace(previous_date, entry.date.clone()),
            *sequence,
        ))
    } else {
        None
    };
    let original_ids = inputs
        .iter()
        .map(|entry| (entry.revision, entry.id))
        .collect::<BTreeMap<_, _>>();
    if let ReplayChange::NewDispatch(entry) = &change {
        inputs.push((**entry).clone());
    }
    if let ReplayChange::Obligation {
        prior, replacement, ..
    } = &change
    {
        let position = inputs
            .iter()
            .position(|entry| entry.revision == *prior)
            .ok_or(Error::EventUnavailable)?;
        if let Some(replacement) = replacement {
            inputs[position] = (**replacement).clone();
        } else {
            inputs.remove(position);
        }
    }
    if let ReplayChange::ReturnVoid { revision } = change {
        inputs.retain(|entry| entry.revision != revision);
    }
    inputs.sort_by(|left, right| (&left.date, left.sequence).cmp(&(&right.date, right.sequence)));
    for entry in inputs {
        if entry.kind == "return" {
            let edited = match &change {
                ReplayChange::Obligation { lines, .. } => lines.as_ref(),
                ReplayChange::Receipt { .. }
                | ReplayChange::ReceiptDate { .. }
                | ReplayChange::ReturnVoid { .. }
                | ReplayChange::Refund { .. }
                | ReplayChange::NewDispatch(_) => None,
            };
            return_replay.apply(ReturnStep {
                db,
                entry: &entry,
                before: revision,
                obligations: &mut obligations,
                allocations: &proposed,
                lots: &mut funds,
                ordering: &ordering,
                edited,
            })?;
            continue;
        }
        if entry.kind == "refund" {
            let replacement = match &change {
                ReplayChange::Refund { revision, sources } if *revision == entry.revision => {
                    Some(*sources)
                }
                _ => None,
            };
            returns::spend_refund(db, entry.revision, revision, replacement, &mut funds)?;
            continue;
        }
        if entry.kind == "opening" || entry.kind == "dispatch" {
            let previous_application = match &change {
                ReplayChange::Obligation {
                    prior,
                    replacement: Some(replacement),
                    ..
                } if replacement.revision == entry.revision => *prior,
                _ => entry.revision,
            };
            let kind = if entry.kind == "opening" {
                ObligationKind::Opening
            } else {
                ObligationKind::Dispatch
            };
            let mut target = Obligation {
                event_id: entry.id,
                reference: entry.reference,
                business_date: entry.date,
                kind,
                face: entry.face,
                estimated_cost: entry.cost,
                allocated_cash: ZERO,
                waived: ZERO,
                outstanding: entry.face,
                revision: entry.revision,
            };
            if kind == ObligationKind::Dispatch && entry.advance != Some(Money::from_paisa(-1)) {
                let funding = if let Some(amendment) = amendments.remove(&entry.id) {
                    if entry.advance.is_none() {
                        return Err(Error::InvalidInput(
                            "Choose an existing explicit advance instruction to amend.",
                        ));
                    }
                    Some(amendment_amounts(amendment, &original_ids)?)
                } else if let Some(amendment) = prior_amendment(db, entry.id, revision)? {
                    Some(amendment_amounts(&amendment, &original_ids)?)
                } else if let Some(amount) = entry.advance
                    && matches!(
                        change,
                        ReplayChange::Obligation { .. }
                            | ReplayChange::ReturnVoid { .. }
                            | ReplayChange::Refund { .. }
                            | ReplayChange::ReceiptDate { .. }
                            | ReplayChange::NewDispatch(_)
                    )
                    && !matches!(&change, ReplayChange::NewDispatch(new) if new.revision == entry.revision)
                {
                    let saved = source_amounts(&baseline, previous_application);
                    let total = saved
                        .values()
                        .try_fold(ZERO, |total, amount| total.checked_add(*amount))?;
                    if total != amount {
                        return Err(Error::InvalidInput(
                            "The saved explicit advance funding cannot be established.",
                        ));
                    }
                    Some(saved)
                } else {
                    None
                };
                apply_dispatch_advance(
                    &mut target,
                    &mut funds,
                    &mut proposed,
                    entry.advance,
                    funding,
                )?;
            }
            obligations.push(target);
            continue;
        }

        let settlement = entry.kind == "settlement";
        let is_manual = entry.kind != "fifo";
        let mut cash = entry.cash;
        if let ReplayChange::Receipt {
            revision: target,
            cash: corrected,
            voided,
        } = change
            && entry.revision == target
        {
            original_cash = entry.cash;
            if entry.voided {
                return Err(Error::EventUnavailable);
            }
            if voided {
                if corrected != ZERO {
                    return Err(Error::InvalidInput(
                        "A voided receipt must have zero effective cash.",
                    ));
                }
                if is_manual {
                    manuals.insert(entry.revision, entry.id);
                }
                continue;
            }
            cash = corrected;
        }
        if entry.voided {
            continue;
        }
        if cash == ZERO && !settlement {
            return Err(Error::InvalidInput(
                "Use a void to remove a non-settlement cash receipt.",
            ));
        }
        let mut eligible = Vec::new();
        for target in &obligations {
            if target.outstanding > ZERO {
                eligible.push(Obligation {
                    event_id: target.event_id,
                    reference: target.reference.clone(),
                    business_date: target.business_date.clone(),
                    kind: target.kind,
                    face: target.face,
                    estimated_cost: target.estimated_cost,
                    allocated_cash: target.allocated_cash,
                    waived: target.waived,
                    outstanding: target.outstanding,
                    revision: target.revision,
                });
            }
        }
        let due = ledger::outstanding(&eligible)?;
        let effects = if is_manual {
            let prior = manual_inputs(&baseline, &original_ids, entry.revision);
            let lines = replacement
                .remove(&entry.id)
                .map(Vec::as_slice)
                .unwrap_or(&prior);
            if matches!(
                change,
                ReplayChange::Obligation { .. }
                    | ReplayChange::ReturnVoid { .. }
                    | ReplayChange::Refund { .. }
                    | ReplayChange::ReceiptDate { .. }
                    | ReplayChange::NewDispatch(_)
            ) && sum_waivers(lines)? != sum_waivers(&prior)?
            {
                return Err(Error::InvalidInput(
                    "Preserve the reviewed receipt's original total waiver.",
                ));
            }
            if instructions(lines) != instructions(&prior) {
                manuals.insert(entry.revision, entry.id);
            }
            manual(&eligible, lines, settlement, entry.revision).map_err(|_| Error::InvalidInput(
                "A manual or settlement allocation became ineligible. Supply reviewed replacement allocations for the affected receipt."
            ))?
        } else {
            fifo(&eligible, cash, entry.revision)?
        };
        let mut allocated = ZERO;
        let mut waived = ZERO;
        for effect in &effects {
            let target = obligations
                .iter_mut()
                .find(|row| row.revision == effect.target_revision)
                .ok_or(Error::Storage)?;
            target.outstanding = effect.outstanding_after;
            target.allocated_cash = target.allocated_cash.checked_add(effect.cash)?;
            target.waived = target.waived.checked_add(effect.waiver)?;
            allocated = allocated.checked_add(effect.cash)?;
            waived = waived.checked_add(effect.waiver)?;
            add_entry(&mut proposed, entry.revision, effect)?;
        }
        if settlement && (waived == ZERO || allocated != cash)
            || !settlement && allocated != cash.min(due)
        {
            return Err(Error::InvalidInput(
                "A manual receipt needs explicit replacement cash and waiver amounts that reconcile to the corrected eligible debt.",
            ));
        }
        let remaining = cash.checked_sub(allocated)?.nonnegative()?;
        if remaining > ZERO {
            funds.push(FundingLot {
                receipt: entry.revision,
                created_by: entry.revision,
                amount: remaining,
            });
        }
    }
    if !amendments.is_empty() {
        return Err(Error::InvalidInput(
            "Choose eligible explicit advance applications for the correction.",
        ));
    }
    if !replacement.is_empty() {
        return Err(Error::InvalidInput(
            "Choose eligible manual receipts on the corrected customer's account for replacement allocations.",
        ));
    }
    let mut lines = Vec::new();
    let mut changed_manuals = BTreeSet::new();
    let mut margin = 0_i128;
    let effective_date =
        super::date_corrections::effective_date_expression(db, "a", "c.revision < ?2")?;
    let mut source = db.prepare(&format!(
        "SELECT a.event_id, e.reference, {effective_date}, e.sequence FROM audit_log AS a
         JOIN posted_events AS e USING (event_id) WHERE a.revision = ?1 AND ?2 IS NOT NULL",
    ))?;
    let mut event_order = |source_revision| {
        if let ReplayChange::Obligation {
            replacement: Some(replacement),
            ..
        } = &change
            && replacement.revision == source_revision
        {
            return Ok((
                replacement.id,
                replacement.reference.clone(),
                (replacement.date.clone(), replacement.sequence),
            ));
        }
        if let Some((date, sequence, id, reference)) = ordering.get(&source_revision) {
            return Ok((*id, reference.clone(), (date.clone(), *sequence)));
        }
        source.query_row(params![source_revision, revision], |row| {
            Ok((
                uuid_column(row, 0)?,
                row.get::<_, String>(1)?,
                (row.get::<_, String>(2)?, row.get::<_, i64>(3)?),
            ))
        })
    };
    let first_affected = match &change {
        ReplayChange::Receipt { revision, .. }
        | ReplayChange::ReturnVoid { revision }
        | ReplayChange::Refund { revision, .. } => event_order(*revision)?.2,
        ReplayChange::ReceiptDate { revision, .. } => event_order(*revision)?
            .2
            .min(prior_receipt_order.ok_or(Error::Storage)?),
        ReplayChange::NewDispatch(entry) => event_order(entry.revision)?.2,
        ReplayChange::Obligation {
            prior,
            replacement: Some(replacement),
            ..
        } => event_order(*prior)?
            .2
            .min(event_order(replacement.revision)?.2),
        ReplayChange::Obligation {
            prior,
            replacement: None,
            ..
        } => event_order(*prior)?.2,
    };
    for key in baseline
        .keys()
        .chain(proposed.keys())
        .copied()
        .collect::<BTreeSet<_>>()
    {
        let before = baseline.get(&key).copied().unwrap_or_default();
        let after = proposed.get(&key).copied().unwrap_or_default();
        if before == after {
            continue;
        }
        let cash_change = after.cash.checked_sub(before.cash)?;
        let waiver_change = after.waiver.checked_sub(before.waiver)?;
        if (cash_change != ZERO || waiver_change != ZERO)
            && let Some(id) = manuals.get(&key.event_revision)
        {
            changed_manuals.insert(*id);
        }
        let estimated_margin_change = if before.margin.is_some() || after.margin.is_some() {
            Some(
                after
                    .margin
                    .unwrap_or(ZERO)
                    .checked_sub(before.margin.unwrap_or(ZERO))?,
            )
        } else {
            None
        };
        margin += i128::from(estimated_margin_change.unwrap_or(ZERO).paisa());
        let (affected_event_id, affected_reference, affected_order) =
            event_order(key.event_revision)?;
        if affected_order < first_affected {
            return Err(Error::InvalidInput(
                "This correction would change accounting before the selected receipt. Reconcile the earlier affected history first.",
            ));
        }
        let (obligation_id, obligation_reference, _) = event_order(
            key.opening_revision
                .or(key.dispatch_revision)
                .ok_or(Error::Storage)?,
        )?;
        let receipt_id = key
            .receipt_revision
            .map(|revision| event_order(revision).map(|event| event.0))
            .transpose()?;
        lines.push(ReplayLine {
            key,
            affected_event_id,
            affected_reference,
            receipt_id,
            obligation_id,
            obligation_reference,
            cash_change,
            waiver_change,
            estimated_margin_change,
        });
    }
    let advance_after = funds
        .into_iter()
        .try_fold(ZERO, |sum, lot| sum.checked_add(lot.amount))?;
    if let ReplayChange::Obligation {
        lines: Some(edited),
        ..
    } = &change
        && return_replay.reviewed_credits != edited.return_credits.len()
    {
        return Err(Error::InvalidInput(
            "Review each affected return credit once and identify its linked sale.",
        ));
    }
    let mut return_replay_effects = if return_activity {
        returns::differences(db, customer, revision, &return_replay.effects)?
    } else {
        ReturnEffects::new()
    };
    margin += return_replay_effects
        .values()
        .map(|delta| i128::from(delta.margin.unwrap_or(0)))
        .sum::<i128>();
    if let ReplayChange::ReturnVoid { revision } = change {
        // The return void projection already reverses the stored intake effects.
        return_replay_effects.retain(|key, _| key.return_revision != revision);
    }
    let affected_returns = return_replay
        .preview
        .into_iter()
        .filter(|(revision, _)| {
            return_replay_effects
                .keys()
                .any(|key| key.return_revision == *revision)
        })
        .map(|(_, preview)| preview)
        .collect();
    Ok(CustomerReplay {
        original_cash,
        return_replay: return_replay_effects,
        affected_returns,
        outstanding_before: before.outstanding,
        outstanding_after: ledger::outstanding(&obligations)?,
        advance_before: before.available_advance,
        advance_after,
        estimated_margin_change: MoneyTotal::from_paisa(margin),
        affected_manual_receipts: changed_manuals.into_iter().collect(),
        approved_advance_changes: review.advances.to_vec(),
        allocation_changes: lines,
    })
}

fn prior_amendment(
    db: &Connection,
    event_id: Uuid,
    before: i64,
) -> Result<Option<AdvanceAmendment>> {
    if crate::db::migration::version(db)? < 14 {
        return Ok(None);
    }
    db.query_row(
        "SELECT instruction FROM dispatch_advance_amendments
         WHERE dispatch_id = ?1 AND revision < ?2 ORDER BY revision DESC LIMIT 1",
        params![event_id.to_string(), before],
        |row| row.get::<_, String>(0),
    )
    .optional()?
    .map(|instruction| serde_json::from_str(&instruction).map_err(Into::into))
    .transpose()
}

fn amendment_amounts(
    amendment: &AdvanceAmendment,
    ids: &BTreeMap<i64, Uuid>,
) -> Result<BTreeMap<i64, Money>> {
    let mut amounts = BTreeMap::new();
    for source in &amendment.sources {
        let revision = ids
            .iter()
            .find_map(|(revision, id)| (*id == source.receipt_id).then_some(*revision))
            .ok_or(Error::InvalidInput(
                "Select an eligible named advance receipt.",
            ))?;
        if source.amount <= ZERO || amounts.insert(revision, source.amount).is_some() {
            return Err(Error::InvalidInput(
                "Enter one positive amount per named advance receipt.",
            ));
        }
    }
    Ok(amounts)
}

fn source_amounts(
    effects: &BTreeMap<AllocationKey, Amounts>,
    dispatch_revision: i64,
) -> BTreeMap<i64, Money> {
    effects
        .iter()
        .filter(|(key, amounts)| {
            key.event_revision == dispatch_revision
                && key.dispatch_revision == Some(dispatch_revision)
                && amounts.cash > ZERO
        })
        .filter_map(|(key, amounts)| key.receipt_revision.map(|receipt| (receipt, amounts.cash)))
        .collect()
}

fn apply_dispatch_advance(
    target: &mut Obligation,
    funds: &mut [FundingLot],
    effects: &mut BTreeMap<AllocationKey, Amounts>,
    advance: Option<Money>,
    mut named: Option<BTreeMap<i64, Money>>,
) -> Result<()> {
    let available = funds
        .iter()
        .try_fold(ZERO, |total, lot| total.checked_add(lot.amount))?;
    let allowed = available.min(target.face);
    let mut left = match &named {
        Some(amounts) => amounts
            .values()
            .try_fold(ZERO, |total, amount| total.checked_add(*amount))?,
        None => advance.unwrap_or(allowed),
    };
    let unfunded = || {
        Error::InvalidInput(
            "A later dispatch advance no longer has enough eligible funding. Review the named receipt and amount.",
        )
    };
    if left > allowed {
        return Err(unfunded());
    }
    for lot in funds {
        let cash = match &mut named {
            Some(amounts) => {
                let pending = amounts.entry(lot.receipt).or_insert(ZERO);
                let used = (*pending).min(lot.amount);
                *pending = pending.checked_sub(used)?;
                used
            }
            None => left.min(lot.amount),
        };
        if cash > ZERO {
            let effect = target.allocate(Some(lot.receipt), cash, ZERO)?;
            target.allocated_cash = target.allocated_cash.checked_add(cash)?;
            target.outstanding = effect.outstanding_after;
            add_entry(effects, target.revision, &effect)?;
            lot.amount = lot.amount.checked_sub(cash)?;
            left = left.checked_sub(cash)?;
        }
    }
    if left > ZERO {
        return Err(unfunded());
    }
    Ok(())
}

fn sum_waivers(lines: &[AllocationInput]) -> Result<Money> {
    lines
        .iter()
        .try_fold(ZERO, |total, line| total.checked_add(line.waiver))
}

fn instructions(lines: &[AllocationInput]) -> BTreeMap<Uuid, (i64, i64)> {
    lines
        .iter()
        .map(|line| (line.obligation_id, (line.cash.paisa(), line.waiver.paisa())))
        .collect()
}

pub(in crate::db) fn replay_dispatch(
    db: &Connection,
    revision: i64,
    prior: i64,
    date: BusinessDate,
    totals: &crate::db::dispatch::DispatchTotals,
    edited: Option<RevisedDispatch<'_>>,
    review: DispatchFundingReview<'_>,
) -> Result<CustomerReplay> {
    let (customer, event, reference, sequence, advance) = db.query_row(
        "SELECT d.customer_id, e.event_id, e.reference, e.sequence, d.advance_override_paisa
         FROM dispatches AS d JOIN audit_log AS a USING (revision) JOIN posted_events AS e USING (event_id)
         WHERE d.revision = ?1",
        [prior],
        |row| Ok((uuid_column(row, 0)?, uuid_column(row, 1)?, row.get::<_, String>(2)?,
                  row.get::<_, i64>(3)?, row.get::<_, Option<i64>>(4)?.map(Money::from_paisa))),
    )?;
    replay(
        db,
        revision,
        customer,
        ReplayChange::Obligation {
            prior,
            replacement: Some(Box::new(ReplayEntry {
                revision,
                id: event,
                reference,
                date: date.to_string(),
                kind: "dispatch".into(),
                face: totals.revenue,
                cost: Some(totals.estimated_cost),
                cash: ZERO,
                advance,
                voided: false,
                sequence,
            })),
            lines: edited,
        },
        review,
    )
}

pub(in crate::db) fn replay_new_dispatch(
    db: &Connection,
    revision: i64,
    customer: Uuid,
    target: &Obligation,
    sequence: i64,
    advance_override: Option<Money>,
    review: DispatchFundingReview<'_>,
) -> Result<CustomerReplay> {
    replay(
        db,
        revision,
        customer,
        ReplayChange::NewDispatch(Box::new(ReplayEntry {
            revision,
            id: target.event_id,
            reference: target.reference.clone(),
            date: target.business_date.clone(),
            kind: "dispatch".to_owned(),
            face: target.face,
            cost: target.estimated_cost,
            cash: ZERO,
            advance: advance_override,
            voided: false,
            sequence,
        })),
        review,
    )
}

pub(in crate::db) fn replay_dispatch_cancellation(
    db: &Connection,
    revision: i64,
    prior: i64,
    customer: Uuid,
    review: DispatchFundingReview<'_>,
) -> Result<CustomerReplay> {
    replay(
        db,
        revision,
        customer,
        ReplayChange::Obligation {
            prior,
            replacement: None,
            lines: None,
        },
        review,
    )
}

pub(in crate::db) fn replay_opening(
    db: &Connection,
    revision: i64,
    prior: i64,
    customer: Uuid,
    amount: Money,
    cost: Option<Money>,
    review: DispatchFundingReview<'_>,
) -> Result<CustomerReplay> {
    let (id, reference, date, sequence) = db.query_row(
        "SELECT e.event_id, e.reference, a.business_date, e.sequence
         FROM audit_log AS a JOIN posted_events AS e USING (event_id) WHERE a.revision = ?1",
        [prior],
        |row| Ok((uuid_column(row, 0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
    )?;
    replay(
        db,
        revision,
        customer,
        ReplayChange::Obligation {
            prior,
            replacement: Some(Box::new(ReplayEntry {
                revision,
                id,
                reference,
                date,
                kind: "opening".into(),
                face: amount,
                cost,
                cash: ZERO,
                advance: None,
                voided: false,
                sequence,
            })),
            lines: None,
        },
        review,
    )
}

pub(in crate::db) fn replay_refund_correction(
    db: &Connection,
    revision: i64,
    prior: i64,
    customer: Uuid,
    sources: &BTreeMap<i64, Money>,
    review: DispatchFundingReview<'_>,
) -> Result<CustomerReplay> {
    replay(
        db,
        revision,
        customer,
        ReplayChange::Refund {
            revision: prior,
            sources,
        },
        review,
    )
}

pub(super) fn replay_receipt_date(
    db: &Connection,
    revision: i64,
    receipt: i64,
    customer: Uuid,
    date: BusinessDate,
    review: DispatchFundingReview<'_>,
) -> Result<CustomerReplay> {
    replay(
        db,
        revision,
        customer,
        ReplayChange::ReceiptDate {
            revision: receipt,
            date,
        },
        review,
    )
}

pub(in crate::db) fn replay_return_void(
    db: &Connection,
    revision: i64,
    prior: i64,
    customer: Uuid,
    manual: &[ManualReplacement],
) -> Result<CustomerReplay> {
    replay(
        db,
        revision,
        customer,
        ReplayChange::ReturnVoid { revision: prior },
        DispatchFundingReview {
            manual,
            advances: &[],
        },
    )
}

pub(in crate::db) fn record_dispatch_replay(
    db: &Connection,
    revision: i64,
    customer: Uuid,
    result: &CustomerReplay,
) -> Result<()> {
    if !result.return_replay.is_empty() {
        returns::save(db, revision, &result.return_replay)?;
    }
    for amendment in &result.approved_advance_changes {
        db.execute(
            "INSERT INTO dispatch_advance_amendments (revision, dispatch_id, instruction) VALUES (?1, ?2, ?3)",
            params![revision, amendment.dispatch_id.to_string(), serde_json::to_string(amendment)?],
        )?;
    }
    let mut statement = db.prepare(
        "INSERT INTO dispatch_allocation_replay VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
    )?;
    for (index, line) in result.allocation_changes.iter().enumerate() {
        statement.execute(params![
            revision,
            i64::try_from(index + 1).map_err(|_| Error::Overflow)?,
            line.key.event_revision,
            customer.to_string(),
            line.key.receipt_revision,
            line.key.opening_revision,
            line.key.dispatch_revision,
            line.cash_change.paisa(),
            line.waiver_change.paisa(),
            line.estimated_margin_change.map(Money::paisa)
        ])?;
    }
    Ok(())
}

pub(in crate::db) fn verify_dispatch_replay(
    db: &Connection,
    revision: i64,
    customer: Uuid,
    result: &CustomerReplay,
) -> Result<()> {
    if crate::db::migration::version(db)? >= 15 {
        returns::verify(db, revision, &result.return_replay)?;
    }
    let mut query = db.prepare("SELECT dispatch_id, instruction FROM dispatch_advance_amendments WHERE revision = ?1 ORDER BY dispatch_id")?;
    let mut actual = BTreeMap::new();
    for row in query.query_map([revision], |row| {
        Ok((uuid_column(row, 0)?, row.get::<_, String>(1)?))
    })? {
        let (id, instruction) = row?;
        actual.insert(id, serde_json::from_str::<AdvanceAmendment>(&instruction)?);
    }
    let expected = result
        .approved_advance_changes
        .iter()
        .map(|amendment| (amendment.dispatch_id, amendment.clone()))
        .collect();
    if actual != expected {
        return Err(Error::InvalidSnapshot);
    }
    verify_effects(
        db,
        "dispatch_allocation_replay",
        revision,
        customer,
        &result.allocation_changes,
    )
}

fn add_entry(
    map: &mut BTreeMap<AllocationKey, Amounts>,
    revision: i64,
    effect: &Allocation,
) -> Result<()> {
    let (opening, dispatch) = match effect.target_kind {
        ObligationKind::Opening => (Some(effect.target_revision), None),
        ObligationKind::Dispatch => (None, Some(effect.target_revision)),
    };
    let key = AllocationKey {
        event_revision: revision,
        receipt_revision: effect.receipt_revision,
        opening_revision: opening,
        dispatch_revision: dispatch,
    };
    let value = map.entry(key).or_default();
    value.cash = value.cash.checked_add(effect.cash)?;
    value.waiver = value.waiver.checked_add(effect.waiver)?;
    if let Some(change) = effect.realised_margin {
        value.margin = Some(value.margin.unwrap_or(ZERO).checked_add(change)?);
    }
    Ok(())
}

fn manual_inputs(
    entries: &BTreeMap<AllocationKey, Amounts>,
    ids: &BTreeMap<i64, Uuid>,
    revision: i64,
) -> Vec<AllocationInput> {
    entries
        .iter()
        .filter(|(key, _)| key.event_revision == revision)
        .filter_map(|(key, amount)| {
            let target = ids.get(&key.opening_revision.or(key.dispatch_revision)?)?;
            Some(AllocationInput {
                obligation_id: *target,
                cash: amount.cash,
                waiver: amount.waiver,
            })
        })
        .collect()
}

pub(in crate::db) fn replay_relation(db: &Connection) -> Result<&'static str> {
    Ok(if crate::db::migration::version(db)? >= 14 {
        "customer_allocation_changes"
    } else {
        "customer_allocation_replay"
    })
}

fn baseline_allocations(
    db: &Connection,
    customer: Uuid,
    before: i64,
) -> Result<BTreeMap<AllocationKey, Amounts>> {
    let replay = replay_relation(db)?;
    let mut query = db.prepare(&format!(
        "WITH all_effects AS (
            SELECT revision AS event_revision, receipt_revision, opening_revision, dispatch_revision, cash_paisa, waiver_paisa, realised_margin_paisa
            FROM customer_allocations WHERE customer_id = ?1 AND revision < ?2
            UNION ALL SELECT event_revision, receipt_revision, opening_revision, dispatch_revision, cash_paisa, waiver_paisa, realised_margin_paisa
            FROM {replay} WHERE customer_id = ?1 AND revision < ?2
         )
         SELECT event_revision, receipt_revision, opening_revision, dispatch_revision,
                sum(cash_paisa), sum(waiver_paisa), sum(realised_margin_paisa)
         FROM all_effects GROUP BY event_revision, receipt_revision, opening_revision, dispatch_revision
         HAVING sum(cash_paisa) <> 0 OR sum(waiver_paisa) <> 0",
    ))?;
    let rows = query.query_map(params![customer.to_string(), before], |row| {
        Ok((
            AllocationKey {
                event_revision: row.get(0)?,
                receipt_revision: row.get(1)?,
                opening_revision: row.get(2)?,
                dispatch_revision: row.get(3)?,
            },
            Amounts {
                cash: Money::from_paisa(row.get(4)?),
                waiver: Money::from_paisa(row.get(5)?),
                margin: row.get::<_, Option<i64>>(6)?.map(Money::from_paisa),
            },
        ))
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

fn entries(db: &Connection, customer: Uuid, before: i64) -> Result<Vec<ReplayEntry>> {
    let ends = crate::db::dispatch::revision_ends(db)?.ok_or(Error::Storage)?;
    let effective_date =
        super::date_corrections::effective_date_expression(db, "a", "c.revision < ?2")?;
    let mut query = db.prepare(&format!(
        "WITH entries AS (
            SELECT o.revision, 'opening' AS kind, o.amount_paisa AS face, o.historical_cost_paisa AS cost,
                0 AS cash, NULL AS advance, 0 AS voided
            FROM opening_accounts AS o WHERE o.party_id = ?1 AND o.balance_kind = 'due' AND o.revision = (
                SELECT max(revision) FROM opening_accounts WHERE party_id = ?1 AND revision < ?2
            )
            UNION ALL
            SELECT d.revision, 'dispatch', d.revenue_paisa, d.estimated_cost_paisa, 0, d.advance_override_paisa, 0
            FROM dispatches AS d WHERE d.customer_id = ?1 AND d.revision < ?2 AND NOT EXISTS (
                SELECT 1 FROM {ends} AS c WHERE c.dispatch_revision = d.revision AND c.revision < ?2
            )
            UNION ALL
            SELECT r.revision, r.mode, 0, NULL, coalesce(c.cash_paisa, r.cash_paisa), NULL, coalesce(c.is_void, 0)
            FROM customer_receipts AS r LEFT JOIN customer_receipt_financial_corrections AS c ON c.revision = (
                SELECT max(revision) FROM customer_receipt_financial_corrections WHERE receipt_revision = r.revision AND revision < ?2
            ) WHERE r.customer_id = ?1 AND r.revision < ?2
         )
         SELECT r.revision, e.event_id, e.reference, {effective_date} AS effective_date,
                r.kind, r.face, r.cost, r.cash, r.advance, r.voided, e.sequence
         FROM entries AS r JOIN audit_log AS a USING (revision) JOIN posted_events AS e USING (event_id)
         ORDER BY effective_date, e.sequence",
    ))?;
    let rows = query.query_map(params![customer.to_string(), before], |row| {
        Ok(ReplayEntry {
            revision: row.get(0)?,
            id: uuid_column(row, 1)?,
            reference: row.get(2)?,
            date: row.get(3)?,
            kind: row.get(4)?,
            face: Money::from_paisa(row.get(5)?),
            cost: row.get::<_, Option<i64>>(6)?.map(Money::from_paisa),
            cash: Money::from_paisa(row.get(7)?),
            advance: row.get::<_, Option<i64>>(8)?.map(Money::from_paisa),
            voided: row.get(9)?,
            sequence: row.get(10)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub(in crate::db) fn verify(db: &Connection) -> Result<()> {
    verify_inner(db).map_err(|_| Error::InvalidSnapshot)
}

fn verify_inner(db: &Connection) -> Result<()> {
    let unmatched = db.query_row(
        "SELECT EXISTS (SELECT 1 FROM posted_events AS e WHERE e.prefix = 'COR' AND NOT EXISTS (
            SELECT 1 FROM customer_receipt_financial_corrections WHERE revision = e.created_revision
         ))",
        [],
        |row| row.get::<_, bool>(0),
    )?;
    if unmatched {
        return Err(Error::InvalidSnapshot);
    }
    let mut query = db.prepare(
        "SELECT c.revision, c.receipt_revision, c.cash_paisa, c.is_void, c.request, a.business_date,
                e.prefix, e.created_revision, w.request_id, w.fingerprint
         FROM customer_receipt_financial_corrections AS c JOIN audit_log AS a USING (revision)
         JOIN posted_events AS e USING (event_id) JOIN write_requests AS w USING (revision) ORDER BY c.revision",
    )?;
    let mut rows = query.query([])?;
    while let Some(row) = rows.next()? {
        let revision: i64 = row.get(0)?;
        let input: ReceiptCashCorrectionWrite = serde_json::from_str(&row.get::<_, String>(4)?)?;
        let plan = prepare(db, revision, &input.draft)?;
        if !input.confirmed
            || !input.confirm_manual_changes && !plan.preview.affected_manual_receipts.is_empty()
            || input.expected_data_revision != (revision - 1).to_string()
            || plan.receipt_revision != row.get::<_, i64>(1)?
            || input.draft.corrected_cash.paisa() != row.get::<_, i64>(2)?
            || input.draft.void_receipt != row.get::<_, bool>(3)?
            || plan.date.to_string() != row.get::<_, String>(5)?
            || row.get::<_, String>(6)? != PREFIX
            || row.get::<_, i64>(7)? != revision
            || input.request_id != uuid_column(row, 8)?
            || row.get::<_, Vec<u8>>(9)? != fingerprint(&(PREFIX, &input))?
        {
            return Err(Error::InvalidSnapshot);
        }
        if crate::db::migration::version(db)? >= 15 {
            returns::verify(db, revision, &plan.return_replay)?;
        }
        verify_effects(
            db,
            "customer_allocation_replay",
            revision,
            plan.customer,
            &plan.preview.allocation_changes,
        )?;
    }
    Ok(())
}

fn verify_effects(
    db: &Connection,
    table: &str,
    revision: i64,
    customer: Uuid,
    changes: &[ReplayLine],
) -> Result<()> {
    let actual: String = db.query_row(
        &format!("SELECT json_group_array(json_array(position, event_revision, customer_id, receipt_revision,
            opening_revision, dispatch_revision, cash_paisa, waiver_paisa, realised_margin_paisa) ORDER BY position)
         FROM {table} WHERE revision = ?1"),
        [revision], |row| row.get(0),
    )?;
    let expected: Vec<_> = changes
        .iter()
        .enumerate()
        .map(|(index, line)| {
            json!([
                index + 1,
                line.key.event_revision,
                customer,
                line.key.receipt_revision,
                line.key.opening_revision,
                line.key.dispatch_revision,
                line.cash_change.paisa(),
                line.waiver_change.paisa(),
                line.estimated_margin_change.map(Money::paisa)
            ])
        })
        .collect();
    if serde_json::from_str::<Vec<Value>>(&actual)? != expected {
        return Err(Error::InvalidSnapshot);
    }
    Ok(())
}
