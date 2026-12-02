use std::{
    fs::{self, File},
    io::{Read, Seek, copy},
    path::Path,
};

use rusqlite::{
    Connection, OpenFlags, TransactionBehavior,
    backup::{Backup, StepResult},
};
use serde::Serialize;
use tempfile::NamedTempFile;
use uuid::Uuid;

use super::{DATABASE_FILE, Database, migration, open_connection, revision};
use crate::{Error, Result};

const MAX_IMAGE_BYTES: u64 = 4 * 1024 * 1024 * 1024;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub name: String,
    pub schema_version: u32,
    pub data_revision: String,
}

impl Database {
    pub fn create_snapshot(&self) -> Result<Snapshot> {
        let mut source = open_connection(
            &self.directory.join(DATABASE_FILE),
            OpenFlags::SQLITE_OPEN_READ_ONLY,
        )?;
        let view = source.transaction_with_behavior(TransactionBehavior::Deferred)?;
        // Reading the revision pins the WAL view before the backup starts.
        publish(&view, &self.directory.join("backups"))
    }

    /// Recovery workflow entry point for a named, app-managed SQLite snapshot.
    /// Returns the recovery copy taken immediately before replacing the live image.
    pub fn restore_snapshot(&self, name: &str) -> Result<Snapshot> {
        let (expected_version, expected_revision) = parse_name(name)?;
        let mut live = self.connection()?;
        let backups = self.directory.join("backups");
        let staged_file = stage(&backups.join(name), &self.directory)?;

        let mut staged = open_connection(staged_file.path(), OpenFlags::SQLITE_OPEN_READ_WRITE)
            .map_err(|_| Error::InvalidSnapshot)?;
        let version = migration::verify_image(&staged).map_err(|_| Error::InvalidSnapshot)?;
        if version != expected_version || revision(&staged)? != expected_revision {
            return Err(Error::InvalidSnapshot);
        }
        migration::upgrade(&mut staged, &backups, migration::MIGRATIONS)?;
        preserve_issued_references(&live, &mut staged)?;
        migration::verify_image(&staged).map_err(|_| Error::InvalidSnapshot)?;

        let recovery = publish(&live, &backups)?;
        // SQLite performs the destination replacement in one transaction, including in WAL mode.
        // Dropping an unfinished backup rolls back the destination.
        copy_image(&staged, &mut live)?;
        Ok(recovery)
    }
}

pub(super) fn publish(source: &Connection, backups: &Path) -> Result<Snapshot> {
    let temporary = NamedTempFile::new_in(backups)?;
    let mut destination = open_connection(temporary.path(), OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    copy_image(source, &mut destination)?;
    let mode: String =
        destination.query_row("PRAGMA journal_mode = DELETE", [], |row| row.get(0))?;
    if mode != "delete" {
        return Err(Error::Storage);
    }
    let schema_version = migration::verify_image(&destination)?;
    let data_revision = revision(&destination)?.to_string();
    destination.close().map_err(|(_, error)| error)?;
    if temporary.as_file().metadata()?.len() > MAX_IMAGE_BYTES {
        return Err(Error::InvalidSnapshot);
    }
    temporary.as_file().sync_all()?;
    let name = format!(
        "erp-v{schema_version:04}-r{data_revision}-{}.sqlite3",
        Uuid::new_v4()
    );
    temporary
        .persist_noclobber(backups.join(&name))
        .map_err(|error| error.error)?;
    #[cfg(unix)]
    File::open(backups)?.sync_all()?;
    Ok(Snapshot {
        name,
        schema_version,
        data_revision,
    })
}

fn preserve_issued_references(live: &Connection, staged: &mut Connection) -> Result<()> {
    let mut query = live.prepare("SELECT prefix, suffix, last_number FROM reference_counters")?;
    let counters = query.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, u32>(1)?,
            row.get::<_, i64>(2)?,
        ))
    })?;
    let tx = staged.transaction_with_behavior(TransactionBehavior::Immediate)?;
    for counter in counters {
        let (prefix, suffix, number) = counter?;
        tx.execute(
            "INSERT INTO reference_counters (prefix, suffix, last_number) VALUES (?1, ?2, ?3)
             ON CONFLICT (prefix, suffix) DO UPDATE SET last_number = excluded.last_number
             WHERE excluded.last_number > reference_counters.last_number",
            rusqlite::params![prefix, suffix, number],
        )?;
    }
    tx.commit()?;
    Ok(())
}

fn copy_image(source: &Connection, destination: &mut Connection) -> Result<()> {
    let backup = Backup::new(source, destination)?;
    match backup.step(-1)? {
        StepResult::Done => Ok(()),
        _ => Err(Error::Storage),
    }
}

fn parse_name(name: &str) -> Result<(u32, i64)> {
    if name.len() > 100 {
        return Err(Error::InvalidSnapshot);
    }
    let (version, rest) = name
        .strip_prefix("erp-v")
        .and_then(|name| name.strip_suffix(".sqlite3"))
        .and_then(|name| name.split_once("-r"))
        .ok_or(Error::InvalidSnapshot)?;
    let (revision, id) = rest.split_once('-').ok_or(Error::InvalidSnapshot)?;
    let version: u32 = version.parse().map_err(|_| Error::InvalidSnapshot)?;
    let revision: i64 = revision.parse().map_err(|_| Error::InvalidSnapshot)?;
    let id = Uuid::parse_str(id).map_err(|_| Error::InvalidSnapshot)?;
    if version == 0 || revision < 0 || name != format!("erp-v{version:04}-r{revision}-{id}.sqlite3")
    {
        return Err(Error::InvalidSnapshot);
    }
    Ok((version, revision))
}

fn stage(source: &Path, directory: &Path) -> Result<NamedTempFile> {
    let metadata = fs::symlink_metadata(source).map_err(|_| Error::InvalidSnapshot)?;
    if !metadata.is_file() || metadata.len() > MAX_IMAGE_BYTES {
        return Err(Error::InvalidSnapshot);
    }
    let mut input = File::open(source).map_err(|_| Error::InvalidSnapshot)?;
    let mut header = [0; 20];
    input
        .read_exact(&mut header)
        .map_err(|_| Error::InvalidSnapshot)?;
    if &header[..16] != b"SQLite format 3\0" || header[18..20] != [1, 1] {
        return Err(Error::InvalidSnapshot);
    }
    input.rewind()?;
    let mut staged = NamedTempFile::new_in(directory)?;
    let length = copy(&mut input.take(MAX_IMAGE_BYTES + 1), &mut staged)?;
    if length != metadata.len() || length > MAX_IMAGE_BYTES {
        return Err(Error::InvalidSnapshot);
    }
    Ok(staged)
}
