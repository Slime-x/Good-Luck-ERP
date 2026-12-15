use std::collections::HashMap;

use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{
    AdvanceApplication, BusinessDate, CalendarDates, CustomerAccount, Error, Result, ledger,
};
use crate::{
    db::opening_inventory::uuid_column,
    values::{Money, MoneyTotal, cumulative_estimated_margin},
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CustomerLedgerQuery {
    pub customer_id: Uuid,
    pub from_date: Option<String>,
    pub through_date: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomerLedger {
    pub lifetime: CustomerAccount,
    pub brought_forward: Balance,
    pub closing_balance: Balance,
    pub period: PeriodTotals,
    pub rows: Vec<ActivityRow>,
}

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Balance {
    pub outstanding: MoneyTotal,
    pub advance: MoneyTotal,
}

impl Balance {
    fn from_paisa(outstanding: i128, advance: i128) -> Self {
        Self {
            outstanding: MoneyTotal::from_paisa(outstanding),
            advance: MoneyTotal::from_paisa(advance),
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PeriodTotals {
    pub opening_due: MoneyTotal,
    pub dispatch_revenue: MoneyTotal,
    pub actual_cash: MoneyTotal,
    pub waived: MoneyTotal,
    pub estimated_gross_margin: MoneyTotal,
    pub known_realised_margin: MoneyTotal,
    pub unknown_cash: MoneyTotal,
    pub unknown_waiver: MoneyTotal,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityRow {
    pub event_id: Uuid,
    pub reference: String,
    pub dates: CalendarDates,
    pub kind: ActivityKind,
    pub charged: MoneyTotal,
    pub cash_received: MoneyTotal,
    pub waived: MoneyTotal,
    pub advance_created: MoneyTotal,
    pub advance_applied: MoneyTotal,
    pub balance: Balance,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ActivityKind {
    Opening,
    Dispatch,
    Payment,
    Settlement,
}

#[derive(Default)]
struct Effects {
    allocated: i128,
    waived: i128,
    known_margin: i128,
    unknown_cash: i128,
    unknown_waiver: i128,
}

fn allocation_effects(db: &Connection, customer: &str) -> Result<HashMap<i64, Effects>> {
    let mut query = db.prepare(
        "SELECT revision, cash_paisa, waiver_paisa, realised_margin_paisa
         FROM customer_allocations WHERE customer_id = ?1",
    )?;
    let mut rows = query.query([customer])?;
    let mut effects = HashMap::<i64, Effects>::new();
    while let Some(row) = rows.next()? {
        let effect = effects.entry(row.get(0)?).or_default();
        let cash = i128::from(row.get::<_, i64>(1)?);
        let waived = i128::from(row.get::<_, i64>(2)?);
        effect.allocated += cash;
        effect.waived += waived;
        if let Some(margin) = row.get::<_, Option<i64>>(3)? {
            effect.known_margin += i128::from(margin);
        } else {
            effect.unknown_cash += cash;
            effect.unknown_waiver += waived;
        }
    }
    Ok(effects)
}

pub(super) fn read(db: &Connection, input: CustomerLedgerQuery) -> Result<CustomerLedger> {
    super::history::validate_range(input.from_date.as_deref(), input.through_date.as_deref())?;
    let lifetime = ledger::account(db, input.customer_id, None)?;
    let customer = input.customer_id.to_string();
    let mut effects = allocation_effects(db, &customer)?;
    let mut query = db.prepare(
        "WITH events AS (
            SELECT revision, 'opening' AS kind, amount_paisa AS charge, 0 AS cost, 0 AS cash
            FROM opening_accounts
            WHERE party_id = ?1 AND party_kind = 'customer' AND balance_kind = 'due'
                AND revision = (SELECT max(revision) FROM opening_accounts WHERE party_id = ?1)
            UNION ALL
            SELECT revision, 'dispatch', revenue_paisa, estimated_cost_paisa, 0
            FROM dispatches WHERE customer_id = ?1
            UNION ALL
            SELECT revision, CASE mode WHEN 'settlement' THEN 'settlement' ELSE 'payment' END,
                0, 0, cash_paisa
            FROM customer_receipts WHERE customer_id = ?1
         )
         SELECT v.revision, v.kind, v.charge, v.cost, v.cash, a.business_date, e.event_id, e.reference
         FROM events AS v JOIN audit_log AS a USING (revision) JOIN posted_events AS e USING (event_id)
         WHERE ?2 IS NULL OR a.business_date <= ?2
         ORDER BY a.business_date, e.sequence",
    )?;
    let mut rows = query.query(params![customer, input.through_date])?;
    let mut visible = Vec::new();
    let (mut outstanding, mut advance) = (0_i128, 0_i128);
    let mut brought_forward = Balance::from_paisa(0, 0);
    let (mut opening, mut revenue, mut cost, mut cash, mut waived) =
        (0_i128, 0_i128, 0_i128, 0_i128, 0_i128);
    let (mut known, mut unknown_cash, mut unknown_waiver) = (0_i128, 0_i128, 0_i128);

    while let Some(row) = rows.next()? {
        let kind = match row.get::<_, String>(1)?.as_str() {
            "opening" => ActivityKind::Opening,
            "dispatch" => ActivityKind::Dispatch,
            "payment" => ActivityKind::Payment,
            "settlement" => ActivityKind::Settlement,
            _ => return Err(Error::Storage),
        };
        let charged = i128::from(row.get::<_, i64>(2)?);
        let dispatch_cost = i128::from(row.get::<_, i64>(3)?);
        let cash_received = i128::from(row.get::<_, i64>(4)?);
        let business_date: String = row.get(5)?;
        let effect = effects.remove(&row.get::<_, i64>(0)?).unwrap_or_default();
        outstanding += charged - effect.allocated - effect.waived;
        advance += cash_received - effect.allocated;
        let balance = Balance::from_paisa(outstanding, advance);
        if input
            .from_date
            .as_ref()
            .is_some_and(|from| &business_date < from)
        {
            brought_forward = balance;
            continue;
        }

        let is_dispatch = kind == ActivityKind::Dispatch;
        if kind == ActivityKind::Opening {
            opening += charged;
        } else if is_dispatch {
            revenue += charged;
            cost += dispatch_cost;
            if charged == 0 {
                known -= dispatch_cost;
            }
        }
        cash += cash_received;
        waived += effect.waived;
        known += effect.known_margin;
        unknown_cash += effect.unknown_cash;
        unknown_waiver += effect.unknown_waiver;
        visible.push(ActivityRow {
            event_id: uuid_column(row, 6)?,
            reference: row.get(7)?,
            dates: business_date.parse::<BusinessDate>()?.calendars(),
            kind,
            charged: MoneyTotal::from_paisa(charged),
            cash_received: MoneyTotal::from_paisa(cash_received),
            waived: MoneyTotal::from_paisa(effect.waived),
            advance_created: MoneyTotal::from_paisa((cash_received - effect.allocated).max(0)),
            advance_applied: MoneyTotal::from_paisa(if is_dispatch { effect.allocated } else { 0 }),
            balance,
        });
    }
    Ok(CustomerLedger {
        lifetime,
        brought_forward,
        closing_balance: Balance::from_paisa(outstanding, advance),
        period: PeriodTotals {
            opening_due: MoneyTotal::from_paisa(opening),
            dispatch_revenue: MoneyTotal::from_paisa(revenue),
            actual_cash: MoneyTotal::from_paisa(cash),
            waived: MoneyTotal::from_paisa(waived),
            estimated_gross_margin: MoneyTotal::from_paisa(revenue - cost),
            known_realised_margin: MoneyTotal::from_paisa(known),
            unknown_cash: MoneyTotal::from_paisa(unknown_cash),
            unknown_waiver: MoneyTotal::from_paisa(unknown_waiver),
        },
        rows: visible,
    })
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DispatchAccountEffects {
    pub allocated_cash: Money,
    pub waived: Money,
    pub outstanding: Money,
    pub estimated_realised_margin: Money,
    pub advance_applications: Vec<AdvanceApplication>,
}

pub(in crate::db) fn dispatch_effects(
    db: &Connection,
    revision: i64,
    face: Money,
    cost: Money,
) -> Result<DispatchAccountEffects> {
    let mut query = db.prepare(
        "SELECT coalesce(sum(cash_paisa), 0), coalesce(sum(waiver_paisa), 0)
         FROM customer_allocations WHERE dispatch_revision = ?1",
    )?;
    let (allocated_cash, waived) = query.query_row([revision], |row| {
        Ok((
            Money::from_paisa(row.get(0)?),
            Money::from_paisa(row.get(1)?),
        ))
    })?;
    let outstanding = face
        .checked_sub(allocated_cash)?
        .checked_sub(waived)?
        .nonnegative()?;
    let mut query = db.prepare(
        "SELECT e.event_id, e.reference, a.business_date, x.cash_paisa, x.realised_margin_paisa
         FROM customer_allocations AS x JOIN audit_log AS a ON a.revision = x.receipt_revision
         JOIN posted_events AS e USING (event_id)
         WHERE x.dispatch_revision = ?1 AND x.revision = ?1 ORDER BY x.position",
    )?;
    let advance_applications = query
        .query_map([revision], |row| {
            Ok(AdvanceApplication {
                receipt_id: uuid_column(row, 0)?,
                receipt_reference: row.get(1)?,
                receipt_date: row.get(2)?,
                cash: Money::from_paisa(row.get(3)?),
                realised_margin: Money::from_paisa(row.get(4)?),
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    let estimated_realised_margin =
        cumulative_estimated_margin(face, Some(cost), allocated_cash, waived)?
            .ok_or(Error::Storage)?;
    Ok(DispatchAccountEffects {
        estimated_realised_margin,
        allocated_cash,
        waived,
        outstanding,
        advance_applications,
    })
}
