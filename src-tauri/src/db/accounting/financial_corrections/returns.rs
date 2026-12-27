use std::collections::BTreeMap;

use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{AllocationKey, Amounts, Obligation, ReplayEntry, ZERO};
use crate::{
    Error, Result,
    db::{
        accounting::return_effects::{
            CashSource, ReturnAccounting, ReturnApplication, apply_return,
        },
        dispatch::DispatchLineSnapshot,
        opening_inventory::uuid_column,
    },
    values::Money,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct FundingLot {
    pub receipt: i64,
    pub created_by: i64,
    pub amount: Money,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ReturnChange {
    pub event_id: Uuid,
    pub reference: String,
    pub accounting: ReturnAccounting,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReturnCreditAmendment {
    pub return_id: Uuid,
    pub position: i64,
    pub credit_per_pair: Money,
    pub reason: String,
    pub evidence: String,
}

pub(in crate::db) struct RevisedDispatch<'a> {
    pub event_id: Uuid,
    pub lines: &'a [DispatchLineSnapshot],
    pub prior_revision: i64,
    pub prior_positions: &'a [Option<usize>],
    pub return_credits: &'a [ReturnCreditAmendment],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub(super) struct EffectKey {
    pub return_revision: i64,
    pub kind: &'static str,
    pub opening_revision: Option<i64>,
    pub dispatch_revision: Option<i64>,
    pub receipt_revision: Option<i64>,
    pub line_position: Option<i64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize)]
pub(super) struct AmountsDelta {
    pub amount: i64,
    pub cost: i64,
    pub margin: Option<i64>,
}

pub(super) type Effects = BTreeMap<EffectKey, AmountsDelta>;

pub(super) fn events(db: &Connection, customer: Uuid, before: i64) -> Result<Vec<ReplayEntry>> {
    if crate::db::migration::version(db)? < 15 {
        return Ok(Vec::new());
    }
    let mut query = db.prepare(
        "WITH activity AS (
            SELECT r.revision, 'return' AS kind FROM customer_returns AS r
            WHERE r.customer_id = ?1 AND r.revision < ?2
               AND NOT EXISTS (SELECT 1 FROM customer_return_voids AS v
                   WHERE v.return_revision = r.revision AND v.revision < ?2)
            UNION ALL
            SELECT f.revision, 'refund' FROM customer_refunds AS f
            JOIN customer_returns AS r ON r.revision = f.return_revision
            WHERE r.customer_id = ?1 AND f.revision < ?2
        )
        SELECT a.revision, e.event_id, e.reference, a.business_date, activity.kind, e.sequence
        FROM activity JOIN audit_log AS a USING (revision) JOIN posted_events AS e USING (event_id)",
    )?;
    Ok(query
        .query_map(params![customer.to_string(), before], |row| {
            Ok(ReplayEntry {
                revision: row.get(0)?,
                id: uuid_column(row, 1)?,
                reference: row.get(2)?,
                date: row.get(3)?,
                kind: row.get(4)?,
                sequence: row.get(5)?,
                face: ZERO,
                cost: None,
                cash: ZERO,
                advance: None,
                voided: false,
            })
        })?
        .collect::<rusqlite::Result<_>>()?)
}

fn linked_source(db: &Connection, revision: i64) -> Result<Option<(i64, Uuid)>> {
    Ok(db.query_row(
        "SELECT d.revision, a.event_id FROM customer_returns AS r
         LEFT JOIN dispatches AS d ON d.revision = r.dispatch_revision
         LEFT JOIN audit_log AS a ON a.revision = d.revision
         WHERE r.revision = ?1",
        [revision],
        |row| {
            let version: Option<i64> = row.get(0)?;
            version
                .map(|version| Ok((version, uuid_column(row, 1)?)))
                .transpose()
        },
    )?)
}

#[derive(Default)]
pub(super) struct ReplayedReturns {
    pub effects: Effects,
    pub preview: Vec<(i64, ReturnChange)>,
    cash_attribution: BTreeMap<(i64, i64), Money>,
    returned_pairs: BTreeMap<(Uuid, i64), i64>,
    pub reviewed_credits: usize,
}

pub(super) struct ReturnStep<'a> {
    pub db: &'a Connection,
    pub entry: &'a ReplayEntry,
    pub before: i64,
    pub obligations: &'a mut [Obligation],
    pub allocations: &'a BTreeMap<AllocationKey, Amounts>,
    pub lots: &'a mut Vec<FundingLot>,
    pub ordering: &'a BTreeMap<i64, (String, i64, Uuid, String)>,
    pub edited: Option<&'a RevisedDispatch<'a>>,
}

impl ReplayedReturns {
    pub(super) fn apply(&mut self, step: ReturnStep<'_>) -> Result<()> {
        let ReturnStep {
            db,
            entry,
            before,
            obligations,
            allocations,
            lots,
            ordering,
            edited,
        } = step;
        let prior_advance = lots
            .iter()
            .try_fold(ZERO, |total, lot| total.checked_add(lot.amount))?;
        let source = linked_source(db, entry.revision)?;
        let target = source.map(|(_, event)| {
            obligations.iter().find(|row| row.event_id == event)
                .map(|row| row.revision)
                .ok_or(Error::InvalidInput("A linked return has no eligible earlier dispatch. Review the original sale and return references."))
        }).transpose()?;
        let (credit, cost) = self.quote(db, entry, before, source, edited)?;
        let accounting = apply_return(
            obligations,
            ReturnApplication {
                date: &entry.date,
                source: target,
                credit,
                cost_to_reverse: cost,
            },
            prior_advance,
            |target, amount| self.release(allocations, ordering, target, amount),
        )?;
        for effect in &accounting.obligations {
            self.effects.insert(
                EffectKey {
                    return_revision: entry.revision,
                    kind: "obligation",
                    opening_revision: effect.target.opening,
                    dispatch_revision: effect.target.dispatch,
                    receipt_revision: None,
                    line_position: None,
                },
                AmountsDelta {
                    amount: effect.credit.paisa(),
                    cost: effect.cost_reversal.paisa(),
                    margin: effect.realised_margin.map(Money::paisa),
                },
            );
        }
        for effect in &accounting.cash_reallocations {
            let target = effect
                .target
                .opening
                .or(effect.target.dispatch)
                .ok_or(Error::Storage)?;
            let balance = self
                .cash_attribution
                .entry((effect.receipt_revision, target))
                .or_insert(ZERO);
            *balance = balance.checked_add(effect.cash)?;
            let merged = self
                .effects
                .entry(EffectKey {
                    return_revision: entry.revision,
                    kind: "cash",
                    opening_revision: effect.target.opening,
                    dispatch_revision: effect.target.dispatch,
                    receipt_revision: Some(effect.receipt_revision),
                    line_position: None,
                })
                .or_default();
            merged.amount = merged
                .amount
                .checked_add(effect.cash.paisa())
                .ok_or(Error::Overflow)?;
        }
        for (&receipt, &amount) in &accounting.advances {
            self.effects.insert(
                EffectKey {
                    return_revision: entry.revision,
                    kind: "advance",
                    opening_revision: None,
                    dispatch_revision: None,
                    receipt_revision: Some(receipt),
                    line_position: None,
                },
                AmountsDelta {
                    amount: amount.paisa(),
                    ..AmountsDelta::default()
                },
            );
            lots.push(FundingLot {
                receipt,
                created_by: entry.revision,
                amount,
            });
        }
        lots.sort_by_key(|lot| {
            (
                ordering
                    .get(&lot.receipt)
                    .map(|(date, seq, _, _)| (date.as_str(), *seq)),
                lot.created_by,
            )
        });
        self.preview.push((
            entry.revision,
            ReturnChange {
                event_id: entry.id,
                reference: entry.reference.clone(),
                accounting,
            },
        ));
        Ok(())
    }

    fn quote(
        &mut self,
        db: &Connection,
        entry: &ReplayEntry,
        before: i64,
        source: Option<(i64, Uuid)>,
        edited: Option<&RevisedDispatch<'_>>,
    ) -> Result<(Money, Money)> {
        let revision = entry.revision;
        let mut query = db.prepare(
            "SELECT l.position, l.dispatch_position, l.colour_id, l.packed_pairs + l.unpacked_pairs,
                l.damaged_pairs, l.credit_paisa + coalesce(sum(x.amount_paisa), 0),
                l.cost_per_pair_paisa + coalesce(sum(x.cost_paisa), 0) FROM customer_return_lines AS l
             LEFT JOIN customer_return_replay AS x ON x.return_revision = l.revision AND x.line_position = l.position
                AND x.kind = 'line' AND x.revision < ?2
             WHERE l.revision = ?1 GROUP BY l.position ORDER BY l.position",
        )?;
        let mut rows = query.query(params![revision, before])?;
        let mut credit = ZERO;
        let mut cost = ZERO;
        while let Some(row) = rows.next()? {
            let position: i64 = row.get(0)?;
            let linked_position: Option<i64> = row.get(1)?;
            let colour = uuid_column(row, 2)?;
            let sellable: i64 = row.get(3)?;
            let damaged: i64 = row.get(4)?;
            let mut amount = Money::from_paisa(row.get(5)?);
            let original_cost: Option<i64> = row.get(6)?;
            let mut unit_cost = original_cost;
            if let Some((version, event)) = source {
                let linked_position = linked_position.ok_or(Error::InvalidSnapshot)?;
                let pairs = sellable.checked_add(damaged).ok_or(Error::Overflow)?;
                if let Some(edited) = edited.filter(|edited| edited.event_id == event) {
                    let current_position = crate::db::dispatch::history::carry_line_position(
                        db,
                        version,
                        edited.prior_revision,
                        linked_position,
                    )?;
                    let returned = self
                        .returned_pairs
                        .entry((event, current_position))
                        .or_default();
                    *returned = returned.checked_add(pairs).ok_or(Error::Overflow)?;
                    let latest = edited.prior_positions.iter()
                        .position(|prior| prior.is_some_and(|index| i64::try_from(index).ok() == Some(current_position)))
                        .and_then(|index| edited.lines.get(index))
                        .filter(|line| line.colour_id == colour)
                        .ok_or(Error::InvalidInput("A posted return needs its documented sale line. Keep the linked line or review the return."))?;
                    if *returned > latest.totals.pairs.pairs() {
                        return Err(Error::InvalidInput(
                            "The corrected dispatch cannot support the already returned quantities.",
                        ));
                    }
                    let stored_price: i64 = db.query_row(
                        "SELECT selling_price_paisa FROM dispatch_lines WHERE revision = ?1 AND position = ?2",
                        params![edited.prior_revision,current_position], |row| row.get(0),
                    )?;
                    let amended = edited
                        .return_credits
                        .iter()
                        .find(|credit| credit.return_id == entry.id && credit.position == position);
                    if let Some(amended) = amended {
                        crate::db::write::correction_reason(&amended.reason)?;
                        crate::db::write::correction_reason(&amended.evidence)?;
                        amount = amended
                            .credit_per_pair
                            .nonnegative()?
                            .checked_times_pairs(crate::values::Pairs::from_pairs(pairs))?;
                        self.reviewed_credits = self
                            .reviewed_credits
                            .checked_add(1)
                            .ok_or(Error::Overflow)?;
                    }
                    if (amended.is_some() || latest.selling_price_per_pair.paisa() != stored_price)
                        && amount
                            > latest
                                .selling_price_per_pair
                                .checked_times_pairs(crate::values::Pairs::from_pairs(pairs))?
                    {
                        return Err(Error::InvalidInput(
                            "The original return credit needs documented review against the corrected sale price.",
                        ));
                    }
                    unit_cost = Some(latest.estimated_cost_per_pair.paisa());
                }
            }
            credit = credit.checked_add(amount)?;
            if let Some(unit) = unit_cost {
                cost = cost.checked_add(
                    Money::from_paisa(unit)
                        .checked_times_pairs(crate::values::Pairs::from_pairs(sellable))?,
                )?;
            }
            let key = EffectKey {
                return_revision: revision,
                kind: "line",
                opening_revision: None,
                dispatch_revision: None,
                receipt_revision: None,
                line_position: Some(position),
            };
            if let Some(unit) = unit_cost {
                self.effects.insert(
                    key,
                    AmountsDelta {
                        amount: amount.paisa(),
                        cost: unit,
                        margin: None,
                    },
                );
            }
        }
        Ok((credit, cost))
    }

    fn release(
        &self,
        allocations: &BTreeMap<AllocationKey, Amounts>,
        ordering: &BTreeMap<i64, (String, i64, Uuid, String)>,
        target: i64,
        mut remainder: Money,
    ) -> Result<Vec<CashSource>> {
        let mut used = BTreeMap::<i64, Money>::new();
        for (key, amounts) in allocations {
            if let Some(receipt) = key.receipt_revision
                && key.dispatch_revision == Some(target)
            {
                let total = used.entry(receipt).or_insert(ZERO);
                *total = total.checked_add(amounts.cash)?;
            }
        }
        for (&(receipt, revision), amount) in &self.cash_attribution {
            if revision == target {
                let total = used.entry(receipt).or_insert(ZERO);
                *total = total.checked_add(*amount)?;
            }
        }
        let mut ordered = used.into_iter().collect::<Vec<_>>();
        ordered.sort_by_key(|(receipt, _)| {
            std::cmp::Reverse(
                ordering
                    .get(receipt)
                    .map(|(date, seq, _, _)| (date.as_str(), *seq)),
            )
        });
        let mut cash = Vec::new();
        for (receipt, amount) in ordered {
            if remainder == ZERO {
                break;
            }
            let used = remainder.min(amount.nonnegative()?);
            if used > ZERO {
                let (_, _, id, reference) = ordering.get(&receipt).ok_or(Error::Storage)?;
                cash.push(CashSource {
                    revision: receipt,
                    id: *id,
                    reference: reference.clone(),
                    remaining: used,
                });
                remainder = remainder.checked_sub(used)?;
            }
        }
        if remainder > ZERO {
            return Err(Error::InvalidInput(
                "The return no longer has eligible receipt funding.",
            ));
        }
        Ok(cash)
    }
}

pub(super) fn spend_refund(
    db: &Connection,
    revision: i64,
    before: i64,
    replacement: Option<&BTreeMap<i64, Money>>,
    lots: &mut [FundingLot],
) -> Result<()> {
    let returned = db.query_row(
        "SELECT return_revision FROM customer_refunds WHERE revision = ?1",
        [revision],
        |row| row.get::<_, i64>(0),
    )?;
    let original;
    let spending = match replacement {
        Some(replacement) => replacement,
        None => {
            original = crate::db::returns::refunds::sources_at(db, revision, before)?;
            &original
        }
    };
    for (&receipt, &amount) in spending {
        let lot = lots.iter_mut().find(|lot| lot.receipt == receipt && lot.created_by == returned)
            .filter(|lot| lot.amount >= amount)
            .ok_or(Error::InvalidInput("The correction would invalidate the funding of a genuine refund. Review its receipt and return references under CORR-01."))?;
        lot.amount = lot.amount.checked_sub(amount)?;
    }
    Ok(())
}

pub(super) fn differences(
    db: &Connection,
    customer: Uuid,
    before: i64,
    proposed: &Effects,
) -> Result<Effects> {
    let mut query = db.prepare(
        "WITH effective_returns AS (
            SELECT revision FROM customer_returns AS r WHERE customer_id = ?1 AND revision < ?2
            AND NOT EXISTS (SELECT 1 FROM customer_return_voids WHERE return_revision = r.revision AND revision < ?2)
        ), effects AS (
            SELECT revision AS return_revision, 'obligation' AS kind, opening_revision, dispatch_revision,
                NULL AS receipt_revision, NULL AS line_position, credit_paisa AS amount, cost_reversal_paisa AS cost,
                realised_margin_paisa AS margin
            FROM customer_return_obligation_effects
            UNION ALL SELECT revision, 'cash', opening_revision, dispatch_revision, receipt_revision, NULL, cash_paisa, 0, NULL
            FROM customer_return_cash_effects
            UNION ALL SELECT revision, 'advance', NULL, NULL, receipt_revision, NULL, cash_paisa, 0, NULL
            FROM customer_return_advances
            UNION ALL SELECT revision, 'line', NULL, NULL, NULL, position, credit_paisa, cost_per_pair_paisa, NULL
            FROM customer_return_lines WHERE cost_per_pair_paisa IS NOT NULL
            UNION ALL SELECT return_revision, kind, opening_revision, dispatch_revision, receipt_revision, line_position,
                amount_paisa, cost_paisa, realised_margin_paisa FROM customer_return_replay WHERE revision < ?2
        )
        SELECT return_revision, kind, opening_revision, dispatch_revision, receipt_revision, line_position,
            sum(amount), sum(cost), sum(margin) FROM effects
        WHERE return_revision IN effective_returns GROUP BY 1, 2, 3, 4, 5, 6",
    )?;
    let baseline = query
        .query_map(params![customer.to_string(), before], read_effect)?
        .collect::<rusqlite::Result<Effects>>()?;
    let mut changes = Effects::new();
    for key in baseline.keys().chain(proposed.keys()) {
        let old = baseline.get(key).copied().unwrap_or_default();
        let new = proposed.get(key).copied().unwrap_or_default();
        if old == new {
            continue;
        }
        let subtract = |new: i64, old: i64| new.checked_sub(old).ok_or(Error::Overflow);
        let delta = AmountsDelta {
            amount: subtract(new.amount, old.amount)?,
            cost: subtract(new.cost, old.cost)?,
            margin: if new.margin.is_some() || old.margin.is_some() {
                Some(subtract(new.margin.unwrap_or(0), old.margin.unwrap_or(0))?)
            } else {
                None
            },
        };
        if delta.amount != 0 || delta.cost != 0 || delta.margin.is_some_and(|margin| margin != 0) {
            changes.insert(*key, delta);
        }
    }
    Ok(changes)
}

fn read_effect(row: &rusqlite::Row<'_>) -> rusqlite::Result<(EffectKey, AmountsDelta)> {
    let kind: String = row.get(1)?;
    let kind = match kind.as_str() {
        "obligation" => "obligation",
        "cash" => "cash",
        "advance" => "advance",
        "line" => "line",
        _ => return Err(rusqlite::Error::InvalidQuery),
    };
    Ok((
        EffectKey {
            return_revision: row.get(0)?,
            kind,
            opening_revision: row.get(2)?,
            dispatch_revision: row.get(3)?,
            receipt_revision: row.get(4)?,
            line_position: row.get(5)?,
        },
        AmountsDelta {
            amount: row.get(6)?,
            cost: row.get(7)?,
            margin: row.get(8)?,
        },
    ))
}

pub(super) fn save(db: &Connection, revision: i64, effects: &Effects) -> Result<()> {
    let mut insert = db.prepare(
        "INSERT INTO customer_return_replay VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
    )?;
    for (index, (key, amounts)) in effects.iter().enumerate() {
        insert.execute(params![
            revision,
            i64::try_from(index + 1).map_err(|_| Error::Overflow)?,
            key.return_revision,
            key.kind,
            key.opening_revision,
            key.dispatch_revision,
            key.receipt_revision,
            key.line_position,
            amounts.amount,
            amounts.cost,
            amounts.margin
        ])?;
    }
    Ok(())
}

pub(super) fn verify(db: &Connection, revision: i64, effects: &Effects) -> Result<()> {
    let mut statement = db.prepare(
        "SELECT return_revision, kind, opening_revision, dispatch_revision, receipt_revision, line_position,
            amount_paisa, cost_paisa, realised_margin_paisa FROM customer_return_replay WHERE revision = ?1 ORDER BY position",
    )?;
    let actual = statement
        .query_map([revision], read_effect)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    if !actual.iter().eq(effects
        .iter()
        .map(|(key, amounts)| (*key, *amounts))
        .collect::<Vec<_>>()
        .iter())
    {
        return Err(Error::InvalidSnapshot);
    }
    Ok(())
}
