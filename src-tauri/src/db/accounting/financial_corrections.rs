use std::collections::{BTreeMap, BTreeSet};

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
}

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
            input.request_id, &(PREFIX, input), chrono::Utc::now,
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
    let (receipt_revision, customer, date, reference) = db.query_row(
        "SELECT r.revision, r.customer_id, a.business_date, e.reference
         FROM customer_receipts AS r JOIN audit_log AS a USING (revision) JOIN posted_events AS e USING (event_id)
         WHERE e.event_id = ?1 AND r.revision < ?2",
        params![draft.receipt_id.to_string(), revision],
        |row| Ok((row.get::<_, i64>(0)?, uuid_column(row, 1)?, row.get::<_, String>(2)?, row.get::<_, String>(3)?)),
    ).optional()?.ok_or(Error::EventUnavailable)?;
    let return_activity = db.query_row(
        "SELECT EXISTS (SELECT 1 FROM customer_returns WHERE customer_id = ?1 AND revision < ?2)",
        params![customer.to_string(), revision],
        |row| row.get::<_, bool>(0),
    )?;
    if return_activity {
        return Err(Error::InvalidInput(
            "This account has return activity. Keep the receipt as posted and record the receipt, return and any refund references for reconciliation under CORR-01.",
        ));
    }
    let before = ledger::account(db, customer, Some(revision))?;
    let baseline = baseline_allocations(db, customer, revision)?;
    let mut replacement = BTreeMap::new();
    for entry in &draft.manual_replacements {
        if replacement
            .insert(entry.receipt_id, &entry.allocations)
            .is_some()
        {
            return Err(Error::InvalidInput(
                "Enter one replacement allocation per receipt.",
            ));
        }
    }

    let mut obligations = Vec::<Obligation>::new();
    let mut funds = Vec::<(i64, Money)>::new();
    let mut proposed = BTreeMap::<AllocationKey, Amounts>::new();
    let mut manuals = BTreeMap::new();
    let mut original_cash = ZERO;
    for entry in entries(db, customer, revision)? {
        if entry.kind == "opening" || entry.kind == "dispatch" {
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
                let available = funds
                    .iter()
                    .try_fold(ZERO, |total, (_, amount)| total.checked_add(*amount))?;
                let allowed = available.min(target.face);
                let mut left = entry.advance.unwrap_or(allowed);
                if left > allowed {
                    return Err(Error::InvalidInput(
                        "A later dispatch applied an explicit advance that this correction would no longer fund. Keep the receipt as posted and record the receipt and dispatch references for reconciliation under CORR-01.",
                    ));
                }
                for (source, amount) in &mut funds {
                    let cash = left.min(*amount);
                    if cash > ZERO {
                        let effect = target.allocate(Some(*source), cash, ZERO)?;
                        target.allocated_cash = target.allocated_cash.checked_add(cash)?;
                        target.outstanding = effect.outstanding_after;
                        add_entry(&mut proposed, entry.revision, &effect)?;
                        *amount = amount.checked_sub(cash)?;
                        left = left.checked_sub(cash)?;
                    }
                }
            }
            obligations.push(target);
            continue;
        }

        let is_target = entry.revision == receipt_revision;
        let settlement = entry.kind == "settlement";
        let is_manual = entry.kind != "fifo";
        if is_manual {
            manuals.insert(entry.revision, entry.id);
        }
        if is_target {
            original_cash = entry.cash;
            if entry.voided {
                return Err(Error::EventUnavailable);
            }
            if draft.void_receipt && draft.corrected_cash != ZERO {
                return Err(Error::InvalidInput(
                    "A voided receipt must have zero effective cash.",
                ));
            }
        }
        if entry.voided || (is_target && draft.void_receipt) {
            continue;
        }
        let cash = if is_target {
            draft.corrected_cash
        } else {
            entry.cash
        };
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
            let prior;
            let lines = if let Some(lines) = replacement.remove(&entry.id) {
                lines
            } else {
                prior = manual_inputs(&baseline, &obligations, entry.revision);
                &prior
            };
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
            funds.push((entry.revision, remaining));
        }
    }
    if !replacement.is_empty() {
        return Err(Error::InvalidInput(
            "Choose eligible manual receipts on the corrected customer's account for replacement allocations.",
        ));
    }
    let mut lines = Vec::new();
    let mut changed_manuals = BTreeSet::new();
    let mut margin = 0_i128;
    let mut source = db.prepare(
        "SELECT a.event_id, e.reference, a.business_date, e.sequence FROM audit_log AS a
         JOIN posted_events AS e USING (event_id) WHERE a.revision = ?1",
    )?;
    let mut event_order = |source_revision| {
        source.query_row([source_revision], |row| {
            Ok((
                uuid_column(row, 0)?,
                row.get::<_, String>(1)?,
                (row.get::<_, String>(2)?, row.get::<_, i64>(3)?),
            ))
        })
    };
    let (_, _, first_affected) = event_order(receipt_revision)?;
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
    if original_cash == draft.corrected_cash && lines.is_empty() && !draft.void_receipt {
        return Err(Error::InvalidInput(
            "Change the receipt amount or its reviewed allocations before confirming.",
        ));
    }
    let advance_after = funds
        .into_iter()
        .try_fold(ZERO, |sum, (_, cash)| sum.checked_add(cash))?;
    Ok(Plan {
        receipt_revision,
        customer,
        date: date.parse()?,
        preview: ReceiptCashCorrectionPreview {
            data_revision: (revision - 1).to_string(),
            receipt_id: draft.receipt_id,
            receipt_reference: reference,
            business_date: date,
            original_cash,
            corrected_cash: draft.corrected_cash,
            outstanding_before: before.outstanding,
            outstanding_after: ledger::outstanding(&obligations)?,
            advance_before: before.available_advance,
            advance_after,
            estimated_margin_change: MoneyTotal::from_paisa(margin),
            affected_manual_receipts: changed_manuals.into_iter().collect(),
            allocation_changes: lines,
        },
    })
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
    targets: &[Obligation],
    revision: i64,
) -> Vec<AllocationInput> {
    entries
        .iter()
        .filter(|(key, _)| key.event_revision == revision)
        .filter_map(|(key, amount)| {
            let target = targets
                .iter()
                .find(|row| Some(row.revision) == key.opening_revision.or(key.dispatch_revision))?;
            Some(AllocationInput {
                obligation_id: target.event_id,
                cash: amount.cash,
                waiver: amount.waiver,
            })
        })
        .collect()
}

fn baseline_allocations(
    db: &Connection,
    customer: Uuid,
    before: i64,
) -> Result<BTreeMap<AllocationKey, Amounts>> {
    let mut query = db.prepare(
        "WITH all_effects AS (
            SELECT revision AS event_revision, receipt_revision, opening_revision, dispatch_revision, cash_paisa, waiver_paisa, realised_margin_paisa
            FROM customer_allocations WHERE customer_id = ?1 AND revision < ?2
            UNION ALL SELECT event_revision, receipt_revision, opening_revision, dispatch_revision, cash_paisa, waiver_paisa, realised_margin_paisa
            FROM customer_allocation_replay WHERE customer_id = ?1 AND revision < ?2
         )
         SELECT event_revision, receipt_revision, opening_revision, dispatch_revision,
                sum(cash_paisa), sum(waiver_paisa), sum(realised_margin_paisa)
         FROM all_effects GROUP BY event_revision, receipt_revision, opening_revision, dispatch_revision
         HAVING sum(cash_paisa) <> 0 OR sum(waiver_paisa) <> 0",
    )?;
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
    let mut query = db.prepare(
        "WITH entries AS (
            SELECT o.revision, 'opening' AS kind, o.amount_paisa AS face, o.historical_cost_paisa AS cost,
                0 AS cash, NULL AS advance, 0 AS voided
            FROM opening_accounts AS o WHERE o.party_id = ?1 AND o.balance_kind = 'due' AND o.revision = (
                SELECT max(revision) FROM opening_accounts WHERE party_id = ?1 AND revision < ?2
            )
            UNION ALL
            SELECT d.revision, 'dispatch', d.revenue_paisa, d.estimated_cost_paisa, 0, d.advance_override_paisa, 0
            FROM dispatches AS d WHERE d.customer_id = ?1 AND d.revision < ?2 AND NOT EXISTS (
                SELECT 1 FROM dispatch_cancellations AS c WHERE c.dispatch_revision = d.revision AND c.revision < ?2
            )
            UNION ALL
            SELECT r.revision, r.mode, 0, NULL, coalesce(c.cash_paisa, r.cash_paisa), NULL, coalesce(c.is_void, 0)
            FROM customer_receipts AS r LEFT JOIN customer_receipt_financial_corrections AS c ON c.revision = (
                SELECT max(revision) FROM customer_receipt_financial_corrections WHERE receipt_revision = r.revision AND revision < ?2
            ) WHERE r.customer_id = ?1 AND r.revision < ?2
         )
         SELECT r.revision, e.event_id, e.reference, a.business_date, r.kind, r.face, r.cost, r.cash, r.advance, r.voided
         FROM entries AS r JOIN audit_log AS a USING (revision) JOIN posted_events AS e USING (event_id)
         ORDER BY a.business_date, e.sequence",
    )?;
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
        let actual: String = db.query_row(
            "SELECT json_group_array(json_array(position, event_revision, customer_id, receipt_revision,
                opening_revision, dispatch_revision, cash_paisa, waiver_paisa, realised_margin_paisa) ORDER BY position)
             FROM customer_allocation_replay WHERE revision = ?1",
            [revision], |row| row.get(0),
        )?;
        let expected: Vec<_> = plan
            .preview
            .allocation_changes
            .iter()
            .enumerate()
            .map(|(index, line)| {
                json!([
                    index + 1,
                    line.key.event_revision,
                    plan.customer,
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
    }
    Ok(())
}
