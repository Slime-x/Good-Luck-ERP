pub(super) mod accounts;
mod customer_corrections;
pub(super) mod stock;

use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{
    Database, EventAction, EventRequest, ReferencePrefix, parse_revision, write::correction_reason,
};
use crate::{Error, Result, values::Money};

pub use accounts::OpeningAccount;
pub use customer_corrections::{
    CustomerOpeningCorrectionDraft, CustomerOpeningCorrectionPreview,
    CustomerOpeningCorrectionWrite, OpeningCostCorrection,
};
pub use stock::{
    FinishedBalance, InventoryState, InventoryTarget, InventoryWindow, MaterialStockLevel,
    StockCount, StockQuery,
};

const OPENING: &str = "OPEN";
const COUNT: &str = "COUNT";
const MAX_OPENING_LINES: usize = 1000;

#[derive(Deserialize, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum OpeningLine {
    Customer {
        customer_id: Uuid,
        amount: Money,
        historical_cost: Option<Money>,
    },
    Supplier {
        supplier_id: Uuid,
        amount: Money,
    },
    Stock {
        count: StockCount,
        historical_cost_per_pair: Option<Money>,
    },
}

#[derive(Deserialize, Serialize)]
#[serde(
    tag = "operation",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum Change {
    Open {
        lines: Vec<OpeningLine>,
    },
    CorrectOpening {
        event_id: Uuid,
        expected_revision: String,
        reason: String,
        line: OpeningLine,
    },
    Count {
        expected_stock_revision: String,
        reason: String,
        count: StockCount,
    },
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OpeningInventoryWrite {
    pub request_id: Uuid,
    pub business_date: String,
    #[serde(default)]
    pub allow_backdate: bool,
    pub change: Change,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Posting {
    pub event_id: Uuid,
    pub reference: String,
    pub revision: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Source {
    pub posting: Posting,
    pub event_revision: String,
    pub business_date: String,
    pub posted_at_utc: String,
    pub reason: Option<String>,
}

impl Database {
    pub fn write_opening_inventory(&self, input: &OpeningInventoryWrite) -> Result<Posting> {
        let action = match &input.change {
            Change::Open { lines } => {
                if !(1..=MAX_OPENING_LINES).contains(&lines.len()) {
                    return Err(Error::InvalidInput(
                        "Enter between 1 and 1000 opening lines.",
                    ));
                }
                EventAction::Post {
                    prefix: ReferencePrefix::new(OPENING)?,
                }
            }
            Change::CorrectOpening {
                event_id,
                expected_revision,
                reason,
                ..
            } => EventAction::Edit {
                event_id: *event_id,
                expected_revision: parse_revision(expected_revision)?,
                reason: correction_reason(reason)?.to_owned(),
            },
            Change::Count { reason, .. } => {
                correction_reason(reason)?;
                EventAction::Post {
                    prefix: ReferencePrefix::new(COUNT)?,
                }
            }
        };
        let request = EventRequest {
            request_id: input.request_id,
            business_date: input.business_date.parse()?,
            allow_backdate: input.allow_backdate,
            action,
            payload: &input.change,
        };
        let receipt = self.write_event(&request, |tx, receipt, request| {
            let revision = receipt.revision;
            let event = receipt.event.as_ref().ok_or(Error::Storage)?;
            let lines = match &input.change {
                Change::Open { lines } => lines.len(),
                _ => 1,
            };
            tx.execute(
                "INSERT INTO opening_inventory_writes (revision, line_count) VALUES (?1, ?2)",
                params![revision, lines as u32],
            )?;
            match &input.change {
                Change::Open { lines } => {
                    for line in lines {
                        save_opening(tx, revision, None, line)?;
                    }
                    Ok(())
                }
                Change::CorrectOpening { line, .. } => {
                    save_opening(tx, revision, Some(event.event_id), line)
                }
                Change::Count {
                    expected_stock_revision,
                    reason,
                    count,
                } => stock::save_count(
                    tx,
                    revision,
                    request.business_date,
                    parse_revision(expected_stock_revision)?,
                    reason.trim(),
                    count,
                ),
            }?;
            if tx.query_row(
                "SELECT EXISTS (SELECT 1 FROM inventory_movements WHERE revision = ?1)",
                [revision],
                |row| row.get::<_, bool>(0),
            )? {
                stock::reconcile_observation(tx, revision)?;
            }
            Ok(())
        })?;
        let event = receipt.event.ok_or(Error::Storage)?;
        Ok(Posting {
            event_id: event.event_id,
            reference: event.reference,
            revision: receipt.revision.to_string(),
        })
    }

    pub fn opening_account_history(&self, party_id: Uuid) -> Result<Vec<OpeningAccount>> {
        let db = self.connection()?;
        accounts::history(&db, party_id)
    }

    pub fn inventory_stock(&self, input: StockQuery) -> Result<InventoryState> {
        let db = self.connection()?;
        stock::read(&db, input)
    }

    pub fn material_stock_levels(&self) -> Result<Vec<MaterialStockLevel>> {
        let db = self.connection()?;
        stock::levels(&db)
    }

    pub fn finished_stock_balances(&self, colour_ids: &[Uuid]) -> Result<Vec<FinishedBalance>> {
        let db = self.connection()?;
        colour_ids
            .iter()
            .map(|&colour_id| stock::finished_balance(&db, colour_id))
            .collect()
    }
}

fn save_opening(
    db: &Connection,
    revision: i64,
    correction: Option<Uuid>,
    line: &OpeningLine,
) -> Result<()> {
    match line {
        OpeningLine::Customer {
            customer_id,
            amount,
            historical_cost,
        } => accounts::save(
            db,
            revision,
            correction,
            *customer_id,
            "customer",
            *amount,
            *historical_cost,
        ),
        OpeningLine::Supplier {
            supplier_id,
            amount,
        } => accounts::save(
            db,
            revision,
            correction,
            *supplier_id,
            "supplier",
            *amount,
            None,
        ),
        OpeningLine::Stock {
            count,
            historical_cost_per_pair,
        } => stock::save_opening(db, revision, correction, count, *historical_cost_per_pair),
    }
}

fn opening_revision(
    original: Option<(i64, Uuid)>,
    correction: Option<Uuid>,
) -> Result<Option<i64>> {
    match (original, correction) {
        (None, None) => Ok(None),
        (Some(_), None) => Err(Error::OpeningDuplicate),
        (Some((revision, event)), Some(expected)) if event == expected => Ok(Some(revision)),
        _ => Err(Error::EventUnavailable),
    }
}

fn read_original(db: &Connection, sql: &str, id: Uuid) -> Result<Option<(i64, Uuid)>> {
    Ok(db
        .query_row(sql, [id.to_string()], |row| {
            Ok((row.get(0)?, uuid_column(row, 1)?))
        })
        .optional()?)
}

pub(super) fn uuid_column(row: &Row<'_>, index: usize) -> rusqlite::Result<Uuid> {
    let raw = row.get_ref(index)?.as_str()?;
    Uuid::parse_str(raw).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(
            index,
            rusqlite::types::Type::Text,
            Box::new(error),
        )
    })
}

pub(super) fn optional_uuid_column(row: &Row<'_>, index: usize) -> rusqlite::Result<Option<Uuid>> {
    if row.get_ref(index)?.data_type() == rusqlite::types::Type::Null {
        return Ok(None);
    }
    uuid_column(row, index).map(Some)
}

// Queries supplying source information share this field order.
pub(super) fn source(row: &Row<'_>, offset: usize) -> rusqlite::Result<Source> {
    Ok(Source {
        posting: Posting {
            event_id: uuid_column(row, offset)?,
            reference: row.get(offset + 1)?,
            revision: row.get::<_, i64>(offset + 2)?.to_string(),
        },
        event_revision: row.get::<_, i64>(offset + 3)?.to_string(),
        business_date: row.get(offset + 4)?,
        posted_at_utc: row.get(offset + 5)?,
        reason: row.get(offset + 6)?,
    })
}

pub(super) fn verify_state(db: &Connection) -> Result<()> {
    let inconsistent: bool = db.query_row(
        "SELECT EXISTS (
            SELECT 1 FROM audit_log AS a JOIN posted_events AS e USING (event_id)
            LEFT JOIN opening_inventory_writes AS w USING (revision)
            WHERE e.prefix IN ('OPEN', 'COUNT') AND (
                w.revision IS NULL OR w.line_count <>
                    (SELECT count(*) FROM opening_accounts WHERE revision = a.revision) +
                    (SELECT count(*) FROM inventory_movements WHERE revision = a.revision)
                OR (a.action <> 'post' AND (e.prefix <> 'OPEN' OR a.action <> 'edit'))
                OR ((e.prefix = 'COUNT' OR a.action = 'edit') AND w.line_count <> 1)
            )
        ) OR EXISTS (
            SELECT 1 FROM opening_inventory_writes AS w JOIN audit_log AS a USING (revision)
            LEFT JOIN posted_events AS e USING (event_id)
            WHERE e.prefix IS NULL OR e.prefix NOT IN ('OPEN', 'COUNT')
        )",
        [],
        |row| row.get(0),
    )?;
    if inconsistent {
        return Err(Error::InvalidSnapshot);
    }
    accounts::verify_history(db)?;
    customer_corrections::verify(db)?;
    stock::verify_history(db)
}
