use rusqlite::{Connection, params};
use serde::Serialize;
use uuid::Uuid;

use super::{Projection, Quantity, Source, TimelineMovement, source, timeline, uuid_column};
use crate::{Error, Result, values::Pairs};

#[derive(Clone, Copy)]
pub(in crate::db) struct Demand {
    pub cartons: Pairs,
    pub loose_pairs: Pairs,
    pub capacity: i64,
    pub archived: bool,
}

impl Demand {
    pub(in crate::db) fn total_pairs(self) -> Result<Pairs> {
        self.cartons
            .nonnegative()?
            .pairs()
            .checked_mul(self.capacity)
            .map(Pairs::from_pairs)
            .ok_or(Error::Overflow)?
            .checked_add(self.loose_pairs.nonnegative()?)
    }

    fn deduction(self, stock: Quantity) -> Result<Quantity> {
        let requested = self.total_pairs()?.pairs();
        let physical = stock.physical_sellable()?.pairs();
        let packed = stock.packed / self.capacity;
        if self.cartons.pairs() > packed && requested <= physical {
            return Err(Error::StockReconciliation(
                "There are enough pairs but too few full cartons for the dispatch. Check the physical count or change the carton and loose-pair quantities.",
            ));
        }
        let sent_cartons = packed.min(self.cartons.pairs());
        let loose_needed = (self.loose_pairs.pairs() - stock.unpacked).max(0);
        let opened = (loose_needed / self.capacity + i64::from(loose_needed % self.capacity != 0))
            .min(packed - sent_cartons);
        let available_loose = stock.unpacked + opened * self.capacity;
        let sent_loose = self.loose_pairs.pairs().min(available_loose);
        let shortage = requested - sent_cartons * self.capacity - sent_loose;
        if self.archived && (shortage > 0 || requested > stock.sellable()?.pairs()) {
            return Err(Error::StockReconciliation(
                "Archived variants may only be dispatched from their remaining sellable stock. Reduce the quantities or review the physical count.",
            ));
        }
        Ok(Quantity {
            packed: -(sent_cartons + opened) * self.capacity,
            unpacked: opened * self.capacity - sent_loose,
            shortage,
            ..Quantity::default()
        })
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DispatchStockBalance {
    pub packed_cartons: Pairs,
    pub unpacked_pairs: Pairs,
    pub damaged_pairs: Pairs,
    pub shortage_pairs: Pairs,
    pub sellable_pairs: Pairs,
}

impl DispatchStockBalance {
    fn from_quantity(stock: Quantity, capacity: i64) -> Result<Self> {
        Ok(Self {
            packed_cartons: Pairs::from_pairs(stock.packed / capacity),
            unpacked_pairs: Pairs::from_pairs(stock.unpacked),
            damaged_pairs: Pairs::from_pairs(stock.damaged),
            shortage_pairs: Pairs::from_pairs(stock.shortage),
            sellable_pairs: stock.sellable()?,
        })
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DispatchStockImpact {
    pub colour_id: Uuid,
    pub requested_cartons: Pairs,
    pub requested_loose_pairs: Pairs,
    pub requested_pairs: Pairs,
    pub before: DispatchStockBalance,
    pub after: DispatchStockBalance,
    pub added_shortage_pairs: Pairs,
    pub requires_shortage_confirmation: bool,
    pub archived: bool,
}

pub(in crate::db) struct Plan {
    pub impact: DispatchStockImpact,
    delta: Quantity,
}

impl Plan {
    pub(in crate::db) fn record(&self, db: &Connection, revision: i64) -> Result<()> {
        db.execute(
            "INSERT INTO dispatch_stock_movements
                (revision, colour_id, packed_pairs, unpacked_pairs, shortage_pairs)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                revision,
                self.impact.colour_id.to_string(),
                self.delta.packed,
                self.delta.unpacked,
                self.delta.shortage
            ],
        )?;
        Ok(())
    }
}

pub(in crate::db) fn plan(
    db: &Connection,
    colour_id: Uuid,
    demand: Demand,
    as_of: i64,
    date: &str,
) -> Result<Plan> {
    let mut projection = Projection::default();
    for row in timeline(db, colour_id, as_of)? {
        if row.order().0 > date {
            let effective = match &row {
                TimelineMovement::Observed(row) => row.effective,
                TimelineMovement::Produced(row) => row.effective.is_some(),
                TimelineMovement::Dispatched(row) => row.effective,
                TimelineMovement::Returned(row) => row.effective,
                TimelineMovement::Material(row) => row.effective,
            };
            if effective {
                return Err(Error::StockReconciliation(
                    "This date precedes later stock activity for a selected colour. Check the actual business date and the later movement references in stock history. If the date is correct, keep the dispatch unposted for reconciliation under CORR-01.",
                ));
            }
        } else {
            row.apply(&mut projection)?;
        }
    }
    let before = projection.quantity;
    let delta = demand.deduction(before)?;
    let after = before.add(delta)?;
    Ok(Plan {
        impact: DispatchStockImpact {
            colour_id,
            requested_cartons: demand.cartons,
            requested_loose_pairs: demand.loose_pairs,
            requested_pairs: demand.total_pairs()?,
            before: DispatchStockBalance::from_quantity(before, demand.capacity)?,
            after: DispatchStockBalance::from_quantity(after, demand.capacity)?,
            added_shortage_pairs: Pairs::from_pairs(delta.shortage),
            requires_shortage_confirmation: requires_confirmation(delta, after)?,
            archived: demand.archived,
        },
        delta,
    })
}

fn requires_confirmation(delta: Quantity, after: Quantity) -> Result<bool> {
    Ok(delta.shortage > 0 || after.sellable()?.pairs() < 0)
}

pub(super) struct StoredDispatch {
    pub(super) source: Source,
    pub(super) sequence: i64,
    pub(super) target: Uuid,
    pub(super) delta: Quantity,
    pub(super) effective: bool,
    demand: Demand,
    shortage_confirmed: bool,
}

impl StoredDispatch {
    pub(super) fn apply(&self, projection: &mut Projection) -> Result<Quantity> {
        let incompatible = || {
            Error::StockReconciliation(
                "The change would alter a posted dispatch's physical deductions or shortage approval. Keep the original movement and record the affected dispatch reference from stock history for reconciliation under CORR-01.",
            )
        };
        let delta = self
            .demand
            .deduction(projection.quantity)
            .map_err(|_| incompatible())?;
        let after = projection.quantity.add(delta)?;
        if delta != self.delta || (requires_confirmation(delta, after)? && !self.shortage_confirmed)
        {
            return Err(incompatible());
        }
        projection.quantity = after;
        Ok(delta)
    }
}

pub(super) fn stored(
    db: &Connection,
    target: Option<Uuid>,
    as_of: i64,
) -> Result<Vec<StoredDispatch>> {
    let colour_filter = if target.is_some() {
        "AND m.colour_id = ?1"
    } else {
        ""
    };
    let effective = if crate::db::migration::version(db)? >= 10 {
        "NOT EXISTS (SELECT 1 FROM dispatch_cancellations AS c WHERE c.dispatch_revision = m.revision AND c.revision <= ?2)"
    } else {
        "1"
    };
    let mut query = db.prepare(&format!(
        "SELECT e.event_id, e.reference, a.revision, a.revision, a.business_date,
            w.posted_at_utc, a.reason, e.sequence,
            m.colour_id, m.packed_pairs, m.unpacked_pairs, m.shortage_pairs,
            sum(l.cartons), sum(l.loose_pairs), max(l.pairs_per_carton), max(l.archived_variant),
            d.shortage_confirmed, {effective}
         FROM dispatch_stock_movements AS m JOIN dispatches AS d USING (revision)
         JOIN audit_log AS a USING (revision) JOIN write_requests AS w USING (revision)
         JOIN posted_events AS e USING (event_id)
         JOIN dispatch_lines AS l USING (revision, colour_id)
         WHERE m.revision <= ?2 {colour_filter}
         GROUP BY m.revision, m.colour_id ORDER BY m.revision, m.colour_id",
    ))?;
    Ok(query
        .query_map(params![target.map(|id| id.to_string()), as_of], |row| {
            Ok(StoredDispatch {
                source: source(row, 0)?,
                sequence: row.get(7)?,
                target: uuid_column(row, 8)?,
                delta: Quantity {
                    packed: row.get(9)?,
                    unpacked: row.get(10)?,
                    shortage: row.get(11)?,
                    ..Quantity::default()
                },
                demand: Demand {
                    cartons: Pairs::from_pairs(row.get(12)?),
                    loose_pairs: Pairs::from_pairs(row.get(13)?),
                    capacity: row.get(14)?,
                    archived: row.get(15)?,
                },
                shortage_confirmed: row.get(16)?,
                effective: row.get(17)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?)
}
