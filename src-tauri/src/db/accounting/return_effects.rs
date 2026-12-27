use std::collections::BTreeMap;

use rusqlite::{Connection, params};
use serde::Serialize;
use uuid::Uuid;

use super::{Obligation, ObligationKind, ZERO, ledger};
use crate::{
    Error, Result,
    db::opening_inventory::uuid_column,
    values::{Money, MoneyTotal},
};

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ObligationEffect {
    pub event_id: Uuid,
    pub reference: String,
    pub credit: Money,
    pub cost_reversal: Money,
    pub realised_margin: Option<Money>,
    #[serde(skip)]
    pub(in crate::db) target: Target,
}

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub(in crate::db) struct Target {
    pub opening: Option<i64>,
    pub dispatch: Option<i64>,
}

impl From<&Obligation> for Target {
    fn from(row: &Obligation) -> Self {
        match row.kind {
            ObligationKind::Opening => Self {
                opening: Some(row.revision),
                dispatch: None,
            },
            ObligationKind::Dispatch => Self {
                opening: None,
                dispatch: Some(row.revision),
            },
        }
    }
}

#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CashEffect {
    pub receipt_id: Uuid,
    pub receipt_reference: String,
    pub obligation_id: Uuid,
    pub cash: Money,
    #[serde(skip)]
    pub(in crate::db) receipt_revision: i64,
    #[serde(skip)]
    pub(in crate::db) target: Target,
}

#[derive(Debug)]
pub(in crate::db) struct CashSource {
    pub revision: i64,
    pub id: Uuid,
    pub reference: String,
    pub remaining: Money,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReturnAccounting {
    pub debt_reduction: Money,
    pub advance_created: Money,
    pub outstanding_after: Money,
    pub advance_after: Money,
    pub known_realised_margin_change: MoneyTotal,
    pub obligations: Vec<ObligationEffect>,
    pub cash_reallocations: Vec<CashEffect>,
    #[serde(skip)]
    pub advances: BTreeMap<i64, Money>,
}

fn revise(
    row: &mut Obligation,
    credit: Money,
    cost: Money,
    cash: Money,
) -> Result<ObligationEffect> {
    let prior = row.margin()?;
    row.face = row.face.checked_sub(credit)?.nonnegative()?;
    row.estimated_cost = row
        .estimated_cost
        .map(|amount| amount.checked_sub(cost)?.nonnegative())
        .transpose()?;
    row.allocated_cash = row.allocated_cash.checked_add(cash)?.nonnegative()?;
    row.outstanding = row
        .face
        .checked_sub(row.allocated_cash)?
        .checked_sub(row.waived)?
        .nonnegative()?;
    let realised_margin = match (prior, row.margin()?) {
        (Some(before), Some(after)) => Some(after.checked_sub(before)?),
        _ => None,
    };
    Ok(ObligationEffect {
        event_id: row.event_id,
        reference: row.reference.clone(),
        credit,
        cost_reversal: cost,
        realised_margin,
        target: Target::from(&*row),
    })
}

fn released_sources(
    db: &Connection,
    dispatch: i64,
    revision: i64,
    mut left: Money,
) -> Result<Vec<CashSource>> {
    let mut query = db.prepare(
        "SELECT x.receipt_revision, e.event_id, e.reference, sum(x.cash_paisa)
         FROM effective_customer_allocations AS x JOIN audit_log AS a ON a.revision = x.receipt_revision
         JOIN posted_events AS e USING (event_id)
         WHERE x.dispatch_revision = ?1 AND x.revision < ?2
         GROUP BY x.receipt_revision HAVING sum(x.cash_paisa) > 0
         ORDER BY a.business_date DESC, e.sequence DESC",
    )?;
    let mut rows = query.query(params![dispatch, revision])?;
    let mut sources = Vec::new();
    while left > ZERO {
        let row = rows.next()?.ok_or(Error::InvalidSnapshot)?;
        let remaining = left.min(Money::from_paisa(row.get(3)?));
        left = left.checked_sub(remaining)?;
        sources.push(CashSource {
            revision: row.get(0)?,
            id: uuid_column(row, 1)?,
            reference: row.get(2)?,
            remaining,
        });
    }
    Ok(sources)
}

fn cash_effect(source: &CashSource, row: &Obligation, cash: Money) -> CashEffect {
    CashEffect {
        receipt_id: source.id,
        receipt_reference: source.reference.clone(),
        obligation_id: row.event_id,
        cash,
        receipt_revision: source.revision,
        target: Target::from(row),
    }
}

pub(in crate::db) struct ReturnSource {
    pub revision: i64,
    pub event_id: Uuid,
    pub reference: String,
    pub date: String,
    pub original_cost: Money,
}

pub(in crate::db) fn plan(
    db: &Connection,
    customer: Uuid,
    revision: i64,
    date: &str,
    original: Option<ReturnSource>,
    credit: Money,
    cost_to_reverse: Money,
) -> Result<ReturnAccounting> {
    let mut rows = ledger::obligations(db, customer, Some(revision))?;
    let prior_advance = ledger::available(&ledger::funding(db, customer, Some(revision))?)?;
    if let Some(source) = &original
        && !rows.iter().any(|row| row.revision == source.revision)
    {
        let previous = db.query_row(
            "SELECT coalesce(sum(cost_reversal_paisa), 0) FROM effective_return_obligation_effects
             WHERE dispatch_revision = ?1 AND revision < ?2",
            params![source.revision, revision],
            |row| Ok(Money::from_paisa(row.get(0)?)),
        )?;
        rows.push(Obligation {
            event_id: source.event_id,
            reference: source.reference.clone(),
            business_date: source.date.clone(),
            kind: ObligationKind::Dispatch,
            face: ZERO,
            estimated_cost: Some(source.original_cost.checked_sub(previous)?),
            allocated_cash: ZERO,
            waived: ZERO,
            outstanding: ZERO,
            revision: source.revision,
        });
    }
    apply_return(
        &mut rows,
        ReturnApplication {
            date,
            source: original.as_ref().map(|source| source.revision),
            credit,
            cost_to_reverse,
        },
        prior_advance,
        |target, amount| released_sources(db, target, revision, amount),
    )
}

pub(in crate::db) struct ReturnApplication<'a> {
    pub date: &'a str,
    pub source: Option<i64>,
    pub credit: Money,
    pub cost_to_reverse: Money,
}

pub(in crate::db) fn apply_return(
    rows: &mut [Obligation],
    application: ReturnApplication<'_>,
    prior_advance: Money,
    release_cash: impl FnOnce(i64, Money) -> Result<Vec<CashSource>>,
) -> Result<ReturnAccounting> {
    let ReturnApplication {
        date,
        source,
        credit,
        cost_to_reverse,
    } = application;
    let prior_due = ledger::outstanding(rows)?;
    let mut effects = Vec::new();
    let mut cash_effects = Vec::new();
    let mut advances = BTreeMap::new();
    if let Some(original) = source {
        let index = rows
            .iter()
            .position(|row| row.revision == original && row.business_date.as_str() <= date)
            .ok_or(Error::InvalidInput(
                "The original dispatch must be effective before its return.",
            ))?;
        let source = &mut rows[index];
        if source.waived > ZERO {
            return Err(Error::InvalidInput(
                "This dispatch has a recorded waiver. Returns against previously waived obligations require a separate treatment.",
            ));
        }
        if credit > source.face {
            return Err(Error::InvalidInput(
                "Reduce the return credit to the remaining eligible value of the original dispatch.",
            ));
        }
        let released = credit.checked_sub(credit.min(source.outstanding))?;
        let mut funding = release_cash(source.revision, released)?;
        for released in &funding {
            cash_effects.push(cash_effect(
                released,
                source,
                ZERO.checked_sub(released.remaining)?,
            ));
        }
        effects.push(revise(
            source,
            credit,
            cost_to_reverse,
            ZERO.checked_sub(released)?,
        )?);
        for (position, row) in rows.iter_mut().enumerate() {
            if position == index || row.business_date.as_str() > date {
                continue;
            }
            let mut applied = ZERO;
            let mut capacity = row.outstanding;
            for source in funding.iter_mut().rev() {
                let cash = capacity.min(source.remaining);
                if cash > ZERO {
                    cash_effects.push(cash_effect(source, row, cash));
                    source.remaining = source.remaining.checked_sub(cash)?;
                    capacity = capacity.checked_sub(cash)?;
                    applied = applied.checked_add(cash)?;
                }
            }
            if applied > ZERO {
                effects.push(revise(row, ZERO, ZERO, applied)?);
            }
        }
        advances.extend(funding.into_iter().filter_map(|source| {
            (source.remaining > ZERO).then_some((source.revision, source.remaining))
        }));
    } else {
        let mut unallocated = credit;
        for row in rows
            .iter_mut()
            .filter(|row| row.business_date.as_str() <= date)
        {
            let amount = unallocated.min(row.outstanding);
            if amount > ZERO {
                effects.push(revise(row, amount, ZERO, ZERO)?);
                unallocated = unallocated.checked_sub(amount)?;
            }
        }
        if unallocated > ZERO {
            return Err(Error::InvalidInput(
                "Limit the legacy return credit to outstanding debt on its business date.",
            ));
        }
    }
    let outstanding_after = ledger::outstanding(rows)?;
    let advance_created = advances
        .values()
        .try_fold(ZERO, |sum, amount| sum.checked_add(*amount))?;
    Ok(ReturnAccounting {
        debt_reduction: prior_due.checked_sub(outstanding_after)?,
        advance_created,
        outstanding_after,
        advance_after: prior_advance.checked_add(advance_created)?,
        known_realised_margin_change: MoneyTotal::from_paisa(
            effects
                .iter()
                .filter_map(|effect| effect.realised_margin)
                .map(|value| i128::from(value.paisa()))
                .sum(),
        ),
        obligations: effects,
        cash_reallocations: cash_effects,
        advances,
    })
}

pub(in crate::db) fn save(
    db: &Connection,
    revision: i64,
    customer: Uuid,
    plan: &ReturnAccounting,
) -> Result<()> {
    let customer = customer.to_string();
    let mut obligation = db.prepare(
        "INSERT INTO customer_return_obligation_effects VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
    )?;
    for (index, row) in plan.obligations.iter().enumerate() {
        obligation.execute(params![
            revision,
            i64::try_from(index + 1).map_err(|_| Error::Overflow)?,
            customer,
            row.target.opening,
            row.target.dispatch,
            row.credit.paisa(),
            row.cost_reversal.paisa(),
            row.realised_margin.map(Money::paisa)
        ])?;
    }
    let mut cash =
        db.prepare("INSERT INTO customer_return_cash_effects VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)")?;
    for (index, row) in plan.cash_reallocations.iter().enumerate() {
        cash.execute(params![
            revision,
            i64::try_from(index + 1).map_err(|_| Error::Overflow)?,
            customer,
            row.receipt_revision,
            row.target.opening,
            row.target.dispatch,
            row.cash.paisa()
        ])?;
    }
    for (&source, &amount) in &plan.advances {
        db.execute(
            "INSERT INTO customer_return_advances VALUES (?1, ?2, ?3)",
            params![revision, source, amount.paisa()],
        )?;
    }
    Ok(())
}

pub(in crate::db) fn guard_later_activity(
    db: &Connection,
    customer: Uuid,
    revision: i64,
    date: &str,
) -> Result<()> {
    let later: bool = db.query_row(
        "WITH customer_events AS (
            SELECT revision FROM customer_receipts WHERE customer_id = ?1
            UNION ALL SELECT revision FROM dispatches WHERE customer_id = ?1
            UNION ALL SELECT revision FROM opening_accounts WHERE party_id = ?1
            UNION ALL SELECT revision FROM customer_returns WHERE customer_id = ?1
            UNION ALL SELECT f.revision FROM customer_refunds AS f
                JOIN customer_returns AS r ON r.revision = f.return_revision WHERE r.customer_id = ?1
         )
         SELECT EXISTS (SELECT 1 FROM customer_events AS e JOIN audit_log AS a USING (revision)
            WHERE e.revision < ?2 AND a.business_date > ?3)",
        params![customer.to_string(), revision, date],
        |row| row.get(0),
    )?;
    if later {
        return Err(Error::InvalidInput(
            "This date precedes later activity on the customer account. Check the actual business date and the later receipt, dispatch, return and refund references. If the date is correct, keep the entry unposted for reconciliation under CORR-01.",
        ));
    }
    Ok(())
}
