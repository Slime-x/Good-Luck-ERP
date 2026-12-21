use std::collections::HashMap;

use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{
    Error, Result,
    db::opening_inventory::{
        FinishedBalance, InventoryTarget, InventoryWindow, MaterialStockLevel, stock, uuid_column,
    },
};

use super::{ReportBounds, ReportPeriod};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FinishedVariant {
    pub article_id: Uuid,
    pub article_number: String,
    pub colour_id: Uuid,
    pub colour_name: String,
    pub archived: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MaterialIdentity {
    pub name: String,
    pub unit_name: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FinishedStockRow {
    pub variant: FinishedVariant,
    pub balance: FinishedBalance,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MaterialStockRow {
    pub material: MaterialIdentity,
    pub level: MaterialStockLevel,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InventoryReportQuery {
    pub target: InventoryReportTarget,
    pub period: ReportPeriod,
}

#[derive(Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum InventoryReportTarget {
    Article {
        article_id: Uuid,
        colour_id: Option<Uuid>,
    },
    Material {
        material_id: Uuid,
    },
}

#[derive(Debug, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum InventoryReport {
    Article {
        article_id: Uuid,
        article_number: String,
        variants: Vec<ArticleMovementWindow>,
    },
    Material {
        material: MaterialIdentity,
        window: Box<InventoryWindow>,
    },
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArticleMovementWindow {
    pub variant: FinishedVariant,
    pub window: InventoryWindow,
}

const VARIANTS: &str = "SELECT a.id, a.article_number, c.id, c.name, ea.archived OR ec.archived
     FROM article_colours AS c JOIN articles AS a ON a.id = c.article_id
     JOIN master_entities AS ea ON ea.id = a.id
     JOIN master_entities AS ec ON ec.id = c.id";
const MATERIALS: &str =
    "SELECT m.id, m.name, u.name FROM materials AS m JOIN material_units AS u ON u.id = m.unit_id";

fn variant(row: &Row<'_>) -> rusqlite::Result<FinishedVariant> {
    Ok(FinishedVariant {
        article_id: uuid_column(row, 0)?,
        article_number: row.get(1)?,
        colour_id: uuid_column(row, 2)?,
        colour_name: row.get(3)?,
        archived: row.get(4)?,
    })
}

fn material(row: &Row<'_>) -> rusqlite::Result<MaterialIdentity> {
    Ok(MaterialIdentity {
        name: row.get(1)?,
        unit_name: row.get(2)?,
    })
}

pub(super) fn finished_stock(db: &Connection) -> Result<Vec<FinishedStockRow>> {
    let mut query = db.prepare(&format!(
        "{VARIANTS} ORDER BY a.number_key, c.name_key, c.id"
    ))?;
    query
        .query_map([], variant)?
        .map(|row| {
            let variant = row?;
            let balance = stock::finished_balance(db, variant.colour_id)?;
            Ok(FinishedStockRow { variant, balance })
        })
        .collect()
}

pub(super) fn material_stock(db: &Connection) -> Result<Vec<MaterialStockRow>> {
    let mut query = db.prepare(MATERIALS)?;
    let mut names = query
        .query_map([], |row| Ok((uuid_column(row, 0)?, material(row)?)))?
        .collect::<rusqlite::Result<HashMap<_, _>>>()?;
    stock::levels(db)?
        .into_iter()
        .map(|level| {
            let material = names.remove(&level.material_id).ok_or(Error::Storage)?;
            Ok(MaterialStockRow { material, level })
        })
        .collect()
}

pub(super) fn ledger(
    db: &Connection,
    target: InventoryReportTarget,
    bounds: &ReportBounds,
) -> Result<InventoryReport> {
    match target {
        InventoryReportTarget::Article {
            article_id,
            colour_id,
        } => {
            let article_key = article_id.to_string();
            let article_number = db
                .query_row(
                    "SELECT article_number FROM articles WHERE id = ?1",
                    [&article_key],
                    |row| row.get(0),
                )
                .optional()?
                .ok_or(Error::InvalidInput("Choose an existing article."))?;
            let mut query = db.prepare(&format!(
                "{VARIANTS} WHERE a.id = ?1 AND (?2 IS NULL OR c.id = ?2) ORDER BY c.name_key, c.id"
            ))?;
            let variants = query
                .query_map(
                    params![article_key, colour_id.map(|id| id.to_string())],
                    variant,
                )?
                .map(|row| {
                    let variant = row?;
                    let window = stock::read_window(
                        db,
                        InventoryTarget::Finished {
                            colour_id: variant.colour_id,
                        },
                        bounds.from_date,
                        bounds.through_date,
                    )?;
                    Ok(ArticleMovementWindow { variant, window })
                })
                .collect::<Result<Vec<_>>>()?;
            if colour_id.is_some() && variants.is_empty() {
                return Err(Error::InvalidInput("Choose a colour for this article."));
            }
            Ok(InventoryReport::Article {
                article_id,
                article_number,
                variants,
            })
        }
        InventoryReportTarget::Material { material_id } => {
            let material = db
                .query_row(
                    &format!("{MATERIALS} WHERE m.id = ?1"),
                    [material_id.to_string()],
                    material,
                )
                .optional()?
                .ok_or(Error::InvalidInput("Choose an existing material."))?;
            let window = stock::read_window(
                db,
                InventoryTarget::Material { material_id },
                bounds.from_date,
                bounds.through_date,
            )?;
            Ok(InventoryReport::Material {
                material,
                window: Box::new(window),
            })
        }
    }
}
