use std::collections::{BTreeMap, BTreeSet};

use rusqlite::params;

use super::*;
use crate::{
    db::{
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
    let date = before.map(|(date, _)| date.to_string());
    let sequence = before.map(|(_, sequence)| sequence);
    let supplier_key = supplier.to_string();
    let excluded = excluded.map(|id| id.to_string());
    let mut query = db.prepare(
        "WITH activity AS (
            SELECT revision, kind, amount_paisa FROM supplier_material_writes WHERE supplier_id = ?1
            UNION ALL
            SELECT revision, 'opening', amount_paisa FROM opening_accounts WHERE party_id = ?1 AND party_kind = 'supplier'
         )
         SELECT e.event_id, e.reference, a.revision, a.revision, a.business_date, w.posted_at_utc,
                a.reason, x.kind, x.amount_paisa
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
        match kind.as_str() {
            "opening" | "purchase" => {
                targets.insert(revision, account.obligations.len());
                account.obligations.push(Obligation {
                    source,
                    opening: kind == "opening",
                    amount,
                    outstanding: amount,
                    revision,
                });
            }
            "payment" => {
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
            "advanceApplication" => {}
            _ => return Err(Error::InvalidSnapshot),
        }
    }

    let mut query = db.prepare(
        "SELECT x.payment_revision, coalesce(x.opening_revision, x.purchase_revision), x.amount_paisa
         FROM supplier_allocations AS x JOIN audit_log AS a USING (revision)
         JOIN posted_events AS e USING (event_id)
         WHERE x.supplier_id = ?1
           AND a.revision = (SELECT max(revision) FROM audit_log WHERE event_id = e.event_id AND revision <= ?2)
           AND (?3 IS NULL OR (a.business_date, e.sequence) < (?3, ?4)) AND e.event_id IS NOT ?5
         ORDER BY a.business_date, e.sequence, x.position",
    )?;
    let mut rows = query.query(params![supplier_key, at, date, sequence, excluded])?;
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
    }
    Ok(account)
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
