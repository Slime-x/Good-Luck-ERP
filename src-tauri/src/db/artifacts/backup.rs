use std::{
    fs::{self, File},
    io::{Read, Write, copy},
    path::{Path, PathBuf},
    sync::Arc,
    thread,
    time::Duration,
};

use rusqlite::OpenFlags;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tempfile::NamedTempFile;
use time::OffsetDateTime;
use uuid::Uuid;

use super::{
    ArtifactMetadata, load_settings, read_json, save_settings, selected_directory, sync_directory,
    write_json,
};
use crate::{
    Error, Result,
    db::{Database, Snapshot, ensure_directory, open_connection, parse_revision, snapshot},
};

const FORMAT_VERSION: u32 = 2;
const MANIFEST_FILE: &str = "manifest.json";
const IMAGE_FILE: &str = "database.sqlite3";
const SETTINGS_FILE: &str = "settings.json";
const POLICY_FILE: &str = "backup-policy.json";
const DELIVERY_FILE: &str = "backup-delivery.json";
const DEVICE_MARKER: &str = ".glf-recovery-destination.json";
const EXTERNAL_FOLDER: &str = "Good Luck Footwear Recovery";

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BackupKind {
    #[default]
    Manual,
    Automatic,
    Safety,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BackupManifest {
    pub backup_format_version: u32,
    pub backup_id: Uuid,
    pub metadata: ArtifactMetadata,
    #[serde(default)]
    pub kind: BackupKind,
    pub files: Vec<BackupFile>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BackupFile {
    pub name: String,
    pub size_bytes: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BackupTheme {
    Light,
    Dark,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RecoverySettings {
    pub theme: Option<BackupTheme>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BackupPolicy {
    pub interval_hours: u32,
    pub retain_automatic: usize,
    external: Option<ExternalTarget>,
}

impl Default for BackupPolicy {
    fn default() -> Self {
        Self {
            interval_hours: 24,
            retain_automatic: 14,
            external: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ExternalTarget {
    folder: PathBuf,
    marker: Uuid,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Delivery {
    marker: Uuid,
    manifest: BackupManifest,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupStatus {
    pub running: bool,
    pub last_verified: Option<BackupManifest>,
    pub last_external: Option<BackupManifest>,
    pub failure_code: Option<&'static str>,
    pub external_failure_code: Option<&'static str>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupWorkspace {
    pub status: BackupStatus,
    pub policy: BackupPolicy,
    pub local_directory: PathBuf,
    pub external_directory: Option<PathBuf>,
    pub history: Vec<BackupManifest>,
    pub external_history: Vec<BackupManifest>,
    pub sqlite_snapshots: Vec<Snapshot>,
}

pub(super) struct StagedBackup {
    pub manifest: BackupManifest,
    pub image: NamedTempFile,
    pub revision: i64,
    pub settings: RecoverySettings,
}

impl Database {
    pub fn start_backup_schedule(self: &Arc<Self>) -> Result<()> {
        let database = Arc::downgrade(self);
        thread::Builder::new()
            .name("recovery-backup".into())
            .spawn(move || {
                while let Some(database) = database.upgrade() {
                    let _ = database.run_backup_schedule();
                    drop(database);
                    thread::sleep(Duration::from_secs(15));
                }
            })?;
        Ok(())
    }

    fn recovery_root(&self) -> PathBuf {
        self.directory.join("recovery")
    }

    pub fn backup_status(&self) -> Result<BackupStatus> {
        Ok(self
            .artifacts
            .backup_status
            .lock()
            .map_err(|_| Error::Storage)?
            .clone())
    }

    pub fn backup_workspace(&self) -> Result<BackupWorkspace> {
        let policy: BackupPolicy = load_settings(&self.directory.join(POLICY_FILE))?;
        let local_directory = self.recovery_root();
        let external_directory = policy.external.as_ref().map(|target| target.folder.clone());
        let external_history = policy
            .external
            .as_ref()
            .filter(|target| check_target(target).is_ok())
            .and_then(|target| history(&target.folder).ok())
            .unwrap_or_default();
        let history = history(&local_directory)?;
        Ok(BackupWorkspace {
            status: self.backup_status()?,
            policy,
            local_directory,
            external_directory,
            history,
            external_history,
            sqlite_snapshots: self.list_snapshots()?,
        })
    }

    pub fn save_recovery_theme(&self, theme: BackupTheme) -> Result<()> {
        save_settings(
            &self.directory.join(SETTINGS_FILE),
            &RecoverySettings { theme: Some(theme) },
        )
    }

    pub fn configure_backup(
        &self,
        interval_hours: u32,
        retain_automatic: usize,
        external: Option<PathBuf>,
    ) -> Result<()> {
        if !(1..=24 * 30).contains(&interval_hours) || !(1..=365).contains(&retain_automatic) {
            return Err(Error::InvalidInput(
                "Use 1–720 hours and keep 1–365 automatic backups.",
            ));
        }
        let _job = self
            .artifacts
            .backup_job
            .try_lock()
            .map_err(|_| Error::BackupInProgress)?;
        let previous: BackupPolicy = load_settings(&self.directory.join(POLICY_FILE))?;
        let external = external
            .map(|path| {
                if let Some(target) = &previous.external
                    && (target.folder == path.join(EXTERNAL_FOLDER)
                        || path
                            .canonicalize()
                            .is_ok_and(|folder| target.folder == folder.join(EXTERNAL_FOLDER)))
                {
                    return Ok(target.clone());
                }
                let folder = selected_directory(&path, &self.directory)?.join(EXTERNAL_FOLDER);
                ensure_directory(&folder)?;
                let marker_path = folder.join(DEVICE_MARKER);
                let marker = match marker_path.symlink_metadata() {
                    Ok(_) => read_json(&marker_path)?,
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                        let marker = Uuid::new_v4();
                        write_json(&mut File::create_new(&marker_path)?, &marker)?;
                        sync_directory(&folder)?;
                        marker
                    }
                    Err(error) => return Err(error.into()),
                };
                Ok::<_, Error>(ExternalTarget { folder, marker })
            })
            .transpose()?;
        save_settings(
            &self.directory.join(POLICY_FILE),
            &BackupPolicy {
                interval_hours,
                retain_automatic,
                external,
            },
        )?;
        let mut status = self
            .artifacts
            .backup_status
            .lock()
            .map_err(|_| Error::Storage)?;
        status.last_external = None;
        status.external_failure_code = None;
        Ok(())
    }

    pub fn create_recovery_backup(&self) -> Result<BackupManifest> {
        let _job = self
            .artifacts
            .backup_job
            .try_lock()
            .map_err(|_| Error::BackupInProgress)?;
        self.create_backup(BackupKind::Manual)
    }

    pub(super) fn create_backup(&self, kind: BackupKind) -> Result<BackupManifest> {
        {
            let mut status = self
                .artifacts
                .backup_status
                .lock()
                .map_err(|_| Error::Storage)?;
            status.running = true;
            status.failure_code = None;
        }
        let result = self.publish_recovery_backup(kind);
        let mut status = self
            .artifacts
            .backup_status
            .lock()
            .map_err(|_| Error::Storage)?;
        status.running = false;
        match &result {
            Ok(manifest) => status.last_verified = Some(manifest.clone()),
            Err(error) => status.failure_code = Some(error.code()),
        }
        result
    }

    fn publish_recovery_backup(&self, kind: BackupKind) -> Result<BackupManifest> {
        let root = self.recovery_root();
        ensure_directory(&root)?;
        let temporary = tempfile::tempdir_in(&root)?;
        let image = temporary.path().join(IMAGE_FILE);
        let image_file = File::options().write(true).create_new(true).open(&image)?;
        let metadata = self.artifact_view(|view, metadata, at| {
            if snapshot::write_image(view, &image)? != (metadata.schema_version, at) {
                return Err(Error::InvalidSnapshot);
            }
            Ok(metadata)
        })?;
        image_file.sync_all()?;
        drop(image_file);
        let settings: RecoverySettings = load_settings(&self.directory.join(SETTINGS_FILE))?;
        let settings_file = temporary.path().join(SETTINGS_FILE);
        write_json(&mut File::create_new(&settings_file)?, &settings)?;
        let manifest = BackupManifest {
            backup_format_version: FORMAT_VERSION,
            backup_id: Uuid::new_v4(),
            metadata,
            kind,
            files: vec![
                inventory(&image, IMAGE_FILE)?,
                inventory(&settings_file, SETTINGS_FILE)?,
            ],
        };
        let manifest_path = temporary.path().join(MANIFEST_FILE);
        write_json(&mut File::create_new(&manifest_path)?, &manifest)?;
        if read_json::<BackupManifest>(&manifest_path)? != manifest
            || read_json::<RecoverySettings>(&settings_file)? != settings
        {
            return Err(Error::InvalidSnapshot);
        }
        sync_directory(temporary.path())?;
        fs::rename(
            temporary.path(),
            root.join(backup_name(kind, manifest.backup_id)),
        )?;
        sync_directory(&root)?;
        Ok(manifest)
    }

    pub fn verify_recovery_backup(&self, id: Uuid) -> Result<BackupManifest> {
        Ok(self
            .verified_stage(&find_backup(&self.recovery_root(), id)?)?
            .manifest)
    }

    /// Rust recovery boundary. The desktop must obtain confirmation before invoking this.
    pub fn restore_recovery_backup(&self, id: Uuid) -> Result<Snapshot> {
        let staged = self.stage_recovery_backup(id)?;
        self.restore_staged(
            &staged.image,
            staged.manifest.metadata.schema_version,
            staged.revision,
        )
    }

    pub(super) fn stage_recovery_backup(&self, id: Uuid) -> Result<StagedBackup> {
        self.stage_bundle(&find_backup(&self.recovery_root(), id)?)
    }

    fn stage_bundle(&self, source: &Path) -> Result<StagedBackup> {
        let manifest = read_manifest(source)?;
        let revision =
            parse_revision(&manifest.metadata.data_revision).map_err(|_| Error::InvalidSnapshot)?;
        let image = snapshot::stage(&source.join(IMAGE_FILE), &self.directory)?;
        if inventory(image.path(), IMAGE_FILE)? != manifest.files[0] {
            return Err(Error::InvalidSnapshot);
        }
        let settings = if manifest.backup_format_version == FORMAT_VERSION {
            let path = source.join(SETTINGS_FILE);
            let bytes = super::read_metadata_bytes(&path)?;
            if bytes.len() as u64 != manifest.files[1].size_bytes
                || hex_digest(Sha256::digest(&bytes)) != manifest.files[1].sha256
            {
                return Err(Error::InvalidSnapshot);
            }
            serde_json::from_slice(&bytes).map_err(|_| Error::InvalidSnapshot)?
        } else {
            RecoverySettings::default()
        };
        Ok(StagedBackup {
            manifest,
            image,
            revision,
            settings,
        })
    }

    pub(super) fn verified_recovery(
        &self,
        id: Uuid,
        location: super::restore::BackupLocation,
    ) -> Result<StagedBackup> {
        let root = match location {
            super::restore::BackupLocation::Local => self.recovery_root(),
            super::restore::BackupLocation::External => {
                let policy: BackupPolicy = load_settings(&self.directory.join(POLICY_FILE))?;
                let target = policy.external.ok_or(Error::InvalidSnapshot)?;
                check_target(&target)?;
                target.folder
            }
        };
        self.verified_stage(&find_backup(&root, id)?)
    }

    fn verified_stage(&self, source: &Path) -> Result<StagedBackup> {
        let staged = self.stage_bundle(source)?;
        let image = open_connection(staged.image.path(), OpenFlags::SQLITE_OPEN_READ_ONLY)
            .map_err(|_| Error::InvalidSnapshot)?;
        snapshot::check_image(
            &image,
            staged.manifest.metadata.schema_version,
            staged.revision,
        )?;
        Ok(staged)
    }

    fn run_backup_schedule(&self) -> Result<()> {
        let Ok(_job) = self.artifacts.backup_job.try_lock() else {
            return Ok(());
        };
        let result = self.refresh_backups_at(OffsetDateTime::now_utc());
        if let Err(error) = &result {
            self.artifacts
                .backup_status
                .lock()
                .map_err(|_| Error::Storage)?
                .failure_code = Some(error.code());
        }
        result
    }

    pub(super) fn refresh_backups_at(&self, now: OffsetDateTime) -> Result<()> {
        let policy: BackupPolicy = load_settings(&self.directory.join(POLICY_FILE))?;
        let root = self.recovery_root();
        let local_history = history(&root)?;
        let mut latest = self.backup_status()?.last_verified;
        if latest.is_none() {
            latest = local_history
                .iter()
                .find_map(|item| self.verify_recovery_backup(item.backup_id).ok());
            self.artifacts
                .backup_status
                .lock()
                .map_err(|_| Error::Storage)?
                .last_verified = latest.clone();
        }
        let due = latest
            .as_ref()
            .and_then(|item| {
                crate::db::timestamps::parse_posted_at(&item.metadata.generated_at_utc).ok()
            })
            .is_none_or(|date| (now - date).whole_hours() >= i64::from(policy.interval_hours));
        if due {
            let created = self.create_backup(BackupKind::Automatic)?;
            // The new verified local image remains even if a later retention operation fails.
            prune_automatic(&root, &local_history, policy.retain_automatic.clamp(1, 365))?;
            latest = Some(created);
        }
        if let (Some(target), Some(manifest)) = (&policy.external, latest) {
            let delivery_path = self.directory.join(DELIVERY_FILE);
            let status = self.backup_status()?;
            // A receipt describes the last successful delivery. Reopen the copy
            // after startup or a failed destination check before clearing errors.
            let recheck = status.last_external.is_none() || status.external_failure_code.is_some();
            let delivered = status.last_external.or_else(|| {
                read_json::<Delivery>(&delivery_path)
                    .ok()
                    .filter(|delivery| delivery.marker == target.marker)
                    .map(|delivery| delivery.manifest)
            });
            let external_copy = target
                .folder
                .join(backup_name(manifest.kind, manifest.backup_id));
            let needs_transfer = recheck
                || delivered
                    .as_ref()
                    .is_none_or(|old| old.backup_id != manifest.backup_id)
                || !external_copy
                    .symlink_metadata()
                    .is_ok_and(|entry| entry.is_dir());
            let result = check_target(target).and_then(|()| {
                if !needs_transfer {
                    return Ok(());
                }
                self.transfer_backup(target, &root, &manifest)?;
                save_settings(
                    &delivery_path,
                    &Delivery {
                        marker: target.marker,
                        manifest: manifest.clone(),
                    },
                )?;
                if manifest.kind == BackupKind::Automatic {
                    let prior: Vec<_> = history(&target.folder)?
                        .into_iter()
                        .filter(|item| {
                            item.backup_id != manifest.backup_id
                                && item.metadata.origin.database_id
                                    == manifest.metadata.origin.database_id
                        })
                        .collect();
                    prune_automatic(
                        &target.folder,
                        &prior,
                        policy.retain_automatic.clamp(1, 365),
                    )?;
                }
                Ok(())
            });
            let mut status = self
                .artifacts
                .backup_status
                .lock()
                .map_err(|_| Error::Storage)?;
            match result {
                Ok(()) => {
                    status.last_external = Some(manifest);
                    status.external_failure_code = None;
                }
                Err(error) => {
                    status.last_external = delivered;
                    status.external_failure_code = Some(error.code());
                }
            }
        }
        Ok(())
    }

    fn transfer_backup(
        &self,
        target: &ExternalTarget,
        root: &Path,
        manifest: &BackupManifest,
    ) -> Result<()> {
        let name = backup_name(manifest.kind, manifest.backup_id);
        let destination = target.folder.join(&name);
        if destination.symlink_metadata().is_ok() {
            if self.verified_stage(&destination)?.manifest == *manifest {
                return Ok(());
            }
            return Err(Error::InvalidSnapshot);
        }
        let source = root.join(&name);
        let staged = self.verified_stage(&source)?;
        if staged.manifest != *manifest {
            return Err(Error::InvalidSnapshot);
        }
        check_target(target)?;
        let temporary = tempfile::tempdir_in(&target.folder)?;
        let image = temporary.path().join(IMAGE_FILE);
        fs::copy(staged.image.path(), &image)?;
        File::options().write(true).open(&image)?.sync_all()?;
        if manifest.backup_format_version == FORMAT_VERSION {
            write_json(
                &mut File::create_new(temporary.path().join(SETTINGS_FILE))?,
                &staged.settings,
            )?;
        }
        write_json(
            &mut File::create_new(temporary.path().join(MANIFEST_FILE))?,
            manifest,
        )?;
        check_content(temporary.path(), manifest)?;
        sync_directory(temporary.path())?;
        check_target(target)?;
        fs::rename(temporary.path(), destination)?;
        sync_directory(&target.folder)
    }
}

fn check_target(target: &ExternalTarget) -> Result<()> {
    if !target.folder.symlink_metadata().is_ok_and(|m| m.is_dir())
        || target.folder.canonicalize()? != target.folder
        || read_json::<Uuid>(&target.folder.join(DEVICE_MARKER))? != target.marker
    {
        return Err(Error::Storage);
    }
    Ok(())
}

fn backup_name(kind: BackupKind, id: Uuid) -> String {
    match kind {
        BackupKind::Manual => format!("backup-{id}"),
        BackupKind::Automatic => format!("backup-auto-{id}"),
        BackupKind::Safety => format!("backup-safety-{id}"),
    }
}

fn find_backup(root: &Path, id: Uuid) -> Result<PathBuf> {
    if id.is_nil() || !root.symlink_metadata().is_ok_and(|m| m.is_dir()) {
        return Err(Error::InvalidSnapshot);
    }
    for kind in [
        BackupKind::Manual,
        BackupKind::Automatic,
        BackupKind::Safety,
    ] {
        let directory = root.join(backup_name(kind, id));
        if directory.symlink_metadata().is_ok_and(|m| m.is_dir()) {
            let manifest = read_manifest(&directory)?;
            if manifest.backup_id == id && manifest.kind == kind {
                return Ok(directory);
            }
        }
    }
    Err(Error::InvalidSnapshot)
}

fn history(root: &Path) -> Result<Vec<BackupManifest>> {
    match root.symlink_metadata() {
        Ok(metadata) if metadata.is_dir() => (),
        Ok(_) => return Err(Error::Storage),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error.into()),
    }
    let mut items = Vec::new();
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        if !entry.file_type()?.is_dir()
            || !entry.file_name().to_string_lossy().starts_with("backup-")
        {
            continue;
        }
        if let Ok(manifest) = read_manifest(&entry.path())
            && entry.file_name()
                == std::ffi::OsStr::new(&backup_name(manifest.kind, manifest.backup_id))
        {
            items.push(manifest);
        }
    }
    items.sort_by(|a, b| {
        b.metadata
            .generated_at_utc
            .cmp(&a.metadata.generated_at_utc)
            .then_with(|| b.backup_id.cmp(&a.backup_id))
    });
    Ok(items)
}

fn prune_automatic(root: &Path, prior: &[BackupManifest], keep: usize) -> Result<()> {
    for item in prior
        .iter()
        .filter(|item| item.kind == BackupKind::Automatic)
        .skip(keep - 1)
    {
        let path = find_backup(root, item.backup_id)?;
        if read_manifest(&path)? != *item {
            continue;
        }
        // Remove only the inventory of an app-owned automatic version.
        for file in &item.files {
            fs::remove_file(path.join(&file.name))?;
        }
        fs::remove_file(path.join(MANIFEST_FILE))?;
        fs::remove_dir(path)?;
    }
    sync_directory(root)
}

fn read_manifest(source: &Path) -> Result<BackupManifest> {
    if !source.symlink_metadata().is_ok_and(|m| m.is_dir()) {
        return Err(Error::InvalidSnapshot);
    }
    let manifest: BackupManifest =
        read_json(&source.join(MANIFEST_FILE)).map_err(|_| Error::InvalidSnapshot)?;
    let names: &[&str] = match manifest.backup_format_version {
        1 => &[IMAGE_FILE],
        FORMAT_VERSION => &[IMAGE_FILE, SETTINGS_FILE],
        _ => return Err(Error::InvalidSnapshot),
    };
    if manifest.backup_id.is_nil()
        || manifest.metadata.origin.database_id.is_nil()
        || crate::db::timestamps::parse_posted_at(&manifest.metadata.generated_at_utc).is_err()
        || manifest
            .files
            .iter()
            .map(|file| file.name.as_str())
            .ne(names.iter().copied())
        || fs::read_dir(source)?.take(names.len() + 2).count() != names.len() + 1
    {
        return Err(Error::InvalidSnapshot);
    }
    for file in &manifest.files {
        let metadata = source.join(&file.name).symlink_metadata()?;
        let limit = if file.name == IMAGE_FILE {
            snapshot::MAX_IMAGE_BYTES
        } else {
            super::MAX_METADATA_BYTES
        };
        if !metadata.is_file() || metadata.len() != file.size_bytes || metadata.len() > limit {
            return Err(Error::InvalidSnapshot);
        }
    }
    Ok(manifest)
}

fn check_content(directory: &Path, manifest: &BackupManifest) -> Result<()> {
    if read_manifest(directory)? != *manifest {
        return Err(Error::InvalidSnapshot);
    }
    for file in &manifest.files {
        if inventory(&directory.join(&file.name), &file.name)? != *file {
            return Err(Error::InvalidSnapshot);
        }
    }
    Ok(())
}

fn inventory(path: &Path, name: &str) -> Result<BackupFile> {
    let input = crate::db::open_regular_input(path)?;
    let limit = if name == IMAGE_FILE {
        snapshot::MAX_IMAGE_BYTES
    } else {
        super::MAX_METADATA_BYTES
    };
    let metadata = input.metadata()?;
    if metadata.len() > limit {
        return Err(Error::InvalidSnapshot);
    }
    let mut digest = Sha256::new();
    let size_bytes = copy(&mut input.take(limit + 1), &mut DigestWriter(&mut digest))?;
    if size_bytes != metadata.len() || size_bytes > limit {
        return Err(Error::InvalidSnapshot);
    }
    Ok(BackupFile {
        name: name.into(),
        size_bytes,
        sha256: hex_digest(digest.finalize()),
    })
}

fn hex_digest(bytes: impl AsRef<[u8]>) -> String {
    bytes
        .as_ref()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

struct DigestWriter<'a>(&'a mut Sha256);
impl Write for DigestWriter<'_> {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.update(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
