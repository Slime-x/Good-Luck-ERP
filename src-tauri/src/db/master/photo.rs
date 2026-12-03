use std::io::Cursor;

use base64::{Engine, engine::general_purpose::STANDARD};
use png::{Decoder, Encoder, Limits, Transformations};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;
use sha2::{Digest, Sha256};
use uuid::Uuid;

use super::{MasterRecord, PhotoChange};
use crate::{Error, Result, db::Database};

const MAX_PNG_BYTES: usize = 8 * 1024 * 1024;
const MAX_EDGE: u32 = 4096;
const MAX_PIXELS: u32 = 8_000_000;
const DECODE_LIMIT: usize = 40 * 1024 * 1024;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Photograph {
    pub id: Uuid,
    pub png_base64: String,
}

impl Database {
    pub fn read_photograph(&self, id: Uuid) -> Result<Photograph> {
        let connection = self.connection()?;
        let png: Vec<u8> = connection
            .query_row(
                "SELECT png FROM master_photos WHERE id = ?1",
                [id.to_string()],
                |row| row.get(0),
            )
            .optional()?
            .ok_or(Error::MasterUnavailable)?;
        Ok(Photograph {
            id,
            png_base64: STANDARD.encode(png),
        })
    }
}

pub(super) fn check_input(change: Option<&PhotoChange>) -> Result<()> {
    if let Some(PhotoChange::Replace { png_base64 }) = change
        && (png_base64.is_empty() || png_base64.len() > MAX_PNG_BYTES.div_ceil(3) * 4)
    {
        return Err(invalid());
    }
    Ok(())
}

pub(super) fn apply(
    connection: &Connection,
    change: Option<&PhotoChange>,
    current: Option<&MasterRecord>,
) -> Result<Option<String>> {
    match change {
        None => Ok(current
            .and_then(|record| record.photo_id)
            .map(|id| id.to_string())),
        Some(PhotoChange::Remove) => Ok(None),
        Some(PhotoChange::Replace { png_base64 }) => {
            let cleaned = normalize(png_base64)?;
            let digest = Sha256::digest(&cleaned);
            let existing = connection
                .query_row(
                    "SELECT id FROM master_photos WHERE digest = ?1",
                    [&digest[..]],
                    |row| row.get(0),
                )
                .optional()?;
            if let Some(id) = existing {
                return Ok(Some(id));
            }
            let id = Uuid::new_v4().to_string();
            connection.execute(
                "INSERT INTO master_photos (id, digest, png) VALUES (?1, ?2, ?3)",
                params![id, &digest[..], cleaned],
            )?;
            Ok(Some(id))
        }
    }
}

pub(super) fn verify_digests(connection: &Connection) -> Result<()> {
    let mut query = connection.prepare("SELECT id, digest, png FROM master_photos")?;
    let mut photos = query.query([])?;
    while let Some(photo) = photos.next()? {
        let id: String = photo.get(0)?;
        let digest = photo.get_ref(1)?;
        let bytes = photo.get_ref(2)?;
        let digest = digest.as_blob().map_err(|_| Error::InvalidSnapshot)?;
        let bytes = bytes.as_blob().map_err(|_| Error::InvalidSnapshot)?;
        if !Uuid::parse_str(&id).is_ok_and(|uuid| !uuid.is_nil() && uuid.to_string() == id)
            || digest != &Sha256::digest(bytes)[..]
        {
            return Err(Error::InvalidSnapshot);
        }
    }
    Ok(())
}

fn normalize(encoded: &str) -> Result<Vec<u8>> {
    let source = STANDARD.decode(encoded).map_err(|_| invalid())?;
    if source.len() > MAX_PNG_BYTES {
        return Err(invalid());
    }
    let mut decoder = Decoder::new_with_limits(
        Cursor::new(source),
        Limits {
            bytes: DECODE_LIMIT,
        },
    );
    decoder.set_ignore_text_chunk(true);
    decoder.set_ignore_iccp_chunk(true);
    decoder.set_transformations(Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().map_err(|_| invalid())?;
    let info = reader.info();
    if info.width > MAX_EDGE
        || info.height > MAX_EDGE
        || info.width.saturating_mul(info.height) > MAX_PIXELS
        || info.animation_control.is_some()
    {
        return Err(invalid());
    }
    let mut pixels = vec![0; reader.output_buffer_size().ok_or_else(invalid)?];
    let frame = reader.next_frame(&mut pixels).map_err(|_| invalid())?;
    reader.finish().map_err(|_| invalid())?;
    if reader.info().animation_control.is_some() {
        return Err(invalid());
    }
    // Re-encode only the decoded pixels so uploaded metadata and trailing data are discarded.
    let mut normalized = Vec::new();
    let mut encoder = Encoder::new(&mut normalized, frame.width, frame.height);
    encoder.set_color(frame.color_type);
    encoder.set_depth(frame.bit_depth);
    encoder
        .write_header()
        .and_then(|mut writer| {
            writer.write_image_data(&pixels[..frame.buffer_size()])?;
            writer.finish()
        })
        .map_err(|_| invalid())?;
    if normalized.len() > MAX_PNG_BYTES {
        return Err(invalid());
    }
    Ok(normalized)
}

fn invalid() -> Error {
    Error::InvalidInput(
        "Use a static PNG of at most 8 MiB, 4096 pixels per side and 8 million pixels.",
    )
}
