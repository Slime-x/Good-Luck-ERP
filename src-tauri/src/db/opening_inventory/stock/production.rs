use std::collections::BTreeMap;

use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::material::{self, MaterialBalanceChange, MaterialImpact, MaterialShortage};
use super::{
    InventoryTarget, Projection, Quantity, StockItem, StockQuantity, dispatch, source, uuid_column,
};
use crate::{
    Error, Result,
    db::{migration, opening_inventory::Source},
    values::MaterialQuantity,
};

const MILLION: i64 = 1_000_000;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProductionImpact {
    pub movements: Vec<MovementChange>,
    pub balances: Vec<BalanceChange>,
    pub shortages: Vec<CartonShortage>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub dispatch_deductions: Vec<DispatchDeductionChange>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub manual_material_shortages: Vec<HistoricalMaterialShortage>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DispatchDeductionChange {
    pub event_id: Uuid,
    pub colour_id: Uuid,
    pub reference: String,
    pub business_date: String,
    pub before: StockQuantity,
    pub after: StockQuantity,
    pub resulting_shortage_pairs: crate::values::Pairs,
    pub requires_shortage_confirmation: bool,
    #[serde(skip)]
    revision: i64,
    #[serde(skip)]
    delta: Quantity,
}

#[derive(Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HistoricalDispatchShortage {
    pub event_id: Uuid,
    pub colour_id: Uuid,
}

impl ProductionImpact {
    pub(in crate::db) fn review_values(&self) -> serde_json::Value {
        let movements = self
            .movements
            .iter()
            .map(|movement| {
                (
                    item_id(&movement.item),
                    movement.event_id,
                    &movement.reference,
                    &movement.business_date,
                    &movement.before,
                    &movement.after,
                )
            })
            .collect::<Vec<_>>();
        let balances = self
            .balances
            .iter()
            .map(|balance| (item_id(&balance.item), &balance.before, &balance.after))
            .collect::<Vec<_>>();
        serde_json::json!((
            movements,
            balances,
            &self.shortages,
            &self.dispatch_deductions,
            &self.manual_material_shortages
        ))
    }

    pub(in crate::db) fn dispatch_shortages(&self) -> Vec<HistoricalDispatchShortage> {
        self.dispatch_deductions
            .iter()
            .filter(|change| change.requires_shortage_confirmation)
            .map(|change| HistoricalDispatchShortage {
                event_id: change.event_id,
                colour_id: change.colour_id,
            })
            .collect()
    }

    pub(in crate::db) fn save_dispatch_deductions(
        &self,
        db: &Connection,
        revision: i64,
    ) -> Result<()> {
        if self.dispatch_deductions.is_empty() {
            return Ok(());
        }
        let mut insert = db.prepare(
            "INSERT INTO dispatch_stock_reconciliations VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        )?;
        for change in &self.dispatch_deductions {
            insert.execute(params![
                revision,
                change.revision,
                change.colour_id.to_string(),
                change.delta.packed,
                change.delta.unpacked,
                change.delta.shortage
            ])?;
        }
        Ok(())
    }

    pub(in crate::db) fn verify_dispatch_deductions(
        &self,
        db: &Connection,
        revision: i64,
    ) -> Result<()> {
        if migration::version(db)? < 19 {
            return Ok(());
        }
        let mut query = db.prepare(
            "SELECT dispatch_revision,colour_id,packed_pairs,unpacked_pairs,shortage_pairs
             FROM dispatch_stock_reconciliations WHERE revision=?1",
        )?;
        let actual: Movements = query
            .query_map([revision], |row| {
                Ok((
                    (row.get(0)?, uuid_column(row, 1)?),
                    Quantity {
                        packed: row.get(2)?,
                        unpacked: row.get(3)?,
                        shortage: row.get(4)?,
                        ..Quantity::default()
                    },
                ))
            })?
            .collect::<rusqlite::Result<_>>()?;
        let expected: Movements = self
            .dispatch_deductions
            .iter()
            .map(|change| ((change.revision, change.colour_id), change.delta))
            .collect();
        if actual != expected {
            return Err(Error::InvalidSnapshot);
        }
        Ok(())
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MovementChange {
    pub item: StockItem,
    pub event_id: Uuid,
    pub reference: String,
    pub business_date: String,
    pub before: StockQuantity,
    pub after: StockQuantity,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BalanceChange {
    pub item: StockItem,
    pub before: StockQuantity,
    pub after: StockQuantity,
    pub below_minimum: bool,
}

#[derive(Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CartonShortage {
    pub material_id: Uuid,
    pub reference: String,
    pub business_date: String,
    pub cartons_used: MaterialQuantity,
    pub resulting_quantity: MaterialQuantity,
}

#[derive(Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HistoricalMaterialShortage {
    pub event_id: Uuid,
    pub material_id: Uuid,
    pub reference: String,
    pub business_date: String,
    pub required: MaterialQuantity,
    pub resulting_quantity: MaterialQuantity,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoricalMaterialImpact {
    pub production: ProductionImpact,
    pub balances: Vec<MaterialBalanceChange>,
    pub manual_shortages: Vec<HistoricalMaterialShortage>,
}

impl HistoricalMaterialImpact {
    pub(in crate::db) fn review_values(&self) -> serde_json::Value {
        let balances = self
            .balances
            .iter()
            .map(|balance| (item_id(&balance.item), balance.before, balance.after))
            .collect::<Vec<_>>();
        serde_json::json!((
            self.production.review_values(),
            balances,
            &self.manual_shortages
        ))
    }
}

fn item_id(item: &StockItem) -> Uuid {
    match item {
        StockItem::Finished { colour_id, .. } => *colour_id,
        StockItem::Material { material_id, .. } => *material_id,
    }
}

#[derive(Clone)]
struct ProductionSource {
    revision: i64,
    event_id: Uuid,
    reference: String,
    date: String,
}

struct Line {
    colour: Uuid,
    carton: Uuid,
    capacity: i64,
    pairs: i64,
}

enum Step {
    Observe {
        target: Uuid,
        is_opening: bool,
        quantity: Quantity,
    },
    Produce {
        source: ProductionSource,
        lines: Vec<Line>,
    },
    Dispatch(dispatch::StoredDispatch),
    ProposedDispatch(Uuid, dispatch::Demand),
    Return(super::ReturnMovement),
    Material(material::StoredMovement),
}

type MovementKey = (i64, Uuid);
type Movements = BTreeMap<MovementKey, Quantity>;

struct Effect {
    source: ProductionSource,
    delta: Quantity,
    ending: Quantity,
    material: bool,
}

#[derive(Default)]
struct Replay {
    stock: BTreeMap<Uuid, Projection>,
    effects: BTreeMap<MovementKey, Effect>,
    dispatch: BTreeMap<MovementKey, Effect>,
    manual: BTreeMap<MovementKey, Effect>,
    proposed_dispatch: Vec<dispatch::Plan>,
}

impl Replay {
    fn produce(&mut self, source: ProductionSource, lines: Vec<Line>) -> Result<()> {
        // Keep the entered lines in the ledger and pack their combined pairs per colour.
        let mut variants = BTreeMap::<Uuid, Line>::new();
        for line in lines {
            let variant = variants
                .entry(line.colour)
                .or_insert(Line { pairs: 0, ..line });
            variant.pairs = variant
                .pairs
                .checked_add(line.pairs)
                .ok_or(Error::Overflow)?;
        }
        let mut cartons = BTreeMap::<Uuid, i64>::new();
        for (colour, line) in variants {
            let stock = self.stock.entry(colour).or_default();
            let (delta, used) = pack(stock, line.pairs, line.capacity)?;
            self.effects.insert(
                (source.revision, colour),
                Effect {
                    source: source.clone(),
                    delta,
                    ending: stock.quantity,
                    material: false,
                },
            );
            let used_total = cartons.entry(line.carton).or_default();
            *used_total = used_total.checked_add(used).ok_or(Error::Overflow)?;
        }
        for (carton, used) in cartons.into_iter().filter(|(_, used)| *used > 0) {
            let stock = self.stock.entry(carton).or_default();
            let delta = Quantity {
                material: used.checked_mul(-MILLION).ok_or(Error::Overflow)?,
                ..Quantity::default()
            };
            stock.apply(delta)?;
            self.effects.insert(
                (source.revision, carton),
                Effect {
                    source: source.clone(),
                    delta,
                    ending: stock.quantity,
                    material: true,
                },
            );
        }
        Ok(())
    }

    fn balance(&self, target: Uuid) -> Quantity {
        self.stock
            .get(&target)
            .map_or(Quantity::default(), |stock| stock.quantity)
    }
}

fn pack(stock: &mut Projection, produced: i64, capacity: i64) -> Result<(Quantity, i64)> {
    let previous = stock.quantity.unpacked;
    let repaid = produced.min(stock.quantity.shortage);
    let ready = previous
        .checked_add(produced - repaid)
        .ok_or(Error::Overflow)?;
    let cartons = ready / capacity;
    let delta = Quantity {
        packed: ready - ready % capacity,
        unpacked: ready % capacity - previous,
        shortage: -repaid,
        ..Quantity::default()
    };
    stock.apply(delta)?;
    Ok((delta, cartons))
}

fn replay(db: &Connection, as_of: i64) -> Result<Replay> {
    replay_excluding_event(db, as_of, None)
}

fn replay_excluding_event(db: &Connection, as_of: i64, excluded: Option<Uuid>) -> Result<Replay> {
    replay_stock(db, as_of, excluded, None, false)
}

pub(in crate::db) struct DispatchReplacement<'a> {
    pub event_id: Uuid,
    pub business_date: &'a str,
    pub sequence: i64,
    pub demand: BTreeMap<Uuid, dispatch::Demand>,
    pub recalculate_dispatch_stock: bool,
}

fn replay_stock(
    db: &Connection,
    as_of: i64,
    excluded: Option<Uuid>,
    replacement: Option<DispatchReplacement<'_>>,
    recalculate_dispatch_stock: bool,
) -> Result<Replay> {
    // Load the effective production source and the effective physical stock anchors at
    // the same revision. Group by business date and the original event sequence.
    let mut steps = BTreeMap::<(String, i64), Vec<Step>>::new();
    let mut targets = std::collections::BTreeSet::new();
    let mut query = db.prepare_cached(
        "SELECT a.business_date, e.sequence, a.revision, e.event_id, e.reference,
                l.colour_id, l.carton_material_id, l.pairs_per_carton, l.pairs
         FROM production_writes AS p JOIN audit_log AS a USING (revision)
         JOIN posted_events AS e USING (event_id) JOIN production_lines AS l USING (revision)
         WHERE p.department = 'shoe' AND p.revision <= ?1
            AND p.revision = (SELECT max(revision) FROM audit_log WHERE event_id = e.event_id AND revision <= ?1)
         ORDER BY a.business_date, e.sequence, l.position",
    )?;
    let mut rows = query.query([as_of])?;
    while let Some(row) = rows.next()? {
        let date: String = row.get(0)?;
        let line = Line {
            colour: uuid_column(row, 5)?,
            carton: uuid_column(row, 6)?,
            capacity: row.get(7)?,
            pairs: row.get(8)?,
        };
        targets.extend([line.colour, line.carton]);
        let day = steps.entry((date.clone(), row.get(1)?)).or_default();
        if day.is_empty() {
            day.push(Step::Produce {
                source: ProductionSource {
                    revision: row.get(2)?,
                    event_id: uuid_column(row, 3)?,
                    reference: row.get(4)?,
                    date,
                },
                lines: Vec::new(),
            });
        }
        let Step::Produce { lines, .. } = &mut day[0] else {
            return Err(Error::Storage);
        };
        lines.push(line);
    }
    if migration::version(db)? >= 6 {
        for row in dispatch::stored(db, None, as_of)? {
            targets.insert(row.target);
            if !row.effective || excluded == Some(row.source.posting.event_id) {
                continue;
            }
            steps
                .entry((row.source.business_date.clone(), row.sequence))
                .or_default()
                .push(Step::Dispatch(row));
        }
    }
    for row in super::stored_returns(db, None, as_of)? {
        targets.insert(row.target);
        if !row.effective || excluded == Some(row.source.posting.event_id) {
            continue;
        }
        steps
            .entry((row.source.business_date.clone(), row.sequence))
            .or_default()
            .push(Step::Return(row));
    }
    for row in material::stored(db, None, as_of)? {
        if !row.effective || excluded == Some(row.source.posting.event_id) {
            continue;
        }
        targets.insert(row.target);
        steps
            .entry((row.source.business_date.clone(), row.sequence))
            .or_default()
            .push(Step::Material(row));
    }
    if let Some(replacement) = replacement {
        targets.extend(replacement.demand.keys().copied());
        let day = steps
            .entry((replacement.business_date.to_owned(), replacement.sequence))
            .or_default();
        day.extend(
            replacement
                .demand
                .into_iter()
                .map(|(colour, demand)| Step::ProposedDispatch(colour, demand)),
        );
    }
    for target in targets {
        for anchor in super::stored(db, target, as_of)?
            .into_iter()
            .filter(|row| row.effective)
        {
            steps
                .entry((anchor.source.business_date, anchor.sequence))
                .or_default()
                .push(Step::Observe {
                    target,
                    is_opening: anchor.kind != super::MovementKind::Count,
                    quantity: anchor.counted,
                });
        }
    }

    let mut result = Replay::default();
    for step in steps.into_values().flatten() {
        match step {
            Step::Observe {
                target,
                is_opening,
                quantity,
            } => {
                if is_opening && result.stock.contains_key(&target) {
                    return Err(Error::StockReconciliation(
                        "Date opening stock before its first production movement or physical count. Use a dated physical count to record stock observed after production.",
                    ));
                }
                result.stock.entry(target).or_default().observe(quantity)?;
            }
            Step::Material(row) => {
                let stock = result.stock.entry(row.target).or_default();
                stock.apply(row.delta)?;
                if row.delta.material < 0 {
                    result.manual.insert(
                        (row.revision, row.target),
                        Effect {
                            source: ProductionSource {
                                revision: row.revision,
                                event_id: row.source.posting.event_id,
                                reference: row.source.posting.reference,
                                date: row.source.business_date,
                            },
                            delta: row.delta,
                            ending: stock.quantity,
                            material: true,
                        },
                    );
                }
            }
            Step::Produce { source, lines } => result.produce(source, lines)?,
            Step::ProposedDispatch(colour, demand) => {
                let stock = result.stock.entry(colour).or_default();
                if demand.cartons.pairs() > stock.quantity.packed / demand.capacity {
                    return Err(Error::StockReconciliation(
                        "The corrected date and stock history do not support the requested sealed cartons. Review the documented packing or physical count.",
                    ));
                }
                let plan = dispatch::plan_from_balance(colour, demand, stock.quantity)?;
                stock.apply(plan.delta)?;
                result.proposed_dispatch.push(plan);
            }
            Step::Dispatch(row) => {
                let stock = result.stock.entry(row.target).or_default();
                let delta = if recalculate_dispatch_stock {
                    row.recalculate(stock)?
                } else {
                    row.apply(stock)?
                };
                let revision = crate::db::parse_revision(&row.source.posting.revision)?;
                result.dispatch.insert(
                    (revision, row.target),
                    Effect {
                        source: ProductionSource {
                            revision,
                            event_id: row.source.posting.event_id,
                            reference: row.source.posting.reference,
                            date: row.source.business_date,
                        },
                        delta,
                        ending: stock.quantity,
                        material: false,
                    },
                );
            }
            Step::Return(row) => result
                .stock
                .entry(row.target)
                .or_default()
                .apply(row.delta)?,
        }
    }
    Ok(result)
}

struct Reconciliation {
    before_revision: i64,
    after_revision: i64,
    before: Replay,
    after: Replay,
    changes: Movements,
}

impl Reconciliation {
    fn plan(db: &Connection, revision: i64) -> Result<Self> {
        let before = replay(db, revision - 1)?;
        let after = replay(db, revision)?;
        Ok(Self::between(revision - 1, before, revision, after))
    }

    fn between(before_revision: i64, before: Replay, after_revision: i64, after: Replay) -> Self {
        let changes = movement_changes(&before.effects, &after.effects);
        Self {
            before_revision,
            after_revision,
            before,
            after,
            changes,
        }
    }

    fn shortages(before: &Replay, after: &Replay) -> Vec<CartonShortage> {
        let prior: BTreeMap<_, _> = before
            .effects
            .iter()
            .map(|((_, id), effect)| ((effect.source.event_id, *id), effect))
            .collect();
        let mut warnings = Vec::new();
        for ((_, id), effect) in &after.effects {
            if !effect.material || effect.ending.material >= 0 {
                continue;
            }
            let confirmed = prior
                .get(&(effect.source.event_id, *id))
                .is_some_and(|old| {
                    old.source.date == effect.source.date
                        && effect.ending.material >= old.ending.material
                        && effect.delta.material >= old.delta.material
                });
            if !confirmed {
                warnings.push(CartonShortage {
                    material_id: *id,
                    reference: effect.source.reference.clone(),
                    business_date: effect.source.date.clone(),
                    cartons_used: MaterialQuantity::from_millionths(-effect.delta.material),
                    resulting_quantity: MaterialQuantity::from_millionths(effect.ending.material),
                });
            }
        }
        warnings
    }

    fn guard_manual_shortages(&self, revision: i64) -> Result<()> {
        guard_manual_shortages(&self.before, &self.after, revision)
    }

    fn impact(
        &self,
        db: &Connection,
        additional_colours: &[Uuid],
        recalculate_dispatch_stock: bool,
    ) -> Result<ProductionImpact> {
        let mut items: BTreeMap<_, _> = additional_colours
            .iter()
            .copied()
            .map(|id| (id, InventoryTarget::Finished { colour_id: id }))
            .collect();
        let mut movements = Vec::new();
        let mut dispatch_deductions = Vec::new();
        if recalculate_dispatch_stock {
            for (&(revision, colour_id), updated) in &self.after.dispatch {
                let Some(original) = self.before.dispatch.get(&(revision, colour_id)) else {
                    continue;
                };
                let shortage_after = updated
                    .ending
                    .shortage
                    .max(-updated.ending.sellable()?.pairs());
                let shortage_before = original
                    .ending
                    .shortage
                    .max(-original.ending.sellable()?.pairs());
                let requires_shortage_confirmation = updated.delta.shortage
                    > original.delta.shortage
                    || shortage_after > shortage_before;
                if original.delta == updated.delta && !requires_shortage_confirmation {
                    continue;
                }
                let target = InventoryTarget::Finished { colour_id };
                let (item, _) = target.resolve(db)?;
                items.insert(colour_id, target);
                dispatch_deductions.push(DispatchDeductionChange {
                    event_id: updated.source.event_id,
                    colour_id,
                    reference: updated.source.reference.clone(),
                    business_date: updated.source.date.clone(),
                    before: original.delta.for_item(&item),
                    after: updated.delta.for_item(&item),
                    resulting_shortage_pairs: crate::values::Pairs::from_pairs(shortage_after),
                    requires_shortage_confirmation,
                    revision,
                    delta: updated.delta,
                });
            }
        }
        // Pair replacement rows with their old source when the business date stays the same.
        let mut by_event = BTreeMap::new();
        for &(source_revision, id) in self.changes.keys() {
            let key = (source_revision, id);
            let effect = self
                .after
                .effects
                .get(&key)
                .or_else(|| self.before.effects.get(&key))
                .ok_or(Error::Storage)?;
            let sides = by_event
                .entry((effect.source.date.clone(), effect.source.event_id, id))
                .or_insert((effect, Quantity::default(), Quantity::default()));
            if let Some(old) = self.before.effects.get(&key) {
                sides.1 = old.delta;
            }
            if let Some(new) = self.after.effects.get(&key) {
                sides.2 = new.delta;
            }
        }
        for ((business_date, event_id, id), (effect, before, after)) in by_event {
            let target = if effect.material {
                InventoryTarget::Material { material_id: id }
            } else {
                InventoryTarget::Finished { colour_id: id }
            };
            let (item, _) = target.resolve(db)?;
            if let StockItem::Finished { packing, .. } = &item {
                let material_id = packing.carton_material_id;
                items.insert(material_id, InventoryTarget::Material { material_id });
            }
            movements.push(MovementChange {
                before: before.for_item(&item),
                after: after.for_item(&item),
                item,
                event_id,
                business_date,
                reference: effect.source.reference.clone(),
            });
            items.insert(id, target);
        }
        let mut balances = Vec::new();
        for (id, target) in items {
            let (item, _) = target.resolve(db)?;
            let before = if self.before.stock.contains_key(&id) {
                self.before.balance(id)
            } else {
                super::balance_at(db, id, self.before_revision, "9999-12-31")?
            };
            let after = if self.after.stock.contains_key(&id) {
                self.after.balance(id)
            } else {
                // This source disappeared from replay. Its physical anchors still apply.
                let mut balance = Projection::default();
                let mut anchors = super::stored(db, id, self.after_revision)?;
                anchors.sort_by(|a, b| {
                    (&a.source.business_date, a.sequence)
                        .cmp(&(&b.source.business_date, b.sequence))
                });
                for anchor in anchors.into_iter().filter(|row| row.effective) {
                    balance.observe(anchor.counted)?;
                }
                balance.quantity
            };
            let below_minimum = matches!(&item, StockItem::Material { minimum_stock, .. }
                if after.material < minimum_stock.millionths());
            balances.push(BalanceChange {
                before: before.for_item(&item),
                after: after.for_item(&item),
                item,
                below_minimum,
            });
        }
        Ok(ProductionImpact {
            movements,
            balances,
            shortages: Self::shortages(&self.before, &self.after),
            dispatch_deductions,
            manual_material_shortages: if recalculate_dispatch_stock {
                material_shortage_changes(&self.before, &self.after)
            } else {
                Vec::new()
            },
        })
    }

    fn record(&self, db: &Connection, revision: i64) -> Result<()> {
        // Schema 5 writes are used to build migration fixtures.
        let has_dispatch = migration::version(db)? >= 6;
        let mut insert = db.prepare(
            if has_dispatch {
                "INSERT INTO production_stock_movements
                 (revision, production_revision, target_id, packed_pairs, unpacked_pairs, material_millionths, shortage_pairs)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)"
            } else {
                "INSERT INTO production_stock_movements
                 (revision, production_revision, target_id, packed_pairs, unpacked_pairs, material_millionths)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)"
            },
        )?;
        for (&(source, target), delta) in &self.changes {
            let target = target.to_string();
            let values = params![
                revision,
                source,
                target,
                delta.packed,
                delta.unpacked,
                delta.material,
                delta.shortage
            ];
            insert.execute(if has_dispatch { values } else { &values[..6] })?;
        }
        Ok(())
    }
}

pub(in crate::db) fn reconcile_production(
    db: &Connection,
    revision: i64,
    confirmed: Option<bool>,
) -> Result<ProductionImpact> {
    let planned = Reconciliation::plan(db, revision)?;
    planned.guard_manual_shortages(revision)?;
    let impact = planned.impact(db, &[], false)?;
    if let Some(confirmed) = confirmed {
        if !confirmed && !impact.shortages.is_empty() {
            return Err(Error::CartonShortage);
        }
        planned.record(db, revision)?;
    }
    Ok(impact)
}

pub(in crate::db) fn reconcile_reviewed_dispatch_stock(
    db: &Connection,
    revision: i64,
    review: &ProductionImpact,
) -> Result<()> {
    let planned = Reconciliation::plan(db, revision)?;
    if Reconciliation::shortages(&planned.before, &planned.after) != review.shortages {
        return Err(Error::CartonShortage);
    }
    if material_shortage_changes(&planned.before, &planned.after)
        != review.manual_material_shortages
    {
        return Err(Error::MaterialShortage);
    }
    planned.record(db, revision)
}

pub(in crate::db) fn preview_dispatch_replacement(
    db: &Connection,
    revision: i64,
    replacement: DispatchReplacement<'_>,
) -> Result<(Vec<dispatch::Plan>, ProductionImpact)> {
    let mut colours = replacement.demand.keys().copied().collect::<Vec<_>>();
    for row in dispatch::stored(db, None, revision)? {
        if row.effective && row.source.posting.event_id == replacement.event_id {
            colours.push(row.target);
        }
    }
    let before = replay(db, revision)?;
    let recalculate = replacement.recalculate_dispatch_stock;
    let mut after = replay_stock(
        db,
        revision,
        Some(replacement.event_id),
        Some(replacement),
        recalculate,
    )?;
    let plans = std::mem::take(&mut after.proposed_dispatch);
    let reconciliation = Reconciliation::between(revision, before, revision, after);
    if !recalculate {
        reconciliation.guard_manual_shortages(revision + 1)?;
    }
    Ok((plans, reconciliation.impact(db, &colours, recalculate)?))
}

pub(in crate::db) fn preview_dispatch_removal(
    db: &Connection,
    revision: i64,
    event_id: Uuid,
    recalculate: bool,
) -> Result<(Vec<MovementChange>, ProductionImpact)> {
    let mut colours = Vec::new();
    let mut removed = Vec::new();
    for row in dispatch::stored(db, None, revision)? {
        if !row.effective || row.source.posting.event_id != event_id {
            continue;
        }
        colours.push(row.target);
        let (item, _) = InventoryTarget::Finished {
            colour_id: row.target,
        }
        .resolve(db)?;
        removed.push(MovementChange {
            before: row.delta.for_item(&item),
            after: Quantity::default().for_item(&item),
            item,
            event_id,
            business_date: row.source.business_date,
            reference: row.source.posting.reference,
        });
    }
    Ok((
        removed,
        preview_removal(db, revision, event_id, &colours, recalculate)?,
    ))
}

pub(in crate::db) fn preview_return_removal(
    db: &Connection,
    revision: i64,
    event_id: Uuid,
) -> Result<ProductionImpact> {
    let colours: Vec<_> = super::stored_returns(db, None, revision)?
        .into_iter()
        .filter(|row| row.effective && row.source.posting.event_id == event_id)
        .map(|row| row.target)
        .collect();
    preview_removal(db, revision, event_id, &colours, false)
}

fn preview_removal(
    db: &Connection,
    revision: i64,
    event_id: Uuid,
    colours: &[Uuid],
    recalculate: bool,
) -> Result<ProductionImpact> {
    let before = replay(db, revision)?;
    let after = replay_stock(db, revision, Some(event_id), None, recalculate)?;
    let planned = Reconciliation::between(revision, before, revision, after);
    if !recalculate {
        planned.guard_manual_shortages(0)?;
    }
    planned.impact(db, colours, recalculate)
}

pub(in crate::db) fn reconcile_observation(db: &Connection, revision: i64) -> Result<()> {
    let version = migration::version(db)?;
    if version < 5 {
        return Ok(());
    }
    let dispatches = if version >= 6 {
        "OR EXISTS (SELECT 1 FROM dispatch_stock_movements WHERE colour_id = m.target_id)"
    } else {
        ""
    };
    let returned = if version >= 10 {
        "OR EXISTS (SELECT 1 FROM customer_return_lines WHERE colour_id = m.target_id)"
    } else {
        ""
    };
    let materials = if version >= 12 {
        "OR EXISTS (SELECT 1 FROM material_transaction_lines WHERE material_id = m.target_id)"
    } else {
        ""
    };
    let affects_production: bool = db.query_row(
        &format!(
            "SELECT EXISTS (
            SELECT 1 FROM inventory_movements AS m WHERE m.revision = ?1 AND (
                EXISTS (SELECT 1 FROM production_lines WHERE colour_id = m.target_id)
                {dispatches} {returned} {materials}
                OR EXISTS (
                    SELECT 1 FROM materials WHERE id = m.target_id AND carton_mode IS NOT NULL
                ) AND EXISTS (SELECT 1 FROM production_writes WHERE department = 'shoe')
            )
         )"
        ),
        [revision],
        |row| row.get(0),
    )?;
    if !affects_production {
        return Ok(());
    }
    let planned = Reconciliation::plan(db, revision)?;
    if !Reconciliation::shortages(&planned.before, &planned.after).is_empty() {
        return Err(Error::StockReconciliation(
            "This stock change would create or worsen a later carton shortage. Reconcile the carton count or review the affected production before posting this adjustment.",
        ));
    }
    planned.guard_manual_shortages(revision)?;
    planned.record(db, revision)
}

fn guard_manual_shortages(before: &Replay, after: &Replay, revision: i64) -> Result<()> {
    if after.manual.iter().any(|(key, effect)| {
        key.0 != revision
            && effect.ending.material < 0
            && before
                .manual
                .get(key)
                .is_none_or(|old| effect.ending.material < old.ending.material)
    }) {
        return Err(Error::StockReconciliation(
            "This change would create or worsen a later manual material shortage. Review the affected consumption first.",
        ));
    }
    Ok(())
}

pub(in crate::db) fn reconcile_material_transaction(
    db: &Connection,
    revision: i64,
) -> Result<MaterialImpact> {
    let targets = supplier_material_targets(db, revision)?;
    if targets.is_empty() {
        return Ok(MaterialImpact::default());
    }
    let planned = Reconciliation::plan(db, revision)?;
    planned.guard_manual_shortages(revision)?;
    if !Reconciliation::shortages(&planned.before, &planned.after).is_empty() {
        return Err(Error::StockReconciliation(
            "This change would create or worsen a later carton shortage. Review the affected production first.",
        ));
    }
    let balances = material_balance_changes(db, &planned, &targets)?;
    let mut impact = MaterialImpact {
        balances,
        ..MaterialImpact::default()
    };
    for material_id in targets {
        if let Some(effect) = planned
            .after
            .manual
            .get(&(revision, material_id))
            .filter(|effect| effect.ending.material < 0)
        {
            impact.shortages.push(MaterialShortage {
                material_id,
                required: MaterialQuantity::from_millionths(-effect.delta.material),
                before: MaterialQuantity::from_millionths(
                    effect
                        .ending
                        .material
                        .checked_sub(effect.delta.material)
                        .ok_or(Error::Overflow)?,
                ),
                after: MaterialQuantity::from_millionths(effect.ending.material),
            });
        }
    }
    Ok(impact)
}

pub(in crate::db) fn historical_material_impact(
    db: &Connection,
    revision: i64,
    record: bool,
) -> Result<HistoricalMaterialImpact> {
    let planned = Reconciliation::plan(db, revision)?;
    let targets = supplier_material_targets(db, revision)?;
    let manual_shortages = material_shortage_changes(&planned.before, &planned.after);
    let balances = material_balance_changes(db, &planned, &targets)?;
    let production = planned.impact(db, &[], false)?;
    if record {
        planned.record(db, revision)?;
    }
    Ok(HistoricalMaterialImpact {
        production,
        balances,
        manual_shortages,
    })
}

fn material_shortage_changes(before: &Replay, after: &Replay) -> Vec<HistoricalMaterialShortage> {
    let previous: BTreeMap<_, _> = before
        .manual
        .iter()
        .map(|((_, id), effect)| ((effect.source.event_id, *id), effect))
        .collect();
    after
        .manual
        .iter()
        .filter_map(|((_, id), updated)| {
            if updated.ending.material >= 0
                || previous
                    .get(&(updated.source.event_id, *id))
                    .is_some_and(|prior| {
                        updated.source.date == prior.source.date
                            && updated.ending.material >= prior.ending.material
                            && updated.delta.material >= prior.delta.material
                    })
            {
                return None;
            }
            Some(HistoricalMaterialShortage {
                event_id: updated.source.event_id,
                material_id: *id,
                reference: updated.source.reference.clone(),
                business_date: updated.source.date.clone(),
                required: MaterialQuantity::from_millionths(-updated.delta.material),
                resulting_quantity: MaterialQuantity::from_millionths(updated.ending.material),
            })
        })
        .collect()
}

fn supplier_material_targets(db: &Connection, revision: i64) -> Result<Vec<Uuid>> {
    let mut query = db.prepare(
        "SELECT DISTINCT l.material_id FROM material_transaction_lines AS l
         JOIN audit_log AS a USING (revision)
         JOIN audit_log AS current ON current.event_id = a.event_id
         WHERE current.revision = ?1 AND (
             l.revision = ?1 OR l.revision = (
                 SELECT max(revision) FROM audit_log WHERE event_id = a.event_id AND revision < ?1
             )
         )
         ORDER BY l.material_id",
    )?;
    Ok(query
        .query_map([revision], |row| uuid_column(row, 0))?
        .collect::<rusqlite::Result<_>>()?)
}

fn material_balance_changes(
    db: &Connection,
    planned: &Reconciliation,
    targets: &[Uuid],
) -> Result<Vec<MaterialBalanceChange>> {
    let mut balances = Vec::with_capacity(targets.len());
    for &material_id in targets {
        let (item, _) = InventoryTarget::Material { material_id }.resolve(db)?;
        let StockItem::Material { minimum_stock, .. } = item else {
            return Err(Error::Storage);
        };
        let projected = |at| {
            Ok::<_, Error>(MaterialQuantity::from_millionths(
                super::balance_at(db, material_id, at, "9999-12-31")?.material,
            ))
        };
        let before = projected(planned.before_revision)?;
        let after = projected(planned.after_revision)?;
        balances.push(MaterialBalanceChange {
            item,
            before,
            after,
            below_minimum: after < minimum_stock,
        });
    }
    Ok(balances)
}

pub(super) struct StoredEffect {
    pub(super) source: Source,
    pub(super) sequence: i64,
    pub(super) posted: Quantity,
    pub(super) effective: Option<Quantity>,
    pub(super) reconciliation_revision: Option<String>,
}

pub(super) fn stored(db: &Connection, target: Uuid, as_of: i64) -> Result<Vec<StoredEffect>> {
    let shortages = if migration::version(db)? >= 6 {
        "initial.shortage_pairs, effective.shortage_pairs"
    } else {
        "0, 0"
    };
    let mut statement = db.prepare(&format!(
        "SELECT e.event_id, e.reference, a.revision, latest.revision,
                a.business_date, w.posted_at_utc, a.reason, e.sequence,
                initial.packed_pairs, initial.unpacked_pairs, initial.material_millionths,
                effective.packed_pairs, effective.unpacked_pairs, effective.material_millionths,
                effective.revision, latest.revision = a.revision, initial.revision = a.revision, {shortages}
         FROM production_stock_movements AS initial
         JOIN audit_log AS a ON a.revision = initial.production_revision
         JOIN write_requests AS w ON w.revision = a.revision
         JOIN posted_events AS e ON e.event_id = a.event_id
         JOIN audit_log AS latest ON latest.revision = (
            SELECT max(revision) FROM audit_log WHERE event_id = e.event_id AND revision <= ?2
         )
         JOIN production_stock_movements AS effective ON
            effective.production_revision = initial.production_revision AND effective.target_id = initial.target_id
            AND effective.revision = (
                SELECT max(revision) FROM production_stock_movements
                WHERE production_revision = initial.production_revision AND target_id = ?1 AND revision <= ?2
            )
         WHERE initial.target_id = ?1 AND initial.revision = (
            SELECT min(revision) FROM production_stock_movements
            WHERE production_revision = initial.production_revision AND target_id = ?1
         ) AND initial.revision <= ?2",
    ))?;
    Ok(statement
        .query_map(params![target.to_string(), as_of], |row| {
            let effect = |offset, shortage| {
                Ok::<_, rusqlite::Error>(Quantity {
                    packed: row.get(offset)?,
                    unpacked: row.get(offset + 1)?,
                    material: row.get(offset + 2)?,
                    shortage: row.get(shortage)?,
                    ..Quantity::default()
                })
            };
            let latest: i64 = row.get(14)?;
            let initial_source: i64 = row.get(2)?;
            Ok(StoredEffect {
                source: source(row, 0)?,
                sequence: row.get(7)?,
                posted: if row.get(16)? {
                    effect(8, 17)?
                } else {
                    Quantity::default()
                },
                effective: row
                    .get::<_, bool>(15)?
                    .then(|| effect(11, 18))
                    .transpose()?,
                reconciliation_revision: (latest != initial_source).then(|| latest.to_string()),
            })
        })?
        .collect::<rusqlite::Result<_>>()?)
}

pub(in crate::db) fn verify_reconciliations(db: &Connection) -> Result<()> {
    let version = migration::version(db)?;
    let (dispatch_writes, shortage) = if version >= 6 {
        ("UNION SELECT revision FROM dispatches
          UNION SELECT m.revision FROM inventory_movements AS m WHERE EXISTS (
              SELECT 1 FROM dispatch_stock_movements WHERE colour_id = m.target_id AND revision < m.revision
          )", "shortage_pairs")
    } else {
        ("", "0")
    };
    let returned = if version >= 10 {
        "UNION SELECT revision FROM customer_returns
         UNION SELECT revision FROM customer_return_voids
         UNION SELECT revision FROM dispatch_cancellations
         UNION SELECT m.revision FROM inventory_movements AS m WHERE EXISTS (
            SELECT 1 FROM customer_return_lines WHERE colour_id = m.target_id AND revision < m.revision
         )"
    } else {
        ""
    };
    let materials = if version >= 12 {
        "UNION SELECT revision FROM supplier_material_writes WHERE kind IN ('purchase', 'consumption')
         UNION SELECT m.revision FROM inventory_movements AS m WHERE EXISTS (
             SELECT 1 FROM material_transaction_lines AS l WHERE l.material_id = m.target_id AND l.revision < m.revision
         )"
    } else {
        ""
    };
    let mut writes = db.prepare(&format!(
        "SELECT revision FROM production_writes WHERE department = 'shoe'
         UNION SELECT m.revision FROM inventory_movements AS m WHERE m.revision > (
            SELECT coalesce(min(revision), 9223372036854775807) FROM production_writes WHERE department = 'shoe'
         ) AND (
            EXISTS (SELECT 1 FROM production_lines WHERE colour_id = m.target_id)
            OR EXISTS (SELECT 1 FROM materials WHERE id = m.target_id AND carton_mode IS NOT NULL)
         )
         UNION SELECT revision FROM production_stock_movements
         {dispatch_writes} {returned} {materials}
         ORDER BY revision"
    ))?;
    let mut stored = db.prepare(&format!(
        "SELECT production_revision, target_id, packed_pairs, unpacked_pairs, material_millionths, {shortage}
         FROM production_stock_movements WHERE revision = ?1",
    ))?;
    // The return and cancellation verifiers also validate these stored requests and their fingerprints.
    let correction_approvals = if version >= 10 {
        "UNION ALL SELECT 1 FROM customer_returns
         WHERE revision = ?1 AND json_type(request, '$.allowCartonShortage') = 'true'
         UNION ALL SELECT 1 FROM customer_return_voids
         WHERE revision = ?1 AND json_type(request, '$.allowCartonShortage') = 'true'
         UNION ALL SELECT 1 FROM dispatch_cancellations
         WHERE revision = ?1 AND json_type(request, '$.allowCartonShortage') = 'true'"
    } else {
        ""
    };
    let edit_approvals = if version >= 13 {
        "UNION ALL SELECT 1 FROM dispatch_edits
         WHERE revision = ?1 AND json_array_length(request, '$.cartonShortages') > 0"
    } else {
        ""
    };
    let historical_approvals = if version >= 21 {
        "UNION ALL SELECT 1 FROM historical_dispatch_posts
         WHERE revision = ?1 AND json_array_length(request, '$.cartonShortages') > 0"
    } else {
        ""
    };
    let material_approvals = if version >= 22 {
        "UNION ALL SELECT 1 FROM historical_supplier_writes
         WHERE revision = ?1 AND json_array_length(request, '$.cartonShortages') > 0"
    } else {
        ""
    };
    let mut shortage_approved = db.prepare(&format!(
        "SELECT EXISTS (
             SELECT 1 FROM production_writes WHERE revision = ?1 AND shortage_confirmed = 1
             {correction_approvals} {edit_approvals} {historical_approvals} {material_approvals}
         )",
    ))?;
    let mut manual_approval = if version >= 12 {
        Some(db.prepare(
            "SELECT EXISTS (SELECT 1 FROM supplier_material_writes
             WHERE revision = ?1 AND json_type(request, '$.confirmShortage') = 'true')",
        )?)
    } else {
        None
    };
    let mut previous = Replay::default();
    for revision in writes.query_map([], |row| row.get(0))? {
        let revision = revision?;
        // Every relevant stock revision is visited in commit order. Reuse the preceding
        // replay so verification compares the original append-only movement sets.
        let after = replay(db, revision).map_err(|_| Error::InvalidSnapshot)?;
        let expected = movement_changes(&previous.effects, &after.effects);
        let actual: Movements = stored
            .query_map([revision], |row| {
                Ok((
                    (row.get(0)?, uuid_column(row, 1)?),
                    Quantity {
                        packed: row.get(2)?,
                        unpacked: row.get(3)?,
                        material: row.get(4)?,
                        shortage: row.get(5)?,
                        ..Quantity::default()
                    },
                ))
            })?
            .collect::<rusqlite::Result<_>>()?;
        if expected != actual {
            return Err(Error::InvalidSnapshot);
        }
        if !Reconciliation::shortages(&previous, &after).is_empty()
            && !shortage_approved.query_row([revision], |row| row.get::<_, bool>(0))?
        {
            return Err(Error::InvalidSnapshot);
        }
        let reviewed_material = version >= 22
            && db
                .prepare_cached(
                    "SELECT EXISTS (SELECT 1 FROM historical_supplier_writes WHERE revision=?1)",
                )?
                .query_row([revision], |row| row.get::<_, bool>(0))?;
        let reviewed_dispatch = version >= 22 && db.prepare_cached(
            "SELECT EXISTS (
                SELECT 1 FROM dispatch_edits WHERE revision=?1 AND json_type(request,'$.draft.recalculateDispatchStock')='true'
                UNION ALL SELECT 1 FROM dispatch_cancellations WHERE revision=?1 AND json_type(request,'$.draft.recalculateDispatchStock')='true'
                UNION ALL SELECT 1 FROM historical_dispatch_posts WHERE revision=?1
            )",
        )?.query_row([revision], |row| row.get::<_, bool>(0))?;
        if !reviewed_material && !reviewed_dispatch {
            guard_manual_shortages(&previous, &after, revision)
                .map_err(|_| Error::InvalidSnapshot)?;
        }
        if after
            .manual
            .iter()
            .any(|(&(source, _), effect)| source == revision && effect.ending.material < 0)
            && !reviewed_material
            && !manual_approval
                .as_mut()
                .ok_or(Error::InvalidSnapshot)?
                .query_row([revision], |row| row.get::<_, bool>(0))?
        {
            return Err(Error::InvalidSnapshot);
        }
        previous = after;
    }
    Ok(())
}

fn movement_changes(
    before: &BTreeMap<MovementKey, Effect>,
    after: &BTreeMap<MovementKey, Effect>,
) -> Movements {
    let removed = before
        .keys()
        .filter(|key| !after.contains_key(key))
        .map(|key| (*key, Quantity::default()));
    let changed = after
        .iter()
        .filter(|(key, effect)| before.get(key).map(|old| old.delta) != Some(effect.delta))
        .map(|(key, effect)| (*key, effect.delta));
    removed.chain(changed).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ac07_unpacked_pairs_removed_from_stock_cannot_pack_later() {
        let mut stock = Projection::default();
        assert_eq!(pack(&mut stock, 210, 20).unwrap().1, 10);
        // Apply the approved future mixed-dispatch example at its stock movement boundary.
        stock
            .apply(Quantity {
                unpacked: -10,
                ..Quantity::default()
            })
            .unwrap();
        assert_eq!(pack(&mut stock, 10, 20).unwrap().1, 0);
        assert_eq!(pack(&mut stock, 10, 20).unwrap().1, 1);
        assert_eq!((stock.quantity.packed, stock.quantity.unpacked), (220, 0));
    }
}
