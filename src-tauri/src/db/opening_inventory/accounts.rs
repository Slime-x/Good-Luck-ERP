use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use uuid::Uuid;

use super::{Source, opening_revision, optional_uuid_column, read_original, source};
use crate::{Error, Result, values::Money};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpeningAccount {
    pub party_id: Uuid,
    pub party_kind: String,
    pub balance_kind: String,
    pub amount: Money,
    pub historical_cost: Option<Money>,
    pub collection_location_id: Option<Uuid>,
    pub effective: bool,
    pub source: Source,
}

pub(super) fn save(
    db: &Connection,
    revision: i64,
    correction: Option<Uuid>,
    party: Uuid,
    party_kind: &str,
    amount: Money,
    cost: Option<Money>,
) -> Result<()> {
    let schema = crate::db::migration::version(db)?;
    if party_kind == "customer" && schema >= 7 {
        crate::db::accounting::guard_opening(db, party)?;
    }
    if party_kind == "supplier" && schema >= 12 {
        crate::db::suppliers::guard_opening(db, party, revision)?;
    }
    let original = opening_revision(read_original(db,
        "SELECT o.revision, a.event_id FROM opening_accounts AS o JOIN audit_log AS a USING (revision)
         WHERE o.party_id = ?1 AND o.original_revision IS NULL", party)?, correction)?;
    let collection_location: Option<Uuid> = db
        .query_row(
            "SELECT e.archived, c.collection_location_id FROM master_entities AS e
         LEFT JOIN customers AS c ON c.id = e.id WHERE e.id = ?1 AND e.kind = ?2",
            params![party.to_string(), party_kind],
            |row| Ok((row.get::<_, bool>(0)?, optional_uuid_column(row, 1)?)),
        )
        .optional()?
        .filter(|(archived, _)| !archived || original.is_some())
        .ok_or(Error::MasterUnavailable)?
        .1;
    let location = match original {
        Some(original) => db.query_row(
            "SELECT collection_location_id FROM opening_accounts WHERE revision = ?1 AND party_id = ?2",
            params![original, party.to_string()], |row| optional_uuid_column(row, 0),
        )?,
        None => collection_location,
    };
    db.execute(
        "INSERT INTO opening_accounts
          (revision, party_id, party_kind, original_revision, balance_kind,
           amount_paisa, historical_cost_paisa, collection_location_id)
         VALUES (?1, ?2, ?3, ?4, 'due', ?5, ?6, ?7)",
        params![
            revision,
            party.to_string(),
            party_kind,
            original,
            amount.nonnegative()?.paisa(),
            cost.map(Money::nonnegative).transpose()?.map(Money::paisa),
            location.map(|id| id.to_string()),
        ],
    )?;
    if party_kind == "customer" {
        if schema >= 7 {
            crate::db::accounting::dispatch_account(db, party, None)?;
        } else if schema == 6 {
            crate::db::dispatch::legacy_account(db, party)?;
        }
    }
    Ok(())
}

pub(in crate::db) fn history(db: &Connection, party_id: Uuid) -> Result<Vec<OpeningAccount>> {
    let mut query = db.prepare(
        "SELECT o.party_kind, o.balance_kind, o.amount_paisa, o.historical_cost_paisa,
            o.collection_location_id, o.revision = max(o.revision) OVER (),
            e.event_id, e.reference, o.revision,
            (SELECT max(revision) FROM audit_log WHERE event_id = e.event_id),
            a.business_date, w.posted_at_utc, a.reason
         FROM opening_accounts AS o JOIN audit_log AS a USING (revision)
         JOIN write_requests AS w USING (revision) JOIN posted_events AS e USING (event_id)
         WHERE o.party_id = ?1 ORDER BY o.revision DESC",
    )?;
    Ok(query
        .query_map([party_id.to_string()], |row| {
            Ok(OpeningAccount {
                party_id,
                party_kind: row.get(0)?,
                balance_kind: row.get(1)?,
                amount: Money::from_paisa(row.get(2)?),
                historical_cost: row.get::<_, Option<i64>>(3)?.map(Money::from_paisa),
                collection_location_id: optional_uuid_column(row, 4)?,
                effective: row.get(5)?,
                source: source(row, 6)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?)
}

pub(super) fn verify_history(db: &Connection) -> Result<()> {
    let inconsistent: bool = db.query_row(
        "SELECT EXISTS (
            SELECT 1 FROM opening_accounts AS o JOIN audit_log AS a USING (revision)
            JOIN posted_events AS e USING (event_id)
            WHERE e.prefix <> 'OPEN' OR o.balance_kind <> 'due'
                OR NOT (
                    (a.action = 'post' AND o.original_revision IS NULL
                      AND (o.party_kind <> 'customer' OR o.collection_location_id IS (
                        SELECT json_extract(m.master_record, '$.collectionLocationId')
                        FROM audit_log AS m WHERE m.master_id = o.party_id AND m.revision < o.revision
                        ORDER BY m.revision DESC LIMIT 1
                      )))
                    OR (a.action = 'edit' AND EXISTS (
                        SELECT 1 FROM opening_accounts AS original JOIN audit_log AS source USING (revision)
                        WHERE original.revision = o.original_revision AND original.party_id = o.party_id
                            AND original.original_revision IS NULL AND source.event_id = a.event_id
                            AND original.collection_location_id IS o.collection_location_id
                    ))
                )
        )",
        [],
        |row| row.get(0),
    )?;
    if inconsistent {
        return Err(Error::InvalidSnapshot);
    }
    Ok(())
}
