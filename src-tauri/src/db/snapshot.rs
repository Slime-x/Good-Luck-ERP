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

use super::{
    DATABASE_FILE, Database, artifacts::ArtifactMetadata, migration, open_connection, revision,
};
use crate::{Error, Result};

pub(super) const MAX_IMAGE_BYTES: u64 = 4 * 1024 * 1024 * 1024;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub name: String,
    pub schema_version: u32,
    pub data_revision: String,
}

impl Database {
    pub fn create_snapshot(&self) -> Result<Snapshot> {
        let backups = self.directory.join("backups");
        let temporary = NamedTempFile::new_in(&backups)?;
        let destination = self.copy_snapshot(temporary.path())?;
        let (schema_version, at) = verify_copy(destination, temporary.path())?;
        persist_snapshot(temporary, &backups, schema_version, at)
    }

    pub(super) fn copy_snapshot(&self, path: &Path) -> Result<Connection> {
        let mut source = open_connection(
            &self.directory.join(DATABASE_FILE),
            OpenFlags::SQLITE_OPEN_READ_ONLY,
        )?;
        let view = source.transaction_with_behavior(TransactionBehavior::Deferred)?;
        // Pin a committed WAL view for the copy. Verification only reads the private copy.
        revision(&view)?;
        let mut destination = open_connection(path, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
        copy_image(&view, &mut destination)?;
        Ok(destination)
    }

    pub(super) fn list_snapshots(&self) -> Result<Vec<Snapshot>> {
        let mut snapshots = Vec::new();
        for entry in fs::read_dir(self.directory.join("backups"))? {
            let entry = entry?;
            if entry.file_type()?.is_file()
                && let Ok(name) = entry.file_name().into_string()
                && let Ok((schema_version, revision)) = parse_name(&name)
            {
                snapshots.push(Snapshot {
                    name,
                    schema_version,
                    data_revision: revision.to_string(),
                });
            }
        }
        snapshots.sort_by(|a, b| b.name.cmp(&a.name));
        Ok(snapshots)
    }

    /// Recovery workflow entry point for a named, app-managed SQLite snapshot.
    /// Returns the recovery copy taken immediately before replacing the live image.
    pub fn restore_snapshot(&self, name: &str) -> Result<Snapshot> {
        let (image, version, at) = self.stage_named_snapshot(name)?;
        self.restore_staged(&image, version, at)
    }

    pub(super) fn stage_named_snapshot(&self, name: &str) -> Result<(NamedTempFile, u32, i64)> {
        let (version, at) = parse_name(name)?;
        let staged = stage(&self.directory.join("backups").join(name), &self.directory)?;
        Ok((staged, version, at))
    }

    pub(super) fn restore_staged(
        &self,
        staged_file: &NamedTempFile,
        expected_version: u32,
        expected_revision: i64,
    ) -> Result<Snapshot> {
        self.activate_staged(staged_file, expected_version, expected_revision, None)?
            .ok_or(Error::InvalidSnapshot)
    }

    pub(super) fn activate_staged(
        &self,
        staged_file: &NamedTempFile,
        expected_version: u32,
        expected_revision: i64,
        reviewed: Option<&ArtifactMetadata>,
    ) -> Result<Option<Snapshot>> {
        let backups = self.directory.join("backups");
        let mut staged = open_connection(staged_file.path(), OpenFlags::SQLITE_OPEN_READ_WRITE)
            .map_err(|_| Error::InvalidSnapshot)?;
        check_image(&staged, expected_version, expected_revision)?;
        migration::upgrade(&mut staged, &backups, migration::MIGRATIONS)?;

        let mut live = self.connection()?;
        if let Some(reviewed) = reviewed {
            let current = self.artifact_metadata()?;
            if current.origin != reviewed.origin
                || current.data_revision != reviewed.data_revision
                || current.schema_version != reviewed.schema_version
            {
                return Err(Error::StaleRevision);
            }
        }
        preserve_issued_references(&live, &mut staged)?;
        migration::verify_image(&staged).map_err(|_| Error::InvalidSnapshot)?;

        let recovery = reviewed
            .is_none()
            .then(|| publish(&live, &backups))
            .transpose()?;
        // SQLite replaces the destination in one transaction, including in WAL mode.
        self.restore_image(&staged, &mut live)?;
        Ok(recovery)
    }
}

pub(super) fn publish(source: &Connection, backups: &Path) -> Result<Snapshot> {
    let temporary = NamedTempFile::new_in(backups)?;
    let (schema_version, at) = write_image(source, temporary.path())?;
    persist_snapshot(temporary, backups, schema_version, at)
}

fn persist_snapshot(
    temporary: NamedTempFile,
    backups: &Path,
    schema_version: u32,
    at: i64,
) -> Result<Snapshot> {
    let data_revision = at.to_string();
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

pub(super) fn write_image(source: &Connection, path: &Path) -> Result<(u32, i64)> {
    let mut destination = open_connection(path, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    copy_image(source, &mut destination)?;
    verify_copy(destination, path)
}

fn verify_copy(destination: Connection, path: &Path) -> Result<(u32, i64)> {
    let mode: String =
        destination.query_row("PRAGMA journal_mode = DELETE", [], |row| row.get(0))?;
    if mode != "delete" {
        return Err(Error::Storage);
    }
    let schema_version = migration::verify_image(&destination)?;
    let at = revision(&destination)?;
    destination.close().map_err(|(_, error)| error)?;
    if fs::metadata(path)?.len() > MAX_IMAGE_BYTES {
        return Err(Error::InvalidSnapshot);
    }
    Ok((schema_version, at))
}

pub(super) fn check_image(
    connection: &Connection,
    expected_version: u32,
    expected_revision: i64,
) -> Result<()> {
    let version = migration::verify_image(connection).map_err(|_| Error::InvalidSnapshot)?;
    if version != expected_version || revision(connection)? != expected_revision {
        return Err(Error::InvalidSnapshot);
    }
    Ok(())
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

pub(super) fn copy_image(source: &Connection, destination: &mut Connection) -> Result<()> {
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

pub(super) fn stage(source: &Path, directory: &Path) -> Result<NamedTempFile> {
    let mut input = super::open_regular_input(source).map_err(|_| Error::InvalidSnapshot)?;
    let metadata = input.metadata().map_err(|_| Error::InvalidSnapshot)?;
    if metadata.len() > MAX_IMAGE_BYTES {
        return Err(Error::InvalidSnapshot);
    }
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
