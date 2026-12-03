use rusqlite::{Connection, OptionalExtension, Row, params, types::Type};
use uuid::Uuid;

use super::{
    MasterData, MasterKind, MasterList, MasterRecord, Packing, PackingMode, Region, SupplierType,
};
use crate::{
    Error, Result,
    values::{MaterialQuantity, Money},
};

impl MasterKind {
    const ALL: [Self; 10] = [
        Self::Unit,
        Self::Material,
        Self::Article,
        Self::Colour,
        Self::Location,
        Self::Customer,
        Self::Branch,
        Self::Phone,
        Self::CustomerPrice,
        Self::Supplier,
    ];

    pub(super) fn key(self) -> &'static str {
        match self {
            Self::Unit => "unit",
            Self::Material => "material",
            Self::Article => "article",
            Self::Colour => "colour",
            Self::Location => "location",
            Self::Customer => "customer",
            Self::Branch => "branch",
            Self::Phone => "phone",
            Self::CustomerPrice => "customerPrice",
            Self::Supplier => "supplier",
        }
    }

    fn query(self) -> String {
        let (table, fields) = match self {
            Self::Unit => ("material_units", "d.name"),
            Self::Material => ("materials", "d.name, d.unit_id, d.minimum_stock_millionths, d.carton_mode"),
            Self::Article => ("articles", "d.article_number, d.size_range, d.production_cost_paisa,
                d.selling_price_paisa, d.packing_mode, d.pairs_per_carton, d.carton_material_id, d.photo_id"),
            Self::Colour => ("article_colours", "d.article_id, d.name, d.production_cost_paisa, d.photo_id"),
            Self::Location => ("locations", "d.name, d.region"),
            Self::Customer => ("customers", "d.name, d.pan, d.collection_location_id"),
            Self::Branch => ("customer_branches", "d.customer_id, d.name, d.location_id, d.address"),
            Self::Phone => ("customer_phones", "d.customer_id, d.phone"),
            Self::CustomerPrice => ("customer_article_prices", "d.customer_id, d.article_id, d.selling_price_paisa"),
            Self::Supplier => ("suppliers", "d.name, d.supplier_type, d.pan, d.phone, d.contact_details, d.location_id"),
        };
        // Both SQL fragments are fixed by the Rust enum.
        format!(
            "SELECT e.id, coalesce(e.revision, 0), e.archived, {fields}
                 FROM master_entities AS e JOIN {table} AS d ON d.id = e.id"
        )
    }

    fn parent_field(self) -> Option<&'static str> {
        match self {
            Self::Colour => Some("d.article_id"),
            Self::Branch | Self::Phone | Self::CustomerPrice => Some("d.customer_id"),
            _ => None,
        }
    }

    fn decode(self, row: &Row<'_>) -> rusqlite::Result<MasterRecord> {
        let mut photo_id = None;
        let mut packing = None;
        let mut carton_mode = None;
        let data = match self {
            Self::Unit => MasterData::Unit { name: row.get(3)? },
            Self::Material => {
                carton_mode = row
                    .get::<_, Option<String>>(6)?
                    .as_deref()
                    .map(PackingMode::parse)
                    .transpose()?;
                MasterData::Material {
                    name: row.get(3)?,
                    unit_id: id(row, 4)?,
                    minimum_stock: MaterialQuantity::from_millionths(row.get(5)?),
                }
            }
            Self::Article => {
                packing = Some(Packing {
                    pairs_per_carton: row.get(8)?,
                    carton_material_id: id(row, 9)?,
                });
                photo_id = optional_id(row, 10)?;
                MasterData::Article {
                    article_number: row.get(3)?,
                    size_range: row.get(4)?,
                    production_cost: Money::from_paisa(row.get(5)?),
                    selling_price: Money::from_paisa(row.get(6)?),
                    packing_mode: Some(PackingMode::parse(&row.get::<_, String>(7)?)?),
                }
            }
            Self::Colour => {
                photo_id = optional_id(row, 6)?;
                MasterData::Colour {
                    article_id: id(row, 3)?,
                    name: row.get(4)?,
                    production_cost: row.get::<_, Option<i64>>(5)?.map(Money::from_paisa),
                }
            }
            Self::Location => MasterData::Location {
                name: row.get(3)?,
                region: Some(Region::parse(&row.get::<_, String>(4)?)?),
            },
            Self::Customer => MasterData::Customer {
                name: row.get(3)?,
                pan: row.get(4)?,
                collection_location_id: id(row, 5)?,
            },
            Self::Branch => MasterData::Branch {
                customer_id: id(row, 3)?,
                name: row.get(4)?,
                location_id: id(row, 5)?,
                address: row.get(6)?,
            },
            Self::Phone => MasterData::Phone {
                customer_id: id(row, 3)?,
                phone: row.get(4)?,
            },
            Self::CustomerPrice => MasterData::CustomerPrice {
                customer_id: id(row, 3)?,
                article_id: id(row, 4)?,
                selling_price: Money::from_paisa(row.get(5)?),
            },
            Self::Supplier => MasterData::Supplier {
                name: row.get(3)?,
                supplier_type: SupplierType::parse(&row.get::<_, String>(4)?)?,
                pan: row.get(5)?,
                phone: row.get(6)?,
                contact_details: row.get(7)?,
                location_id: optional_id(row, 8)?,
            },
        };
        Ok(MasterRecord {
            id: id(row, 0)?,
            revision: row.get::<_, i64>(1)?.to_string(),
            archived: row.get(2)?,
            data,
            photo_id,
            packing,
            carton_mode,
        })
    }
}

pub(super) fn kind(connection: &Connection, id: Uuid) -> Result<MasterKind> {
    let key: String = connection
        .prepare_cached("SELECT kind FROM master_entities WHERE id = ?1")?
        .query_row([id.to_string()], |row| row.get(0))
        .optional()?
        .ok_or(Error::MasterUnavailable)?;
    MasterKind::ALL
        .into_iter()
        .find(|kind| kind.key() == key)
        .ok_or(Error::Storage)
}

pub(super) fn read(connection: &Connection, id: Uuid) -> Result<MasterRecord> {
    let kind = kind(connection, id)?;
    Ok(connection
        .prepare_cached(&(kind.query() + " WHERE e.id = ?1"))?
        .query_row([id.to_string()], |row| kind.decode(row))?)
}

pub(super) fn list(connection: &Connection, input: MasterList) -> Result<Vec<MasterRecord>> {
    let kind = input.kind;
    let mut sql = kind.query();
    sql.push_str(" WHERE e.kind = ?1");
    let parent = kind.parent_field();
    if input.parent_id.is_some() {
        let field = parent.ok_or(Error::InvalidInput(
            "This record type has no parent filter.",
        ))?;
        sql.push_str(&format!(" AND {field} = ?2"));
    }
    if !input.include_archived {
        sql.push_str(" AND e.archived = 0");
        if let Some(field) = parent {
            sql.push_str(&format!(
                " AND EXISTS (SELECT 1 FROM master_entities WHERE id = {field} AND archived = 0)"
            ));
        }
        if kind == MasterKind::CustomerPrice {
            sql.push_str(" AND EXISTS (SELECT 1 FROM master_entities WHERE id = d.article_id AND archived = 0)");
        }
    }
    sql.push_str(" ORDER BY e.id");
    let mut statement = connection.prepare(&sql)?;
    let mut data = match input.parent_id {
        Some(id) => statement.query(params![kind.key(), id.to_string()])?,
        None => statement.query([kind.key()])?,
    };
    let mut records = Vec::new();
    while let Some(row) = data.next()? {
        records.push(kind.decode(row)?);
    }
    Ok(records)
}

pub(super) fn verify_search_keys(connection: &Connection) -> Result<()> {
    let mut query = connection.prepare(
        "SELECT article_number, number_key FROM articles
         UNION ALL SELECT name, name_key FROM article_colours
         UNION ALL SELECT name, name_key FROM material_units
         UNION ALL SELECT name, name_key FROM locations",
    )?;
    let mut keys = query.query([])?;
    while let Some(row) = keys.next()? {
        let name: String = row.get(0)?;
        let key: String = row.get(1)?;
        if super::save::normalized_name(&name) != (name, key) {
            return Err(Error::InvalidSnapshot);
        }
    }
    Ok(())
}

fn parse_id(value: &str, index: usize) -> rusqlite::Result<Uuid> {
    Uuid::parse_str(value).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(index, Type::Text, Box::new(error))
    })
}

fn id(row: &Row<'_>, index: usize) -> rusqlite::Result<Uuid> {
    parse_id(&row.get::<_, String>(index)?, index)
}

fn optional_id(row: &Row<'_>, index: usize) -> rusqlite::Result<Option<Uuid>> {
    row.get::<_, Option<String>>(index)?
        .as_deref()
        .map(|value| parse_id(value, index))
        .transpose()
}

impl PackingMode {
    pub(super) fn key(self) -> &'static str {
        match self {
            Self::Boxed => "boxed",
            Self::Loose => "loose",
        }
    }

    fn parse(value: &str) -> rusqlite::Result<Self> {
        match value {
            "boxed" => Ok(Self::Boxed),
            "loose" => Ok(Self::Loose),
            _ => Err(rusqlite::Error::InvalidQuery),
        }
    }
}

impl Region {
    pub(super) fn key(self) -> &'static str {
        match self {
            Self::East => "east",
            Self::West => "west",
            Self::Others => "others",
            Self::NotGiven => "notGiven",
        }
    }

    fn parse(value: &str) -> rusqlite::Result<Self> {
        match value {
            "east" => Ok(Self::East),
            "west" => Ok(Self::West),
            "others" => Ok(Self::Others),
            "notGiven" => Ok(Self::NotGiven),
            _ => Err(rusqlite::Error::InvalidQuery),
        }
    }
}

impl SupplierType {
    pub(super) fn key(self) -> &'static str {
        match self {
            Self::Business => "business",
            Self::Individual => "individual",
            Self::Miscellaneous => "miscellaneous",
        }
    }

    fn parse(value: &str) -> rusqlite::Result<Self> {
        match value {
            "business" => Ok(Self::Business),
            "individual" => Ok(Self::Individual),
            "miscellaneous" => Ok(Self::Miscellaneous),
            _ => Err(rusqlite::Error::InvalidQuery),
        }
    }
}
