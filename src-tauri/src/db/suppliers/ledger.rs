pub(super) mod replay;

use std::collections::{BTreeMap, BTreeSet};

use rusqlite::params;

use super::*;
use crate::{
    db::{
        accounting::Balance,
        opening_inventory::{MaterialStockLevel, Source, source, stock, uuid_column},
        revision,
    },
    values::MoneyTotal,
};

const ZERO: Money = Money::from_paisa(0);

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SupplierQuery {
    pub supplier_id: Uuid,
    pub through_date: Option<BusinessDate>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SupplierBalance {
    pub data_revision: String,
    pub supplier_id: Uuid,
    pub outstanding: MoneyTotal,
    pub advance: MoneyTotal,
    pub actual_cash_paid: MoneyTotal,
    pub obligations: Vec<Obligation>,
    pub advances: Vec<Advance>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Obligation {
    pub source: Source,
    pub opening: bool,
    pub amount: Money,
    pub outstanding: Money,
    #[serde(skip)]
    revision: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Advance {
    pub source: Source,
    pub cash_paid: Money,
    pub remaining: Money,
    #[serde(skip)]
    revision: i64,
}

pub(super) struct Account {
    supplier: Uuid,
    at: i64,
    obligations: Vec<Obligation>,
    payments: BTreeMap<i64, Advance>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MaterialsOverview {
    pub data_revision: String,
    pub supplier_outstanding: MoneyTotal,
    pub supplier_advances: MoneyTotal,
    pub stock: Vec<MaterialStockLevel>,
}

impl Database {
    pub fn materials_overview(&self) -> Result<MaterialsOverview> {
        let db = self.connection()?;
        let at = revision(&db)?;
        let mut query = db.prepare(
            "SELECT party_id FROM opening_accounts WHERE party_kind = 'supplier'
             UNION SELECT supplier_id FROM supplier_material_writes WHERE supplier_id IS NOT NULL",
        )?;
        let mut outstanding = 0i128;
        let mut advances = 0i128;
        for id in query.query_map([], |row| uuid_column(row, 0))? {
            let account = load(&db, id?, at, None, None)?.summary()?;
            outstanding += account.outstanding.paisa();
            advances += account.advance.paisa();
        }
        Ok(MaterialsOverview {
            data_revision: at.to_string(),
            supplier_outstanding: MoneyTotal::from_paisa(outstanding),
            supplier_advances: MoneyTotal::from_paisa(advances),
            stock: stock::levels(&db)?,
        })
    }

    pub fn supplier_balance(&self, query: SupplierQuery) -> Result<SupplierBalance> {
        let db = self.connection()?;
        let at = revision(&db)?;
        records::supplier_exists(
            &db,
            query.supplier_id,
            at.checked_add(1).ok_or(Error::Overflow)?,
            false,
        )?;
        load(
            &db,
            query.supplier_id,
            at,
            query.through_date.map(|date| (date, i64::MAX)),
            None,
        )?
        .summary()
    }
}

pub(super) fn load(
    db: &Connection,
    supplier: Uuid,
    at: i64,
    before: Option<(BusinessDate, i64)>,
    excluded: Option<Uuid>,
) -> Result<Account> {
    Ok(load_account(db, supplier, at, before, excluded, None)?.0)
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SupplierActivityKind {
    Opening,
    Purchase,
    Payment,
    AdvanceApplication,
}

struct EffectiveActivity {
    revision: i64,
    source: Source,
    kind: SupplierActivityKind,
    amount: Money,
    sequence: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SupplierActivity {
    pub source: Source,
    pub dates: crate::calendar::CalendarDates,
    pub kind: SupplierActivityKind,
    pub amount: Money,
    pub allocated: MoneyTotal,
    pub balance: Balance,
}

pub(in crate::db) struct SupplierPeriod {
    pub brought_forward: Balance,
    pub closing: Balance,
    pub current: Balance,
    pub purchases: MoneyTotal,
    pub actual_cash_paid: MoneyTotal,
    pub allocated: MoneyTotal,
    pub rows: Vec<SupplierActivity>,
}

pub(in crate::db) fn report_period(
    db: &Connection,
    supplier: Uuid,
    at: i64,
    from: Option<&str>,
    through: Option<&str>,
    include_rows: bool,
) -> Result<SupplierPeriod> {
    let mut activities = Vec::new();
    let (account, mut allocations) =
        load_account(db, supplier, at, None, None, Some(&mut activities))?;
    let mut window = SupplierPeriod {
        brought_forward: Balance::from_paisa(0, 0),
        closing: Balance::from_paisa(0, 0),
        current: Balance::from_paisa(0, 0),
        purchases: MoneyTotal::from_paisa(0),
        actual_cash_paid: MoneyTotal::from_paisa(0),
        allocated: MoneyTotal::from_paisa(0),
        rows: Vec::new(),
    };
    let (mut due, mut advance) = (0_i128, 0_i128);
    let (mut purchases, mut cash, mut applied) = (0_i128, 0_i128, 0_i128);
    for row in activities {
        let date = row.source.business_date.as_str();
        let allocated = allocations.remove(&row.revision).unwrap_or(0);
        let amount = i128::from(row.amount.paisa());
        let (obligation, payment) = match row.kind {
            SupplierActivityKind::Opening | SupplierActivityKind::Purchase => (amount, 0),
            SupplierActivityKind::Payment => (0, amount),
            SupplierActivityKind::AdvanceApplication => (0, 0),
        };
        due += obligation - allocated;
        advance += payment - allocated;
        let balance = Balance::from_paisa(due, advance);
        if through.is_some_and(|through| date > through) {
            break;
        }
        window.closing = balance;
        if from.is_some_and(|from| date < from) {
            window.brought_forward = balance;
            continue;
        }
        if matches!(row.kind, SupplierActivityKind::Purchase) {
            purchases += obligation;
        }
        cash += payment;
        applied += allocated;
        if include_rows {
            let dates = date.parse::<BusinessDate>()?.calendars();
            window.rows.push(SupplierActivity {
                source: row.source,
                dates,
                kind: row.kind,
                amount: row.amount,
                allocated: MoneyTotal::from_paisa(allocated),
                balance,
            });
        }
    }
    let current = account.summary()?;
    window.current = Balance {
        outstanding: current.outstanding,
        advance: current.advance,
    };
    window.purchases = MoneyTotal::from_paisa(purchases);
    window.actual_cash_paid = MoneyTotal::from_paisa(cash);
    window.allocated = MoneyTotal::from_paisa(applied);
    Ok(window)
}

fn load_account(
    db: &Connection,
    supplier: Uuid,
    at: i64,
    before: Option<(BusinessDate, i64)>,
    excluded: Option<Uuid>,
    mut activities: Option<&mut Vec<EffectiveActivity>>,
) -> Result<(Account, BTreeMap<i64, i128>)> {
    let date = before.map(|(date, _)| date.to_string());
    let sequence = before.map(|(_, sequence)| sequence);
    let supplier_key = supplier.to_string();
    let excluded = excluded.map(|id| id.to_string());
    let mut query = db.prepare_cached(
        "WITH activity AS (
            SELECT revision, kind, amount_paisa FROM supplier_material_writes WHERE supplier_id = ?1
            UNION ALL
            SELECT revision, 'opening', amount_paisa FROM opening_accounts WHERE party_id = ?1 AND party_kind = 'supplier'
         )
         SELECT e.event_id, e.reference, a.revision, a.revision, a.business_date, w.posted_at_utc,
                a.reason, x.kind, x.amount_paisa, e.sequence
         FROM activity AS x JOIN audit_log AS a USING (revision)
         JOIN posted_events AS e USING (event_id) JOIN write_requests AS w USING (revision)
         WHERE a.revision = CASE WHEN x.kind = 'opening' THEN (
               SELECT max(revision) FROM opening_accounts WHERE party_id = ?1 AND revision <= ?2
           ) ELSE (
               SELECT max(revision) FROM audit_log WHERE event_id = e.event_id AND revision <= ?2
           ) END
           AND a.action <> 'void' AND (?3 IS NULL OR (a.business_date, e.sequence) < (?3, ?4))
           AND e.event_id IS NOT ?5
         ORDER BY a.business_date, e.sequence",
    )?;
    let mut rows = query.query(params![supplier_key, at, date, sequence, excluded])?;
    let mut account = Account {
        supplier,
        at,
        obligations: Vec::new(),
        payments: BTreeMap::new(),
    };
    let mut targets = BTreeMap::new();
    while let Some(row) = rows.next()? {
        let source = source(row, 0)?;
        let kind: String = row.get(7)?;
        let amount = Money::from_paisa(row.get(8)?);
        let revision = row.get(2)?;
        let kind = match kind.as_str() {
            "opening" => SupplierActivityKind::Opening,
            "purchase" => SupplierActivityKind::Purchase,
            "payment" => SupplierActivityKind::Payment,
            "advanceApplication" => SupplierActivityKind::AdvanceApplication,
            _ => return Err(Error::InvalidSnapshot),
        };
        if let Some(activities) = activities.as_deref_mut() {
            activities.push(EffectiveActivity {
                revision,
                source: source.clone(),
                kind,
                amount,
                sequence: row.get(9)?,
            });
        }
        match kind {
            SupplierActivityKind::Opening | SupplierActivityKind::Purchase => {
                targets.insert(revision, account.obligations.len());
                account.obligations.push(Obligation {
                    source,
                    opening: matches!(kind, SupplierActivityKind::Opening),
                    amount,
                    outstanding: amount,
                    revision,
                });
            }
            SupplierActivityKind::Payment => {
                account.payments.insert(
                    revision,
                    Advance {
                        source,
                        cash_paid: amount,
                        remaining: amount,
                        revision,
                    },
                );
            }
            SupplierActivityKind::AdvanceApplication => {}
        }
    }

    let (relation, effective) = records::effective_allocation_relation(db, "?2")?;
    let mut query = db.prepare_cached(&format!(
        "SELECT x.payment_revision, coalesce(x.opening_revision, x.purchase_revision), x.amount_paisa, x.revision
         FROM {relation} AS x JOIN audit_log AS a USING (revision)
         JOIN posted_events AS e USING (event_id)
         WHERE x.supplier_id = ?1 {effective}
           AND a.revision = (SELECT max(revision) FROM audit_log WHERE event_id = e.event_id AND revision <= ?2)
           AND (?3 IS NULL OR (a.business_date, e.sequence) < (?3, ?4)) AND e.event_id IS NOT ?5
         ORDER BY a.business_date, e.sequence, x.position",
    ))?;
    let mut rows = query.query(params![supplier_key, at, date, sequence, excluded])?;
    let mut allocated = BTreeMap::new();
    while let Some(row) = rows.next()? {
        let payment = account
            .payments
            .get_mut(&row.get::<_, i64>(0)?)
            .ok_or(Error::InvalidSnapshot)?;
        let target = *targets
            .get(&row.get::<_, i64>(1)?)
            .ok_or(Error::InvalidSnapshot)?;
        let obligation = &mut account.obligations[target];
        let amount = Money::from_paisa(row.get(2)?);
        payment.remaining = payment.remaining.checked_sub(amount)?.nonnegative()?;
        obligation.outstanding = obligation.outstanding.checked_sub(amount)?.nonnegative()?;
        if activities.is_some() {
            *allocated.entry(row.get(3)?).or_default() += i128::from(amount.paisa());
        }
    }
    Ok((account, allocated))
}

impl Account {
    pub(super) fn summary(self) -> Result<SupplierBalance> {
        let outstanding = self
            .obligations
            .iter()
            .map(|row| i128::from(row.outstanding.paisa()))
            .sum();
        let actual_cash_paid = self
            .payments
            .values()
            .map(|row| i128::from(row.cash_paid.paisa()))
            .sum();
        let advance = self
            .payments
            .values()
            .map(|row| i128::from(row.remaining.paisa()))
            .sum();
        let mut advances: Vec<_> = self
            .payments
            .into_values()
            .filter(|row| row.remaining > ZERO)
            .collect();
        advances.sort_by(|a, b| {
            (&a.source.business_date, a.revision).cmp(&(&b.source.business_date, b.revision))
        });
        Ok(SupplierBalance {
            data_revision: self.at.to_string(),
            supplier_id: self.supplier,
            outstanding: MoneyTotal::from_paisa(outstanding),
            advance: MoneyTotal::from_paisa(advance),
            actual_cash_paid: MoneyTotal::from_paisa(actual_cash_paid),
            obligations: self.obligations,
            advances,
        })
    }

    pub(super) fn payment(
        &self,
        event: Uuid,
        revision: i64,
        amount: Money,
        mode: &AllocationMode,
    ) -> Result<Vec<Allocation>> {
        let mut remaining = amount;
        let mut result = Vec::new();
        match mode {
            AllocationMode::Fifo => {
                for target in self.obligations.iter().filter(|row| row.outstanding > ZERO) {
                    if remaining == ZERO {
                        break;
                    }
                    let applied = remaining.min(target.outstanding);
                    result.push(target.allocate(event, revision, applied)?);
                    remaining = remaining.checked_sub(applied)?;
                }
            }
            AllocationMode::Manual { allocations } => {
                let mut seen = BTreeSet::new();
                let targets: BTreeMap<_, _> = self
                    .obligations
                    .iter()
                    .map(|row| (row.source.posting.event_id, row))
                    .collect();
                for line in allocations {
                    if !seen.insert(line.obligation_id) {
                        return Err(Error::InvalidInput(
                            "Allocate to each selected supplier obligation once.",
                        ));
                    }
                    let target = targets.get(&line.obligation_id).ok_or(Error::InvalidInput(
                        "Select an eligible obligation for this supplier and business date.",
                    ))?;
                    result.push(target.allocate(event, revision, line.amount)?);
                    remaining = remaining.checked_sub(line.amount)?.nonnegative()?;
                }
                let due: i128 = self
                    .obligations
                    .iter()
                    .map(|row| i128::from(row.outstanding.paisa()))
                    .sum();
                let allocated = i128::from(amount.checked_sub(remaining)?.paisa());
                if allocated != due.min(i128::from(amount.paisa())) {
                    return Err(Error::InvalidInput(
                        "Allocate the payment up to the eligible supplier due before creating an advance.",
                    ));
                }
            }
        }
        Ok(result)
    }

    pub(super) fn apply_advance(
        &self,
        payment: Uuid,
        purchase: Uuid,
        amount: Money,
    ) -> Result<Allocation> {
        let advance = self
            .payments
            .values()
            .find(|row| row.source.posting.event_id == payment && row.remaining >= amount)
            .ok_or(Error::InvalidInput(
                "Select an eligible supplier payment with enough remaining advance.",
            ))?;
        let target = self
            .obligations
            .iter()
            .find(|row| !row.opening && row.source.posting.event_id == purchase)
            .ok_or(Error::InvalidInput(
                "Select an eligible purchase for the same supplier and business date.",
            ))?;
        target.allocate(payment, advance.revision, amount)
    }
}

impl Obligation {
    fn allocate(
        &self,
        payment_id: Uuid,
        payment_revision: i64,
        amount: Money,
    ) -> Result<Allocation> {
        if amount <= ZERO || amount > self.outstanding {
            return Err(Error::InvalidInput(
                "Enter a positive allocation within the remaining supplier due.",
            ));
        }
        Ok(Allocation {
            payment_id,
            payment_revision,
            obligation_id: self.source.posting.event_id,
            obligation_revision: self.revision,
            opening: self.opening,
            amount,
        })
    }
}

pub(in crate::db) fn guard_opening(db: &Connection, supplier: Uuid, revision: i64) -> Result<()> {
    if db.query_row(
        "SELECT EXISTS (
            SELECT 1 FROM supplier_material_writes AS x JOIN audit_log AS a USING (revision)
            WHERE x.supplier_id = ?1 AND x.kind IN ('payment', 'advanceApplication')
              AND a.revision = (SELECT max(revision) FROM audit_log WHERE event_id = a.event_id AND revision < ?2)
              AND a.action <> 'void'
        )",
        params![supplier.to_string(), revision],
        |row| row.get::<_, bool>(0),
    )? {
        return Err(Error::SupplierDependency(
            "This supplier has effective payment history. Review its allocations before changing opening dues.",
        ));
    }
    Ok(())
}

pub(super) fn guard_later_finance(
    db: &Connection,
    supplier: Uuid,
    revision: i64,
    date: BusinessDate,
    sequence: i64,
) -> Result<()> {
    if db.query_row(
        "SELECT EXISTS (
            SELECT 1 FROM supplier_material_writes AS x JOIN audit_log AS a USING (revision)
            JOIN posted_events AS e USING (event_id)
            WHERE x.supplier_id = ?1 AND x.kind IN ('payment', 'advanceApplication')
              AND a.revision = (SELECT max(revision) FROM audit_log WHERE event_id = e.event_id AND revision < ?2)
              AND a.action <> 'void' AND (a.business_date, e.sequence) > (?3, ?4)
        )",
        params![supplier.to_string(), revision, date.to_string(), sequence],
        |row| row.get::<_, bool>(0),
    )? {
        return Err(Error::SupplierDependency(
            "Later supplier payments or advance applications may depend on this record. Review those records first.",
        ));
    }
    Ok(())
}
