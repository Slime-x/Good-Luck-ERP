use std::collections::BTreeMap;

use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{Source, opening_revision, read_original, source, uuid_column};
use crate::{
    Error, Result,
    calendar::BusinessDate,
    db::master::Packing,
    values::{MaterialQuantity, Money, Pairs},
};

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum InventoryTarget {
    Finished { colour_id: Uuid },
    Material { material_id: Uuid },
}

#[derive(Deserialize, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum StockCount {
    Finished {
        article_id: Uuid,
        colour_id: Uuid,
        packed_cartons: Pairs,
        unpacked_pairs: Pairs,
        damaged_pairs: Pairs,
    },
    Material {
        material_id: Uuid,
        unit_id: Uuid,
        quantity: MaterialQuantity,
    },
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StockQuery {
    pub target: InventoryTarget,
    pub through_date: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum StockItem {
    Finished {
        article_id: Uuid,
        colour_id: Uuid,
        packing: Packing,
    },
    Material {
        material_id: Uuid,
        unit_id: Uuid,
        minimum_stock: MaterialQuantity,
    },
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum StockQuantity {
    Finished {
        packed_pairs: Pairs,
        unpacked_pairs: Pairs,
        damaged_pairs: Pairs,
    },
    Material {
        quantity: MaterialQuantity,
    },
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InventoryState {
    pub item: StockItem,
    pub stock_revision: String,
    pub quantity: StockQuantity,
    pub sellable_pairs: Option<Pairs>,
    pub packed_cartons: Option<Pairs>,
    pub history: Vec<InventoryMovement>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InventoryMovement {
    pub kind: MovementKind,
    pub counted: StockQuantity,
    pub posted_delta: StockQuantity,
    pub effective_delta: Option<StockQuantity>,
    pub historical_cost_per_pair: Option<Money>,
    pub source: Source,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum MovementKind {
    Opening,
    OpeningCorrection,
    Count,
}

impl MovementKind {
    fn sql(self) -> &'static str {
        match self {
            Self::Opening => "opening",
            Self::OpeningCorrection => "openingCorrection",
            Self::Count => "count",
        }
    }
}

#[derive(Default, PartialEq, Eq, Clone, Copy)]
struct Quantity {
    packed: i64,
    unpacked: i64,
    damaged: i64,
    material: i64,
}

impl Quantity {
    fn subtract(self, prior: Self) -> Result<Self> {
        Ok(Self {
            packed: self
                .packed
                .checked_sub(prior.packed)
                .ok_or(Error::Overflow)?,
            unpacked: self
                .unpacked
                .checked_sub(prior.unpacked)
                .ok_or(Error::Overflow)?,
            damaged: self
                .damaged
                .checked_sub(prior.damaged)
                .ok_or(Error::Overflow)?,
            material: self
                .material
                .checked_sub(prior.material)
                .ok_or(Error::Overflow)?,
        })
    }

    fn sellable(self) -> Result<Pairs> {
        Pairs::from_pairs(self.packed).checked_add(Pairs::from_pairs(self.unpacked))
    }

    fn for_item(self, item: &StockItem) -> StockQuantity {
        match item {
            StockItem::Finished { .. } => StockQuantity::Finished {
                packed_pairs: Pairs::from_pairs(self.packed),
                unpacked_pairs: Pairs::from_pairs(self.unpacked),
                damaged_pairs: Pairs::from_pairs(self.damaged),
            },
            StockItem::Material { .. } => StockQuantity::Material {
                quantity: MaterialQuantity::from_millionths(self.material),
            },
        }
    }
}

impl InventoryTarget {
    fn id(self) -> Uuid {
        match self {
            Self::Finished { colour_id } => colour_id,
            Self::Material { material_id } => material_id,
        }
    }

    fn resolve(self, db: &Connection) -> Result<(StockItem, bool)> {
        let item = match self {
            Self::Finished { colour_id } => db.query_row(
                "SELECT a.id, a.pairs_per_carton, a.carton_material_id, colour.archived OR article.archived
                 FROM article_colours AS c JOIN articles AS a ON a.id = c.article_id
                 JOIN master_entities AS colour ON colour.id = c.id
                 JOIN master_entities AS article ON article.id = a.id
                 WHERE c.id = ?1",
                [colour_id.to_string()],
                |row| Ok((
                    StockItem::Finished {
                        article_id: uuid_column(row, 0)?,
                        colour_id,
                        packing: Packing { pairs_per_carton: row.get(1)?, carton_material_id: uuid_column(row, 2)? },
                    },
                    row.get(3)?,
                )),
            ).optional()?,
            Self::Material { material_id } => db.query_row(
                "SELECT m.unit_id, m.minimum_stock_millionths, e.archived
                 FROM materials AS m JOIN master_entities AS e USING (id) WHERE m.id = ?1",
                [material_id.to_string()],
                |row| Ok((
                    StockItem::Material {
                        material_id,
                        unit_id: uuid_column(row, 0)?,
                        minimum_stock: MaterialQuantity::from_millionths(row.get(1)?),
                    },
                    row.get(2)?,
                )),
            ).optional()?,
        };
        item.ok_or(Error::MasterUnavailable)
    }
}

impl StockCount {
    fn target(&self) -> InventoryTarget {
        match *self {
            Self::Finished { colour_id, .. } => InventoryTarget::Finished { colour_id },
            Self::Material { material_id, .. } => InventoryTarget::Material { material_id },
        }
    }

    fn validate(&self, item: &StockItem) -> Result<Quantity> {
        match (self, item) {
            (
                Self::Finished {
                    article_id,
                    packed_cartons,
                    unpacked_pairs,
                    damaged_pairs,
                    ..
                },
                StockItem::Finished {
                    article_id: actual,
                    packing,
                    ..
                },
            ) if article_id == actual => {
                let packed = packed_cartons
                    .nonnegative()?
                    .pairs()
                    .checked_mul(i64::from(packing.pairs_per_carton))
                    .ok_or(Error::Overflow)?;
                let count = Quantity {
                    packed,
                    unpacked: unpacked_pairs.nonnegative()?.pairs(),
                    damaged: damaged_pairs.nonnegative()?.pairs(),
                    ..Quantity::default()
                };
                count.sellable()?.checked_add(*damaged_pairs)?;
                Ok(count)
            }
            (
                Self::Material {
                    unit_id, quantity, ..
                },
                StockItem::Material {
                    unit_id: actual, ..
                },
            ) if unit_id == actual => Ok(Quantity {
                material: quantity.nonnegative()?.millionths(),
                ..Quantity::default()
            }),
            _ => Err(Error::InvalidInput(
                "Check the selected article and colour or the material unit.",
            )),
        }
    }
}

struct StoredMovement {
    kind: MovementKind,
    effective: bool,
    counted: Quantity,
    previous: Quantity,
    cost: Option<Money>,
    source: Source,
}

struct MovementInput {
    revision: i64,
    kind: MovementKind,
    original: Option<i64>,
    counted: Quantity,
    previous: Quantity,
    cost: Option<Money>,
    reason: Option<String>,
}

impl MovementInput {
    fn insert(self, db: &Connection, target: InventoryTarget, item: &StockItem) -> Result<()> {
        let (article, capacity, carton, unit) = match item {
            StockItem::Finished {
                article_id,
                packing,
                ..
            } => (
                Some(article_id.to_string()),
                Some(packing.pairs_per_carton),
                Some(packing.carton_material_id.to_string()),
                None,
            ),
            StockItem::Material { unit_id, .. } => (None, None, None, Some(unit_id.to_string())),
        };
        db.execute(
            "INSERT INTO inventory_movements
                (revision, target_id, kind, original_revision, article_id, pairs_per_carton,
                 carton_material_id, unit_id, packed_pairs, unpacked_pairs, damaged_pairs,
                 material_millionths, previous_packed_pairs, previous_unpacked_pairs, previous_damaged_pairs,
                 previous_material_millionths, historical_cost_per_pair_paisa, reason)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)",
            params![
                self.revision, target.id().to_string(), self.kind.sql(), self.original,
                article, capacity, carton, unit, self.counted.packed, self.counted.unpacked,
                self.counted.damaged, self.counted.material, self.previous.packed, self.previous.unpacked,
                self.previous.damaged, self.previous.material, self.cost.map(Money::paisa), self.reason,
            ],
        )?;
        verify_target_order(db, target.id())
    }
}

pub(super) fn save_opening(
    db: &Connection,
    revision: i64,
    correction: Option<Uuid>,
    count: &StockCount,
    cost: Option<Money>,
) -> Result<()> {
    let target = count.target();
    let original = opening_revision(read_original(db,
        "SELECT m.revision, a.event_id FROM inventory_movements AS m JOIN audit_log AS a USING (revision)
         WHERE m.target_id = ?1 AND m.kind = 'opening'", target.id())?, correction)?;
    let (item, archived) = target.resolve(db)?;
    if archived && original.is_none() {
        return Err(Error::MasterUnavailable);
    }
    if cost.is_some() && matches!(item, StockItem::Material { .. }) {
        return Err(Error::InvalidInput(
            "Enter material opening quantities without a purchase price.",
        ));
    }
    let movement = MovementInput {
        revision,
        kind: if original.is_some() {
            MovementKind::OpeningCorrection
        } else {
            MovementKind::Opening
        },
        original,
        counted: count.validate(&item)?,
        previous: Quantity::default(),
        cost: cost.map(Money::nonnegative).transpose()?,
        reason: None,
    };
    movement.insert(db, target, &item)
}

pub(super) fn save_count(
    db: &Connection,
    revision: i64,
    date: BusinessDate,
    expected: i64,
    reason: &str,
    count: &StockCount,
) -> Result<()> {
    let target = count.target();
    let (item, _) = target.resolve(db)?;
    if stock_revision(db, target.id())? != expected {
        return Err(Error::StaleRevision);
    }
    let date = date.to_string();
    let mut projection = Projection::default();
    for row in stored(db, target.id())? {
        if row.effective && row.source.business_date <= date {
            projection.apply(row.counted)?;
        }
    }
    let movement = MovementInput {
        revision,
        kind: MovementKind::Count,
        original: None,
        counted: count.validate(&item)?,
        previous: projection.quantity,
        cost: None,
        reason: Some(reason.to_owned()),
    };
    movement.insert(db, target, &item)
}

#[derive(Default)]
struct Projection {
    quantity: Quantity,
}

impl Projection {
    // A physical count anchors this point in the stock history. The effective delta is
    // recomputed if an earlier opening or count is reconciled. The posted delta is retained.
    fn apply(&mut self, counted: Quantity) -> Result<Quantity> {
        let delta = counted.subtract(self.quantity)?;
        self.quantity = counted;
        Ok(delta)
    }
}

fn stock_revision(db: &Connection, id: Uuid) -> Result<i64> {
    Ok(db.query_row(
        "SELECT coalesce(max(revision), 0) FROM inventory_movements WHERE target_id = ?1",
        [id.to_string()],
        |row| row.get(0),
    )?)
}

fn quantity(row: &Row<'_>, offset: usize) -> rusqlite::Result<Quantity> {
    Ok(Quantity {
        packed: row.get(offset)?,
        unpacked: row.get(offset + 1)?,
        damaged: row.get(offset + 2)?,
        material: row.get(offset + 3)?,
    })
}

fn stored(db: &Connection, target: Uuid) -> Result<Vec<StoredMovement>> {
    let mut query = db.prepare(
        "SELECT m.kind, m.kind = 'count' OR NOT EXISTS (
            SELECT 1 FROM inventory_movements AS newer
            WHERE newer.target_id = m.target_id AND newer.kind = 'openingCorrection'
                AND newer.revision > m.revision
         ),
         m.packed_pairs, m.unpacked_pairs, m.damaged_pairs, m.material_millionths,
         m.previous_packed_pairs, m.previous_unpacked_pairs, m.previous_damaged_pairs,
         m.previous_material_millionths, m.historical_cost_per_pair_paisa,
         e.event_id, e.reference, m.revision,
         (SELECT max(revision) FROM audit_log WHERE event_id = e.event_id),
         a.business_date, w.posted_at_utc, coalesce(a.reason, m.reason)
         FROM inventory_movements AS m JOIN audit_log AS a USING (revision)
         JOIN write_requests AS w USING (revision) JOIN posted_events AS e USING (event_id)
         WHERE m.target_id = ?1 ORDER BY a.business_date, e.sequence, m.revision",
    )?;
    Ok(query
        .query_map([target.to_string()], |row| {
            let kind = match row.get_ref(0)?.as_str()? {
                "opening" => MovementKind::Opening,
                "openingCorrection" => MovementKind::OpeningCorrection,
                "count" => MovementKind::Count,
                _ => return Err(rusqlite::Error::InvalidQuery),
            };
            Ok(StoredMovement {
                kind,
                effective: row.get(1)?,
                counted: quantity(row, 2)?,
                previous: quantity(row, 6)?,
                cost: row.get::<_, Option<i64>>(10)?.map(Money::from_paisa),
                source: source(row, 11)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?)
}

pub(super) fn read(db: &Connection, query: StockQuery) -> Result<InventoryState> {
    let target = query.target;
    let (item, _) = target.resolve(db)?;
    let through_date = query
        .through_date
        .as_deref()
        .map(str::parse::<BusinessDate>)
        .transpose()?
        .map(|date| date.to_string());
    let mut projection = Projection::default();
    let mut history = Vec::new();
    for row in stored(db, target.id())? {
        if through_date
            .as_ref()
            .is_some_and(|date| row.source.business_date > *date)
        {
            continue;
        }
        let effective_delta = if row.effective {
            Some(projection.apply(row.counted)?.for_item(&item))
        } else {
            None
        };
        history.push(InventoryMovement {
            kind: row.kind,
            counted: row.counted.for_item(&item),
            posted_delta: row.counted.subtract(row.previous)?.for_item(&item),
            effective_delta,
            historical_cost_per_pair: row.cost,
            source: row.source,
        });
    }
    let quantity = projection.quantity;
    let (sellable_pairs, packed_cartons) = match &item {
        StockItem::Finished { packing, .. } => (
            Some(quantity.sellable()?),
            Some(Pairs::from_pairs(
                quantity.packed / i64::from(packing.pairs_per_carton),
            )),
        ),
        StockItem::Material { .. } => (None, None),
    };
    Ok(InventoryState {
        quantity: quantity.for_item(&item),
        item,
        stock_revision: stock_revision(db, target.id())?.to_string(),
        sellable_pairs,
        packed_cartons,
        history,
    })
}

fn out_of_order(db: &Connection, target: Option<Uuid>) -> Result<bool> {
    Ok(db.query_row(
        "SELECT EXISTS (
            SELECT 1 FROM inventory_movements AS m JOIN audit_log AS a USING (revision)
            JOIN posted_events AS e USING (event_id)
            WHERE m.kind <> 'count' AND (?1 IS NULL OR m.target_id = ?1)
              AND NOT EXISTS (
                SELECT 1 FROM inventory_movements AS newer
                WHERE newer.target_id = m.target_id AND newer.kind = 'openingCorrection'
                  AND newer.revision > m.revision
              )
              AND EXISTS (
                SELECT 1 FROM inventory_movements AS c JOIN audit_log AS ca USING (revision)
                JOIN posted_events AS ce USING (event_id)
                WHERE c.target_id = m.target_id AND c.kind = 'count'
                  AND (ca.business_date, ce.sequence) < (a.business_date, e.sequence)
              )
        )",
        [target.map(|id| id.to_string())],
        |row| row.get(0),
    )?)
}

fn verify_target_order(db: &Connection, target: Uuid) -> Result<()> {
    if out_of_order(db, Some(target))? {
        return Err(Error::InvalidInput(
            "Date the opening stock before the first stock count.",
        ));
    }
    Ok(())
}

pub(super) fn verify_history(db: &Connection) -> Result<()> {
    let mut query = db.prepare(
        "SELECT m.target_id, m.kind = 'count', a.business_date, e.sequence,
            m.packed_pairs, m.unpacked_pairs, m.damaged_pairs, m.material_millionths,
            m.previous_packed_pairs, m.previous_unpacked_pairs, m.previous_damaged_pairs,
            m.previous_material_millionths,
            ((m.kind = 'count' AND e.prefix = 'COUNT' AND a.action = 'post')
                OR (m.kind = 'opening' AND e.prefix = 'OPEN' AND a.action = 'post')
                OR (m.kind = 'openingCorrection' AND e.prefix = 'OPEN' AND a.action = 'edit'
                    AND EXISTS (
                        SELECT 1 FROM inventory_movements AS original JOIN audit_log AS source USING (revision)
                        WHERE original.revision = m.original_revision AND original.target_id = m.target_id
                          AND original.kind = 'opening' AND source.event_id = e.event_id
                    )))
         FROM inventory_movements AS m JOIN audit_log AS a USING (revision)
         JOIN posted_events AS e USING (event_id)
         ORDER BY m.target_id, m.revision",
    )?;
    let mut rows = query.query([])?;
    let mut target = String::new();
    let mut counts = BTreeMap::new();
    let mut opening = None;
    // Replay each item's writes in commit order. Within that view, each new count reads
    // the most recent observation by business date and immutable sequence.
    while let Some(row) = rows.next()? {
        let id: String = row.get(0)?;
        if id != target {
            counts.clear();
            opening = None;
            target = id;
        }
        if !row.get::<_, bool>(12)? {
            return Err(Error::InvalidSnapshot);
        }
        let key = (row.get::<_, String>(2)?, row.get::<_, i64>(3)?);
        let counted = quantity(row, 4)?;
        if row.get::<_, bool>(1)? {
            if opening.as_ref().is_some_and(|(date, _)| date >= &key) {
                return Err(Error::InvalidSnapshot);
            }
            let previous = counts
                .range(..key.clone())
                .next_back()
                .map(|(_, value)| *value)
                .or_else(|| opening.as_ref().map(|(_, value)| *value))
                .unwrap_or_default();
            if previous != quantity(row, 8)? {
                return Err(Error::InvalidSnapshot);
            }
            counts.insert(key, counted);
        } else {
            if counts
                .first_key_value()
                .is_some_and(|(date, _)| date <= &key)
            {
                return Err(Error::InvalidSnapshot);
            }
            opening = Some((key, counted));
        }
    }
    Ok(())
}
