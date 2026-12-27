mod photo;
mod rows;
mod save;

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use uuid::Uuid;

use super::Database;
use crate::{
    Error, Result,
    values::{MaterialQuantity, Money},
};

pub use photo::Photograph;

const CARTON_UNIT_ID: Uuid = uuid::uuid!("00000000-0000-4000-8000-000000000001");
const BOXED_CARTON_ID: Uuid = uuid::uuid!("00000000-0000-4000-8000-000000000002");
const LOOSE_CARTON_ID: Uuid = uuid::uuid!("00000000-0000-4000-8000-000000000003");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum MasterKind {
    Unit,
    Material,
    Article,
    Colour,
    Location,
    Customer,
    Branch,
    Phone,
    CustomerPrice,
    Supplier,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum PackingMode {
    #[default]
    Boxed,
    Loose,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Region {
    East,
    West,
    Others,
    #[default]
    NotGiven,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum SupplierType {
    Business,
    Individual,
    Miscellaneous,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum MasterData {
    Unit {
        name: String,
    },
    Material {
        name: String,
        unit_id: Uuid,
        minimum_stock: MaterialQuantity,
    },
    Article {
        article_number: String,
        size_range: String,
        production_cost: Money,
        selling_price: Money,
        packing_mode: Option<PackingMode>,
    },
    Colour {
        article_id: Uuid,
        name: String,
        production_cost: Option<Money>,
    },
    Location {
        name: String,
        region: Option<Region>,
    },
    Customer {
        name: String,
        pan: String,
        collection_location_id: Uuid,
    },
    Branch {
        customer_id: Uuid,
        name: String,
        location_id: Uuid,
        address: Option<String>,
    },
    Phone {
        customer_id: Uuid,
        phone: String,
    },
    CustomerPrice {
        customer_id: Uuid,
        article_id: Uuid,
        selling_price: Money,
    },
    Supplier {
        name: String,
        supplier_type: SupplierType,
        pan: Option<String>,
        phone: Option<String>,
        contact_details: Option<String>,
        location_id: Option<Uuid>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Packing {
    pub pairs_per_carton: u32,
    pub carton_material_id: Uuid,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MasterRecord {
    pub id: Uuid,
    pub revision: String,
    pub archived: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub photo_id: Option<Uuid>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub packing: Option<Packing>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub carton_mode: Option<PackingMode>,
    #[serde(flatten)]
    pub data: MasterData,
}

impl MasterRecord {
    fn is_fixed_supply(&self) -> bool {
        self.id == CARTON_UNIT_ID || self.carton_mode.is_some()
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MasterList {
    pub kind: MasterKind,
    #[serde(default)]
    pub include_archived: bool,
    pub parent_id: Option<Uuid>,
}

#[derive(Deserialize, Serialize)]
#[serde(
    tag = "operation",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum PhotoChange {
    Remove,
    Replace { png_base64: String },
}

#[derive(Deserialize, Serialize)]
#[serde(
    tag = "operation",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum MasterChange {
    Create {
        data: MasterData,
        photo: Option<PhotoChange>,
    },
    Update {
        id: Uuid,
        expected_revision: String,
        data: MasterData,
        photo: Option<PhotoChange>,
    },
    Archive {
        id: Uuid,
        expected_revision: String,
    },
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MasterWrite {
    pub request_id: Uuid,
    pub change: MasterChange,
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MasterAction {
    Create,
    Update,
    Archive,
}

impl MasterAction {
    fn sql(&self) -> &'static str {
        match self {
            Self::Create => "master_create",
            Self::Update => "master_update",
            Self::Archive => "master_archive",
        }
    }

    fn parse(value: &str) -> Result<Self> {
        match value {
            "master_create" => Ok(Self::Create),
            "master_update" => Ok(Self::Update),
            "master_archive" => Ok(Self::Archive),
            _ => Err(Error::Storage),
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MasterHistory {
    pub action: MasterAction,
    pub at_utc: String,
    pub previous: Option<MasterRecord>,
    pub record: MasterRecord,
}

impl Database {
    pub fn read_master(&self, id: Uuid) -> Result<MasterRecord> {
        let connection = self.connection()?;
        rows::read(&connection, id)
    }

    pub fn list_master(&self, input: MasterList) -> Result<Vec<MasterRecord>> {
        let connection = self.connection()?;
        rows::list(&connection, input)
    }

    pub fn master_history(&self, id: Uuid) -> Result<Vec<MasterHistory>> {
        let connection = self.connection()?;
        rows::kind(&connection, id)?;
        let mut query = connection.prepare(
            "SELECT a.action, w.posted_at_utc, a.master_previous, a.master_record
             FROM audit_log AS a JOIN write_requests AS w USING (revision)
             WHERE a.master_id = ?1 ORDER BY a.revision DESC",
        )?;
        let records = query.query_map([id.to_string()], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get(1)?,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, String>(3)?,
            ))
        })?;
        records
            .map(|row| {
                let (action, at_utc, previous, record) = row?;
                Ok(MasterHistory {
                    action: MasterAction::parse(&action)?,
                    at_utc,
                    previous: previous.as_deref().map(serde_json::from_str).transpose()?,
                    record: serde_json::from_str(&record)?,
                })
            })
            .collect()
    }

    pub fn write_master(&self, request: &MasterWrite) -> Result<MasterRecord> {
        let photo = match &request.change {
            MasterChange::Create { photo, .. } | MasterChange::Update { photo, .. } => photo,
            MasterChange::Archive { .. } => &None,
        };
        // Bound the payload before the common write boundary fingerprints the request.
        photo::check_input(photo.as_ref())?;
        self.write_and_read(request.request_id, &("master", request), OffsetDateTime::now_utc, |tx, revision, _| {
            let (id, action, previous) = match &request.change {
                MasterChange::Create { data, photo } => {
                    let id = Uuid::new_v4();
                    tx.execute(
                        "INSERT INTO master_entities (id, kind, revision) VALUES (?1, ?2, ?3)",
                        params![id.to_string(), data.kind().key(), revision],
                    )?;
                    save::data(tx, id, data, photo.as_ref(), None)?;
                    (id, MasterAction::Create, None)
                }
                MasterChange::Update { id, expected_revision, data, photo } => {
                    let current = editable(tx, *id, expected_revision)?;
                    if current.data.kind() != data.kind() {
                        return Err(Error::InvalidInput("The record type cannot be changed."));
                    }
                    save::data(tx, *id, data, photo.as_ref(), Some(&current))?;
                    advance(tx, *id, revision, false)?;
                    (*id, MasterAction::Update, Some(current))
                }
                MasterChange::Archive { id, expected_revision } => {
                    let current = editable(tx, *id, expected_revision)?;
                    if current.is_fixed_supply() {
                        return Err(Error::InvalidInput("The built-in carton supplies and their unit must remain available."));
                    }
                    advance(tx, *id, revision, true)?;
                    (*id, MasterAction::Archive, Some(current))
                }
            };
            let record = rows::read(tx, id)?;
            tx.execute(
                "INSERT INTO audit_log (revision, action, master_id, master_record, master_previous, master_photo_id)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    revision, action.sql(), id.to_string(), serde_json::to_string(&record)?,
                    previous.as_ref().map(serde_json::to_string).transpose()?,
                    record.photo_id.map(|id| id.to_string()),
                ],
            )?;
            Ok(())
        }, |conn, revision| {
            // The audit snapshot gives replays the original response even after later edits.
            let record: String = conn.query_row(
                "SELECT master_record FROM audit_log WHERE revision = ?1",
                [revision],
                |row| row.get(0),
            )?;
            Ok(serde_json::from_str(&record)?)
        })
    }
}

fn editable(connection: &Connection, id: Uuid, expected: &str) -> Result<MasterRecord> {
    if !expected
        .parse::<i64>()
        .is_ok_and(|value| value >= 0 && value.to_string() == expected)
    {
        return Err(Error::InvalidInput("Use a valid master record revision."));
    }
    let current = rows::read(connection, id)?;
    if current.revision != expected {
        return Err(Error::StaleRevision);
    }
    if current.archived {
        return Err(Error::MasterUnavailable);
    }
    Ok(current)
}

fn advance(connection: &Connection, id: Uuid, revision: i64, archived: bool) -> Result<()> {
    connection.execute(
        "UPDATE master_entities SET revision = ?2, archived = ?3 WHERE id = ?1",
        params![id.to_string(), revision, archived],
    )?;
    Ok(())
}

fn check_link(connection: &Connection, id: Uuid, kind: MasterKind, unchanged: bool) -> Result<()> {
    let archived = connection
        .query_row(
            "SELECT archived FROM master_entities WHERE id = ?1 AND kind = ?2",
            params![id.to_string(), kind.key()],
            |row| row.get::<_, bool>(0),
        )
        .optional()?;
    match archived {
        Some(false) => Ok(()),
        Some(true) if unchanged => Ok(()),
        _ => Err(Error::MasterUnavailable),
    }
}

impl MasterData {
    pub fn kind(&self) -> MasterKind {
        match self {
            Self::Unit { .. } => MasterKind::Unit,
            Self::Material { .. } => MasterKind::Material,
            Self::Article { .. } => MasterKind::Article,
            Self::Colour { .. } => MasterKind::Colour,
            Self::Location { .. } => MasterKind::Location,
            Self::Customer { .. } => MasterKind::Customer,
            Self::Branch { .. } => MasterKind::Branch,
            Self::Phone { .. } => MasterKind::Phone,
            Self::CustomerPrice { .. } => MasterKind::CustomerPrice,
            Self::Supplier { .. } => MasterKind::Supplier,
        }
    }
}

pub(super) fn verify_state(connection: &Connection) -> Result<()> {
    let valid: bool = connection.query_row(
        "SELECT (SELECT count(*) FROM master_entities) =
            (SELECT count(*) FROM material_units) + (SELECT count(*) FROM materials)
            + (SELECT count(*) FROM articles) + (SELECT count(*) FROM article_colours)
            + (SELECT count(*) FROM locations) + (SELECT count(*) FROM customers)
            + (SELECT count(*) FROM customer_branches) + (SELECT count(*) FROM customer_phones)
            + (SELECT count(*) FROM customer_article_prices) + (SELECT count(*) FROM suppliers)
         AND NOT EXISTS (
            SELECT 1 FROM master_entities AS e
            WHERE e.revision IS NOT (SELECT max(a.revision) FROM audit_log AS a WHERE a.master_id = e.id)
                OR (e.revision IS NOT NULL AND NOT EXISTS (
                    SELECT 1 FROM audit_log AS a
                    WHERE a.revision = e.revision
                        AND json_extract(a.master_record, '$.kind') IS e.kind
                        AND json_extract(a.master_record, '$.archived') IS e.archived
                ))
         )
         AND NOT EXISTS (
            SELECT 1 FROM master_photos AS p
            WHERE NOT EXISTS (SELECT 1 FROM audit_log AS a WHERE a.master_photo_id = p.id)
         )",
        [],
        |row| row.get(0),
    )?;
    if !valid {
        return Err(Error::InvalidSnapshot);
    }
    for id in [CARTON_UNIT_ID, BOXED_CARTON_ID, LOOSE_CARTON_ID] {
        let record = rows::read(connection, id).map_err(|_| Error::InvalidSnapshot)?;
        if record.archived || (record.revision == "0" && Some(record) != baseline(id)) {
            return Err(Error::InvalidSnapshot);
        }
    }
    verify_history(connection)?;
    rows::verify_search_keys(connection)?;
    photo::verify_digests(connection)
}

// These three records are created by migration 0003 without an application revision.
fn baseline(id: Uuid) -> Option<MasterRecord> {
    let carton = match id {
        CARTON_UNIT_ID => None,
        BOXED_CARTON_ID => Some((PackingMode::Boxed, "Boxed big carton")),
        LOOSE_CARTON_ID => Some((PackingMode::Loose, "Loose big carton")),
        _ => return None,
    };
    let data = match carton {
        Some((_, name)) => MasterData::Material {
            name: name.into(),
            unit_id: CARTON_UNIT_ID,
            minimum_stock: MaterialQuantity::from_millionths(0),
        },
        None => MasterData::Unit {
            name: "carton".into(),
        },
    };
    Some(MasterRecord {
        id,
        revision: "0".into(),
        archived: false,
        photo_id: None,
        packing: None,
        carton_mode: carton.map(|(mode, _)| mode),
        data,
    })
}

fn verify_history(connection: &Connection) -> Result<()> {
    let mut query = connection.prepare(
        "SELECT a.master_id, a.master_previous, a.master_record, a.revision = e.revision
         FROM audit_log AS a JOIN master_entities AS e ON e.id = a.master_id
         ORDER BY a.master_id, a.revision",
    )?;
    let mut entries = query.query([])?;
    let mut prior: Option<MasterRecord> = None;
    while let Some(entry) = entries.next()? {
        let id = Uuid::parse_str(
            entry
                .get_ref(0)?
                .as_str()
                .map_err(|_| Error::InvalidSnapshot)?,
        )
        .map_err(|_| Error::InvalidSnapshot)?;
        let previous: Option<MasterRecord> = entry
            .get::<_, Option<String>>(1)?
            .as_deref()
            .map(serde_json::from_str)
            .transpose()
            .map_err(|_| Error::InvalidSnapshot)?;
        let current: MasterRecord = serde_json::from_str(&entry.get::<_, String>(2)?)
            .map_err(|_| Error::InvalidSnapshot)?;

        let expected = prior
            .take()
            .filter(|record| record.id == id)
            .or_else(|| baseline(id));
        if current.id != id || previous != expected {
            return Err(Error::InvalidSnapshot);
        }
        if let Some(previous) = previous
            && (previous.archived
                || previous.data.kind() != current.data.kind()
                || previous.packing != current.packing
                || previous.carton_mode != current.carton_mode
                || (current.archived
                    && (previous.data != current.data || previous.photo_id != current.photo_id)))
        {
            return Err(Error::InvalidSnapshot);
        }
        if entry.get::<_, bool>(3)? && rows::read(connection, id)? != current {
            return Err(Error::InvalidSnapshot);
        }
        prior = Some(current);
    }
    Ok(())
}
