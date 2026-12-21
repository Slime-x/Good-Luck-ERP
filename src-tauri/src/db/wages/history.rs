use std::collections::HashSet;

use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};

use super::*;
use crate::{
    db::opening_inventory::{Source, source},
    values::MoneyTotal,
};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PaymentVersion {
    pub source: Source,
    pub department: WageDepartment,
    pub dates: CalendarDates,
    pub payment: PaymentDetails,
    pub reversed: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PaymentRecord {
    pub current: PaymentVersion,
    pub history: Vec<PaymentVersion>,
    pub settlements: Vec<SettlementSummary>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PaymentHistoryRow {
    #[serde(flatten)]
    pub version: PaymentVersion,
    pub settlement_count: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PaymentHistoryQuery {
    pub department: WageDepartment,
    pub period: WagePeriod,
}

const PAYMENT_COLUMNS: &str =
    "e.event_id, e.reference, a.revision, latest.revision, a.business_date, w.posted_at_utc,
     a.reason, p.department, p.amount_paisa, p.payment_type, p.notes, p.covered_from, p.covered_through, a.action";

fn payment_version(row: &Row<'_>) -> rusqlite::Result<PaymentVersion> {
    let source = source(row, 0)?;
    let date: BusinessDate = source.business_date.parse().map_err(sql_invalid)?;
    let department = match row.get_ref(7)?.as_str()? {
        "shoe" => WageDepartment::Shoe,
        "upper" => WageDepartment::Upper,
        "packing" => WageDepartment::Packing,
        _ => return Err(sql_invalid(Error::Storage)),
    };
    let payment_type = match row.get_ref(9)?.as_str()? {
        "ordinary" => PaymentType::Ordinary,
        "partial" => PaymentType::Partial,
        "advance" => PaymentType::Advance,
        _ => return Err(sql_invalid(Error::Storage)),
    };
    let covered_period = match (
        row.get::<_, Option<String>>(11)?,
        row.get::<_, Option<String>>(12)?,
    ) {
        (Some(from), Some(through)) => Some(CoveredPeriod {
            from_date: from.parse().map_err(sql_invalid)?,
            through_date: through.parse().map_err(sql_invalid)?,
        }),
        (None, None) => None,
        _ => return Err(sql_invalid(Error::Storage)),
    };
    Ok(PaymentVersion {
        source,
        department,
        dates: date.calendars(),
        payment: PaymentDetails {
            amount: Money::from_paisa(row.get(8)?),
            payment_type,
            notes: row.get(10)?,
            covered_period,
        },
        reversed: row.get_ref(13)?.as_str()? == "void",
    })
}

fn sql_invalid(error: Error) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(error))
}

pub(super) fn payment_at(db: &Connection, id: Uuid, at: i64) -> Result<PaymentVersion> {
    db.query_row(
        &format!(
            "SELECT {PAYMENT_COLUMNS}
         FROM wage_payments AS p JOIN audit_log AS a USING (revision)
         JOIN posted_events AS e USING (event_id) JOIN write_requests AS w USING (revision)
         JOIN audit_log AS latest ON latest.revision = a.revision
         WHERE e.event_id = ?1 AND a.revision < ?2 ORDER BY a.revision DESC LIMIT 1"
        ),
        params![id.to_string(), at],
        payment_version,
    )
    .optional()?
    .ok_or(Error::EventUnavailable)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettlementSummary {
    pub source: Source,
    pub dates: CalendarDates,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettlementRecord {
    pub settlement: SettlementSummary,
    pub department: Department,
    pub linked_payment: Option<PaymentVersion>,
    pub production: Vec<ProductionWageRow>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettlementWarning {
    pub settlement: SettlementSummary,
    pub covered_pairs: Pairs,
    pub covered_production_date: CalendarDates,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProductionWageRow {
    pub source: Source,
    pub dates: CalendarDates,
    pub pairs: Pairs,
    pub current: bool,
    pub settlement: Option<SettlementSummary>,
}

pub(in crate::db) const SETTLEMENT_COLUMNS: &str = "se.event_id, se.reference, sa.revision, sa.revision, sa.business_date, sw.posted_at_utc, sa.reason";
pub(in crate::db) const SETTLEMENT_JOINS: &str = "JOIN audit_log AS sa ON sa.revision = s.revision
     JOIN posted_events AS se ON se.event_id = sa.event_id
     JOIN write_requests AS sw ON sw.revision = s.revision";

pub(in crate::db) fn settlement_summary(
    row: &Row<'_>,
    offset: usize,
) -> rusqlite::Result<SettlementSummary> {
    let source = source(row, offset)?;
    let date: BusinessDate = source.business_date.parse().map_err(sql_invalid)?;
    Ok(SettlementSummary {
        source,
        dates: date.calendars(),
    })
}

pub(in crate::db) fn settlement_warning(
    db: &Connection,
    production_revision: i64,
) -> Result<Option<SettlementWarning>> {
    let mut query = db.prepare_cached(
        &format!("SELECT {SETTLEMENT_COLUMNS}, p.total_pairs, a.business_date
         FROM wage_settlement_coverage AS c JOIN wage_settlements AS s ON s.revision = c.settlement_revision
         {SETTLEMENT_JOINS}
         JOIN production_writes AS p ON p.revision = c.production_revision
         JOIN audit_log AS a ON a.revision = p.revision WHERE p.revision = ?1"),
    )?;
    Ok(query
        .query_row([production_revision], |row| {
            let date: BusinessDate = row.get::<_, String>(8)?.parse().map_err(sql_invalid)?;
            Ok(SettlementWarning {
                settlement: settlement_summary(row, 0)?,
                covered_pairs: Pairs::from_pairs(row.get(7)?),
                covered_production_date: date.calendars(),
            })
        })
        .optional()?)
}

struct ProductionFilter<'a> {
    department: Department,
    period: &'a WagePeriod,
    before_revision: i64,
    settlement_revision: Option<i64>,
}

fn production_rows(
    db: &Connection,
    filter: ProductionFilter<'_>,
) -> Result<Vec<ProductionWageRow>> {
    let (from, through) = filter.period.bounds();
    let mut query = db.prepare(&format!(
        "SELECT e.event_id, e.reference, a.revision, latest.revision, a.business_date,
             w.posted_at_utc, a.reason, p.total_pairs, p.revision = latest.revision, {SETTLEMENT_COLUMNS}
         FROM production_writes AS p JOIN audit_log AS a USING (revision)
         JOIN posted_events AS e USING (event_id) JOIN write_requests AS w USING (revision)
         JOIN audit_log AS latest ON latest.revision = (
             SELECT max(revision) FROM audit_log WHERE event_id = e.event_id AND revision < ?4
         )
         LEFT JOIN wage_settlement_coverage AS c ON c.production_revision = p.revision AND c.settlement_revision < ?4
         LEFT JOIN (wage_settlements AS s {SETTLEMENT_JOINS}) ON s.revision = c.settlement_revision
         WHERE p.department = ?1 AND p.total_pairs > 0
             AND (?2 IS NULL OR a.business_date >= ?2) AND (?3 IS NULL OR a.business_date <= ?3)
             AND ((?5 IS NULL AND p.revision = latest.revision) OR c.settlement_revision = ?5)
         ORDER BY a.business_date, e.sequence",
    ))?;
    let rows = query.query_map(
        params![
            filter.department.name(),
            from,
            through,
            filter.before_revision,
            filter.settlement_revision
        ],
        |row| {
            let source = source(row, 0)?;
            let date: BusinessDate = source.business_date.parse().map_err(sql_invalid)?;
            Ok(ProductionWageRow {
                source,
                dates: date.calendars(),
                pairs: Pairs::from_pairs(row.get(7)?),
                current: row.get(8)?,
                settlement: if row.get::<_, Option<i64>>(11)?.is_some() {
                    Some(settlement_summary(row, 9)?)
                } else {
                    None
                },
            })
        },
    )?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub(super) fn select_coverage(
    db: &Connection,
    department: Department,
    selection: &CoverageSelection,
    date: BusinessDate,
    at: i64,
) -> Result<Vec<ProductionWageRow>> {
    let (period, selected) = match selection {
        CoverageSelection::Period { period } => {
            if period.from_date > period.through_date || period.through_date > date {
                return Err(Error::InvalidInput(
                    "Choose a production period ending on or before the settlement date.",
                ));
            }
            (
                WagePeriod {
                    from_date: Some(period.from_date),
                    through_date: Some(period.through_date),
                },
                None,
            )
        }
        CoverageSelection::Records { event_ids } => {
            let ids: HashSet<_> = event_ids.iter().copied().collect();
            if ids.len() != event_ids.len() {
                return Err(Error::InvalidInput(
                    "Select each production record only once.",
                ));
            }
            (
                WagePeriod {
                    from_date: None,
                    through_date: Some(date),
                },
                Some(ids),
            )
        }
    };
    let mut rows = production_rows(
        db,
        ProductionFilter {
            department,
            period: &period,
            before_revision: at,
            settlement_revision: None,
        },
    )?;
    rows.retain(|row| {
        row.settlement.is_none()
            && selected
                .as_ref()
                .is_none_or(|ids| ids.contains(&row.source.posting.event_id))
    });
    if rows.is_empty() || selected.is_some_and(|ids| ids.len() != rows.len()) {
        return Err(Error::InvalidInput(
            "Select unsettled production in this department on or before the settlement date.",
        ));
    }
    Ok(rows)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WagePeriodQuery {
    pub department: Department,
    pub period: WagePeriod,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DepartmentSummary {
    pub data_revision: String,
    pub total_pairs: Pairs,
    pub settled_pairs: Pairs,
    pub unsettled_pairs: Pairs,
    pub unsettled_days: usize,
    pub actual_payments: MoneyTotal,
    pub production: Vec<ProductionWageRow>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DepartmentCash {
    pub shoe: MoneyTotal,
    pub upper: MoneyTotal,
    pub packing: MoneyTotal,
}

impl DepartmentCash {
    pub(in crate::db) fn read(db: &Connection, period: &WagePeriod) -> Result<Self> {
        let (from, through) = period.bounds();
        let mut query = db.prepare(
            "SELECT department, amount_paisa FROM current_wage_payments
             WHERE action <> 'void' AND (?1 IS NULL OR business_date >= ?1) AND (?2 IS NULL OR business_date <= ?2)",
        )?;
        let mut rows = query.query(params![from, through])?;
        let (mut shoe, mut upper, mut packing) = (0_i128, 0_i128, 0_i128);
        while let Some(row) = rows.next()? {
            let amount = i128::from(row.get::<_, i64>(1)?);
            match row.get::<_, String>(0)?.as_str() {
                "shoe" => shoe += amount,
                "upper" => upper += amount,
                "packing" => packing += amount,
                _ => return Err(Error::Storage),
            }
        }
        Ok(Self {
            shoe: MoneyTotal::from_paisa(shoe),
            upper: MoneyTotal::from_paisa(upper),
            packing: MoneyTotal::from_paisa(packing),
        })
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FinancialSummary {
    pub payments: DepartmentCash,
    pub sales_based_estimated_gross_margin: MoneyTotal,
    pub unknown_return_cost_pairs: String,
    pub realised_estimated_gross_margin: accounting::PeriodMargin,
    pub realised_estimated_gross_margin_less_packing: accounting::PeriodMargin,
}

impl Database {
    pub fn wage_payment_history(
        &self,
        input: PaymentHistoryQuery,
    ) -> Result<Vec<PaymentHistoryRow>> {
        let db = self.connection()?;
        payment_history(&db, input)
    }

    pub fn wage_payment_record(&self, id: Uuid) -> Result<PaymentRecord> {
        let db = self.connection()?;
        let mut query = db.prepare(&format!(
            "SELECT {PAYMENT_COLUMNS} FROM wage_payments AS p
             JOIN audit_log AS a USING (revision) JOIN posted_events AS e USING (event_id)
             JOIN write_requests AS w USING (revision)
             JOIN current_wage_payments AS latest ON latest.event_id = e.event_id
             WHERE e.event_id = ?1 ORDER BY a.revision",
        ))?;
        let mut history = query
            .query_map([id.to_string()], payment_version)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let current = history.pop().ok_or(Error::EventUnavailable)?;
        let mut query = db.prepare(&format!(
            "SELECT {SETTLEMENT_COLUMNS} FROM wage_settlements AS s {SETTLEMENT_JOINS}
             JOIN audit_log AS p ON p.revision = s.payment_revision
             WHERE p.event_id = ?1 ORDER BY sa.business_date DESC, se.sequence DESC",
        ))?;
        let settlements = query
            .query_map([id.to_string()], |row| settlement_summary(row, 0))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(PaymentRecord {
            current,
            history,
            settlements,
        })
    }

    pub fn wage_settlement_history(
        &self,
        input: WagePeriodQuery,
    ) -> Result<Vec<SettlementSummary>> {
        let db = self.connection()?;
        settlement_history(&db, input)
    }

    pub fn wage_settlement_record(&self, id: Uuid) -> Result<SettlementRecord> {
        let db = self.connection()?;
        let (settlement, department, payment_revision) = db
            .query_row(
                &format!(
                    "SELECT {SETTLEMENT_COLUMNS}, s.department, s.payment_revision
             FROM wage_settlements AS s {SETTLEMENT_JOINS} WHERE se.event_id = ?1",
                ),
                [id.to_string()],
                |row| {
                    let department = match row.get_ref(7)?.as_str()? {
                        "shoe" => Department::Shoe,
                        "upper" => Department::Upper,
                        _ => return Err(sql_invalid(Error::Storage)),
                    };
                    Ok((
                        settlement_summary(row, 0)?,
                        department,
                        row.get::<_, Option<i64>>(8)?,
                    ))
                },
            )
            .optional()?
            .ok_or(Error::EventUnavailable)?;
        let production = production_rows(
            &db,
            ProductionFilter {
                department,
                period: &WagePeriod::default(),
                before_revision: i64::MAX,
                settlement_revision: Some(parse_revision(&settlement.source.posting.revision)?),
            },
        )?;
        let linked_payment = payment_revision
            .map(|revision| {
                db.query_row(
                    &format!(
            "SELECT {PAYMENT_COLUMNS} FROM wage_payments AS p JOIN audit_log AS a USING (revision)
             JOIN posted_events AS e USING (event_id) JOIN write_requests AS w USING (revision)
             JOIN current_wage_payments AS latest ON latest.event_id = e.event_id
             WHERE p.revision = ?1",
        ),
                    [revision],
                    payment_version,
                )
            })
            .transpose()?;
        Ok(SettlementRecord {
            settlement,
            department,
            linked_payment,
            production,
        })
    }

    pub fn wage_department_summary(&self, input: WagePeriodQuery) -> Result<DepartmentSummary> {
        input.period.validate()?;
        let db = self.connection()?;
        let current = revision(&db)?;
        let cash = DepartmentCash::read(&db, &input.period)?;
        DepartmentSummary::read(&db, input.department, &input.period, current, &cash)
    }

    pub fn wage_financial_summary(&self, period: WagePeriod) -> Result<FinancialSummary> {
        period.validate()?;
        let db = self.connection()?;
        let payments = DepartmentCash::read(&db, &period)?;
        let (from, through) = period.bounds();
        let customer = accounting::financial_period(&db, from, through)?;
        Ok(FinancialSummary::from_period(payments, &customer))
    }
}

impl DepartmentSummary {
    pub(in crate::db) fn read(
        db: &Connection,
        department: Department,
        period: &WagePeriod,
        current: i64,
        cash: &DepartmentCash,
    ) -> Result<Self> {
        let production = production_rows(
            db,
            ProductionFilter {
                department,
                period,
                before_revision: current.checked_add(1).ok_or(Error::Overflow)?,
                settlement_revision: None,
            },
        )?;
        let (mut settled, mut unsettled) = (Pairs::from_pairs(0), Pairs::from_pairs(0));
        let mut unsettled_days = 0;
        for row in &production {
            if row.settlement.is_some() {
                settled = settled.checked_add(row.pairs)?;
            } else {
                unsettled = unsettled.checked_add(row.pairs)?;
                unsettled_days += 1;
            }
        }
        Ok(DepartmentSummary {
            data_revision: current.to_string(),
            total_pairs: settled.checked_add(unsettled)?,
            settled_pairs: settled,
            unsettled_pairs: unsettled,
            unsettled_days,
            actual_payments: match department {
                Department::Shoe => cash.shoe,
                Department::Upper => cash.upper,
            },
            production,
        })
    }
}

impl FinancialSummary {
    pub(in crate::db) fn from_period(
        payments: DepartmentCash,
        customer: &accounting::PeriodTotals,
    ) -> Self {
        let realised = accounting::PeriodMargin {
            known: customer.known_realised_margin,
            unknown_cash: customer.unknown_cash,
            unknown_waiver: customer.unknown_waiver,
        };
        let adjusted = accounting::PeriodMargin {
            known: MoneyTotal::from_paisa(realised.known.paisa() - payments.packing.paisa()),
            ..realised
        };
        Self {
            payments,
            sales_based_estimated_gross_margin: customer.estimated_gross_margin,
            unknown_return_cost_pairs: customer.unknown_return_cost_pairs.clone(),
            realised_estimated_gross_margin: realised,
            realised_estimated_gross_margin_less_packing: adjusted,
        }
    }
}

pub(in crate::db) fn payment_history(
    db: &Connection,
    input: PaymentHistoryQuery,
) -> Result<Vec<PaymentHistoryRow>> {
    input.period.validate()?;
    let (from, through) = input.period.bounds();
    let mut query = db.prepare(&format!(
            "SELECT {PAYMENT_COLUMNS}, (
                SELECT count(*) FROM wage_settlements AS s
                JOIN audit_log AS linked ON linked.revision = s.payment_revision
                WHERE linked.event_id = p.event_id
             ) FROM current_wage_payments AS p
             JOIN audit_log AS a USING (revision) JOIN posted_events AS e ON e.event_id = p.event_id
             JOIN write_requests AS w USING (revision) JOIN audit_log AS latest ON latest.revision = p.revision
             WHERE p.department = ?1 AND (?2 IS NULL OR a.business_date >= ?2)
                 AND (?3 IS NULL OR a.business_date <= ?3)
             ORDER BY a.business_date DESC, e.sequence DESC",
        ))?;
    let rows = query.query_map(params![input.department.name(), from, through], |row| {
        Ok(PaymentHistoryRow {
            version: payment_version(row)?,
            settlement_count: row.get(14)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub(in crate::db) fn settlement_history(
    db: &Connection,
    input: WagePeriodQuery,
) -> Result<Vec<SettlementSummary>> {
    input.period.validate()?;
    let (from, through) = input.period.bounds();
    let mut query = db.prepare(&format!(
        "SELECT {SETTLEMENT_COLUMNS} FROM wage_settlements AS s {SETTLEMENT_JOINS}
             WHERE s.department = ?1 AND (?2 IS NULL OR sa.business_date >= ?2)
                 AND (?3 IS NULL OR sa.business_date <= ?3)
             ORDER BY sa.business_date DESC, se.sequence DESC",
    ))?;
    let rows = query.query_map(params![input.department.name(), from, through], |row| {
        settlement_summary(row, 0)
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}
