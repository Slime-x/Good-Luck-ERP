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
    pub(in crate::db) fn from_paisa(outstanding: i128, advance: i128) -> Self {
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
    pub unknown_return_cost_pairs: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityRow {
    pub revision: String,
    pub sequence: String,
    pub event_id: Uuid,
    pub reference: String,
    pub dates: CalendarDates,
    pub kind: ActivityKind,
    pub charged: MoneyTotal,
    pub cash_received: MoneyTotal,
    pub allocated_cash: MoneyTotal,
    pub cash_refunded: MoneyTotal,
    pub return_credit: MoneyTotal,
    pub waived: MoneyTotal,
    pub advance_created: MoneyTotal,
    pub advance_applied: MoneyTotal,
    pub realised_margin_change: MoneyTotal,
    pub unknown_cash: MoneyTotal,
    pub unknown_waiver: MoneyTotal,
    pub unknown_return_cost_pairs: String,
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

fn allocation_effects(
    db: &Connection,
    customer: &str,
    has_returns: bool,
) -> Result<HashMap<i64, Effects>> {
    let mut query = db.prepare_cached(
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
    if has_returns {
        let mut query = db.prepare_cached(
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
        let mut query = db.prepare_cached(
            "SELECT revision, realised_margin_paisa FROM customer_return_obligation_effects
             WHERE customer_id = ?1 AND realised_margin_paisa IS NOT NULL",
        )?;
        let mut rows = query.query([customer])?;
        while let Some(row) = rows.next()? {
            effects.entry(row.get(0)?).or_default().known_margin +=
                i128::from(row.get::<_, i64>(1)?);
        }
        if crate::db::migration::version(db)? >= 15 {
            let mut query = db.prepare_cached(
                "SELECT x.return_revision, x.kind, x.amount_paisa, x.realised_margin_paisa,
                    x.opening_revision IS NOT NULL AND NOT EXISTS (
                      SELECT 1 FROM opening_accounts AS o WHERE o.revision = x.opening_revision
                        AND o.party_id = r.customer_id AND o.historical_cost_paisa IS NOT NULL)
                 FROM customer_return_replay AS x JOIN customer_returns AS r ON r.revision = x.return_revision
                 WHERE r.customer_id = ?1 AND x.kind IN ('cash', 'obligation')",
            )?;
            let mut rows = query.query([customer])?;
            while let Some(row) = rows.next()? {
                let entry = effects.entry(row.get(0)?).or_default();
                if row.get::<_, String>(1)? == "cash" {
                    let cash = i128::from(row.get::<_, i64>(2)?);
                    entry.allocated += cash;
                    if row.get::<_, bool>(4)? {
                        entry.unknown_cash += cash;
                    }
                } else if let Some(margin) = row.get::<_, Option<i64>>(3)? {
                    entry.known_margin += i128::from(margin);
                }
            }
        }
        let corrections = super::financial_corrections::replay_relation(db)?;
        let mut query = db.prepare_cached(&format!(
            "SELECT event_revision, cash_paisa, waiver_paisa, realised_margin_paisa
             FROM {corrections} WHERE customer_id = ?1",
        ))?;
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
    Ok(read_report(db, input, false)?.0)
}

pub(in crate::db) fn read_report(
    db: &Connection,
    input: CustomerLedgerQuery,
    to_current: bool,
) -> Result<(CustomerLedger, Option<Uuid>)> {
    let lifetime = ledger::account(db, input.customer_id, None)?;
    let activity = period_activity(
        db,
        input,
        ActivityOptions {
            include_rows: true,
            to_current,
            track_current: false,
        },
    )?;
    Ok((
        CustomerLedger {
            lifetime,
            brought_forward: activity.brought_forward,
            closing_balance: activity.closing_balance,
            period: activity.totals.into(),
            rows: activity.rows,
        },
        activity.start_event_id,
    ))
}

#[derive(Default)]
struct ActivityOptions {
    include_rows: bool,
    to_current: bool,
    track_current: bool,
}

pub(in crate::db) struct PeriodActivity {
    pub brought_forward: Balance,
    pub closing_balance: Balance,
    pub current_balance: Balance,
    pub totals: PeriodSums,
    start_event_id: Option<Uuid>,
    rows: Vec<ActivityRow>,
}

#[derive(Default)]
pub(in crate::db) struct PeriodSums {
    opening: i128,
    revenue: i128,
    cost: i128,
    cash: i128,
    waived: i128,
    known: i128,
    unknown_cash: i128,
    unknown_waiver: i128,
    refunds: i128,
    return_credits: i128,
    recovered_cost: i128,
    unknown_return_pairs: i128,
}

impl PeriodSums {
    pub fn add(&mut self, other: Self) {
        self.opening += other.opening;
        self.revenue += other.revenue;
        self.cost += other.cost;
        self.cash += other.cash;
        self.waived += other.waived;
        self.known += other.known;
        self.unknown_cash += other.unknown_cash;
        self.unknown_waiver += other.unknown_waiver;
        self.refunds += other.refunds;
        self.return_credits += other.return_credits;
        self.recovered_cost += other.recovered_cost;
        self.unknown_return_pairs += other.unknown_return_pairs;
    }
}

impl From<PeriodSums> for PeriodTotals {
    fn from(p: PeriodSums) -> Self {
        Self {
            opening_due: MoneyTotal::from_paisa(p.opening),
            dispatch_revenue: MoneyTotal::from_paisa(p.revenue),
            actual_cash: MoneyTotal::from_paisa(p.cash),
            cash_refunds: MoneyTotal::from_paisa(p.refunds),
            net_actual_cash: MoneyTotal::from_paisa(p.cash - p.refunds),
            return_credits: MoneyTotal::from_paisa(p.return_credits),
            net_sales: MoneyTotal::from_paisa(p.revenue - p.return_credits),
            waived: MoneyTotal::from_paisa(p.waived),
            estimated_gross_margin: MoneyTotal::from_paisa(
                p.revenue - p.return_credits - p.cost + p.recovered_cost,
            ),
            dispatch_estimated_gross_margin: MoneyTotal::from_paisa(p.revenue - p.cost),
            returned_sellable_estimated_cost: MoneyTotal::from_paisa(p.recovered_cost),
            known_realised_margin: MoneyTotal::from_paisa(p.known),
            unknown_cash: MoneyTotal::from_paisa(p.unknown_cash),
            unknown_waiver: MoneyTotal::from_paisa(p.unknown_waiver),
            unknown_return_cost_pairs: p.unknown_return_pairs.to_string(),
        }
    }
}

pub(in crate::db) fn report_period(
    db: &Connection,
    input: CustomerLedgerQuery,
) -> Result<PeriodActivity> {
    period_activity(
        db,
        input,
        ActivityOptions {
            track_current: true,
            ..ActivityOptions::default()
        },
    )
}

pub(in crate::db) fn activity_rows(
    db: &Connection,
    input: CustomerLedgerQuery,
) -> Result<Vec<ActivityRow>> {
    Ok(period_activity(
        db,
        input,
        ActivityOptions {
            include_rows: true,
            ..ActivityOptions::default()
        },
    )?
    .rows)
}

fn period_activity(
    db: &Connection,
    input: CustomerLedgerQuery,
    options: ActivityOptions,
) -> Result<PeriodActivity> {
    let customer = input.customer_id.to_string();
    let has_returns = crate::db::migration::version(db)? >= 10;
    let mut effects = allocation_effects(db, &customer, has_returns)?;
    let effective_dispatch = match crate::db::dispatch::revision_ends(db)? {
        Some(ends) => format!(
            "AND NOT EXISTS (SELECT 1 FROM {ends} AS c WHERE c.dispatch_revision = d.revision)"
        ),
        None => String::new(),
    };
    let (effective_cash, receipt_filter) = if has_returns {
        (
            "coalesce((SELECT cash_paisa FROM customer_receipt_financial_corrections
             WHERE receipt_revision = r.revision ORDER BY revision DESC LIMIT 1), r.cash_paisa)",
            "AND NOT coalesce((SELECT is_void FROM customer_receipt_financial_corrections
             WHERE receipt_revision = r.revision ORDER BY revision DESC LIMIT 1), 0)",
        )
    } else {
        ("r.cash_paisa", "")
    };
    let adjustments = if has_returns {
        let refund_amount = crate::db::returns::refunds::amount_expression(db, "f", "1")?;
        let return_lines = if crate::db::migration::version(db)? >= 15 {
            "effective_return_lines"
        } else {
            "customer_return_lines"
        };
        format!("UNION ALL
         SELECT r.revision, 'return', -sum(l.credit_paisa),
            sum(coalesce(l.cost_per_pair_paisa, 0) * (l.packed_pairs + l.unpacked_pairs)), 0,
            r.dispatch_revision, 'dispatch', NULL, NULL, NULL,
            sum(CASE WHEN l.cost_per_pair_paisa IS NULL
                THEN l.packed_pairs + l.unpacked_pairs + l.damaged_pairs ELSE 0 END)
         FROM customer_returns AS r JOIN {return_lines} AS l USING (revision)
         WHERE r.customer_id = ?1 AND NOT EXISTS (SELECT 1 FROM customer_return_voids WHERE return_revision = r.revision)
         GROUP BY r.revision
         UNION ALL SELECT f.revision, 'refund', 0, 0, -({refund_amount}), r.revision, 'return', NULL, NULL, NULL, 0
         FROM customer_refunds AS f JOIN customer_returns AS r ON r.revision = f.return_revision
         WHERE r.customer_id = ?1
         UNION ALL SELECT v.revision, 'returnVoid', 0, 0, 0, r.revision, 'return', NULL, NULL, NULL, 0
         FROM customer_return_voids AS v JOIN customer_returns AS r ON r.revision = v.return_revision
         WHERE r.customer_id = ?1
         UNION ALL SELECT c.revision, 'dispatchCorrection', 0, 0, 0, d.revision, 'dispatch', NULL, NULL, NULL, 0
         FROM dispatch_cancellations AS c JOIN dispatches AS d ON d.revision = c.dispatch_revision
         WHERE d.customer_id = ?1
         UNION ALL SELECT c.revision, 'receiptCorrection', 0, 0, 0, r.revision, 'payment',
            CASE WHEN c.is_void THEN 'void' ELSE 'edit' END, json_extract(c.request, '$.draft.reason'), c.cash_paisa, 0
         FROM customer_receipt_financial_corrections AS c
         JOIN customer_receipts AS r ON r.revision = c.receipt_revision
         WHERE r.customer_id = ?1
         UNION ALL SELECT c.revision, 'receiptCorrection', 0, 0, 0, r.revision, 'payment', NULL, NULL, NULL, 0
         FROM customer_receipt_metadata_corrections AS c
         JOIN customer_receipts AS r ON r.revision = c.receipt_revision
         WHERE r.customer_id = ?1")
    } else {
        String::new()
    };
    let receipt_date = super::date_corrections::effective_date_expression(db, "a", "1")?;
    let receipt_date_audit = if crate::db::migration::version(db)? >= 20 {
        "UNION ALL SELECT c.revision, 'receiptCorrection', 0, 0, 0, r.revision, 'payment', NULL, NULL, NULL, 0
         FROM customer_receipt_date_corrections AS c JOIN customer_receipts AS r ON r.revision = c.receipt_revision
         WHERE r.customer_id = ?1"
    } else {
        ""
    };
    let mut query = db.prepare_cached(&format!(
        "WITH events AS (
            SELECT revision, 'opening' AS kind, amount_paisa AS charge, 0 AS cost, 0 AS cash,
                NULL AS original_revision, NULL AS original_kind,
                NULL AS audit_action, NULL AS audit_reason, NULL AS effective_cash,
                0 AS unknown_return_pairs
            FROM opening_accounts
            WHERE party_id = ?1 AND party_kind = 'customer' AND balance_kind = 'due'
                AND revision = (SELECT max(revision) FROM opening_accounts WHERE party_id = ?1)
            UNION ALL
            SELECT revision, 'dispatch', revenue_paisa, estimated_cost_paisa, 0, NULL, NULL, NULL, NULL, NULL, 0
            FROM dispatches AS d WHERE customer_id = ?1 {effective_dispatch}
            UNION ALL
            SELECT revision, CASE mode WHEN 'settlement' THEN 'settlement' ELSE 'payment' END,
                0, 0, {effective_cash}, NULL, NULL, NULL, NULL, NULL, 0
            FROM customer_receipts AS r WHERE customer_id = ?1 {receipt_filter}
            {adjustments} {receipt_date_audit}
         )
         SELECT v.revision, v.kind, v.charge, v.cost, v.cash, {receipt_date} AS effective_date, e.event_id, e.reference,
             original.event_id, original.reference, v.original_kind,
             coalesce(v.audit_action, a.action), coalesce(v.audit_reason, a.reason), w.posted_at_utc, v.effective_cash, v.unknown_return_pairs, e.sequence
         FROM events AS v JOIN audit_log AS a USING (revision) JOIN posted_events AS e USING (event_id)
         JOIN write_requests AS w USING (revision)
         LEFT JOIN posted_events AS original ON original.created_revision = v.original_revision
         WHERE ?3 OR ?2 IS NULL OR {receipt_date} <= ?2
         ORDER BY effective_date, e.sequence, v.revision",
    ))?;
    let mut rows = query.query(params![customer, input.through_date, options.track_current])?;
    let mut visible = Vec::new();
    let (mut outstanding, mut advance) = (0_i128, 0_i128);
    let mut brought_forward = Balance::from_paisa(0, 0);
    let mut closing_balance = brought_forward;
    let mut totals = PeriodSums::default();
    let mut start_event_id = None;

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
        let previous_balance = Balance::from_paisa(outstanding, advance);
        outstanding += charged - effect.allocated - effect.waived;
        advance += cash_change - effect.allocated;
        let balance = Balance::from_paisa(outstanding, advance);
        if input
            .through_date
            .as_ref()
            .is_some_and(|through| &business_date > through)
        {
            continue;
        }
        closing_balance = balance;
        if input
            .from_date
            .as_ref()
            .is_some_and(|from| &business_date < from)
        {
            brought_forward = balance;
            continue;
        }

        if options.to_current && previous_balance.outstanding.paisa() > 0 && outstanding == 0 {
            brought_forward = previous_balance;
            start_event_id = Some(uuid_column(row, 6)?);
            totals = PeriodSums::default();
            visible.clear();
        }
        let is_dispatch = kind == ActivityKind::Dispatch;
        if kind == ActivityKind::Opening {
            totals.opening += charged;
        } else if is_dispatch {
            totals.revenue += charged;
            totals.cost += dispatch_cost;
            if charged == 0 {
                totals.known -= dispatch_cost;
            }
        } else if kind == ActivityKind::Return {
            totals.return_credits += return_credit;
            totals.recovered_cost += dispatch_cost;
        }
        let unknown_return_pairs = row.get::<_, i64>(15)?;
        totals.cash += cash_received;
        totals.refunds += cash_refunded;
        totals.waived += effect.waived;
        totals.known += effect.known_margin;
        totals.unknown_cash += effect.unknown_cash;
        totals.unknown_waiver += effect.unknown_waiver;
        totals.unknown_return_pairs += i128::from(unknown_return_pairs);
        if !options.include_rows {
            continue;
        }
        visible.push(ActivityRow {
            revision: revision.to_string(),
            sequence: row.get::<_, i64>(16)?.to_string(),
            event_id: uuid_column(row, 6)?,
            reference: row.get(7)?,
            dates: business_date.parse::<BusinessDate>()?.calendars(),
            kind,
            charged: MoneyTotal::from_paisa(charged.max(0)),
            cash_received: MoneyTotal::from_paisa(cash_received),
            allocated_cash: MoneyTotal::from_paisa(effect.allocated),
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
            unknown_cash: MoneyTotal::from_paisa(effect.unknown_cash),
            unknown_waiver: MoneyTotal::from_paisa(effect.unknown_waiver),
            unknown_return_cost_pairs: unknown_return_pairs.to_string(),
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
        closing_balance,
        current_balance: Balance::from_paisa(outstanding, advance),
        totals,
        start_event_id,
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

pub(in crate::db) fn financial_period(
    db: &Connection,
    from_date: Option<String>,
    through_date: Option<String>,
) -> Result<PeriodTotals> {
    let mut customers = db.prepare(
        "SELECT customer_id FROM dispatches
         UNION SELECT customer_id FROM customer_receipts
         UNION SELECT customer_id FROM customer_returns",
    )?;
    let mut rows = customers.query([])?;
    let mut totals = PeriodSums::default();
    while let Some(row) = rows.next()? {
        totals.add(
            period_activity(
                db,
                CustomerLedgerQuery {
                    customer_id: uuid_column(row, 0)?,
                    from_date: from_date.clone(),
                    through_date: through_date.clone(),
                },
                ActivityOptions::default(),
            )?
            .totals,
        );
    }
    Ok(totals.into())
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
        let relation = super::financial_corrections::replay_relation(db)?;
        format!(
            "UNION ALL SELECT receipt_revision, cash_paisa, realised_margin_paisa
         FROM {relation} WHERE dispatch_revision = ?1 AND event_revision = ?1"
        )
    } else {
        String::new()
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
