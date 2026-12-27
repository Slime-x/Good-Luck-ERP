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

    pub(super) fn margin(&self) -> Result<Option<Money>> {
        if self.kind == ObligationKind::Opening && self.face == ZERO {
            return Ok(self.estimated_cost.map(|_| ZERO));
        }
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
    pub actual_refunds: MoneyTotal,
    pub net_actual_cash: MoneyTotal,
    pub allocated_cash: MoneyTotal,
    pub waived: MoneyTotal,
    pub dispatch_revenue: MoneyTotal,
    pub dispatch_estimated_cost: MoneyTotal,
    pub dispatch_estimated_gross_margin: MoneyTotal,
    pub return_credits: MoneyTotal,
    pub returned_sellable_estimated_cost: MoneyTotal,
    pub retained_damaged_estimated_cost: MoneyTotal,
    pub unknown_return_cost_pairs: String,
    pub net_sales: MoneyTotal,
    pub net_estimated_gross_margin: MoneyTotal,
    pub realised_margin: Margin,
    pub obligations: Vec<Obligation>,
}

pub(super) fn allocations_relation(db: &Connection) -> Result<&'static str> {
    Ok(if crate::db::migration::version(db)? >= 10 {
        "effective_customer_allocations"
    } else {
        "customer_allocations"
    })
}

fn effective_dispatch_condition(db: &Connection) -> Result<String> {
    Ok(match crate::db::dispatch::revision_ends(db)? {
        Some(ends) => format!(
            "AND NOT EXISTS (SELECT 1 FROM {ends} AS c
           WHERE c.dispatch_revision = d.revision AND (?2 IS NULL OR c.revision < ?2))"
        ),
        None => String::new(),
    })
}

pub(super) fn obligations(
    db: &Connection,
    customer: Uuid,
    before: Option<i64>,
) -> Result<Vec<Obligation>> {
    let allocations = allocations_relation(db)?;
    let effective = effective_dispatch_condition(db)?;
    let (credit, reversed_cost) = if crate::db::migration::version(db)? >= 10 {
        (
            "coalesce((SELECT sum(credit_paisa) FROM effective_return_obligation_effects AS effects
                 WHERE (effects.opening_revision = t.revision AND t.kind = 'opening'
                     OR effects.dispatch_revision = t.revision AND t.kind = 'dispatch')
                 AND effects.customer_id = ?1 AND (?2 IS NULL OR effects.revision < ?2)), 0)",
            "coalesce((SELECT sum(cost_reversal_paisa) FROM effective_return_obligation_effects
                 WHERE dispatch_revision = t.revision AND t.kind = 'dispatch'
                 AND (?2 IS NULL OR revision < ?2)), 0)",
        )
    } else {
        ("0", "0")
    };
    let mut query = db.prepare(&format!(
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
            WHERE o.customer_id = ?1 AND (?2 IS NULL OR d.revision < ?2) {effective}
        )
        SELECT t.revision, t.face - {credit}, t.cost - {reversed_cost}, t.kind, e.event_id, e.reference, a.business_date,
            coalesce(sum(x.cash_paisa), 0), coalesce(sum(x.waiver_paisa), 0)
        FROM targets AS t JOIN audit_log AS a USING (revision) JOIN posted_events AS e USING (event_id)
        LEFT JOIN {allocations} AS x ON x.customer_id = ?1
            AND (x.opening_revision = t.revision AND t.kind = 'opening'
                OR x.dispatch_revision = t.revision AND t.kind = 'dispatch')
            AND (?2 IS NULL OR x.revision < ?2)
        GROUP BY t.revision, t.kind ORDER BY a.business_date, e.sequence",
    ))?;
    let mut rows = query.query(params![customer.to_string(), before])?;
    let mut obligations = Vec::new();
    while let Some(row) = rows.next()? {
        let face = Money::from_paisa(row.get(1)?).nonnegative()?;
        let allocated_cash = Money::from_paisa(row.get(7)?);
        let waived = Money::from_paisa(row.get(8)?);
        obligations.push(Obligation {
            revision: row.get(0)?,
            face,
            estimated_cost: row
                .get::<_, Option<i64>>(2)?
                .map(Money::from_paisa)
                .map(Money::nonnegative)
                .transpose()?,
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
    let allocations = allocations_relation(db)?;
    let (refunds, effective_cash) = if crate::db::migration::version(db)? >= 10 {
        (
            "coalesce((SELECT sum(cash_paisa) FROM customer_refund_sources
           WHERE receipt_revision = r.revision AND (?2 IS NULL OR revision < ?2)), 0)",
            "coalesce((SELECT cash_paisa FROM customer_receipt_financial_corrections
            WHERE receipt_revision = original.revision AND (?2 IS NULL OR revision < ?2)
            ORDER BY revision DESC LIMIT 1), original.cash_paisa)",
        )
    } else {
        ("0", "original.cash_paisa")
    };
    let refunds = if crate::db::migration::version(db)? >= 16 {
        "coalesce((SELECT sum(s.cash_paisa) FROM customer_refund_funding_versions AS s
           WHERE s.receipt_revision = r.revision AND s.revision = (
             SELECT max(v.revision) FROM customer_refund_versions AS v
             WHERE v.refund_revision = s.refund_revision AND (?2 IS NULL OR v.revision < ?2)
           )), 0)"
    } else {
        refunds
    };
    let date = super::date_corrections::effective_date_expression(
        db,
        "a",
        "(?2 IS NULL OR c.revision < ?2)",
    )?;
    let mut query = db.prepare(&format!(
        "WITH cash_source AS (
            SELECT original.revision, {effective_cash} AS cash_paisa
            FROM customer_receipts AS original WHERE original.customer_id = ?1
                AND (?2 IS NULL OR original.revision < ?2)
         )
         SELECT r.revision, e.event_id, e.reference, {date} AS effective_date, r.cash_paisa,
            r.cash_paisa - coalesce(sum(x.cash_paisa), 0) - {refunds}
         FROM cash_source AS r JOIN audit_log AS a USING (revision)
         JOIN posted_events AS e USING (event_id)
         LEFT JOIN {allocations} AS x ON x.receipt_revision = r.revision
            AND (?2 IS NULL OR x.revision < ?2)
         WHERE r.cash_paisa > 0
         GROUP BY r.revision ORDER BY effective_date, e.sequence",
    ))?;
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
    let has_returns = crate::db::migration::version(db)? >= 10;
    let mut actual_refunds = 0_i128;
    let mut return_credits = 0_i128;
    let mut return_cost = 0_i128;
    let mut retained_damage_cost = 0_i128;
    let mut unknown_return_pairs = 0_i128;
    if has_returns {
        let refund_amount = crate::db::returns::refunds::amount_expression(
            db,
            "f",
            "(?2 IS NULL OR v.revision < ?2)",
        )?;
        let mut query = db.prepare(&format!(
            "SELECT {refund_amount} FROM customer_refunds AS f JOIN customer_returns AS r ON r.revision = f.return_revision
             WHERE r.customer_id = ?1 AND (?2 IS NULL OR f.revision < ?2)",
        ))?;
        for amount in query.query_map(params![customer.to_string(), before], |row| {
            row.get::<_, i64>(0)
        })? {
            actual_refunds += i128::from(amount?);
        }
        let (credit, cost) = if crate::db::migration::version(db)? >= 15 {
            (
                "l.credit_paisa + coalesce((SELECT sum(x.amount_paisa) FROM customer_return_replay AS x
                  WHERE x.return_revision = l.revision AND x.line_position = l.position AND x.kind = 'line'
                    AND (?2 IS NULL OR x.revision < ?2)), 0)",
                "l.cost_per_pair_paisa + coalesce((SELECT sum(x.cost_paisa) FROM customer_return_replay AS x
                  WHERE x.return_revision = l.revision AND x.line_position = l.position AND x.kind = 'line'
                    AND (?2 IS NULL OR x.revision < ?2)), 0)",
            )
        } else {
            ("l.credit_paisa", "l.cost_per_pair_paisa")
        };
        let mut query = db.prepare(&format!(
            "SELECT {credit}, {cost}, l.packed_pairs, l.unpacked_pairs, l.damaged_pairs
             FROM customer_return_lines AS l JOIN customer_returns AS r USING (revision)
             WHERE r.customer_id = ?1 AND (?2 IS NULL OR r.revision < ?2)
                AND NOT EXISTS (SELECT 1 FROM customer_return_voids AS v WHERE v.return_revision = r.revision
                     AND (?2 IS NULL OR v.revision < ?2))",
        ))?;
        let mut rows = query.query(params![customer.to_string(), before])?;
        while let Some(row) = rows.next()? {
            return_credits += i128::from(row.get::<_, i64>(0)?);
            let sellable = i128::from(row.get::<_, i64>(2)?) + i128::from(row.get::<_, i64>(3)?);
            let damaged = i128::from(row.get::<_, i64>(4)?);
            if let Some(cost) = row.get::<_, Option<i64>>(1)? {
                return_cost = return_cost
                    .checked_add(i128::from(cost) * sellable)
                    .ok_or(Error::Overflow)?;
                retained_damage_cost = retained_damage_cost
                    .checked_add(i128::from(cost) * damaged)
                    .ok_or(Error::Overflow)?;
            } else {
                unknown_return_pairs += sellable + damaged;
            }
        }
    }
    let net_actual_cash = actual_cash - actual_refunds;
    let allocated_cash = net_actual_cash - i128::from(available_advance.paisa());
    let mut waived = 0_i128;
    let mut reconciled_cash = 0_i128;
    let mut unknown_cash = ZERO;
    let mut unknown_waiver = ZERO;
    let mut known_margin = 0_i128;
    for row in &obligations {
        waived += i128::from(row.waived.paisa());
        reconciled_cash += i128::from(row.allocated_cash.paisa());
        // A zero opening balance carries no obligation or operational loss.
        if row.face == ZERO && row.kind == ObligationKind::Opening {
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

    let free_sale_recovered_cost = if has_returns {
        "coalesce((SELECT sum(cost_reversal_paisa) FROM effective_return_obligation_effects AS x
           WHERE x.dispatch_revision = d.revision AND (?2 IS NULL OR x.revision < ?2)), 0)"
    } else {
        "0"
    };
    let effective = effective_dispatch_condition(db)?;
    let mut query = db.prepare(&format!(
        "SELECT revenue_paisa, estimated_cost_paisa, {free_sale_recovered_cost} FROM dispatches AS d
         WHERE customer_id = ?1 AND (?2 IS NULL OR revision < ?2) {effective}",
    ))?;
    let mut rows = query.query(params![customer.to_string(), before])?;
    let mut revenue = 0_i128;
    let mut estimated_cost = 0_i128;
    while let Some(row) = rows.next()? {
        let sale = i128::from(row.get::<_, i64>(0)?);
        let cost = i128::from(row.get::<_, i64>(1)?);
        revenue += sale;
        estimated_cost += cost;
        if sale == 0 {
            known_margin -= cost - i128::from(row.get::<_, i64>(2)?);
        }
    }
    Ok(CustomerAccount {
        opening_due,
        opening_outstanding,
        dispatch_outstanding: outstanding.checked_sub(opening_outstanding)?,
        outstanding,
        available_advance,
        actual_cash: MoneyTotal::from_paisa(actual_cash),
        actual_refunds: MoneyTotal::from_paisa(actual_refunds),
        net_actual_cash: MoneyTotal::from_paisa(net_actual_cash),
        allocated_cash: MoneyTotal::from_paisa(allocated_cash),
        waived: MoneyTotal::from_paisa(waived),
        dispatch_revenue: MoneyTotal::from_paisa(revenue),
        dispatch_estimated_cost: MoneyTotal::from_paisa(estimated_cost),
        dispatch_estimated_gross_margin: MoneyTotal::from_paisa(revenue - estimated_cost),
        return_credits: MoneyTotal::from_paisa(return_credits),
        returned_sellable_estimated_cost: MoneyTotal::from_paisa(return_cost),
        retained_damaged_estimated_cost: MoneyTotal::from_paisa(retained_damage_cost),
        unknown_return_cost_pairs: unknown_return_pairs.to_string(),
        net_sales: MoneyTotal::from_paisa(revenue - return_credits),
        net_estimated_gross_margin: MoneyTotal::from_paisa(
            revenue - return_credits - estimated_cost + return_cost,
        ),
        realised_margin: Margin {
            known: MoneyTotal::from_paisa(known_margin),
            unknown_cash,
            unknown_waiver,
        },
        obligations,
    })
}
