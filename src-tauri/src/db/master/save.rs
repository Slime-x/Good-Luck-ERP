use rusqlite::{Connection, params};
use uuid::Uuid;

use super::{
    CARTON_UNIT_ID, MasterData, MasterKind, MasterRecord, PackingMode, PhotoChange, check_link,
    photo,
};
use crate::{Error, Result};

pub(super) fn data(
    db: &Connection,
    id: Uuid,
    input: &MasterData,
    photo_change: Option<&PhotoChange>,
    current: Option<&MasterRecord>,
) -> Result<()> {
    if photo_change.is_some()
        && !matches!(
            input,
            MasterData::Article { .. } | MasterData::Colour { .. }
        )
    {
        return Err(Error::InvalidInput(
            "Only articles and colours can have a photograph.",
        ));
    }
    let previous = current.map(|record| &record.data);
    let id_text = id.to_string();
    let result = match input {
        MasterData::Unit { name } => {
            let (name, key) = keyed_text(name, 80, "Enter a unit name of 1 to 80 characters.")?;
            if id == CARTON_UNIT_ID && name != "carton" {
                return Err(Error::InvalidInput("The built-in carton unit is fixed."));
            }
            db.execute(
                "INSERT INTO material_units (id, name, name_key) VALUES (?1, ?2, ?3)
                 ON CONFLICT(id) DO UPDATE SET name = excluded.name, name_key = excluded.name_key",
                params![id_text, name, key],
            )
        }
        MasterData::Material {
            name,
            unit_id,
            minimum_stock,
        } => {
            let name = name_text(name)?;
            let minimum_stock = minimum_stock.nonnegative()?.millionths();
            let mode = current.and_then(|record| record.carton_mode);
            if mode.is_some() && *unit_id != CARTON_UNIT_ID {
                return Err(Error::InvalidInput(
                    "A built-in big carton is measured in cartons.",
                ));
            }
            let unchanged = matches!(previous, Some(MasterData::Material { unit_id: old, .. }) if old == unit_id);
            let material_transactions = if crate::db::migration::version(db)? >= 12 {
                "OR EXISTS (SELECT 1 FROM material_transaction_lines WHERE material_id = ?1)"
            } else {
                ""
            };
            if previous.is_some()
                && !unchanged
                && db.query_row(
                    &format!("SELECT EXISTS (SELECT 1 FROM inventory_movements WHERE target_id = ?1) {material_transactions}"),
                    [&id_text],
                    |row| row.get::<_, bool>(0),
                )?
            {
                return Err(Error::InvalidInput(
                    "The unit is fixed after this material has an inventory movement.",
                ));
            }
            check_link(db, *unit_id, MasterKind::Unit, unchanged)?;
            db.execute(
                "INSERT INTO materials (id, name, unit_id, minimum_stock_millionths, carton_mode)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(id) DO UPDATE SET name = excluded.name,
                    unit_id = excluded.unit_id, minimum_stock_millionths = excluded.minimum_stock_millionths",
                params![id_text, name, unit_id.to_string(), minimum_stock, mode.map(PackingMode::key)],
            )
        }
        MasterData::Article {
            article_number,
            size_range,
            production_cost,
            selling_price,
            packing_mode,
        } => {
            let (number, key) = keyed_text(
                article_number,
                80,
                "Enter an article number of 1 to 80 characters.",
            )?;
            let size_range =
                required_text(size_range, 80, "Enter a size range of 1 to 80 characters.")?;
            let cost = production_cost.nonnegative()?.paisa();
            let price = selling_price.nonnegative()?.paisa();
            let old_mode = match previous {
                Some(MasterData::Article { packing_mode, .. }) => *packing_mode,
                _ => None,
            };
            let mode = packing_mode.or(old_mode).unwrap_or_default();
            if old_mode.is_some_and(|old| old != mode) {
                return Err(Error::InvalidInput(
                    "The article's packing mode is fixed after creation.",
                ));
            }
            let carton_id: String = db.query_row(
                "SELECT id FROM materials WHERE carton_mode = ?1",
                [mode.key()],
                |row| row.get(0),
            )?;
            let photo_id = photo::apply(db, photo_change, current)?;
            db.execute(
                "INSERT INTO articles (id, article_number, number_key, size_range, production_cost_paisa,
                                       selling_price_paisa, packing_mode, carton_material_id, photo_id)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
                 ON CONFLICT(id) DO UPDATE SET article_number = excluded.article_number,
                    number_key = excluded.number_key, size_range = excluded.size_range,
                    production_cost_paisa = excluded.production_cost_paisa,
                    selling_price_paisa = excluded.selling_price_paisa, photo_id = excluded.photo_id",
                params![id_text, number, key, size_range, cost, price, mode.key(), carton_id, photo_id],
            )
        }
        MasterData::Colour {
            article_id,
            name,
            production_cost,
        } => {
            let (name, key) = keyed_text(name, 80, "Enter a colour name of 1 to 80 characters.")?;
            let cost = production_cost
                .map(|cost| cost.nonnegative().map(|cost| cost.paisa()))
                .transpose()?;
            if let Some(MasterData::Colour {
                article_id: old, ..
            }) = previous
            {
                fixed(*old, *article_id)?;
            }
            check_link(db, *article_id, MasterKind::Article, false)?;
            let photo_id = photo::apply(db, photo_change, current)?;
            db.execute(
                "INSERT INTO article_colours (id, article_id, name, name_key, production_cost_paisa, photo_id)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(id) DO UPDATE SET name = excluded.name, name_key = excluded.name_key,
                    production_cost_paisa = excluded.production_cost_paisa, photo_id = excluded.photo_id",
                params![id_text, article_id.to_string(), name, key, cost, photo_id],
            )
        }
        MasterData::Location { name, region } => {
            let (name, key) =
                keyed_text(name, 160, "Enter a location name of 1 to 160 characters.")?;
            let old_region = match previous {
                Some(MasterData::Location { region, .. }) => *region,
                _ => None,
            };
            let region = region.or(old_region).unwrap_or_default();
            db.execute(
                "INSERT INTO locations (id, name, name_key, region) VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(id) DO UPDATE SET name = excluded.name, name_key = excluded.name_key,
                    region = excluded.region",
                params![id_text, name, key, region.key()],
            )
        }
        MasterData::Customer {
            name,
            pan,
            collection_location_id,
        } => {
            let name = name_text(name)?;
            if pan.len() != 9 || !pan.bytes().all(|byte| byte.is_ascii_digit()) {
                return Err(Error::InvalidInput(
                    "Enter exactly nine digits for the customer PAN.",
                ));
            }
            let unchanged = matches!(previous, Some(MasterData::Customer { collection_location_id: old, .. })
                if old == collection_location_id);
            check_link(db, *collection_location_id, MasterKind::Location, unchanged)?;
            db.execute(
                "INSERT INTO customers (id, name, pan, collection_location_id) VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(id) DO UPDATE SET name = excluded.name, pan = excluded.pan,
                    collection_location_id = excluded.collection_location_id",
                params![id_text, name, pan, collection_location_id.to_string()],
            )
        }
        MasterData::Branch {
            customer_id,
            name,
            location_id,
            address,
        } => {
            let name = name_text(name)?;
            let address = optional_text(
                address.as_deref(),
                500,
                "Enter an address of at most 500 characters.",
            )?;
            let unchanged = if let Some(MasterData::Branch {
                customer_id: old,
                location_id: old_location,
                ..
            }) = previous
            {
                fixed(*old, *customer_id)?;
                old_location == location_id
            } else {
                false
            };
            check_link(db, *customer_id, MasterKind::Customer, false)?;
            check_link(db, *location_id, MasterKind::Location, unchanged)?;
            db.execute(
                "INSERT INTO customer_branches (id, customer_id, name, location_id, address)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(id) DO UPDATE SET name = excluded.name, location_id = excluded.location_id,
                    address = excluded.address",
                params![id_text, customer_id.to_string(), name, location_id.to_string(), address],
            )
        }
        MasterData::Phone { customer_id, phone } => {
            let phone = required_text(phone, 80, "Enter a phone number of 1 to 80 characters.")?;
            if let Some(MasterData::Phone {
                customer_id: old, ..
            }) = previous
            {
                fixed(*old, *customer_id)?;
            }
            check_link(db, *customer_id, MasterKind::Customer, false)?;
            db.execute(
                "INSERT INTO customer_phones (id, customer_id, phone) VALUES (?1, ?2, ?3)
                 ON CONFLICT(id) DO UPDATE SET phone = excluded.phone",
                params![id_text, customer_id.to_string(), phone],
            )
        }
        MasterData::CustomerPrice {
            customer_id,
            article_id,
            selling_price,
        } => {
            let price = selling_price.nonnegative()?.paisa();
            if let Some(MasterData::CustomerPrice {
                customer_id: old_customer,
                article_id: old_article,
                ..
            }) = previous
            {
                fixed(*old_customer, *customer_id)?;
                fixed(*old_article, *article_id)?;
            }
            check_link(db, *customer_id, MasterKind::Customer, false)?;
            check_link(db, *article_id, MasterKind::Article, false)?;
            db.execute(
                "INSERT INTO customer_article_prices (id, customer_id, article_id, selling_price_paisa)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(id) DO UPDATE SET selling_price_paisa = excluded.selling_price_paisa",
                params![id_text, customer_id.to_string(), article_id.to_string(), price],
            )
        }
        MasterData::Supplier {
            name,
            supplier_type,
            pan,
            phone,
            contact_details,
            location_id,
        } => {
            let name = name_text(name)?;
            let pan = optional_text(
                pan.as_deref(),
                80,
                "Enter a supplier PAN of at most 80 characters.",
            )?;
            let phone = optional_text(
                phone.as_deref(),
                80,
                "Enter a phone number of at most 80 characters.",
            )?;
            let contact = optional_text(
                contact_details.as_deref(),
                500,
                "Enter contact details of at most 500 characters.",
            )?;
            if let Some(location) = location_id {
                let unchanged = matches!(previous, Some(MasterData::Supplier { location_id: old, .. }) if old == location_id);
                check_link(db, *location, MasterKind::Location, unchanged)?;
            }
            db.execute(
                "INSERT INTO suppliers (id, name, supplier_type, pan, phone, contact_details, location_id)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                 ON CONFLICT(id) DO UPDATE SET name = excluded.name, supplier_type = excluded.supplier_type,
                    pan = excluded.pan, phone = excluded.phone, contact_details = excluded.contact_details,
                    location_id = excluded.location_id",
                params![id_text, name, supplier_type.key(), pan, phone, contact, location_id.map(|id| id.to_string())],
            )
        }
    };
    result.map_err(|error| map_write_error(error, input.kind()))?;
    Ok(())
}

fn map_write_error(error: rusqlite::Error, kind: MasterKind) -> Error {
    if let rusqlite::Error::SqliteFailure(code, message) = &error {
        if code.extended_code == rusqlite::ffi::SQLITE_CONSTRAINT_UNIQUE {
            let message = match kind {
                MasterKind::Unit => "That material unit already exists.",
                MasterKind::Article => "That article number already exists.",
                MasterKind::Colour => "That colour already exists for this article.",
                MasterKind::Location => "That location already exists.",
                MasterKind::Customer => "That customer PAN already exists.",
                _ => return error.into(),
            };
            return Error::MasterDuplicate(message);
        }
        if code.extended_code == rusqlite::ffi::SQLITE_CONSTRAINT_TRIGGER
            && message.as_deref() == Some("active customer article price already exists")
        {
            return Error::MasterDuplicate("This customer already has a price for that article.");
        }
    }
    error.into()
}

fn fixed(previous: Uuid, proposed: Uuid) -> Result<()> {
    if previous != proposed {
        return Err(Error::InvalidInput(
            "The record's parent cannot be changed.",
        ));
    }
    Ok(())
}

fn name_text(input: &str) -> Result<&str> {
    required_text(input, 160, "Enter a name of 1 to 160 characters.")
}

fn required_text<'a>(input: &'a str, max: usize, error: &'static str) -> Result<&'a str> {
    let value = input.trim();
    if value.is_empty() || value.chars().count() > max || value.chars().any(char::is_control) {
        return Err(Error::InvalidInput(error));
    }
    Ok(value)
}

fn keyed_text(input: &str, max: usize, error: &'static str) -> Result<(String, String)> {
    let (clean, key) = normalized_name(input);
    required_text(&clean, max, error)?;
    Ok((clean, key))
}

pub(super) fn normalized_name(input: &str) -> (String, String) {
    let clean = input.split_whitespace().collect::<Vec<_>>().join(" ");
    let key = clean.chars().flat_map(char::to_lowercase).collect();
    (clean, key)
}

fn optional_text<'a>(
    input: Option<&'a str>,
    max: usize,
    error: &'static str,
) -> Result<Option<&'a str>> {
    input
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(|value| required_text(value, max, error))
        .transpose()
}
