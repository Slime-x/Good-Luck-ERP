use rusqlite::params;

use super::*;
use crate::db::migration;

pub(super) struct StoredMovement {
    pub(super) source: Source,
    pub(super) sequence: i64,
    pub(super) revision: i64,
    pub(super) target: Uuid,
    pub(super) delta: Quantity,
    pub(super) effective: bool,
}

pub(super) fn stored(
    db: &Connection,
    target: Option<Uuid>,
    as_of: i64,
) -> Result<Vec<StoredMovement>> {
    if migration::version(db)? < 12 {
        return Ok(Vec::new());
    }
    let mut query = db.prepare_cached(
        "SELECT e.event_id, e.reference, a.revision, latest.revision, a.business_date, w.posted_at_utc,
                a.reason, e.sequence, l.material_id, l.quantity_millionths
         FROM material_transaction_lines AS l JOIN audit_log AS a USING (revision)
         JOIN write_requests AS w USING (revision) JOIN posted_events AS e USING (event_id)
         JOIN audit_log AS latest ON latest.revision = (
             SELECT max(revision) FROM audit_log WHERE event_id = e.event_id AND revision <= ?2
         )
         WHERE (?1 IS NULL OR l.material_id = ?1) AND l.revision <= ?2",
    )?;
    Ok(query
        .query_map(params![target.map(|id| id.to_string()), as_of], |row| {
            let revision = row.get(2)?;
            Ok(StoredMovement {
                source: source(row, 0)?,
                sequence: row.get(7)?,
                revision,
                target: uuid_column(row, 8)?,
                delta: Quantity {
                    material: row.get(9)?,
                    ..Quantity::default()
                },
                effective: revision == row.get::<_, i64>(3)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MaterialStockLevel {
    pub material_id: Uuid,
    pub unit_id: Uuid,
    pub stock_revision: String,
    pub quantity: MaterialQuantity,
    pub minimum_stock: MaterialQuantity,
    pub below_minimum: bool,
    pub negative: bool,
}

pub(in crate::db) fn levels(db: &Connection) -> Result<Vec<MaterialStockLevel>> {
    let mut query = db.prepare(
        "SELECT m.id, m.unit_id, m.minimum_stock_millionths FROM materials AS m
         JOIN master_entities AS e USING (id) WHERE e.archived = 0 ORDER BY m.name, m.id",
    )?;
    let mut rows = query.query([])?;
    let mut levels = Vec::new();
    while let Some(row) = rows.next()? {
        let material_id = uuid_column(row, 0)?;
        let minimum_stock = MaterialQuantity::from_millionths(row.get(2)?);
        let quantity = MaterialQuantity::from_millionths(
            balance_at(db, material_id, i64::MAX, "9999-12-31")?.material,
        );
        levels.push(MaterialStockLevel {
            material_id,
            unit_id: uuid_column(row, 1)?,
            stock_revision: stock_revision(db, material_id)?.to_string(),
            quantity,
            minimum_stock,
            below_minimum: quantity < minimum_stock,
            negative: quantity.millionths() < 0,
        });
    }
    Ok(levels)
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MaterialImpact {
    pub balances: Vec<MaterialBalanceChange>,
    pub shortages: Vec<MaterialShortage>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MaterialBalanceChange {
    pub(super) item: StockItem,
    pub(super) before: MaterialQuantity,
    pub(super) after: MaterialQuantity,
    pub(super) below_minimum: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MaterialShortage {
    pub(super) material_id: Uuid,
    pub(super) required: MaterialQuantity,
    pub(super) before: MaterialQuantity,
    pub(super) after: MaterialQuantity,
}
