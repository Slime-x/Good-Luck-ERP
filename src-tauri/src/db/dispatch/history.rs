use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{DispatchLineSnapshot, DispatchTotals, PREFIX};
use crate::{
    Error, Result,
    calendar::{BusinessDate, CalendarDates},
    db::{
        accounting::{DispatchAccountEffects, dispatch_effects},
        master::{MasterData, MasterRecord, Packing},
        opening_inventory::{Source, optional_uuid_column, source, uuid_column},
    },
    values::{Money, Pairs},
};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DispatchRecord {
    pub source: Source,
    pub dates: CalendarDates,
    pub customer_id: Uuid,
    pub branch_id: Option<Uuid>,
    pub archived_stock_confirmed: bool,
    pub shortage_confirmed: bool,
    pub effective: bool,
    pub totals: DispatchTotals,
    pub estimated_margin_at_posting: Option<Money>,
    pub account: DispatchAccountEffects,
    pub lines: Vec<DispatchLineSnapshot>,
}

pub(in crate::db) fn read(db: &Connection, event_id: Uuid) -> Result<DispatchRecord> {
    read_at(db, event_id, i64::MAX)
}

pub(in crate::db) fn read_at(
    db: &Connection,
    event_id: Uuid,
    before: i64,
) -> Result<DispatchRecord> {
    let (
        source,
        revision,
        customer_id,
        branch_id,
        archived_stock_confirmed,
        shortage_confirmed,
        pairs,
        revenue,
        cost,
    ) = db
        .query_row(
            "SELECT e.event_id, e.reference, a.revision, a.revision, a.business_date,
                w.posted_at_utc, a.reason, d.customer_id, d.branch_id, d.archived_stock_confirmed,
                d.shortage_confirmed, d.total_pairs, d.revenue_paisa, d.estimated_cost_paisa
         FROM dispatches AS d JOIN audit_log AS a USING (revision)
         JOIN write_requests AS w USING (revision) JOIN posted_events AS e USING (event_id)
         WHERE e.event_id = ?1 AND d.revision < ?2 ORDER BY d.revision DESC LIMIT 1",
            params![event_id.to_string(), before],
            |row| {
                Ok((
                    source(row, 0)?,
                    row.get::<_, i64>(2)?,
                    uuid_column(row, 7)?,
                    optional_uuid_column(row, 8)?,
                    row.get(9)?,
                    row.get(10)?,
                    Pairs::from_pairs(row.get(11)?),
                    Money::from_paisa(row.get(12)?),
                    Money::from_paisa(row.get(13)?),
                ))
            },
        )
        .optional()?
        .ok_or(Error::EventUnavailable)?;
    let totals = DispatchTotals::new(pairs, revenue, cost)?;
    let effective = super::is_effective(db, revision, before)?;
    let date: BusinessDate = source.business_date.parse()?;
    let mut query = db.prepare(
        "SELECT article_id, colour_id, pairs_per_carton, carton_material_id, cartons, loose_pairs,
                selling_price_paisa, estimated_cost_paisa, price_source, cost_source, archived_variant,
                total_pairs, total_pairs * selling_price_paisa, total_pairs * estimated_cost_paisa
         FROM dispatch_lines WHERE revision = ?1 ORDER BY position",
    )?;
    let mut rows = query.query([revision])?;
    let mut lines = Vec::new();
    while let Some(row) = rows.next()? {
        lines.push(DispatchLineSnapshot {
            article_id: uuid_column(row, 0)?,
            colour_id: uuid_column(row, 1)?,
            packing: Packing {
                pairs_per_carton: row.get(2)?,
                carton_material_id: uuid_column(row, 3)?,
            },
            cartons: Pairs::from_pairs(row.get(4)?),
            loose_pairs: Pairs::from_pairs(row.get(5)?),
            selling_price_per_pair: Money::from_paisa(row.get(6)?),
            estimated_cost_per_pair: Money::from_paisa(row.get(7)?),
            price_source: row.get(8)?,
            cost_source: row.get(9)?,
            archived: row.get(10)?,
            totals: DispatchTotals::new(
                Pairs::from_pairs(row.get(11)?),
                Money::from_paisa(row.get(12)?),
                Money::from_paisa(row.get(13)?),
            )?,
        });
    }
    Ok(DispatchRecord {
        source,
        dates: date.calendars(),
        customer_id,
        branch_id,
        archived_stock_confirmed,
        shortage_confirmed,
        effective,
        estimated_margin_at_posting: totals.at_posting_loss()?,
        account: if effective {
            dispatch_effects(db, revision, revenue, cost)?
        } else {
            dispatch_effects(db, revision, Money::from_paisa(0), Money::from_paisa(0))?
        },
        totals,
        lines,
    })
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DispatchRange {
    pub from_date: Option<String>,
    pub through_date: Option<String>,
}

impl DispatchRange {
    pub(super) fn validate(&self) -> Result<()> {
        let from = self
            .from_date
            .as_deref()
            .map(str::parse::<BusinessDate>)
            .transpose()?;
        let through = self
            .through_date
            .as_deref()
            .map(str::parse::<BusinessDate>)
            .transpose()?;
        if matches!((from, through), (Some(from), Some(through)) if from > through) {
            return Err(Error::InvalidInput(
                "The dispatch date range starts after it ends.",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DispatchSale {
    pub event_id: Uuid,
    pub reference: String,
    pub dates: CalendarDates,
    pub customer_id: Uuid,
    pub customer_name: String,
    pub branch_name: Option<String>,
    pub article_numbers: String,
    pub effective: bool,
    pub cartons: Pairs,
    pub loose_pairs: Pairs,
    pub pairs: Pairs,
    pub revenue: Money,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DispatchHistoryRow {
    #[serde(flatten)]
    pub sale: DispatchSale,
    pub estimated_cost: Money,
    pub estimated_gross_margin: Money,
}

fn effective_column(db: &Connection) -> Result<String> {
    Ok(match super::revision_ends(db)? {
        Some(ends) => {
            format!("NOT EXISTS (SELECT 1 FROM {ends} WHERE dispatch_revision = d.revision)")
        }
        None => "1".to_owned(),
    })
}

fn latest_condition(db: &Connection) -> Result<&'static str> {
    Ok(if crate::db::migration::version(db)? >= 13 {
        "AND NOT EXISTS (SELECT 1 FROM dispatch_edits WHERE superseded_revision = d.revision)"
    } else {
        ""
    })
}

pub(in crate::db) fn list(
    db: &Connection,
    range: DispatchRange,
    customer: Option<Uuid>,
) -> Result<Vec<DispatchHistoryRow>> {
    range.validate()?;
    let effective = effective_column(db)?;
    let latest = latest_condition(db)?;
    let mut query = db.prepare(&format!(
        "SELECT e.event_id, e.reference, a.business_date, d.customer_id, c.name, b.name,
            (SELECT sum(cartons) FROM dispatch_lines WHERE revision = d.revision),
            (SELECT sum(loose_pairs) FROM dispatch_lines WHERE revision = d.revision),
            d.total_pairs, d.revenue_paisa, d.estimated_cost_paisa,
            (SELECT group_concat(DISTINCT article.article_number) FROM dispatch_lines AS l
             JOIN articles AS article ON article.id = l.article_id WHERE l.revision = d.revision), {effective}
         FROM dispatches AS d JOIN audit_log AS a USING (revision)
         JOIN posted_events AS e USING (event_id)
         JOIN customers AS c ON c.id = d.customer_id
         LEFT JOIN customer_branches AS b ON b.id = d.branch_id
         WHERE a.business_date BETWEEN coalesce(?1, '0000-01-01') AND coalesce(?2, '9999-12-31')
           AND (?3 IS NULL OR d.customer_id = ?3) {latest}
         ORDER BY a.business_date DESC, e.sequence DESC",
    ))?;
    let mut rows = query.query(params![
        range.from_date,
        range.through_date,
        customer.map(|id| id.to_string())
    ])?;
    let mut history = Vec::new();
    while let Some(row) = rows.next()? {
        let date: BusinessDate = row.get::<_, String>(2)?.parse()?;
        let revenue = Money::from_paisa(row.get(9)?);
        let estimated_cost = Money::from_paisa(row.get(10)?);
        history.push(DispatchHistoryRow {
            sale: DispatchSale {
                event_id: uuid_column(row, 0)?,
                reference: row.get(1)?,
                dates: date.calendars(),
                customer_id: uuid_column(row, 3)?,
                customer_name: row.get(4)?,
                branch_name: row.get(5)?,
                article_numbers: row.get(11)?,
                effective: row.get(12)?,
                cartons: Pairs::from_pairs(row.get(6)?),
                loose_pairs: Pairs::from_pairs(row.get(7)?),
                pairs: Pairs::from_pairs(row.get(8)?),
                revenue,
            },
            estimated_cost,
            estimated_gross_margin: revenue.checked_sub(estimated_cost)?,
        });
    }
    Ok(history)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArticleDispatch {
    pub event_id: Uuid,
    pub reference: String,
    pub dates: CalendarDates,
    pub customer_id: Uuid,
    pub customer_name: String,
    pub colours: Vec<ArticleDispatchColour>,
    pub effective: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArticleDispatchColour {
    pub colour_id: Uuid,
    pub pairs: Pairs,
}

pub(super) fn article(db: &Connection, article_id: Uuid) -> Result<Vec<ArticleDispatch>> {
    let effective = effective_column(db)?;
    let latest = latest_condition(db)?;
    let mut query = db.prepare(&format!(
        "SELECT e.event_id, e.reference, a.business_date, c.id, c.name, l.colour_id, sum(l.total_pairs), {effective}
         FROM dispatch_lines AS l JOIN dispatches AS d USING (revision)
         JOIN audit_log AS a USING (revision) JOIN posted_events AS e USING (event_id)
         JOIN customers AS c ON c.id = d.customer_id
         WHERE l.article_id = ?1 {latest} GROUP BY l.revision, l.colour_id
         ORDER BY a.business_date DESC, e.sequence DESC, min(l.position)",
    ))?;
    let mut rows = query.query([article_id.to_string()])?;
    let mut history = Vec::<ArticleDispatch>::new();
    while let Some(row) = rows.next()? {
        let event_id = uuid_column(row, 0)?;
        if history
            .last()
            .is_none_or(|record| record.event_id != event_id)
        {
            let date: BusinessDate = row.get::<_, String>(2)?.parse()?;
            history.push(ArticleDispatch {
                event_id,
                reference: row.get(1)?,
                dates: date.calendars(),
                customer_id: uuid_column(row, 3)?,
                customer_name: row.get(4)?,
                colours: Vec::new(),
                effective: row.get(7)?,
            });
        }
        history
            .last_mut()
            .ok_or(Error::Storage)?
            .colours
            .push(ArticleDispatchColour {
                colour_id: uuid_column(row, 5)?,
                pairs: Pairs::from_pairs(row.get(6)?),
            });
    }
    Ok(history)
}

pub(super) fn verify(db: &Connection) -> Result<()> {
    let legacy_guard = if crate::db::migration::version(db)? < 10 {
        "OR EXISTS (SELECT 1 FROM audit_log WHERE event_id = e.event_id AND revision <> d.revision)
         OR EXISTS (SELECT 1 FROM posted_events WHERE reverses_event_id = e.event_id)"
    } else {
        ""
    };
    let source = if crate::db::migration::version(db)? >= 13 {
        "(a.action <> 'post' OR e.created_revision IS NOT d.revision) AND NOT EXISTS (
            SELECT 1 FROM dispatch_edits WHERE revision = d.revision AND a.action = 'edit'
        )"
    } else {
        "a.action <> 'post' OR e.created_revision IS NOT d.revision"
    };
    let inconsistent: bool = db.query_row(
        &format!("WITH sums AS (
            SELECT revision, count(*) AS lines, max(position) AS last_position,
                sum(total_pairs) AS pairs, sum(total_pairs * selling_price_paisa) AS revenue,
                sum(total_pairs * estimated_cost_paisa) AS cost, max(archived_variant) AS archived
            FROM dispatch_lines GROUP BY revision
        )
        SELECT EXISTS (
            SELECT 1 FROM dispatches AS d JOIN audit_log AS a USING (revision)
            LEFT JOIN posted_events AS e USING (event_id) LEFT JOIN sums AS s USING (revision)
            LEFT JOIN dispatch_obligations AS o ON o.dispatch_revision = d.revision
            WHERE ({source}) OR e.prefix IS NOT ?1
                OR (SELECT json_extract(master_record, '$.archived') FROM audit_log
                    WHERE master_id = d.customer_id AND revision < d.revision
                    ORDER BY revision DESC LIMIT 1) IS NOT 0
                OR (d.branch_id IS NOT NULL AND (
                    SELECT json_extract(master_record, '$.archived') FROM audit_log
                    WHERE master_id = d.branch_id AND revision < d.revision
                    ORDER BY revision DESC LIMIT 1) IS NOT 0)
                {legacy_guard}
                OR d.line_count IS NOT s.lines OR d.line_count IS NOT s.last_position
                OR d.total_pairs IS NOT s.pairs OR d.revenue_paisa IS NOT s.revenue
                OR d.estimated_cost_paisa IS NOT s.cost OR d.archived_stock_confirmed IS NOT s.archived
                OR o.face_paisa IS NOT nullif(d.revenue_paisa, 0)
                OR EXISTS (
                    SELECT 1 FROM dispatch_lines AS l WHERE l.revision = d.revision
                        AND NOT EXISTS (SELECT 1 FROM dispatch_stock_movements AS m
                            WHERE m.revision = l.revision AND m.colour_id = l.colour_id)
                )
                OR EXISTS (
                    SELECT 1 FROM dispatch_stock_movements AS m WHERE m.revision = d.revision
                        AND NOT EXISTS (SELECT 1 FROM dispatch_lines AS l
                            WHERE l.revision = m.revision AND l.colour_id = m.colour_id)
                )
        )"),
        [PREFIX],
        |row| row.get(0),
    ).map_err(|_| Error::InvalidSnapshot)?;
    if inconsistent {
        return Err(Error::InvalidSnapshot);
    }
    verify_line_snapshots(db).map_err(|_| Error::InvalidSnapshot)?;
    if crate::db::migration::version(db)? == 6 {
        let mut customers = db.prepare("SELECT DISTINCT customer_id FROM dispatch_obligations")?;
        for id in customers.query_map([], |row| uuid_column(row, 0))? {
            super::legacy_account(db, id?).map_err(|_| Error::InvalidSnapshot)?;
        }
    }
    Ok(())
}

fn verify_line_snapshots(db: &Connection) -> Result<()> {
    let mut query = db.prepare(
        "SELECT l.price_source, l.cost_source, l.selling_price_paisa, l.estimated_cost_paisa,
            l.archived_variant, article.master_record, colour.master_record, negotiated.master_record, posting.action
         FROM dispatch_lines AS l JOIN dispatches AS d USING (revision)
         JOIN audit_log AS posting USING (revision)
         LEFT JOIN audit_log AS article ON article.revision = (
            SELECT max(revision) FROM audit_log WHERE master_id = l.article_id AND revision < l.revision
         )
         LEFT JOIN audit_log AS colour ON colour.revision = (
            SELECT max(revision) FROM audit_log WHERE master_id = l.colour_id AND revision < l.revision
         )
         LEFT JOIN audit_log AS negotiated ON negotiated.revision = (
            SELECT a.revision FROM customer_article_prices AS p
            JOIN audit_log AS a ON a.revision = (
                SELECT max(revision) FROM audit_log WHERE master_id = p.id AND revision < l.revision
            )
            WHERE p.customer_id = d.customer_id AND p.article_id = l.article_id
              AND a.action <> 'master_archive'
            ORDER BY a.revision DESC LIMIT 1
         )",
    )?;
    let mut rows = query.query([])?;
    while let Some(row) = rows.next()? {
        let article = audited_master(row, 5)?.ok_or(Error::InvalidSnapshot)?;
        let colour = audited_master(row, 6)?.ok_or(Error::InvalidSnapshot)?;
        let MasterData::Article {
            selling_price,
            production_cost,
            ..
        } = article.data
        else {
            return Err(Error::InvalidSnapshot);
        };
        let MasterData::Colour {
            production_cost: colour_cost,
            ..
        } = colour.data
        else {
            return Err(Error::InvalidSnapshot);
        };
        let negotiated = match audited_master(row, 7)? {
            Some(MasterRecord {
                data: MasterData::CustomerPrice { selling_price, .. },
                ..
            }) => Some(selling_price),
            None => None,
            _ => return Err(Error::InvalidSnapshot),
        };
        if row.get::<_, bool>(4)? != (article.archived || colour.archived)
            || (row.get::<_, String>(8)? == "post"
                && (!matches_unit_amount(row, 0, 2, negotiated, selling_price, "customer")?
                    || !matches_unit_amount(row, 1, 3, colour_cost, production_cost, "colour")?))
        {
            return Err(Error::InvalidSnapshot);
        }
    }
    Ok(())
}

fn audited_master(row: &Row<'_>, column: usize) -> Result<Option<MasterRecord>> {
    row.get::<_, Option<String>>(column)?
        .as_deref()
        .map(serde_json::from_str)
        .transpose()
        .map_err(Into::into)
}

fn matches_unit_amount(
    row: &Row<'_>,
    source_column: usize,
    amount_column: usize,
    preferred: Option<Money>,
    catalogue: Money,
    preferred_source: &str,
) -> Result<bool> {
    let source: String = row.get(source_column)?;
    let amount = Money::from_paisa(row.get(amount_column)?);
    let expected = super::unit_amount(
        (source == "override").then_some(amount),
        preferred.map(Money::paisa),
        catalogue.paisa(),
        preferred_source,
    )?;
    Ok((amount, source) == expected)
}

pub(in crate::db) fn carry_line_position(
    db: &Connection,
    mut version: i64,
    current: i64,
    mut position: i64,
) -> Result<i64> {
    while version < current {
        let next = db
            .query_row(
                "SELECT edit.revision, CAST(line.key AS INTEGER) + 1 FROM dispatch_edits AS edit,
                json_each(edit.request, '$.draft.lines') AS line
             WHERE edit.superseded_revision = ?1 AND edit.revision <= ?2
                AND json_extract(line.value, '$.priorPosition') = ?3",
                params![version, current, position],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?
            .ok_or(Error::InvalidInput(
                "A linked physical return needs its original dispatch line.",
            ))?;
        (version, position) = next;
    }
    if version != current {
        return Err(Error::InvalidSnapshot);
    }
    Ok(position)
}

pub(in crate::db) fn previously_returned(
    db: &Connection,
    dispatch_revision: i64,
    before: i64,
) -> Result<std::collections::BTreeMap<i64, Pairs>> {
    let linked_version = if crate::db::migration::version(db)? >= 15 {
        "source.event_id = (SELECT event_id FROM audit_log WHERE revision = ?1)"
    } else {
        "r.dispatch_revision = ?1"
    };
    let mut statement = db.prepare(&format!(
        "SELECT r.dispatch_revision, l.dispatch_position, l.packed_pairs + l.unpacked_pairs + l.damaged_pairs
         FROM customer_returns AS r JOIN customer_return_lines AS l USING (revision)
         JOIN audit_log AS source ON source.revision = r.dispatch_revision
         WHERE {linked_version} AND r.dispatch_revision <= ?1 AND r.revision < ?2
           AND NOT EXISTS (SELECT 1 FROM customer_return_voids AS v WHERE v.return_revision = r.revision AND v.revision < ?2)",
    ))?;
    let mut quantities = std::collections::BTreeMap::new();
    for row in statement.query_map(params![dispatch_revision, before], |row| {
        Ok((
            row.get::<_, i64>(0)?,
            row.get::<_, i64>(1)?,
            Pairs::from_pairs(row.get(2)?),
        ))
    })? {
        let (source, position, pairs) = row?;
        let mapped = carry_line_position(db, source, dispatch_revision, position)?;
        let total = quantities.entry(mapped).or_insert(Pairs::from_pairs(0));
        *total = total.checked_add(pairs)?;
    }
    Ok(quantities)
}
