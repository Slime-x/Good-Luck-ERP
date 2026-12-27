use std::collections::HashMap;

use rusqlite::{OptionalExtension, Row, params};

use super::*;
use crate::db::{
    opening_inventory::{Source, optional_uuid_column, source, uuid_column},
    write::fingerprint,
};

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MaterialLine {
    pub material_id: Uuid,
    pub unit_id: Uuid,
    pub quantity: MaterialQuantity,
    pub unit_price: Option<Money>,
    pub line_amount: Option<Money>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Allocation {
    pub payment_id: Uuid,
    #[serde(serialize_with = "string_revision")]
    pub payment_revision: i64,
    pub obligation_id: Uuid,
    #[serde(serialize_with = "string_revision")]
    pub obligation_revision: i64,
    pub opening: bool,
    pub amount: Money,
}

fn string_revision<S: serde::Serializer>(
    revision: &i64,
    serializer: S,
) -> std::result::Result<S::Ok, S::Error> {
    serializer.collect_str(revision)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SupplierMaterialRecord {
    pub source: Source,
    pub dates: CalendarDates,
    pub kind: Kind,
    pub action: String,
    pub effective: bool,
    pub supplier_id: Option<Uuid>,
    pub amount: Option<Money>,
    pub pricing: Option<String>,
    pub method: Option<String>,
    pub notes: Option<String>,
    pub allocation_mode: Option<String>,
    pub shortage_confirmed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub historical_evidence: Option<String>,
    pub lines: Vec<MaterialLine>,
    pub allocations: Vec<Allocation>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TransactionQuery {
    pub event_id: Option<Uuid>,
    pub supplier_id: Option<Uuid>,
    pub kind: Option<Kind>,
    pub from_date: Option<BusinessDate>,
    pub through_date: Option<BusinessDate>,
    #[serde(default)]
    pub include_history: bool,
}

impl Database {
    pub fn supplier_material_history(
        &self,
        query: TransactionQuery,
    ) -> Result<Vec<SupplierMaterialRecord>> {
        let db = self.connection()?;
        transaction_history(&db, query)
    }
}

pub(super) fn supplier_exists(db: &Connection, id: Uuid, before: i64, active: bool) -> Result<()> {
    let archived = db
        .query_row(
            "SELECT json_extract(a.master_record, '$.archived')
         FROM suppliers AS s JOIN audit_log AS a ON a.master_id = s.id
         WHERE s.id = ?1 AND a.revision < ?2 ORDER BY a.revision DESC LIMIT 1",
            params![id.to_string(), before],
            |row| row.get::<_, bool>(0),
        )
        .optional()?;
    if !archived.is_some_and(|archived| !active || !archived) {
        return Err(Error::MasterUnavailable);
    }
    Ok(())
}

pub(super) fn check_material(db: &Connection, id: Uuid, unit: Uuid, before: i64) -> Result<()> {
    let valid = db
        .query_row(
            "SELECT json_extract(master_record, '$.archived') = 0
            AND json_extract(master_record, '$.unitId') = ?2
         FROM audit_log WHERE master_id = ?1 AND revision < ?3
         ORDER BY revision DESC LIMIT 1",
            params![id.to_string(), unit.to_string(), before],
            |row| row.get::<_, Option<bool>>(0),
        )
        .optional()?
        .flatten();
    // Built-in cartons are seeded in schema 3 before any master-data revision.
    let seeded = valid.is_none() && db.query_row(
        "SELECT EXISTS (SELECT 1 FROM materials WHERE id = ?1 AND unit_id = ?2 AND carton_mode IS NOT NULL)",
        params![id.to_string(), unit.to_string()], |row| row.get::<_, bool>(0),
    )?;
    if valid != Some(true) && !seeded {
        return Err(Error::InvalidInput(
            "Select an active material and its catalogue unit.",
        ));
    }
    Ok(())
}

pub(super) fn current(db: &Connection, id: Uuid, at: i64) -> Result<SupplierMaterialRecord> {
    let revision = db.query_row(
        "SELECT max(a.revision) FROM audit_log AS a JOIN supplier_material_writes USING (revision)
         WHERE a.event_id = ?1 AND a.revision <= ?2",
        params![id.to_string(), at], |row| row.get::<_, Option<i64>>(0),
    )?.ok_or(Error::EventUnavailable)?;
    at_revision(db, revision)
}

const RECORD_COLUMNS: &str = "e.event_id, e.reference, a.revision,
     (SELECT max(revision) FROM audit_log WHERE event_id = e.event_id),
     a.business_date, r.posted_at_utc, a.reason, w.kind, a.action, w.supplier_id,
     w.amount_paisa, w.pricing, w.method, w.notes,
     json_extract(w.request, '$.draft.change.transaction.allocation.mode'),
     json_type(w.request, '$.confirmShortage') IS 'true'";

const RECORD_SOURCE: &str = "supplier_material_writes AS w JOIN audit_log AS a USING (revision)
     JOIN posted_events AS e USING (event_id) JOIN write_requests AS r USING (revision)";

const LINE_COLUMNS: &str =
    "l.material_id, l.unit_id, l.quantity_millionths, l.unit_price_paisa, l.line_amount_paisa";

const ALLOCATION_COLUMNS: &str = "payment.event_id, x.payment_revision, target.event_id,
     target.revision, x.opening_revision IS NOT NULL, x.amount_paisa";

const ALLOCATION_JOINS: &str =
    "JOIN audit_log AS payment ON payment.revision = x.payment_revision
     JOIN audit_log AS target ON target.revision = coalesce(x.opening_revision, x.purchase_revision)";

pub(super) fn effective_allocation_relation(
    db: &Connection,
    cutoff: &str,
) -> Result<(&'static str, String)> {
    Ok(if crate::db::migration::version(db)? >= 18 {
        ("supplier_allocation_history", format!(
            "AND x.correction_revision = coalesce((SELECT max(v.revision) FROM supplier_allocation_versions AS v
                  WHERE v.event_revision = x.revision AND v.revision <= {cutoff}), 0)"
        ))
    } else {
        ("supplier_allocations", String::new())
    })
}

pub(super) fn effective_allocations(
    db: &Connection,
    revision: i64,
    at: i64,
) -> Result<Vec<Allocation>> {
    let (relation, effective) = effective_allocation_relation(db, "?2")?;
    let mut query = db.prepare_cached(&format!(
        "SELECT {ALLOCATION_COLUMNS} FROM {relation} AS x {ALLOCATION_JOINS}
         WHERE x.revision = ?1 AND ?2 >= x.revision {effective} ORDER BY x.position"
    ))?;
    Ok(query
        .query_map(params![revision, at], |row| allocation(row, 0))?
        .collect::<rusqlite::Result<_>>()?)
}

fn record(row: &Row<'_>) -> Result<SupplierMaterialRecord> {
    let source = source(row, 0)?;
    let action: String = row.get(8)?;
    Ok(SupplierMaterialRecord {
        dates: source.business_date.parse::<BusinessDate>()?.calendars(),
        effective: action != "void" && source.event_revision == source.posting.revision,
        source,
        kind: Kind::from_name(&row.get::<_, String>(7)?)?,
        action,
        supplier_id: optional_uuid_column(row, 9)?,
        amount: row.get::<_, Option<i64>>(10)?.map(Money::from_paisa),
        pricing: row.get(11)?,
        method: row.get(12)?,
        notes: row.get(13)?,
        allocation_mode: row.get(14)?,
        shortage_confirmed: row.get(15)?,
        historical_evidence: None,
        lines: Vec::new(),
        allocations: Vec::new(),
    })
}

fn line(row: &Row<'_>, offset: usize) -> rusqlite::Result<MaterialLine> {
    Ok(MaterialLine {
        material_id: uuid_column(row, offset)?,
        unit_id: uuid_column(row, offset + 1)?,
        quantity: MaterialQuantity::from_millionths(row.get(offset + 2)?),
        unit_price: row
            .get::<_, Option<i64>>(offset + 3)?
            .map(Money::from_paisa),
        line_amount: row
            .get::<_, Option<i64>>(offset + 4)?
            .map(Money::from_paisa),
    })
}

fn allocation(row: &Row<'_>, offset: usize) -> rusqlite::Result<Allocation> {
    Ok(Allocation {
        payment_id: uuid_column(row, offset)?,
        payment_revision: row.get(offset + 1)?,
        obligation_id: uuid_column(row, offset + 2)?,
        obligation_revision: row.get(offset + 3)?,
        opening: row.get(offset + 4)?,
        amount: Money::from_paisa(row.get(offset + 5)?),
    })
}

pub(super) fn at_revision(db: &Connection, revision: i64) -> Result<SupplierMaterialRecord> {
    let mut query = db.prepare_cached(&format!(
        "SELECT {RECORD_COLUMNS} FROM {RECORD_SOURCE} WHERE w.revision = ?1"
    ))?;
    let mut rows = query.query([revision])?;
    let mut record = record(rows.next()?.ok_or(Error::EventUnavailable)?)?;
    let mut lines = db.prepare_cached(&format!(
        "SELECT {LINE_COLUMNS} FROM material_transaction_lines AS l WHERE l.revision = ?1 ORDER BY l.position"
    ))?;
    record.lines = lines
        .query_map([revision], |row| line(row, 0))?
        .collect::<rusqlite::Result<_>>()?;
    let mut allocations = db.prepare_cached(&format!(
        "SELECT {ALLOCATION_COLUMNS} FROM supplier_allocations AS x {ALLOCATION_JOINS}
         WHERE x.revision = ?1 ORDER BY x.position"
    ))?;
    record.allocations = allocations
        .query_map([revision], |row| allocation(row, 0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(record)
}

pub(super) fn save(db: &Connection, revision: i64, effect: &Effect, request: &str) -> Result<()> {
    let supplier = effect.supplier.map(|id| id.to_string());
    db.execute(
        "INSERT INTO supplier_material_writes (revision, kind, supplier_id, amount_paisa, pricing, method, notes, request)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![revision, effect.kind.name(), supplier, effect.amount.map(Money::paisa),
            effect.pricing, effect.method, effect.notes, request],
    )?;
    let mut insert_line = db.prepare(
        "INSERT INTO material_transaction_lines
           (revision, position, material_id, unit_id, quantity_millionths, unit_price_paisa, line_amount_paisa)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
    )?;
    for (position, line) in effect.lines.iter().enumerate() {
        insert_line.execute(params![
            revision,
            position as i64,
            line.material_id.to_string(),
            line.unit_id.to_string(),
            line.quantity.millionths(),
            line.unit_price.map(Money::paisa),
            line.line_amount.map(Money::paisa),
        ])?;
    }
    let mut insert_allocation = db.prepare(
        "INSERT INTO supplier_allocations
           (revision, position, supplier_id, payment_revision, opening_revision, purchase_revision, amount_paisa)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
    )?;
    for (position, allocation) in effect.allocations.iter().enumerate() {
        insert_allocation.execute(params![
            revision,
            position as i64,
            supplier,
            allocation.payment_revision,
            allocation.opening.then_some(allocation.obligation_revision),
            (!allocation.opening).then_some(allocation.obligation_revision),
            allocation.amount.paisa(),
        ])?;
    }
    Ok(())
}

pub(in crate::db) fn verify_state(db: &Connection) -> Result<()> {
    verify(db).map_err(|_| Error::InvalidSnapshot)
}

fn verify(db: &Connection) -> Result<()> {
    let version = crate::db::migration::version(db)?;
    let mut query = db.prepare(
        "SELECT a.revision, e.event_id, e.prefix, e.sequence, a.business_date, a.action, a.reason,
                r.request_id, r.fingerprint, r.posted_at_utc, w.request
         FROM audit_log AS a LEFT JOIN posted_events AS e USING (event_id)
         JOIN write_requests AS r USING (revision) LEFT JOIN supplier_material_writes AS w USING (revision)
         WHERE e.prefix IN ('MPUR', 'SPAY', 'SADV', 'MUSE') OR w.revision IS NOT NULL
         ORDER BY a.revision",
    )?;
    let mut rows = query.query([])?;
    while let Some(row) = rows.next()? {
        let revision: i64 = row.get(0)?;
        let event_id = uuid_column(row, 1)?;
        if version >= 22
            && let Some((prior, request)) = db.query_row(
                "SELECT prior_revision,request FROM historical_supplier_writes WHERE revision=?1",
                [revision],
                |row| Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?)),
            ).optional()?
        {
            super::historical::verify(db, revision, prior, event_id, serde_json::from_str(&request)?)?;
            continue;
        }
        let prefix: String = row.get(2)?;
        let sequence = row.get(3)?;
        let date: String = row.get(4)?;
        let action: String = row.get(5)?;
        let reason: Option<String> = row.get(6)?;
        let request_id = uuid_column(row, 7)?;
        let digest: Vec<u8> = row.get(8)?;
        let now = crate::db::timestamps::parse_posted_at(&row.get::<_, String>(9)?)
            .map_err(|_| Error::InvalidSnapshot)?;
        let request: SupplierMaterialWrite = serde_json::from_str(&row.get::<_, String>(10)?)?;
        if request.request_id != request_id
            || request_id.is_nil()
            || request.expected_data_revision != (revision - 1).to_string()
            || request.draft.business_date.to_string() != date
            || fingerprint(&(REQUEST_KIND, &request))?[..] != digest
        {
            return Err(Error::InvalidSnapshot);
        }
        request
            .draft
            .business_date
            .validate_posting(now, request.allow_backdate)?;
        let valid_action = match request.draft.change.action()? {
            EventAction::Post { .. } => action == "post" && reason.is_none(),
            EventAction::Edit {
                event_id: id,
                reason: expected,
                ..
            } => action == "edit" && id == event_id && reason == Some(expected),
            EventAction::Void {
                event_id: id,
                reason: expected,
                ..
            } => action == "void" && id == event_id && reason == Some(expected),
            EventAction::Reverse { .. } => false,
        };
        let expected = prepare(db, &request.draft, revision, event_id, sequence)?;
        let actual = at_revision(db, revision)?;
        let positions_match: bool = db.query_row(
            "SELECT (SELECT coalesce(max(position) + 1, 0) = count(*) FROM material_transaction_lines WHERE revision = ?1)
                AND (SELECT coalesce(max(position) + 1, 0) = count(*) FROM supplier_allocations WHERE revision = ?1)",
            [revision], |row| row.get(0),
        )?;
        if !valid_action
            || !positions_match
            || prefix != expected.kind.prefix()
            || actual.kind != expected.kind
            || actual.supplier_id != expected.supplier
            || actual.amount != expected.amount
            || actual.pricing.as_deref() != expected.pricing
            || actual.method != expected.method
            || actual.notes != expected.notes
            || actual.lines != expected.lines
            || actual.allocations != expected.allocations
        {
            return Err(Error::InvalidSnapshot);
        }
    }
    let mut openings = db
        .prepare("SELECT revision, party_id FROM opening_accounts WHERE party_kind = 'supplier'")?;
    let mut rows = openings.query([])?;
    while let Some(row) = rows.next()? {
        let revision: i64 = row.get(0)?;
        if version >= 18
            && db.query_row(
                "SELECT EXISTS (SELECT 1 FROM supplier_opening_reconciliations WHERE revision=?1)",
                [revision],
                |row| row.get::<_, bool>(0),
            )?
        {
            continue;
        }
        ledger::guard_opening(db, uuid_column(row, 1)?, revision)?;
    }
    super::opening_corrections::verify(db)
}

pub(in crate::db) fn transaction_history(
    db: &Connection,
    query: TransactionQuery,
) -> Result<Vec<SupplierMaterialRecord>> {
    if matches!((query.from_date, query.through_date), (Some(from), Some(through)) if from > through)
    {
        return Err(Error::InvalidInput("Enter a valid date range."));
    }
    const SELECTED: &str =
        "WITH selected AS (
            SELECT w.revision FROM supplier_material_writes AS w JOIN audit_log AS a USING (revision)
             JOIN posted_events AS e USING (event_id)
             WHERE (?1 IS NULL OR e.event_id = ?1) AND (?2 IS NULL OR w.supplier_id = ?2)
               AND (?3 IS NULL OR w.kind = ?3) AND (?4 IS NULL OR a.business_date >= ?4)
               AND (?5 IS NULL OR a.business_date <= ?5)
               AND (?6 OR a.revision = (SELECT max(revision) FROM audit_log WHERE event_id = e.event_id))
         )";
    let event = query.event_id.map(|id| id.to_string());
    let supplier = query.supplier_id.map(|id| id.to_string());
    let from = query.from_date.map(|date| date.to_string());
    let through = query.through_date.map(|date| date.to_string());
    let kind = query.kind.map(Kind::name);
    let include = query.include_history;
    let args = params![event, supplier, kind, from, through, include];

    let mut records = Vec::new();
    let mut indexes = HashMap::new();
    let mut headers = db.prepare(&format!(
        "{SELECTED} SELECT {RECORD_COLUMNS} FROM {RECORD_SOURCE} JOIN selected ON selected.revision = w.revision
         ORDER BY a.business_date DESC, e.sequence DESC, a.revision DESC",
    ))?;
    let mut rows = headers.query(args)?;
    while let Some(row) = rows.next()? {
        indexes.insert(row.get::<_, i64>(2)?, records.len());
        records.push(record(row)?);
    }
    if crate::db::migration::version(db)? >= 22 {
        let mut reviews = db.prepare(&format!(
            "{SELECTED} SELECT h.revision,json_extract(h.request,'$.draft.evidence'),
                json_array_length(h.request,'$.manualShortages') > 0
                OR json_array_length(h.request,'$.cartonShortages') > 0
             FROM historical_supplier_writes AS h JOIN selected ON selected.revision = h.revision"
        ))?;
        let mut rows = reviews.query(args)?;
        while let Some(row) = rows.next()? {
            let index = *indexes.get(&row.get::<_, i64>(0)?).ok_or(Error::Storage)?;
            records[index].historical_evidence = row.get(1)?;
            records[index].shortage_confirmed = row.get(2)?;
        }
    }
    let mut lines = db.prepare(&format!(
        "{SELECTED} SELECT l.revision, {LINE_COLUMNS} FROM material_transaction_lines AS l
         JOIN selected ON selected.revision = l.revision ORDER BY l.revision, l.position",
    ))?;
    let mut rows = lines.query(args)?;
    while let Some(row) = rows.next()? {
        let index = *indexes.get(&row.get::<_, i64>(0)?).ok_or(Error::Storage)?;
        records[index].lines.push(line(row, 1)?);
    }
    let (relation, effective) = if include {
        ("supplier_allocations", String::new())
    } else {
        effective_allocation_relation(db, "(SELECT revision FROM data_state WHERE singleton = 1)")?
    };
    let mut allocations = db.prepare(&format!(
        "{SELECTED} SELECT x.revision, {ALLOCATION_COLUMNS} FROM {relation} AS x {ALLOCATION_JOINS}
         JOIN selected ON selected.revision = x.revision WHERE 1 {effective} ORDER BY x.revision, x.position",
    ))?;
    let mut rows = allocations.query(args)?;
    while let Some(row) = rows.next()? {
        let index = *indexes.get(&row.get::<_, i64>(0)?).ok_or(Error::Storage)?;
        records[index].allocations.push(allocation(row, 1)?);
    }
    Ok(records)
}
