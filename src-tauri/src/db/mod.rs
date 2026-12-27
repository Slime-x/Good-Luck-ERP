pub mod accounting;
pub mod artifacts;
pub mod correction_history;
pub mod dispatch;
pub mod master;
mod migration;
pub mod opening_inventory;
pub mod production;
pub mod reporting;
pub mod returns;
mod snapshot;
pub mod suppliers;
mod timestamps;
pub mod wages;
mod write;

use std::{
    fs::{self, File, OpenOptions, TryLockError},
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard},
    time::Duration,
};

use rusqlite::{Connection, OpenFlags};
use serde::Serialize;

use crate::{Error, Result};

pub use snapshot::Snapshot;
pub use write::{
    EventAction, EventIdentity, EventRequest, FiscalPolicy, ReferencePrefix, WriteReceipt,
};

const DATABASE_FILE: &str = "erp.sqlite3";

pub struct Database {
    connection: Mutex<Connection>,
    directory: PathBuf,
    artifacts: artifacts::Artifacts,
    _instance_lock: File,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DatabaseStatus {
    pub schema_version: u32,
    pub data_revision: String,
    pub sqlite_version: &'static str,
}

impl Database {
    pub fn open(directory: &Path) -> Result<Self> {
        ensure_directory(directory)?;
        let directory = directory.canonicalize()?;
        let lock_path = directory.join("instance.lock");
        check_regular_if_present(&lock_path)?;
        let instance_lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(lock_path)?;
        instance_lock.try_lock().map_err(|error| match error {
            TryLockError::WouldBlock => Error::AlreadyOpen,
            TryLockError::Error(error) => error.into(),
        })?;

        ensure_directory(&directory.join("backups"))?;
        let path = directory.join(DATABASE_FILE);
        let mut connection = open_connection(
            &path,
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_CREATE,
        )?;
        migration::upgrade(
            &mut connection,
            &directory.join("backups"),
            migration::MIGRATIONS,
        )?;
        let mode: String =
            connection.query_row("PRAGMA journal_mode = WAL", [], |row| row.get(0))?;
        if mode != "wal" {
            return Err(Error::Storage);
        }
        Ok(Self {
            artifacts: artifacts::Artifacts::default(),
            connection: Mutex::new(connection),
            directory,
            _instance_lock: instance_lock,
        })
    }

    fn connection(&self) -> Result<MutexGuard<'_, Connection>> {
        self.connection.lock().map_err(|_| Error::Storage)
    }

    pub fn status(&self) -> Result<DatabaseStatus> {
        let conn = self.connection()?;
        Ok(DatabaseStatus {
            schema_version: migration::version(&conn)?,
            data_revision: revision(&conn)?.to_string(),
            sqlite_version: rusqlite::version(),
        })
    }
}

fn revision(connection: &Connection) -> Result<i64> {
    Ok(connection.query_row(
        "SELECT revision FROM data_state WHERE singleton = 1",
        [],
        |row| row.get(0),
    )?)
}

fn parse_revision(value: &str) -> Result<i64> {
    value
        .parse::<i64>()
        .ok()
        .filter(|n| *n >= 0 && n.to_string() == value)
        .ok_or(Error::InvalidInput("Use a valid data revision."))
}

fn ensure_directory(path: &Path) -> Result<()> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_dir() => Ok(()),
        Ok(_) => Err(Error::Storage),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            let mut builder = fs::DirBuilder::new();
            builder.recursive(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::DirBuilderExt;
                builder.mode(0o700);
            }
            builder.create(path)?;
            Ok(())
        }
        Err(error) => Err(error.into()),
    }
}

fn check_regular_if_present(path: &Path) -> Result<()> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_file() => Ok(()),
        Ok(_) => Err(Error::Storage),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error.into()),
    }
}

fn open_regular_input(path: &Path) -> Result<fs::File> {
    #[cfg(unix)]
    let file = {
        use rustix::fs::{Mode, OFlags, open};
        let descriptor = open(
            path,
            OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC,
            Mode::empty(),
        )
        .map_err(std::io::Error::from)?;
        fs::File::from(descriptor)
    };
    #[cfg(not(unix))]
    let file = {
        check_regular_if_present(path)?;
        fs::File::open(path)?
    };
    // Validate the opened descriptor as well as refusing a final-component link.
    if !file.metadata()?.is_file() {
        return Err(Error::InvalidSnapshot);
    }
    Ok(file)
}

fn open_connection(path: &Path, flags: OpenFlags) -> Result<Connection> {
    check_regular_if_present(path)?;
    configure(Connection::open_with_flags(
        path,
        flags | OpenFlags::SQLITE_OPEN_NOFOLLOW,
    )?)
}

fn configure(connection: Connection) -> Result<Connection> {
    connection.busy_timeout(Duration::from_secs(5))?;
    connection.pragma_update(None, "trusted_schema", false)?;
    connection.pragma_update(None, "foreign_keys", true)?;
    connection.pragma_update(None, "recursive_triggers", true)?;
    connection.pragma_update(None, "synchronous", "FULL")?;
    let foreign_keys: bool =
        connection.pragma_query_value(None, "foreign_keys", |row| row.get(0))?;
    if !foreign_keys {
        return Err(Error::Storage);
    }
    Ok(connection)
}

#[cfg(test)]
mod tests;
