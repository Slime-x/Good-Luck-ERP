use rusqlite::{Connection, params};
use serde::Serialize;
use uuid::Uuid;

use super::{Allocation, Margin, ZERO};
use crate::{
    Error, Result,
    values::{Money, MoneyTotal, cumulative_estimated_margin},
};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Obligation {
    pub event_id: Uuid,
    pub reference: String,
    pub business_date: String,
    pub kind: ObligationKind,
    pub face: Money,
    pub estimated_cost: Option<Money>,
    pub allocated_cash: Money,
    pub waived: Money,
    pub outstanding: Money,
    #[serde(skip)]
    pub(in crate::db) revision: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ObligationKind {
    Opening,
    Dispatch,
}

impl Obligation {
    pub(super) fn allocate(
        &self,
        receipt_revision: Option<i64>,
        cash: Money,
        waiver: Money,
    ) -> Result<Allocation> {
        let cleared = cash.checked_add(waiver)?;
        if cleared == ZERO || cleared > self.outstanding {
            return Err(Error::InvalidInput(
                "Enter a positive allocation within the obligation's remaining balance.",
            ));
        }
        let previous = self.margin()?;
        let cumulative = self.margin_after(cash, waiver)?;
        let waiver_margin = match (cumulative, waiver) {
            (Some(final_margin), applied) if applied > ZERO => {
                let cash_only = self.margin_after(cash, ZERO)?.ok_or(Error::Storage)?;
                final_margin.checked_sub(cash_only)?
            }
            _ => ZERO,
        };
        Ok(Allocation {
            obligation_id: self.event_id,
            reference: self.reference.clone(),
            cash,
            waiver,
            outstanding_after: self.outstanding.checked_sub(cleared)?,
            realised_margin: match (previous, cumulative) {
                (Some(previous), Some(cumulative)) => Some(cumulative.checked_sub(previous)?),
                _ => None,
            },
            waiver_margin,
            receipt_revision,
            target_revision: self.revision,
            target_kind: self.kind,
        })
    }

    fn margin(&self) -> Result<Option<Money>> {
        self.margin_after(ZERO, ZERO)
    }

    fn margin_after(&self, cash: Money, waiver: Money) -> Result<Option<Money>> {
        cumulative_estimated_margin(
            self.face,
            self.estimated_cost,
            self.allocated_cash.checked_add(cash)?,
            self.waived.checked_add(waiver)?,
        )
    }
}

#[derive(Debug)]
pub(super) struct Funding {
    pub revision: i64,
    pub event_id: Uuid,
    pub reference: String,
    pub business_date: String,
    pub cash: Money,
    pub available: Money,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomerAccount {
    pub opening_due: Money,
    pub opening_outstanding: Money,
    pub dispatch_outstanding: Money,
    pub outstanding: Money,
    pub available_advance: Money,
    pub actual_cash: MoneyTotal,
    pub allocated_cash: MoneyTotal,
    pub waived: MoneyTotal,
    pub dispatch_revenue: MoneyTotal,
    pub dispatch_estimated_cost: MoneyTotal,
    pub dispatch_estimated_gross_margin: MoneyTotal,
    pub realised_margin: Margin,
    pub obligations: Vec<Obligation>,
}

pub(super) fn obligations(
    db: &Connection,
    customer: Uuid,
    before: Option<i64>,
) -> Result<Vec<Obligation>> {
    let mut query = db.prepare(
        "WITH opening AS (
            SELECT o.revision, o.amount_paisa AS face, o.historical_cost_paisa AS cost
            FROM opening_accounts AS o WHERE o.party_id = ?1 AND o.party_kind = 'customer'
                AND o.balance_kind = 'due' AND o.revision = (
                    SELECT max(revision) FROM opening_accounts
                    WHERE party_id = ?1 AND (?2 IS NULL OR revision < ?2)
                )
        ), targets AS (
            SELECT revision, face, cost, 'opening' AS kind FROM opening
            UNION ALL
            SELECT d.revision, o.face_paisa, d.estimated_cost_paisa, 'dispatch'
            FROM dispatch_obligations AS o JOIN dispatches AS d ON d.revision = o.dispatch_revision
            WHERE o.customer_id = ?1 AND (?2 IS NULL OR d.revision < ?2)
        )
        SELECT t.revision, t.face, t.cost, t.kind, e.event_id, e.reference, a.business_date,
            coalesce(sum(x.cash_paisa), 0), coalesce(sum(x.waiver_paisa), 0)
        FROM targets AS t JOIN audit_log AS a USING (revision) JOIN posted_events AS e USING (event_id)
        LEFT JOIN customer_allocations AS x ON x.customer_id = ?1
            AND (x.opening_revision = t.revision AND t.kind = 'opening'
                OR x.dispatch_revision = t.revision AND t.kind = 'dispatch')
            AND (?2 IS NULL OR x.revision < ?2)
        GROUP BY t.revision, t.kind ORDER BY a.business_date, e.sequence",
    )?;
    let mut rows = query.query(params![customer.to_string(), before])?;
    let mut obligations = Vec::new();
    while let Some(row) = rows.next()? {
        let face = Money::from_paisa(row.get(1)?);
        let allocated_cash = Money::from_paisa(row.get(7)?);
        let waived = Money::from_paisa(row.get(8)?);
        obligations.push(Obligation {
            revision: row.get(0)?,
            face,
            estimated_cost: row.get::<_, Option<i64>>(2)?.map(Money::from_paisa),
            kind: match row.get::<_, String>(3)?.as_str() {
                "opening" => ObligationKind::Opening,
                "dispatch" => ObligationKind::Dispatch,
                _ => return Err(Error::Storage),
            },
            event_id: crate::db::opening_inventory::uuid_column(row, 4)?,
            reference: row.get(5)?,
            business_date: row.get(6)?,
            allocated_cash,
            waived,
            outstanding: face
                .checked_sub(allocated_cash)?
                .checked_sub(waived)?
                .nonnegative()?,
        });
    }
    Ok(obligations)
}

pub(super) fn funding(
    db: &Connection,
    customer: Uuid,
    before: Option<i64>,
) -> Result<Vec<Funding>> {
    let mut query = db.prepare(
        "SELECT r.revision, e.event_id, e.reference, a.business_date, r.cash_paisa,
            r.cash_paisa - coalesce(sum(x.cash_paisa), 0)
         FROM customer_receipts AS r JOIN audit_log AS a USING (revision)
         JOIN posted_events AS e USING (event_id)
         LEFT JOIN customer_allocations AS x ON x.receipt_revision = r.revision
            AND (?2 IS NULL OR x.revision < ?2)
         WHERE r.customer_id = ?1 AND r.cash_paisa > 0 AND (?2 IS NULL OR r.revision < ?2)
         GROUP BY r.revision ORDER BY a.business_date, e.sequence",
    )?;
    let rows = query.query_map(params![customer.to_string(), before], |row| {
        Ok(Funding {
            revision: row.get(0)?,
            event_id: crate::db::opening_inventory::uuid_column(row, 1)?,
            reference: row.get(2)?,
            business_date: row.get(3)?,
            cash: Money::from_paisa(row.get(4)?),
            available: Money::from_paisa(row.get(5)?),
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub(super) fn outstanding(obligations: &[Obligation]) -> Result<Money> {
    obligations
        .iter()
        .try_fold(ZERO, |total, row| total.checked_add(row.outstanding))
}

pub(super) fn available(funding: &[Funding]) -> Result<Money> {
    funding.iter().try_fold(ZERO, |total, row| {
        total.checked_add(row.available.nonnegative()?)
    })
}

pub(super) fn account(
    db: &Connection,
    customer: Uuid,
    before: Option<i64>,
) -> Result<CustomerAccount> {
    let obligations = obligations(db, customer, before)?;
    let opening = obligations
        .iter()
        .find(|row| row.kind == ObligationKind::Opening);
    let opening_due = opening.map_or(ZERO, |row| row.face);
    let opening_outstanding = opening.map_or(ZERO, |row| row.outstanding);
    let outstanding = outstanding(&obligations)?;
    let funding = funding(db, customer, before)?;
    let available_advance = available(&funding)?;
    let actual_cash: i128 = funding.iter().map(|row| i128::from(row.cash.paisa())).sum();
    let allocated_cash = actual_cash - i128::from(available_advance.paisa());
    let mut waived = 0_i128;
    let mut reconciled_cash = 0_i128;
    let mut unknown_cash = ZERO;
    let mut unknown_waiver = ZERO;
    let mut known_margin = 0_i128;
    for row in &obligations {
        waived += i128::from(row.waived.paisa());
        reconciled_cash += i128::from(row.allocated_cash.paisa());
        // A zero opening balance carries no obligation or operational loss.
        if row.face == ZERO {
            continue;
        }
        if let Some(margin) = row.margin()? {
            known_margin += i128::from(margin.paisa());
        } else {
            unknown_cash = unknown_cash.checked_add(row.allocated_cash)?;
            unknown_waiver = unknown_waiver.checked_add(row.waived)?;
        }
    }
    if reconciled_cash != allocated_cash {
        return Err(Error::Storage);
    }

    let mut query = db.prepare(
        "SELECT revenue_paisa, estimated_cost_paisa FROM dispatches
         WHERE customer_id = ?1 AND (?2 IS NULL OR revision < ?2)",
    )?;
    let mut rows = query.query(params![customer.to_string(), before])?;
    let mut revenue = 0_i128;
    let mut estimated_cost = 0_i128;
    while let Some(row) = rows.next()? {
        let sale = i128::from(row.get::<_, i64>(0)?);
        let cost = i128::from(row.get::<_, i64>(1)?);
        revenue += sale;
        estimated_cost += cost;
        if sale == 0 {
            known_margin -= cost;
        }
    }
    Ok(CustomerAccount {
        opening_due,
        opening_outstanding,
        dispatch_outstanding: outstanding.checked_sub(opening_outstanding)?,
        outstanding,
        available_advance,
        actual_cash: MoneyTotal::from_paisa(actual_cash),
        allocated_cash: MoneyTotal::from_paisa(allocated_cash),
        waived: MoneyTotal::from_paisa(waived),
        dispatch_revenue: MoneyTotal::from_paisa(revenue),
        dispatch_estimated_cost: MoneyTotal::from_paisa(estimated_cost),
        dispatch_estimated_gross_margin: MoneyTotal::from_paisa(revenue - estimated_cost),
        realised_margin: Margin {
            known: MoneyTotal::from_paisa(known_margin),
            unknown_cash,
            unknown_waiver,
        },
        obligations,
    })
}
