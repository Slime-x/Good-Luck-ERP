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
    pub cash_refunds: MoneyTotal,
    pub net_actual_cash: MoneyTotal,
    pub return_credits: MoneyTotal,
    pub net_sales: MoneyTotal,
    pub waived: MoneyTotal,
    pub estimated_gross_margin: MoneyTotal,
    pub dispatch_estimated_gross_margin: MoneyTotal,
    pub returned_sellable_estimated_cost: MoneyTotal,
    pub known_realised_margin: MoneyTotal,
    pub unknown_cash: MoneyTotal,
    pub unknown_waiver: MoneyTotal,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityRow {
    pub revision: String,
    pub event_id: Uuid,
    pub reference: String,
    pub dates: CalendarDates,
    pub kind: ActivityKind,
    pub charged: MoneyTotal,
    pub cash_received: MoneyTotal,
    pub cash_refunded: MoneyTotal,
    pub return_credit: MoneyTotal,
    pub waived: MoneyTotal,
    pub advance_created: MoneyTotal,
    pub advance_applied: MoneyTotal,
    pub realised_margin_change: MoneyTotal,
    pub original: Option<ActivitySource>,
    pub audit: Option<ActivityAudit>,
    pub balance: Balance,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivitySource {
    pub event_id: Uuid,
    pub reference: String,
    pub kind: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityAudit {
    pub action: String,
    pub reason: String,
    pub recorded_at_utc: String,
    pub effective_cash: Option<Money>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ActivityKind {
    Opening,
    Dispatch,
    Payment,
    Settlement,
    Return,
    Refund,
    DispatchCorrection,
    ReceiptCorrection,
    ReturnVoid,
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
    if crate::db::migration::version(db)? >= 10 {
        let mut query = db.prepare(
            "SELECT revision, cash_paisa, opening_revision IS NOT NULL AND NOT EXISTS (
                SELECT 1 FROM opening_accounts AS o WHERE o.revision = x.opening_revision
                    AND o.party_id = x.customer_id AND o.historical_cost_paisa IS NOT NULL
             ) FROM customer_return_cash_effects AS x WHERE customer_id = ?1",
        )?;
        let mut rows = query.query([customer])?;
        while let Some(row) = rows.next()? {
            let effect = effects.entry(row.get(0)?).or_default();
            let cash = i128::from(row.get::<_, i64>(1)?);
            effect.allocated += cash;
            if row.get::<_, bool>(2)? {
                effect.unknown_cash += cash;
            }
        }
        let mut query = db.prepare(
            "SELECT revision, realised_margin_paisa FROM customer_return_obligation_effects
             WHERE customer_id = ?1 AND realised_margin_paisa IS NOT NULL",
        )?;
        let mut rows = query.query([customer])?;
        while let Some(row) = rows.next()? {
            effects.entry(row.get(0)?).or_default().known_margin +=
                i128::from(row.get::<_, i64>(1)?);
        }
        let mut query = db.prepare(
            "SELECT event_revision, cash_paisa, waiver_paisa, realised_margin_paisa
             FROM customer_allocation_replay WHERE customer_id = ?1",
        )?;
        let mut rows = query.query([customer])?;
        while let Some(row) = rows.next()? {
            let entry = effects.entry(row.get(0)?).or_default();
            let cash = i128::from(row.get::<_, i64>(1)?);
            let waiver = i128::from(row.get::<_, i64>(2)?);
            entry.allocated += cash;
            entry.waived += waiver;
            if let Some(margin) = row.get::<_, Option<i64>>(3)? {
                entry.known_margin += i128::from(margin);
            } else {
                entry.unknown_cash += cash;
                entry.unknown_waiver += waiver;
            }
        }
    }
    Ok(effects)
}

pub(super) fn read(db: &Connection, input: CustomerLedgerQuery) -> Result<CustomerLedger> {
    super::history::validate_range(input.from_date.as_deref(), input.through_date.as_deref())?;
    let lifetime = ledger::account(db, input.customer_id, None)?;
    let activity = period_activity(db, input, true)?;
    Ok(CustomerLedger {
        lifetime,
        brought_forward: activity.brought_forward,
        closing_balance: activity.closing_balance,
        period: activity.period,
        rows: activity.rows,
    })
}

struct PeriodActivity {
    brought_forward: Balance,
    closing_balance: Balance,
    period: PeriodTotals,
    rows: Vec<ActivityRow>,
}

fn period_activity(
    db: &Connection,
    input: CustomerLedgerQuery,
    include_rows: bool,
) -> Result<PeriodActivity> {
    let customer = input.customer_id.to_string();
    let mut effects = allocation_effects(db, &customer)?;
    let effective_dispatch = if crate::db::migration::version(db)? >= 10 {
        "AND NOT EXISTS (SELECT 1 FROM dispatch_cancellations AS c WHERE c.dispatch_revision = d.revision)"
    } else {
        ""
    };
    let (effective_cash, receipt_filter) = if crate::db::migration::version(db)? >= 10 {
        (
            "coalesce((SELECT cash_paisa FROM customer_receipt_financial_corrections
             WHERE receipt_revision = r.revision ORDER BY revision DESC LIMIT 1), r.cash_paisa)",
            "AND NOT coalesce((SELECT is_void FROM customer_receipt_financial_corrections
             WHERE receipt_revision = r.revision ORDER BY revision DESC LIMIT 1), 0)",
        )
    } else {
        ("r.cash_paisa", "")
    };
    let adjustments = if crate::db::migration::version(db)? >= 10 {
        "UNION ALL
         SELECT r.revision, 'return', -sum(l.credit_paisa),
            sum(coalesce(l.cost_per_pair_paisa, 0) * (l.packed_pairs + l.unpacked_pairs)), 0,
            r.dispatch_revision, 'dispatch', NULL, NULL, NULL
         FROM customer_returns AS r JOIN customer_return_lines AS l USING (revision)
         WHERE r.customer_id = ?1 AND NOT EXISTS (SELECT 1 FROM customer_return_voids WHERE return_revision = r.revision)
         GROUP BY r.revision
         UNION ALL SELECT f.revision, 'refund', 0, 0, -f.cash_paisa, r.revision, 'return', NULL, NULL, NULL
         FROM customer_refunds AS f JOIN customer_returns AS r ON r.revision = f.return_revision
         WHERE r.customer_id = ?1
         UNION ALL SELECT v.revision, 'returnVoid', 0, 0, 0, r.revision, 'return', NULL, NULL, NULL
         FROM customer_return_voids AS v JOIN customer_returns AS r ON r.revision = v.return_revision
         WHERE r.customer_id = ?1
         UNION ALL SELECT c.revision, 'dispatchCorrection', 0, 0, 0, d.revision, 'dispatch', NULL, NULL, NULL
         FROM dispatch_cancellations AS c JOIN dispatches AS d ON d.revision = c.dispatch_revision
         WHERE d.customer_id = ?1
         UNION ALL SELECT c.revision, 'receiptCorrection', 0, 0, 0, r.revision, 'payment',
            CASE WHEN c.is_void THEN 'void' ELSE 'edit' END, json_extract(c.request, '$.draft.reason'), c.cash_paisa
         FROM customer_receipt_financial_corrections AS c
         JOIN customer_receipts AS r ON r.revision = c.receipt_revision
         WHERE r.customer_id = ?1
         UNION ALL SELECT c.revision, 'receiptCorrection', 0, 0, 0, r.revision, 'payment', NULL, NULL, NULL
         FROM customer_receipt_metadata_corrections AS c
         JOIN customer_receipts AS r ON r.revision = c.receipt_revision
         WHERE r.customer_id = ?1"
    } else {
        ""
    };
    let mut query = db.prepare(&format!(
        "WITH events AS (
            SELECT revision, 'opening' AS kind, amount_paisa AS charge, 0 AS cost, 0 AS cash,
                NULL AS original_revision, NULL AS original_kind,
                NULL AS audit_action, NULL AS audit_reason, NULL AS effective_cash
            FROM opening_accounts
            WHERE party_id = ?1 AND party_kind = 'customer' AND balance_kind = 'due'
                AND revision = (SELECT max(revision) FROM opening_accounts WHERE party_id = ?1)
            UNION ALL
            SELECT revision, 'dispatch', revenue_paisa, estimated_cost_paisa, 0, NULL, NULL, NULL, NULL, NULL
            FROM dispatches AS d WHERE customer_id = ?1 {effective_dispatch}
            UNION ALL
            SELECT revision, CASE mode WHEN 'settlement' THEN 'settlement' ELSE 'payment' END,
                0, 0, {effective_cash}, NULL, NULL, NULL, NULL, NULL
            FROM customer_receipts AS r WHERE customer_id = ?1 {receipt_filter}
            {adjustments}
         )
         SELECT v.revision, v.kind, v.charge, v.cost, v.cash, a.business_date, e.event_id, e.reference,
             original.event_id, original.reference, v.original_kind,
             coalesce(v.audit_action, a.action), coalesce(v.audit_reason, a.reason), w.posted_at_utc, v.effective_cash
         FROM events AS v JOIN audit_log AS a USING (revision) JOIN posted_events AS e USING (event_id)
         JOIN write_requests AS w USING (revision)
         LEFT JOIN posted_events AS original ON original.created_revision = v.original_revision
         WHERE ?2 IS NULL OR a.business_date <= ?2
         ORDER BY a.business_date, e.sequence, v.revision",
    ))?;
    let mut rows = query.query(params![customer, input.through_date])?;
    let mut visible = Vec::new();
    let (mut outstanding, mut advance) = (0_i128, 0_i128);
    let mut brought_forward = Balance::from_paisa(0, 0);
    let (mut opening, mut revenue, mut cost, mut cash, mut waived) =
        (0_i128, 0_i128, 0_i128, 0_i128, 0_i128);
    let (mut known, mut unknown_cash, mut unknown_waiver) = (0_i128, 0_i128, 0_i128);
    let (mut refunds, mut return_credits, mut recovered_cost) = (0_i128, 0_i128, 0_i128);

    while let Some(row) = rows.next()? {
        let kind = match row.get::<_, String>(1)?.as_str() {
            "opening" => ActivityKind::Opening,
            "dispatch" => ActivityKind::Dispatch,
            "payment" => ActivityKind::Payment,
            "settlement" => ActivityKind::Settlement,
            "return" => ActivityKind::Return,
            "refund" => ActivityKind::Refund,
            "dispatchCorrection" => ActivityKind::DispatchCorrection,
            "receiptCorrection" => ActivityKind::ReceiptCorrection,
            "returnVoid" => ActivityKind::ReturnVoid,
            _ => return Err(Error::Storage),
        };
        let charged = i128::from(row.get::<_, i64>(2)?);
        let dispatch_cost = i128::from(row.get::<_, i64>(3)?);
        let cash_change = i128::from(row.get::<_, i64>(4)?);
        let cash_received = cash_change.max(0);
        let cash_refunded = (-cash_change).max(0);
        let return_credit = if kind == ActivityKind::Return {
            -charged
        } else {
            0
        };
        let business_date: String = row.get(5)?;
        let revision: i64 = row.get(0)?;
        let effect = effects.remove(&revision).unwrap_or_default();
        outstanding += charged - effect.allocated - effect.waived;
        advance += cash_change - effect.allocated;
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
        } else if kind == ActivityKind::Return {
            return_credits += return_credit;
            recovered_cost += dispatch_cost;
        }
        cash += cash_received;
        refunds += cash_refunded;
        waived += effect.waived;
        known += effect.known_margin;
        unknown_cash += effect.unknown_cash;
        unknown_waiver += effect.unknown_waiver;
        if !include_rows {
            continue;
        }
        visible.push(ActivityRow {
            revision: revision.to_string(),
            event_id: uuid_column(row, 6)?,
            reference: row.get(7)?,
            dates: business_date.parse::<BusinessDate>()?.calendars(),
            kind,
            charged: MoneyTotal::from_paisa(charged.max(0)),
            cash_received: MoneyTotal::from_paisa(cash_received),
            cash_refunded: MoneyTotal::from_paisa(cash_refunded),
            return_credit: MoneyTotal::from_paisa(return_credit),
            waived: MoneyTotal::from_paisa(effect.waived),
            advance_created: MoneyTotal::from_paisa(
                if matches!(
                    kind,
                    ActivityKind::Payment | ActivityKind::Settlement | ActivityKind::Return
                ) {
                    (cash_received - effect.allocated).max(0)
                } else {
                    0
                },
            ),
            advance_applied: MoneyTotal::from_paisa(if is_dispatch { effect.allocated } else { 0 }),
            realised_margin_change: MoneyTotal::from_paisa(
                effect.known_margin
                    - if is_dispatch && charged == 0 {
                        dispatch_cost
                    } else {
                        0
                    },
            ),
            original: if row.get::<_, Option<String>>(8)?.is_some() {
                Some(ActivitySource {
                    event_id: uuid_column(row, 8)?,
                    reference: row.get(9)?,
                    kind: row.get(10)?,
                })
            } else {
                None
            },
            audit: if matches!(
                kind,
                ActivityKind::DispatchCorrection
                    | ActivityKind::ReceiptCorrection
                    | ActivityKind::ReturnVoid
            ) {
                Some(ActivityAudit {
                    action: row.get(11)?,
                    reason: row.get(12)?,
                    recorded_at_utc: row.get(13)?,
                    effective_cash: row.get::<_, Option<i64>>(14)?.map(Money::from_paisa),
                })
            } else {
                None
            },
            balance,
        });
    }
    Ok(PeriodActivity {
        brought_forward,
        closing_balance: Balance::from_paisa(outstanding, advance),
        period: PeriodTotals {
            opening_due: MoneyTotal::from_paisa(opening),
            dispatch_revenue: MoneyTotal::from_paisa(revenue),
            actual_cash: MoneyTotal::from_paisa(cash),
            cash_refunds: MoneyTotal::from_paisa(refunds),
            net_actual_cash: MoneyTotal::from_paisa(cash - refunds),
            return_credits: MoneyTotal::from_paisa(return_credits),
            net_sales: MoneyTotal::from_paisa(revenue - return_credits),
            waived: MoneyTotal::from_paisa(waived),
            estimated_gross_margin: MoneyTotal::from_paisa(
                revenue - return_credits - cost + recovered_cost,
            ),
            dispatch_estimated_gross_margin: MoneyTotal::from_paisa(revenue - cost),
            returned_sellable_estimated_cost: MoneyTotal::from_paisa(recovered_cost),
            known_realised_margin: MoneyTotal::from_paisa(known),
            unknown_cash: MoneyTotal::from_paisa(unknown_cash),
            unknown_waiver: MoneyTotal::from_paisa(unknown_waiver),
        },
        rows: visible,
    })
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PeriodMargin {
    pub known: MoneyTotal,
    pub unknown_cash: MoneyTotal,
    pub unknown_waiver: MoneyTotal,
}

pub(in crate::db) fn period_margins(
    db: &Connection,
    from_date: Option<String>,
    through_date: Option<String>,
) -> Result<(MoneyTotal, PeriodMargin, i128)> {
    let mut customers = db.prepare(
        "SELECT customer_id FROM dispatches
         UNION SELECT customer_id FROM customer_receipts
         UNION SELECT customer_id FROM customer_returns",
    )?;
    let mut rows = customers.query([])?;
    let (mut sales, mut realised, mut unknown_cash, mut unknown_waiver) =
        (0_i128, 0_i128, 0_i128, 0_i128);
    while let Some(row) = rows.next()? {
        let period = period_activity(
            db,
            CustomerLedgerQuery {
                customer_id: uuid_column(row, 0)?,
                from_date: from_date.clone(),
                through_date: through_date.clone(),
            },
            false,
        )?
        .period;
        sales += period.estimated_gross_margin.paisa();
        realised += period.known_realised_margin.paisa();
        unknown_cash += period.unknown_cash.paisa();
        unknown_waiver += period.unknown_waiver.paisa();
    }
    let mut returns = db.prepare(
        "SELECT l.packed_pairs + l.unpacked_pairs + l.damaged_pairs
         FROM customer_return_lines AS l JOIN audit_log AS a USING (revision)
         WHERE l.cost_per_pair_paisa IS NULL
           AND (?1 IS NULL OR a.business_date >= ?1)
           AND (?2 IS NULL OR a.business_date <= ?2)
           AND NOT EXISTS (SELECT 1 FROM customer_return_voids WHERE return_revision = l.revision)",
    )?;
    let unknown_return_pairs = returns
        .query_map(params![from_date, through_date], |row| row.get::<_, i64>(0))?
        .try_fold(0_i128, |total, pairs| {
            Ok::<_, rusqlite::Error>(total + i128::from(pairs?))
        })?;
    Ok((
        MoneyTotal::from_paisa(sales),
        PeriodMargin {
            known: MoneyTotal::from_paisa(realised),
            unknown_cash: MoneyTotal::from_paisa(unknown_cash),
            unknown_waiver: MoneyTotal::from_paisa(unknown_waiver),
        },
        unknown_return_pairs,
    ))
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DispatchAccountEffects {
    pub allocated_cash: Money,
    pub waived: Money,
    pub outstanding: Money,
    pub estimated_realised_margin: Money,
    pub advance_applications: Vec<AdvanceApplication>,
    pub advance_applications_at_posting: Option<Vec<AdvanceApplication>>,
}

pub(in crate::db) fn dispatch_effects(
    db: &Connection,
    revision: i64,
    face: Money,
    cost: Money,
) -> Result<DispatchAccountEffects> {
    let allocations = ledger::allocations_relation(db)?;
    let supports_replay = crate::db::migration::version(db)? >= 10;
    let (face, cost) =
        if supports_replay {
            db.query_row(
            "SELECT ?2 - coalesce(sum(credit_paisa), 0), ?3 - coalesce(sum(cost_reversal_paisa), 0)
             FROM effective_return_obligation_effects WHERE dispatch_revision = ?1",
            params![revision, face.paisa(), cost.paisa()],
            |row| Ok((Money::from_paisa(row.get(0)?), Money::from_paisa(row.get(1)?))),
        )?
        } else {
            (face, cost)
        };
    let mut query = db.prepare(&format!(
        "SELECT coalesce(sum(cash_paisa), 0), coalesce(sum(waiver_paisa), 0)
         FROM {allocations} WHERE dispatch_revision = ?1",
    ))?;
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
    let original_applications = dispatch_advance_applications(db, revision, false)?;
    let (advance_applications, advance_applications_at_posting) = if supports_replay {
        let effective = dispatch_advance_applications(db, revision, true)?;
        let original = (effective != original_applications).then_some(original_applications);
        (effective, original)
    } else {
        (original_applications, None)
    };
    let estimated_realised_margin =
        cumulative_estimated_margin(face, Some(cost), allocated_cash, waived)?
            .ok_or(Error::Storage)?;
    Ok(DispatchAccountEffects {
        estimated_realised_margin,
        allocated_cash,
        waived,
        outstanding,
        advance_applications,
        advance_applications_at_posting,
    })
}

fn dispatch_advance_applications(
    db: &Connection,
    revision: i64,
    replay: bool,
) -> Result<Vec<AdvanceApplication>> {
    let corrections = if replay {
        "UNION ALL SELECT receipt_revision, cash_paisa, realised_margin_paisa
         FROM customer_allocation_replay WHERE dispatch_revision = ?1 AND event_revision = ?1"
    } else {
        ""
    };
    let mut query = db.prepare(&format!(
        "WITH applied AS (
             SELECT receipt_revision, cash_paisa, realised_margin_paisa FROM customer_allocations
             WHERE dispatch_revision = ?1 AND revision = ?1
             {corrections}
         )
         SELECT e.event_id, e.reference, a.business_date, sum(x.cash_paisa), sum(x.realised_margin_paisa)
         FROM applied AS x JOIN audit_log AS a ON a.revision = x.receipt_revision
         JOIN posted_events AS e USING (event_id)
         GROUP BY x.receipt_revision HAVING sum(x.cash_paisa) > 0
         ORDER BY a.business_date, e.sequence",
    ))?;
    let rows = query.query_map([revision], |row| {
        Ok(AdvanceApplication {
            receipt_id: uuid_column(row, 0)?,
            receipt_reference: row.get(1)?,
            receipt_date: row.get(2)?,
            cash: Money::from_paisa(row.get(3)?),
            realised_margin: Money::from_paisa(row.get(4)?),
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}
