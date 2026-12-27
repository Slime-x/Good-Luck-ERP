use std::{
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, Weak,
        mpsc::{Receiver, RecvTimeoutError, SyncSender, TrySendError, sync_channel},
    },
    thread,
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};
use tempfile::NamedTempFile;

use super::{
    ArtifactMetadata, load_settings, save_settings, selected_directory, sync_directory, workbook,
};
use crate::{
    Error, Result,
    db::{Database, check_regular_if_present, ensure_directory},
};

const PRIMARY_NAME: &str = "good-luck-footwear.xlsx";
pub const EXPORT_FORMAT_VERSION: u32 = 3;
const INITIAL_RETRY: Duration = Duration::from_secs(2);
const MAX_RETRY: Duration = Duration::from_secs(30);
const MAX_BATCH_DELAY: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ExportPhase {
    #[default]
    Pending,
    Running,
    Ready,
    RetryPending,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ExportFailure {
    Snapshot,
    Workbook,
    Destination,
    Replacement,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportArtifact {
    pub name: String,
    pub export_format_version: u32,
    pub metadata: ArtifactMetadata,
}

#[derive(Debug, Default, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportStatus {
    pub phase: ExportPhase,
    pub last_success: Option<ExportArtifact>,
    pub alternate: Option<ExportArtifact>,
    pub failure: Option<ExportFailure>,
    pub attempts: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExportSettings {
    pub directory: Option<PathBuf>,
    pub debounce_ms: u64,
}

impl Default for ExportSettings {
    fn default() -> Self {
        Self {
            directory: None,
            debounce_ms: 750,
        }
    }
}

impl ExportSettings {
    fn debounce(&self) -> Duration {
        Duration::from_millis(self.debounce_ms.clamp(1, 5000))
    }

    fn destination(&self, database: &Database) -> PathBuf {
        self.directory
            .clone()
            .unwrap_or_else(|| database.directory.join("exports"))
    }
}

const SETTINGS: &str = "export-settings.json";

pub struct ExportWorker {
    sender: SyncSender<()>,
    status: Arc<Mutex<ExportStatus>>,
    settings: Arc<Mutex<ExportSettings>>,
    immediate: Arc<std::sync::atomic::AtomicBool>,
}

impl ExportWorker {
    pub fn start(database: &Arc<Database>, debounce: Duration) -> Result<Self> {
        if debounce.is_zero() || debounce > MAX_BATCH_DELAY {
            return Err(Error::InvalidInput(
                "Use an export debounce of at most five seconds.",
            ));
        }
        let (sender, receiver) = sync_channel(1);
        let status = Arc::new(Mutex::new(ExportStatus::default()));
        let fallback = ExportSettings {
            debounce_ms: debounce.as_millis() as u64,
            directory: None,
        };
        let settings = if database.directory.join(SETTINGS).exists() {
            load_settings(&database.directory.join(SETTINGS)).unwrap_or(fallback)
        } else {
            fallback
        };
        let settings = Arc::new(Mutex::new(settings));
        let immediate = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let worker_db = Arc::downgrade(database);
        let worker_status = Arc::clone(&status);
        let worker_settings = Arc::clone(&settings);
        let worker_immediate = Arc::clone(&immediate);
        thread::Builder::new()
            .name("workbook-export".to_owned())
            .spawn(move || {
                run(
                    worker_db,
                    receiver,
                    worker_status,
                    worker_settings,
                    worker_immediate,
                )
            })?;
        database
            .artifacts
            .changed
            .set(sender.clone())
            .map_err(|_| Error::ExportUnavailable)?;
        let worker = Self {
            sender,
            status,
            settings,
            immediate,
        };
        worker.wake()?;
        Ok(worker)
    }

    pub fn settings(&self, database: &Database) -> Result<(ExportSettings, PathBuf)> {
        let settings = self.settings.lock().map_err(|_| Error::Storage)?.clone();
        let destination = settings.destination(database);
        Ok((settings, destination))
    }

    pub fn configure(&self, database: &Database, mut settings: ExportSettings) -> Result<()> {
        if !(1..=5000).contains(&settings.debounce_ms) {
            return Err(Error::InvalidInput(
                "Use an export delay between 1 and 5000 milliseconds.",
            ));
        }
        if let Some(path) = settings.directory.as_mut() {
            *path = selected_directory(path, &database.directory)?;
        }
        let mut active = self.settings.lock().map_err(|_| Error::Storage)?;
        save_settings(&database.directory.join(SETTINGS), &settings)?;
        *active = settings;
        *self.status.lock().map_err(|_| Error::Storage)? = ExportStatus::default();
        self.wake()
    }

    pub fn queue(&self) -> Result<()> {
        self.immediate
            .store(true, std::sync::atomic::Ordering::Relaxed);
        self.wake()
    }

    fn wake(&self) -> Result<()> {
        match self.sender.try_send(()) {
            Ok(()) | Err(TrySendError::Full(())) => Ok(()),
            Err(TrySendError::Disconnected(())) => Err(Error::ExportUnavailable),
        }
    }

    pub fn status(&self) -> Result<ExportStatus> {
        Ok(self
            .status
            .lock()
            .map_err(|_| Error::ExportUnavailable)?
            .clone())
    }
}

fn run(
    database: Weak<Database>,
    receiver: Receiver<()>,
    status: Arc<Mutex<ExportStatus>>,
    settings: Arc<Mutex<ExportSettings>>,
    immediate: Arc<std::sync::atomic::AtomicBool>,
) {
    let mut retry = None;
    loop {
        let wakeup = match retry {
            Some(delay) => receiver.recv_timeout(delay),
            None => receiver.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        let Ok(debounce) = settings.lock().map(|settings| settings.debounce()) else {
            break;
        };
        match wakeup {
            Ok(()) if !wait_for_quiet(&receiver, debounce, &immediate) => break,
            Err(RecvTimeoutError::Disconnected) => break,
            _ => (),
        }
        // A settings change can be coalesced with the initial wake. Resolve
        // the destination after draining that batch so the change is applied.
        let Ok(config) = settings.lock().map(|settings| settings.clone()) else {
            break;
        };
        let Some(database) = database.upgrade() else {
            break;
        };
        let previous = {
            let Ok(mut status) = status.lock() else { break };
            status.phase = ExportPhase::Running;
            status.attempts = status.attempts.saturating_add(1);
            status.clone()
        };
        let next = match export_once(&database, &config, &settings, previous.clone()) {
            Ok(next) => next,
            Err(failure) => ExportStatus {
                phase: ExportPhase::RetryPending,
                failure: Some(failure),
                ..previous
            },
        };
        retry = if next.phase == ExportPhase::RetryPending {
            Some(retry.map_or(INITIAL_RETRY, |delay: Duration| (delay * 2).min(MAX_RETRY)))
        } else {
            None
        };
        let Ok(active) = settings.lock() else { break };
        if *active == config {
            let Ok(mut status) = status.lock() else { break };
            *status = next;
        }
    }
}

fn wait_for_quiet(
    receiver: &Receiver<()>,
    debounce: Duration,
    immediate: &std::sync::atomic::AtomicBool,
) -> bool {
    let limit = Instant::now() + MAX_BATCH_DELAY;
    while Instant::now() < limit && !immediate.swap(false, std::sync::atomic::Ordering::Relaxed) {
        match receiver.recv_timeout(debounce.min(limit.saturating_duration_since(Instant::now()))) {
            Ok(()) => (),
            Err(RecvTimeoutError::Timeout) => break,
            Err(RecvTimeoutError::Disconnected) => return false,
        }
    }
    true
}

fn export_once(
    database: &Database,
    config: &ExportSettings,
    settings: &Mutex<ExportSettings>,
    previous: ExportStatus,
) -> std::result::Result<ExportStatus, ExportFailure> {
    let directory = config.destination(database);
    if config.directory.is_some() {
        let checked = selected_directory(&directory, &database.directory)
            .map_err(|_| ExportFailure::Destination)?;
        if checked != directory {
            return Err(ExportFailure::Destination);
        }
    } else {
        ensure_directory(&directory).map_err(|_| ExportFailure::Destination)?;
    }
    let (metadata, at, mut book) = database
        .artifact_view(|view, metadata, at| {
            let report = super::super::reporting::project_summary(view, at, &Default::default())?;
            let book = workbook::build(&metadata, report, view, at)?;
            Ok((metadata, at, book))
        })
        .map_err(|error| {
            if matches!(error, Error::InvalidWorkbook) {
                ExportFailure::Workbook
            } else {
                ExportFailure::Snapshot
            }
        })?;
    let mut temporary =
        NamedTempFile::new_in(&directory).map_err(|_| ExportFailure::Destination)?;
    book.save_to_writer(temporary.as_file_mut())
        .map_err(|_| ExportFailure::Workbook)?;
    drop(book);
    workbook::verify(temporary.path(), &metadata).map_err(|_| ExportFailure::Workbook)?;
    temporary
        .as_file()
        .sync_all()
        .map_err(|_| ExportFailure::Destination)?;
    let active = settings.lock().map_err(|_| ExportFailure::Destination)?;
    if *active != *config {
        return Ok(ExportStatus::default());
    }
    publish(database, &directory, temporary, metadata, at, previous)
}

fn publish(
    database: &Database,
    directory: &Path,
    temporary: NamedTempFile,
    metadata: ArtifactMetadata,
    at: i64,
    status: ExportStatus,
) -> std::result::Result<ExportStatus, ExportFailure> {
    publish_with_replacement(
        database,
        directory,
        temporary,
        metadata,
        at,
        status,
        |file, path| file.persist(path),
    )
}

fn publish_with_replacement(
    database: &Database,
    directory: &Path,
    temporary: NamedTempFile,
    metadata: ArtifactMetadata,
    at: i64,
    mut status: ExportStatus,
    replace_primary: impl FnOnce(
        NamedTempFile,
        &Path,
    ) -> std::result::Result<std::fs::File, tempfile::PersistError>,
) -> std::result::Result<ExportStatus, ExportFailure> {
    let origin = database
        .artifacts
        .lock_origin()
        .map_err(|_| ExportFailure::Snapshot)?;
    if *origin != Some(metadata.origin) {
        // Restore already queued a wakeup for the new generation.
        if !status
            .last_success
            .as_ref()
            .is_some_and(|last| Some(last.metadata.origin) == *origin)
        {
            status.phase = ExportPhase::Pending;
            status.failure = None;
        }
        return Ok(status);
    }
    if [&status.last_success, &status.alternate]
        .into_iter()
        .flatten()
        .any(|old| {
            old.metadata.origin == metadata.origin
                && old
                    .metadata
                    .data_revision
                    .parse::<i64>()
                    .is_ok_and(|old_at| old_at > at)
        })
    {
        return Ok(status);
    }

    let primary = directory.join(PRIMARY_NAME);
    let artifact = |name| ExportArtifact {
        name,
        export_format_version: EXPORT_FORMAT_VERSION,
        metadata: metadata.clone(),
    };
    // Atomic replacement in the destination directory. Never unlink the current file first.
    let temporary = if check_regular_if_present(&primary).is_ok() {
        match replace_primary(temporary, &primary) {
            Ok(_) => {
                status.last_success = Some(artifact(PRIMARY_NAME.to_owned()));
                status.alternate = None;
                status.phase = ExportPhase::Ready;
                status.failure = None;
                if sync_directory(directory).is_err() {
                    status.phase = ExportPhase::RetryPending;
                    status.failure = Some(ExportFailure::Destination);
                }
                return Ok(status);
            }
            Err(error) => error.file,
        }
    } else {
        temporary
    };

    status.phase = ExportPhase::RetryPending;
    status.failure = Some(ExportFailure::Replacement);
    let alternate_exists = status.alternate.as_ref().is_some_and(|old| {
        old.metadata.origin == metadata.origin
            && old.metadata.data_revision == metadata.data_revision
            && directory
                .join(&old.name)
                .symlink_metadata()
                .is_ok_and(|file| file.is_file())
    });
    if !alternate_exists {
        let name = format!(
            "good-luck-footwear-{}-g{}-r{}-{}.xlsx",
            metadata.origin.database_id,
            metadata.origin.restore_generation,
            at,
            uuid::Uuid::new_v4()
        );
        if temporary.persist_noclobber(directory.join(&name)).is_ok() {
            status.alternate = Some(artifact(name));
            if sync_directory(directory).is_err() {
                status.failure = Some(ExportFailure::Destination);
            }
        }
    }
    Ok(status)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;
    use uuid::Uuid;

    fn render_candidate(
        database: &Database,
        directory: &Path,
    ) -> (ArtifactMetadata, i64, NamedTempFile) {
        let (metadata, at, mut book) = database
            .artifact_view(|view, metadata, at| {
                let report = crate::db::reporting::project_summary(view, at, &Default::default())?;
                Ok((
                    metadata.clone(),
                    at,
                    workbook::build(&metadata, report, view, at)?,
                ))
            })
            .unwrap();
        let mut candidate = NamedTempFile::new_in(directory).unwrap();
        book.save_to_writer(candidate.as_file_mut()).unwrap();
        workbook::verify(candidate.path(), &metadata).unwrap();
        (metadata, at, candidate)
    }

    #[test]
    fn ac19_locked_replacement_keeps_readable_primary_and_alternate_until_retry() {
        let profile = tempdir().unwrap();
        let database = Database::open(profile.path()).unwrap();
        let directory = profile.path().join("exports");
        ensure_directory(&directory).unwrap();
        let (old, at, first) = render_candidate(&database, &directory);
        let status = publish(
            &database,
            &directory,
            first,
            old.clone(),
            at,
            Default::default(),
        )
        .unwrap();

        database
            .change_fiscal_policy(Uuid::new_v4(), 1, 5, 2)
            .unwrap();
        let (next, at, candidate) = render_candidate(&database, &directory);
        let status = publish_with_replacement(
            &database,
            &directory,
            candidate,
            next.clone(),
            at,
            status,
            |file, _| {
                Err(tempfile::PersistError {
                    file,
                    error: std::io::ErrorKind::PermissionDenied.into(),
                })
            },
        )
        .unwrap();
        assert_eq!(status.phase, ExportPhase::RetryPending);
        assert_eq!(status.failure, Some(ExportFailure::Replacement));
        assert_eq!(database.status().unwrap().data_revision, "1");
        workbook::verify(&directory.join(PRIMARY_NAME), &old).unwrap();
        let alternate = directory.join(&status.alternate.as_ref().unwrap().name);
        workbook::verify(&alternate, &next).unwrap();

        let (retried, at, candidate) = render_candidate(&database, &directory);
        let ready = publish(
            &database,
            &directory,
            candidate,
            retried.clone(),
            at,
            status,
        )
        .unwrap();
        assert_eq!(ready.phase, ExportPhase::Ready);
        workbook::verify(&directory.join(PRIMARY_NAME), &retried).unwrap();
        workbook::verify(&alternate, &next).unwrap();
    }

    #[test]
    fn ac19_a_delayed_job_cannot_replace_a_newer_revision_or_a_restored_generation() {
        let profile = tempdir().unwrap();
        let database = Database::open(profile.path()).unwrap();
        let directory = profile.path().join("exports");
        ensure_directory(&directory).unwrap();
        let earlier = database.create_recovery_backup().unwrap();
        let (first, at, slow_first) = render_candidate(&database, &directory);
        database
            .change_fiscal_policy(Uuid::new_v4(), 1, 5, 2)
            .unwrap();
        let (second, second_at, current) = render_candidate(&database, &directory);
        let status = publish(
            &database,
            &directory,
            current,
            second.clone(),
            second_at,
            Default::default(),
        )
        .unwrap();
        let status = publish(&database, &directory, slow_first, first, at, status).unwrap();
        let primary = directory.join(PRIMARY_NAME);
        workbook::verify(&primary, &second).unwrap();

        thread::scope(|scope| {
            let (staged, staged_ready) = std::sync::mpsc::channel();
            let (resume, newer_status) = std::sync::mpsc::channel();
            let database = &database;
            let directory = &directory;
            let delayed = scope.spawn(move || {
                let (old, at, candidate) = render_candidate(database, directory);
                staged.send(old.origin).unwrap();
                publish(
                    database,
                    directory,
                    candidate,
                    old,
                    at,
                    newer_status.recv().unwrap(),
                )
                .unwrap()
            });

            assert_eq!(staged_ready.recv().unwrap(), second.origin);
            database.restore_recovery_backup(earlier.backup_id).unwrap();
            let (restored, restored_at, restored_book) = render_candidate(database, directory);
            assert_eq!(restored_at, 0);
            assert_eq!(
                restored.origin.restore_generation,
                second.origin.restore_generation + 1
            );
            let status = publish(
                database,
                directory,
                restored_book,
                restored.clone(),
                restored_at,
                status,
            )
            .unwrap();
            resume.send(status).unwrap();
            let status = delayed.join().unwrap();
            assert_eq!(status.last_success.unwrap().metadata, restored);
            workbook::verify(&primary, &restored).unwrap();
        });
    }
}
