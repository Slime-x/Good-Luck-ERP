use std::collections::BTreeMap;

use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{Source, opening_revision, read_original, source, uuid_column};
use crate::{
    Error, Result,
    calendar::{BusinessDate, CalendarDates},
    db::master::Packing,
    values::{MaterialQuantity, MaterialQuantityTotal, Money, Pairs},
};

pub(in crate::db) mod dispatch;
mod material;
mod production;
pub(in crate::db) use material::levels;
pub use material::{MaterialImpact, MaterialStockLevel};
pub use production::{
    CartonShortage, HistoricalDispatchShortage, HistoricalMaterialImpact,
    HistoricalMaterialShortage, MovementChange, ProductionImpact,
};
pub(in crate::db) use production::{
    DispatchReplacement, historical_material_impact, preview_dispatch_removal,
    preview_dispatch_replacement, preview_return_removal, reconcile_material_transaction,
    reconcile_observation, reconcile_production, reconcile_reviewed_dispatch_stock,
    verify_reconciliations,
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
pub enum StockQuantity<Q = MaterialQuantity> {
    Finished {
        packed_pairs: Pairs,
        unpacked_pairs: Pairs,
        damaged_pairs: Pairs,
        #[serde(skip_serializing_if = "zero_pairs")]
        shortage_pairs: Pairs,
    },
    Material {
        quantity: Q,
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
pub struct FinishedBalance {
    pub colour_id: Uuid,
    pub packed_pairs: Pairs,
    pub packed_cartons: Pairs,
    pub unpacked_pairs: Pairs,
    pub sellable_pairs: Pairs,
    pub damaged_pairs: Pairs,
    #[serde(skip_serializing_if = "zero_pairs")]
    pub shortage_pairs: Pairs,
}

fn zero_pairs(pairs: &Pairs) -> bool {
    pairs.pairs() == 0
}

pub(in crate::db) fn finished_balance(db: &Connection, colour_id: Uuid) -> Result<FinishedBalance> {
    let (StockItem::Finished { packing, .. }, _) =
        (InventoryTarget::Finished { colour_id }).resolve(db)?
    else {
        return Err(Error::Storage);
    };
    let balance = balance_at(db, colour_id, i64::MAX, "9999-12-31")?;
    Ok(FinishedBalance {
        colour_id,
        packed_pairs: Pairs::from_pairs(balance.packed),
        packed_cartons: Pairs::from_pairs(balance.packed / i64::from(packing.pairs_per_carton)),
        unpacked_pairs: Pairs::from_pairs(balance.unpacked),
        sellable_pairs: balance.sellable()?,
        damaged_pairs: Pairs::from_pairs(balance.damaged),
        shortage_pairs: Pairs::from_pairs(balance.shortage),
    })
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InventoryMovement {
    pub kind: MovementKind,
    pub dates: CalendarDates,
    pub counted: Option<StockQuantity>,
    pub posted_delta: StockQuantity,
    pub effective_delta: Option<StockQuantity>,
    pub reconciliation_revision: Option<String>,
    pub historical_cost_per_pair: Option<Money>,
    pub source: Source,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum MovementKind {
    Opening,
    OpeningCorrection,
    Count,
    Production,
    Dispatch,
    Return,
    MaterialPurchase,
    ManualConsumption,
}

impl MovementKind {
    fn sql(self) -> &'static str {
        match self {
            Self::Opening => "opening",
            Self::OpeningCorrection => "openingCorrection",
            Self::Count => "count",
            Self::Production => "production",
            Self::Dispatch => "dispatch",
            Self::Return => "return",
            Self::MaterialPurchase => "materialPurchase",
            Self::ManualConsumption => "manualConsumption",
        }
    }
}

#[derive(Debug, Default, PartialEq, Eq, Clone, Copy)]
struct Quantity {
    packed: i64,
    unpacked: i64,
    damaged: i64,
    material: i64,
    shortage: i64,
}

impl Quantity {
    fn add(self, delta: Self) -> Result<Self> {
        let next = Self {
            packed: self
                .packed
                .checked_add(delta.packed)
                .ok_or(Error::Overflow)?,
            unpacked: self
                .unpacked
                .checked_add(delta.unpacked)
                .ok_or(Error::Overflow)?,
            damaged: self
                .damaged
                .checked_add(delta.damaged)
                .ok_or(Error::Overflow)?,
            material: self
                .material
                .checked_add(delta.material)
                .ok_or(Error::Overflow)?,
            shortage: self
                .shortage
                .checked_add(delta.shortage)
                .ok_or(Error::Overflow)?,
        };
        if next.packed < 0 || next.unpacked < 0 || next.damaged < 0 || next.shortage < 0 {
            return Err(Error::StockReconciliation(
                "Review the dependent stock movements. Physical stock cannot be negative.",
            ));
        }
        next.physical_sellable()?
            .checked_add(Pairs::from_pairs(next.damaged))?;
        Ok(next)
    }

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
            shortage: self
                .shortage
                .checked_sub(prior.shortage)
                .ok_or(Error::Overflow)?,
        })
    }

    fn sellable(self) -> Result<Pairs> {
        self.physical_sellable()?
            .checked_sub(Pairs::from_pairs(self.shortage))
    }

    fn physical_sellable(self) -> Result<Pairs> {
        Pairs::from_pairs(self.packed).checked_add(Pairs::from_pairs(self.unpacked))
    }

    fn for_item(self, item: &StockItem) -> StockQuantity {
        match item {
            StockItem::Finished { .. } => StockQuantity::Finished {
                packed_pairs: Pairs::from_pairs(self.packed),
                unpacked_pairs: Pairs::from_pairs(self.unpacked),
                damaged_pairs: Pairs::from_pairs(self.damaged),
                shortage_pairs: Pairs::from_pairs(self.shortage),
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

    pub(in crate::db) fn resolve(self, db: &Connection) -> Result<(StockItem, bool)> {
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
    sequence: i64,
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
        let has_dispatch = crate::db::migration::version(db)? >= 6;
        let (column, value) = if has_dispatch {
            (", previous_shortage_pairs", ", ?19")
        } else {
            ("", "")
        };
        let sql = format!(
            "INSERT INTO inventory_movements
                (revision, target_id, kind, original_revision, article_id, pairs_per_carton,
                 carton_material_id, unit_id, packed_pairs, unpacked_pairs, damaged_pairs,
                 material_millionths, previous_packed_pairs, previous_unpacked_pairs, previous_damaged_pairs,
                 previous_material_millionths, historical_cost_per_pair_paisa, reason{column})
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18{value})"
        );
        let id = target.id().to_string();
        let cost = self.cost.map(Money::paisa);
        let values = params![
            self.revision,
            id,
            self.kind.sql(),
            self.original,
            article,
            capacity,
            carton,
            unit,
            self.counted.packed,
            self.counted.unpacked,
            self.counted.damaged,
            self.counted.material,
            self.previous.packed,
            self.previous.unpacked,
            self.previous.damaged,
            self.previous.material,
            cost,
            self.reason,
            self.previous.shortage,
        ];
        db.execute(&sql, if has_dispatch { values } else { &values[..18] })?;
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
    let movement = MovementInput {
        revision,
        kind: MovementKind::Count,
        original: None,
        counted: count.validate(&item)?,
        previous: balance_at(db, target.id(), revision - 1, &date.to_string())?,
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
    fn observe(&mut self, counted: Quantity) -> Result<Quantity> {
        let delta = counted.subtract(self.quantity)?;
        self.quantity = counted;
        Ok(delta)
    }

    fn apply(&mut self, delta: Quantity) -> Result<()> {
        self.quantity = self.quantity.add(delta)?;
        Ok(())
    }
}

fn stock_revision(db: &Connection, id: Uuid) -> Result<i64> {
    let version = crate::db::migration::version(db)?;
    if version >= 5 {
        let dispatch = if version >= 6 {
            ", coalesce((SELECT max(revision) FROM dispatch_stock_movements WHERE colour_id = ?1), 0)"
        } else {
            ""
        };
        let returned = if let Some(ends) = crate::db::dispatch::revision_ends(db)? {
            format!(", coalesce((SELECT max(revision) FROM customer_return_lines WHERE colour_id = ?1), 0)
             , coalesce((SELECT max(v.revision) FROM customer_return_voids AS v JOIN customer_return_lines AS l
                ON l.revision = v.return_revision WHERE l.colour_id = ?1), 0)
             , coalesce((SELECT max(c.revision) FROM {ends} AS c JOIN dispatch_stock_movements AS m
                ON m.revision = c.dispatch_revision WHERE m.colour_id = ?1), 0)")
        } else {
            String::new()
        };
        let materials = if version >= 12 {
            ", coalesce((SELECT max(coalesce((
                 SELECT min(revision) FROM audit_log WHERE event_id = a.event_id AND revision > a.revision
               ), a.revision))
               FROM material_transaction_lines AS l JOIN audit_log AS a USING (revision)
               WHERE l.material_id = ?1), 0)"
        } else {
            ""
        };
        return Ok(db.query_row(
            &format!("SELECT max(
                coalesce((SELECT max(revision) FROM inventory_movements WHERE target_id = ?1), 0),
                coalesce((SELECT max(revision) FROM production_stock_movements WHERE target_id = ?1), 0)
                {dispatch} {returned} {materials}
             )"),
            [id.to_string()],
            |row| row.get(0),
        )?);
    }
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
        ..Quantity::default()
    })
}

fn stored(db: &Connection, target: Uuid, as_of: i64) -> Result<Vec<StoredMovement>> {
    let shortage = previous_shortage_column(db)?;
    let mut query = db.prepare_cached(&format!(
        "SELECT m.kind, m.kind = 'count' OR NOT EXISTS (
            SELECT 1 FROM inventory_movements AS newer
            WHERE newer.target_id = m.target_id AND newer.kind = 'openingCorrection'
                AND newer.revision > m.revision AND newer.revision <= ?2
         ),
         m.packed_pairs, m.unpacked_pairs, m.damaged_pairs, m.material_millionths,
         m.previous_packed_pairs, m.previous_unpacked_pairs, m.previous_damaged_pairs,
         m.previous_material_millionths, m.historical_cost_per_pair_paisa,
         e.event_id, e.reference, m.revision,
         (SELECT max(revision) FROM audit_log WHERE event_id = e.event_id),
         a.business_date, w.posted_at_utc, coalesce(a.reason, m.reason), e.sequence, {shortage}
         FROM inventory_movements AS m JOIN audit_log AS a USING (revision)
         JOIN write_requests AS w USING (revision) JOIN posted_events AS e USING (event_id)
         WHERE m.target_id = ?1 AND m.revision <= ?2",
    ))?;
    Ok(query
        .query_map(params![target.to_string(), as_of], |row| {
            let kind = match row.get_ref(0)?.as_str()? {
                "opening" => MovementKind::Opening,
                "openingCorrection" => MovementKind::OpeningCorrection,
                "count" => MovementKind::Count,
                _ => return Err(rusqlite::Error::InvalidQuery),
            };
            Ok(StoredMovement {
                kind,
                effective: row.get(1)?,
                sequence: row.get(18)?,
                counted: quantity(row, 2)?,
                previous: Quantity {
                    shortage: row.get(19)?,
                    ..quantity(row, 6)?
                },
                cost: row.get::<_, Option<i64>>(10)?.map(Money::from_paisa),
                source: source(row, 11)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?)
}

enum TimelineMovement {
    Observed(StoredMovement),
    Produced(production::StoredEffect),
    Dispatched(dispatch::StoredDispatch),
    Returned(ReturnMovement),
    Material(material::StoredMovement),
}

struct ReturnMovement {
    source: Source,
    sequence: i64,
    target: Uuid,
    delta: Quantity,
    effective: bool,
}

fn stored_returns(
    db: &Connection,
    target: Option<Uuid>,
    as_of: i64,
) -> Result<Vec<ReturnMovement>> {
    if crate::db::migration::version(db)? < 10 {
        return Ok(Vec::new());
    }
    let mut query = db.prepare_cached(
        "SELECT e.event_id, e.reference, a.revision, a.revision, a.business_date,
            w.posted_at_utc, a.reason, e.sequence, m.colour_id, m.packed_pairs, m.unpacked_pairs, m.damaged_pairs,
            NOT EXISTS (SELECT 1 FROM customer_return_voids AS v WHERE v.return_revision = m.revision AND v.revision <= ?2)
         FROM customer_return_stock AS m JOIN audit_log AS a USING (revision)
         JOIN write_requests AS w USING (revision) JOIN posted_events AS e USING (event_id)
         WHERE (?1 IS NULL OR m.colour_id = ?1) AND m.revision <= ?2",
    )?;
    let rows = query.query_map(params![target.map(|id| id.to_string()), as_of], |row| {
        Ok(ReturnMovement {
            source: source(row, 0)?,
            sequence: row.get(7)?,
            target: uuid_column(row, 8)?,
            effective: row.get(12)?,
            delta: Quantity {
                packed: row.get(9)?,
                unpacked: row.get(10)?,
                damaged: row.get(11)?,
                ..Quantity::default()
            },
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

impl TimelineMovement {
    fn order(&self) -> (&str, i64, &str) {
        let (source, sequence) = match self {
            Self::Observed(row) => (&row.source, row.sequence),
            Self::Produced(row) => (&row.source, row.sequence),
            Self::Dispatched(row) => (&row.source, row.sequence),
            Self::Returned(row) => (&row.source, row.sequence),
            Self::Material(row) => (&row.source, row.sequence),
        };
        (&source.business_date, sequence, &source.posting.revision)
    }

    fn apply(&self, projection: &mut Projection) -> Result<Option<Quantity>> {
        match self {
            Self::Observed(row) if row.effective => Ok(Some(projection.observe(row.counted)?)),
            Self::Produced(row) => row
                .effective
                .map(|delta| {
                    projection.apply(delta)?;
                    Ok(delta)
                })
                .transpose(),
            Self::Dispatched(row) if row.effective => Ok(Some(row.apply(projection)?)),
            Self::Dispatched(_) => Ok(None),
            Self::Returned(row) if row.effective => {
                projection.apply(row.delta)?;
                Ok(Some(row.delta))
            }
            Self::Returned(_) => Ok(None),
            Self::Material(row) if row.effective => {
                projection.apply(row.delta)?;
                Ok(Some(row.delta))
            }
            Self::Material(_) => Ok(None),
            Self::Observed(_) => Ok(None),
        }
    }
}

fn timeline(db: &Connection, target: Uuid, as_of: i64) -> Result<Vec<TimelineMovement>> {
    let mut rows: Vec<_> = stored(db, target, as_of)?
        .into_iter()
        .map(TimelineMovement::Observed)
        .collect();
    let version = crate::db::migration::version(db)?;
    if version >= 5 {
        rows.extend(
            production::stored(db, target, as_of)?
                .into_iter()
                .map(TimelineMovement::Produced),
        );
    }
    if version >= 6 {
        rows.extend(
            dispatch::stored(db, Some(target), as_of)?
                .into_iter()
                .map(TimelineMovement::Dispatched),
        );
    }
    rows.extend(
        stored_returns(db, Some(target), as_of)?
            .into_iter()
            .map(TimelineMovement::Returned),
    );
    rows.extend(
        material::stored(db, Some(target), as_of)?
            .into_iter()
            .map(TimelineMovement::Material),
    );
    rows.sort_by(|a, b| {
        let (date_a, sequence_a, revision_a) = a.order();
        let (date_b, sequence_b, revision_b) = b.order();
        (date_a, sequence_a, revision_a.len(), revision_a).cmp(&(
            date_b,
            sequence_b,
            revision_b.len(),
            revision_b,
        ))
    });
    Ok(rows)
}

fn balance_at(db: &Connection, target: Uuid, as_of: i64, date: &str) -> Result<Quantity> {
    let mut projection = Projection::default();
    for row in timeline(db, target, as_of)? {
        if row.order().0 > date {
            break;
        }
        row.apply(&mut projection)?;
    }
    Ok(projection.quantity)
}

pub(super) fn read(db: &Connection, query: StockQuery) -> Result<InventoryState> {
    let through = query
        .through_date
        .as_deref()
        .map(str::parse::<BusinessDate>)
        .transpose()?;
    Ok(read_window(db, query.target, None, through)?.closing)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InventoryWindow {
    pub brought_forward: StockQuantity,
    pub period_movement: StockQuantity<MaterialQuantityTotal>,
    pub closing: InventoryState,
}

pub(in crate::db) fn read_window(
    db: &Connection,
    target: InventoryTarget,
    from: Option<BusinessDate>,
    through: Option<BusinessDate>,
) -> Result<InventoryWindow> {
    let (item, _) = target.resolve(db)?;
    let from = from.map(|date| date.to_string());
    let through = through.map(|date| date.to_string());
    let mut brought_forward = Quantity::default();
    let mut projection = Projection::default();
    let mut history = Vec::new();
    for row in timeline(db, target.id(), i64::MAX)? {
        let date = row.order().0;
        if through.as_deref().is_some_and(|through| date > through) {
            break;
        }
        let before_period = from.as_deref().is_some_and(|from| date < from);
        let dates = (!before_period)
            .then(|| date.parse::<BusinessDate>().map(BusinessDate::calendars))
            .transpose()?;
        let effective_delta = row.apply(&mut projection)?;
        let Some(dates) = dates else {
            brought_forward = projection.quantity;
            continue;
        };
        let effective_delta = effective_delta.map(|delta| delta.for_item(&item));
        history.push(match row {
            TimelineMovement::Observed(row) => InventoryMovement {
                dates,
                kind: row.kind,
                counted: Some(row.counted.for_item(&item)),
                posted_delta: row.counted.subtract(row.previous)?.for_item(&item),
                effective_delta,
                reconciliation_revision: None,
                historical_cost_per_pair: row.cost,
                source: row.source,
            },
            TimelineMovement::Produced(row) => InventoryMovement {
                dates,
                kind: MovementKind::Production,
                counted: None,
                posted_delta: row.posted.for_item(&item),
                effective_delta,
                reconciliation_revision: row.reconciliation_revision,
                historical_cost_per_pair: None,
                source: row.source,
            },
            TimelineMovement::Dispatched(row) => InventoryMovement {
                dates,
                kind: MovementKind::Dispatch,
                counted: None,
                posted_delta: row.posted_delta.for_item(&item),
                effective_delta,
                reconciliation_revision: row.reconciliation_revision,
                historical_cost_per_pair: None,
                source: row.source,
            },
            TimelineMovement::Material(row) => InventoryMovement {
                dates,
                kind: if row.delta.material > 0 {
                    MovementKind::MaterialPurchase
                } else {
                    MovementKind::ManualConsumption
                },
                counted: None,
                posted_delta: row.delta.for_item(&item),
                effective_delta,
                reconciliation_revision: (!row.effective)
                    .then(|| row.source.event_revision.clone()),
                historical_cost_per_pair: None,
                source: row.source,
            },
            TimelineMovement::Returned(row) => InventoryMovement {
                dates,
                kind: MovementKind::Return,
                counted: None,
                posted_delta: row.delta.for_item(&item),
                effective_delta,
                reconciliation_revision: None,
                historical_cost_per_pair: None,
                source: row.source,
            },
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
    let period_movement = match item {
        StockItem::Finished { .. } => StockQuantity::Finished {
            packed_pairs: Pairs::from_pairs(quantity.packed - brought_forward.packed),
            unpacked_pairs: Pairs::from_pairs(quantity.unpacked - brought_forward.unpacked),
            damaged_pairs: Pairs::from_pairs(quantity.damaged - brought_forward.damaged),
            shortage_pairs: Pairs::from_pairs(quantity.shortage - brought_forward.shortage),
        },
        StockItem::Material { .. } => StockQuantity::Material {
            quantity: MaterialQuantityTotal::difference(
                MaterialQuantity::from_millionths(quantity.material),
                MaterialQuantity::from_millionths(brought_forward.material),
            ),
        },
    };
    Ok(InventoryWindow {
        brought_forward: brought_forward.for_item(&item),
        period_movement,
        closing: InventoryState {
            quantity: quantity.for_item(&item),
            item,
            stock_revision: stock_revision(db, target.id())?.to_string(),
            sellable_pairs,
            packed_cartons,
            history,
        },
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
    let shortage = previous_shortage_column(db)?;
    let mut query = db.prepare(&format!(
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
                    ))), m.revision, {shortage}
         FROM inventory_movements AS m JOIN audit_log AS a USING (revision)
         JOIN posted_events AS e USING (event_id)
         ORDER BY m.target_id, m.revision",
    ))?;
    let mut rows = query.query([])?;
    let mut target = String::new();
    let mut counts = BTreeMap::new();
    let mut opening = None;
    let has_production = crate::db::migration::version(db)? >= 5;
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
            let previous = if has_production {
                balance_at(db, uuid_column(row, 0)?, row.get::<_, i64>(13)? - 1, &key.0)?
            } else {
                counts
                    .range(..key.clone())
                    .next_back()
                    .map(|(_, value)| *value)
                    .or_else(|| opening.as_ref().map(|(_, value)| *value))
                    .unwrap_or_default()
            };
            let posted_previous = Quantity {
                shortage: row.get(14)?,
                ..quantity(row, 8)?
            };
            if previous != posted_previous {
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

fn previous_shortage_column(db: &Connection) -> Result<&'static str> {
    Ok(if crate::db::migration::version(db)? >= 6 {
        "m.previous_shortage_pairs"
    } else {
        "0"
    })
}
