mod backup;
mod export;
mod restore;
mod workbook;
mod workbook_data;

use std::{
    fs::File,
    io::{Read, Write},
    path::Path,
    sync::{Mutex, MutexGuard, OnceLock, mpsc::SyncSender},
};

use chrono::{SecondsFormat, Utc};
use rusqlite::{Connection, OpenFlags, TransactionBehavior};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use tempfile::NamedTempFile;
use uuid::Uuid;

use super::{
    DATABASE_FILE, Database, check_regular_if_present, migration, open_connection, revision,
};
use crate::{Error, Result};

pub use backup::{BackupManifest, BackupStatus, BackupTheme, BackupWorkspace};
pub use export::{
    ExportArtifact, ExportFailure, ExportPhase, ExportSettings, ExportStatus, ExportWorker,
};
pub use restore::{RestorePreview, RestoreResult, RestoreSelection};

const ORIGIN_FILE: &str = "database-origin.json";
const MAX_METADATA_BYTES: u64 = 16 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DatabaseOrigin {
    pub database_id: Uuid,
    pub restore_generation: u32,
}

impl DatabaseOrigin {
    fn new() -> Self {
        Self {
            database_id: Uuid::new_v4(),
            restore_generation: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactMetadata {
    pub origin: DatabaseOrigin,
    pub schema_version: u32,
    pub data_revision: String,
    pub generated_at_utc: String,
}

#[derive(Default)]
pub(super) struct Artifacts {
    origin: Mutex<Option<DatabaseOrigin>>,
    changed: OnceLock<SyncSender<()>>,
    backup_status: Mutex<BackupStatus>,
    backup_job: Mutex<()>,
    restore_plan: Mutex<Option<restore::RestorePlan>>,
}

impl Artifacts {
    fn load_origin(directory: &Path) -> Result<DatabaseOrigin> {
        let path = directory.join(ORIGIN_FILE);
        let origin = match path.symlink_metadata() {
            Ok(_) => read_json::<DatabaseOrigin>(&path)?,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                let origin = DatabaseOrigin::new();
                Self::persist_origin(directory, origin)?;
                sync_directory(directory)?;
                origin
            }
            Err(error) => return Err(error.into()),
        };
        if origin.database_id.is_nil() {
            return Err(Error::Storage);
        }
        Ok(origin)
    }

    fn lock_origin(&self) -> Result<MutexGuard<'_, Option<DatabaseOrigin>>> {
        self.origin.lock().map_err(|_| Error::Storage)
    }

    fn get_origin(origin: &mut Option<DatabaseOrigin>, directory: &Path) -> Result<DatabaseOrigin> {
        match *origin {
            Some(current) => Ok(current),
            None => {
                let current = Self::load_origin(directory)?;
                *origin = Some(current);
                Ok(current)
            }
        }
    }

    fn persist_origin(directory: &Path, origin: DatabaseOrigin) -> Result<()> {
        let mut temporary = NamedTempFile::new_in(directory)?;
        write_json(temporary.as_file_mut(), &origin)?;
        temporary
            .persist(directory.join(ORIGIN_FILE))
            .map_err(|error| error.error)?;
        Ok(())
    }

    pub(super) fn notify_committed(&self) {
        if let Some(sender) = self.changed.get() {
            // One pending wakeup suffices. Snapshot capture always reads the latest commit.
            let _ = sender.try_send(());
        }
    }
}

impl Database {
    pub fn artifact_metadata(&self) -> Result<ArtifactMetadata> {
        self.artifact_view(|_, metadata, _| Ok(metadata))
    }

    pub(super) fn artifact_view<T>(
        &self,
        read: impl FnOnce(&Connection, ArtifactMetadata, i64) -> Result<T>,
    ) -> Result<T> {
        let mut source = open_connection(
            &self.directory.join(DATABASE_FILE),
            OpenFlags::SQLITE_OPEN_READ_ONLY,
        )?;
        let view = source.transaction_with_behavior(TransactionBehavior::Deferred)?;
        let mut origin = self.artifacts.lock_origin()?;
        let current = Artifacts::get_origin(&mut origin, &self.directory)?;
        // Pin the WAL read transaction while holding the same guard as restore activation.
        let at = revision(&view)?;
        let metadata = ArtifactMetadata {
            origin: current,
            schema_version: migration::version(&view)?,
            data_revision: at.to_string(),
            generated_at_utc: Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true),
        };
        drop(origin);
        read(&view, metadata, at)
    }

    pub(super) fn restore_image(&self, staged: &Connection, live: &mut Connection) -> Result<()> {
        let mut origin = self.artifacts.lock_origin()?;
        let current = Artifacts::get_origin(&mut origin, &self.directory)?;
        let next = DatabaseOrigin {
            restore_generation: current
                .restore_generation
                .checked_add(1)
                .ok_or(Error::Overflow)?,
            ..current
        };
        // Reserve a new generation before activation. A crash may skip a generation,
        // but can never attach a restored image to a previously published generation.
        Artifacts::persist_origin(&self.directory, next)?;
        *origin = Some(next);
        let result = sync_directory(&self.directory)
            .and_then(|()| super::snapshot::copy_image(staged, live));
        self.artifacts.notify_committed();
        result
    }
}

fn load_settings<T: DeserializeOwned + Default>(path: &Path) -> Result<T> {
    match path.symlink_metadata() {
        Ok(_) => read_json(path),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(T::default()),
        Err(error) => Err(error.into()),
    }
}

fn save_settings(path: &Path, value: &impl Serialize) -> Result<()> {
    let parent = path.parent().ok_or(Error::Storage)?;
    let mut temporary = NamedTempFile::new_in(parent)?;
    write_json(temporary.as_file_mut(), value)?;
    temporary.persist(path).map_err(|error| error.error)?;
    sync_directory(parent)
}

pub(in crate::db) fn selected_directory(
    path: &Path,
    database: &Path,
) -> Result<std::path::PathBuf> {
    let canonical = path
        .canonicalize()
        .map_err(|_| Error::InvalidInput("Choose an existing folder."))?;
    if !path.is_absolute()
        || !canonical.is_dir()
        || canonical == database
        || database.starts_with(&canonical)
        || canonical.starts_with(database)
        || canonical.ancestors().any(|folder| {
            let marker = folder.join(".git");
            marker.is_file() || marker.join("HEAD").is_file()
        })
        || std::env::current_exe()
            .ok()
            .and_then(|file| file.parent().map(Path::to_owned))
            .is_some_and(|install| canonical.starts_with(install))
    {
        return Err(Error::InvalidInput(
            "Choose a folder outside the application and source directories.",
        ));
    }
    Ok(canonical)
}

fn sync_directory(path: &Path) -> Result<()> {
    #[cfg(unix)]
    File::open(path)?.sync_all()?;
    #[cfg(not(unix))]
    let _ = path;
    Ok(())
}

fn read_json<T: DeserializeOwned>(path: &Path) -> Result<T> {
    Ok(serde_json::from_slice(&read_metadata_bytes(path)?)?)
}

fn read_metadata_bytes(path: &Path) -> Result<Vec<u8>> {
    check_regular_if_present(path)?;
    let mut bytes = Vec::new();
    File::open(path)?
        .take(MAX_METADATA_BYTES + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_METADATA_BYTES {
        return Err(Error::InvalidSnapshot);
    }
    Ok(bytes)
}

fn write_json(file: &mut File, value: &impl Serialize) -> Result<()> {
    serde_json::to_writer_pretty(&mut *file, value)?;
    file.write_all(b"\n")?;
    file.sync_all()?;
    Ok(())
}

#[cfg(test)]
mod tests;
