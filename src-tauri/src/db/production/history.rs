use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::Department;
use crate::{
    Error, Result,
    calendar::BusinessDate,
    db::{
        master::Packing,
        opening_inventory::{Source, source, uuid_column},
        wages::{
            SettlementSummary,
            history::{SETTLEMENT_COLUMNS, SETTLEMENT_JOINS, settlement_summary},
        },
    },
    values::Pairs,
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProductionQuery {
    pub department: Department,
    pub from_date: Option<String>,
    pub through_date: Option<String>,
    pub article_id: Option<Uuid>,
    pub colour_id: Option<Uuid>,
    pub event_id: Option<Uuid>,
    #[serde(default)]
    pub include_history: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProductionHistory {
    pub total_pairs: Pairs,
    pub unsettled_pairs: Pairs,
    pub records: Vec<ProductionRecord>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProductionRecord {
    pub source: Source,
    pub business_date_bs: String,
    pub action: String,
    pub effective: bool,
    pub total_pairs: Pairs,
    pub matching_pairs: Pairs,
    pub shortage_confirmed: bool,
    pub lines: Vec<RecordedLine>,
    pub settlement: Option<SettlementSummary>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordedLine {
    pub article_id: Uuid,
    pub colour_id: Uuid,
    pub pairs: Pairs,
    pub packing: Packing,
}

impl RecordedLine {
    fn matches(&self, input: &ProductionQuery) -> bool {
        input.article_id.is_none_or(|id| id == self.article_id)
            && input.colour_id.is_none_or(|id| id == self.colour_id)
    }
}

pub(in crate::db) fn read(db: &Connection, input: ProductionQuery) -> Result<ProductionHistory> {
    let from = input
        .from_date
        .as_deref()
        .map(str::parse::<BusinessDate>)
        .transpose()?;
    let through = input
        .through_date
        .as_deref()
        .map(str::parse::<BusinessDate>)
        .transpose()?;
    if matches!((from, through), (Some(a), Some(b)) if a > b) {
        return Err(Error::InvalidInput(
            "The production date range starts after it ends.",
        ));
    }
    let coverage_available = crate::db::migration::version(db)? >= 11;
    let (columns, coverage_join) = if coverage_available {
        (
            format!(", {SETTLEMENT_COLUMNS}"),
            format!(
                "LEFT JOIN wage_settlement_coverage AS c ON c.production_revision = p.revision
                 LEFT JOIN (wage_settlements AS s {SETTLEMENT_JOINS}) ON s.revision = c.settlement_revision"
            ),
        )
    } else {
        (String::new(), String::new())
    };
    let mut query = db.prepare(&format!(
        "SELECT e.event_id, e.reference, a.revision, latest.revision,
                a.business_date, w.posted_at_utc, a.reason, a.action,
                latest.revision = a.revision AND a.action <> 'void',
                p.total_pairs, p.shortage_confirmed,
                l.position, l.article_id, l.colour_id, l.pairs, l.pairs_per_carton, l.carton_material_id {columns}
         FROM production_writes AS p JOIN audit_log AS a USING (revision)
         JOIN posted_events AS e USING (event_id) JOIN write_requests AS w USING (revision)
         JOIN audit_log AS latest ON latest.revision = (
             SELECT max(revision) FROM audit_log WHERE event_id = e.event_id
         )
         LEFT JOIN production_lines AS l USING (revision)
         {coverage_join}
         WHERE p.department = ?1 AND (?2 IS NULL OR a.business_date >= ?2)
            AND (?3 IS NULL OR a.business_date <= ?3) AND (?4 IS NULL OR e.event_id = ?4)
            AND (?5 OR (latest.revision = a.revision AND a.action <> 'void'))
         ORDER BY a.business_date DESC, e.sequence DESC, a.revision DESC, l.position",
    ))?;
    let mut rows = query.query(params![
        input.department.name(),
        from.map(|date| date.to_string()),
        through.map(|date| date.to_string()),
        input.event_id.map(|id| id.to_string()),
        input.include_history
    ])?;
    let mut records: Vec<ProductionRecord> = Vec::new();
    let mut current = 0;
    while let Some(row) = rows.next()? {
        let revision = row.get(2)?;
        if current != revision {
            current = revision;
            let source = source(row, 0)?;
            let business_date_bs = source.business_date.parse::<BusinessDate>()?.calendars().bs;
            records.push(ProductionRecord {
                source,
                business_date_bs,
                action: row.get(7)?,
                effective: row.get(8)?,
                total_pairs: Pairs::from_pairs(row.get(9)?),
                shortage_confirmed: row.get(10)?,
                matching_pairs: Pairs::from_pairs(0),
                lines: Vec::new(),
                settlement: if coverage_available && row.get::<_, Option<String>>(17)?.is_some() {
                    Some(settlement_summary(row, 17)?)
                } else {
                    None
                },
            });
        }
        if row.get::<_, Option<i64>>(11)?.is_some() {
            let line = RecordedLine {
                article_id: uuid_column(row, 12)?,
                colour_id: uuid_column(row, 13)?,
                pairs: Pairs::from_pairs(row.get(14)?),
                packing: Packing {
                    pairs_per_carton: row.get(15)?,
                    carton_material_id: uuid_column(row, 16)?,
                },
            };
            let record = records.last_mut().ok_or(Error::Storage)?;
            if line.matches(&input) {
                record.matching_pairs = record.matching_pairs.checked_add(line.pairs)?;
            }
            record.lines.push(line);
        }
    }
    if input.article_id.is_some() || input.colour_id.is_some() {
        records.retain(|record| record.matching_pairs.pairs() > 0);
    }
    let total = records
        .iter()
        .filter(|record| record.effective)
        .try_fold(Pairs::from_pairs(0), |total, record| {
            total.checked_add(record.matching_pairs)
        })?;
    let unsettled = records
        .iter()
        .filter(|record| record.effective && record.settlement.is_none())
        .try_fold(Pairs::from_pairs(0), |total, record| {
            total.checked_add(record.matching_pairs)
        })?;
    Ok(ProductionHistory {
        total_pairs: total,
        unsettled_pairs: unsettled,
        records,
    })
}

pub(super) fn verify(db: &Connection) -> Result<()> {
    let inconsistent: bool = db.query_row(
        "WITH history AS (
            SELECT p.*, a.event_id, a.action, a.business_date, e.prefix,
                lag(p.revision) OVER (PARTITION BY a.event_id ORDER BY p.revision) AS previous_revision,
                lag(a.action) OVER (PARTITION BY a.event_id ORDER BY p.revision) AS previous_action,
                lag(a.business_date) OVER (PARTITION BY a.event_id ORDER BY p.revision) AS previous_date,
                lead(p.revision) OVER (PARTITION BY a.event_id ORDER BY p.revision) AS next_revision
            FROM production_writes AS p JOIN audit_log AS a USING (revision)
            LEFT JOIN posted_events AS e USING (event_id)
         )
         SELECT EXISTS (
            SELECT 1 FROM audit_log AS a JOIN posted_events AS e USING (event_id)
            WHERE e.prefix IN ('SHOE', 'UPPER') AND NOT EXISTS (
                SELECT 1 FROM production_writes WHERE revision = a.revision
            )
         ) OR EXISTS (
            SELECT 1 FROM history AS h
            WHERE h.prefix IS NOT CASE h.department WHEN 'shoe' THEN 'SHOE' ELSE 'UPPER' END
                OR h.action NOT IN ('post', 'edit', 'void')
                OR ((h.action = 'post') <> (h.previous_revision IS NULL))
                OR h.previous_action = 'void'
                OR ((h.action = 'void') <> (h.total_pairs = 0))
                OR (h.action = 'void' AND h.business_date <> h.previous_date)
                OR h.line_count <> (SELECT count(*) FROM production_lines WHERE revision = h.revision)
                OR h.line_count <> (SELECT coalesce(max(position), 0) FROM production_lines WHERE revision = h.revision)
                OR h.total_pairs <> (SELECT coalesce(sum(pairs), 0) FROM production_lines WHERE revision = h.revision)
                OR (h.total_pairs > 0 AND EXISTS (
                    SELECT 1 FROM history AS peer
                    WHERE peer.department = h.department AND peer.event_id <> h.event_id
                        AND peer.business_date = h.business_date AND peer.total_pairs > 0 AND peer.revision < h.revision
                        AND (peer.next_revision IS NULL OR peer.next_revision > h.revision)
                ))
         ) OR EXISTS (
            SELECT 1 FROM history AS h JOIN production_lines AS l USING (revision)
            WHERE NOT EXISTS (SELECT 1 FROM production_lines
                WHERE revision = h.previous_revision AND colour_id = l.colour_id)
              AND (
                (SELECT action FROM audit_log WHERE master_id = l.colour_id AND revision < h.revision
                    ORDER BY revision DESC LIMIT 1) NOT IN ('master_create', 'master_update')
                OR (SELECT action FROM audit_log WHERE master_id = l.article_id AND revision < h.revision
                    ORDER BY revision DESC LIMIT 1) NOT IN ('master_create', 'master_update')
                OR NOT EXISTS (SELECT 1 FROM audit_log WHERE master_id = l.colour_id AND revision < h.revision)
                OR NOT EXISTS (SELECT 1 FROM audit_log WHERE master_id = l.article_id AND revision < h.revision)
              )
         )",
        [], |row| row.get(0),
    )?;
    if inconsistent {
        return Err(Error::InvalidSnapshot);
    }
    Ok(())
}
