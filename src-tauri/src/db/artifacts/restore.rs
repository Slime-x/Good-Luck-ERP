use rusqlite::OpenFlags;
use serde::{Deserialize, Serialize};
use tempfile::NamedTempFile;
use uuid::Uuid;

use super::{
    ArtifactMetadata, BackupManifest, BackupTheme,
    backup::{BackupKind, StagedBackup},
};
use crate::{
    Error, Result,
    db::{DATABASE_FILE, Database, open_connection, snapshot},
};

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BackupLocation {
    Local,
    External,
}

#[derive(Debug, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum RestoreSelection {
    Recovery {
        backup_id: Uuid,
        location: BackupLocation,
    },
    Snapshot {
        name: String,
    },
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RestorePreview {
    pub token: Uuid,
    pub backup_label: String,
    pub backup_created_at: Option<String>,
    pub backup_schema_version: u32,
    pub backup_data_revision: String,
    pub current: ArtifactMetadata,
    pub current_database: std::path::PathBuf,
    pub safety_backup: BackupManifest,
    pub theme: Option<BackupTheme>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreResult {
    pub restored_data_revision: String,
    pub theme: Option<BackupTheme>,
}

pub(super) struct RestorePlan {
    preview: RestorePreview,
    image: NamedTempFile,
    at: i64,
}

impl Database {
    pub fn prepare_recovery_restore(&self, selection: RestoreSelection) -> Result<RestorePreview> {
        let _job = self
            .artifacts
            .backup_job
            .try_lock()
            .map_err(|_| Error::BackupInProgress)?;
        *self
            .artifacts
            .restore_plan
            .lock()
            .map_err(|_| Error::Storage)? = None;
        let (image, version, at, name, created, theme) = match selection {
            RestoreSelection::Recovery {
                backup_id,
                location,
            } => {
                let StagedBackup {
                    manifest,
                    image,
                    revision,
                    settings,
                } = self.verified_recovery(backup_id, location)?;
                (
                    image,
                    manifest.metadata.schema_version,
                    revision,
                    manifest.backup_id.to_string(),
                    Some(manifest.metadata.generated_at_utc),
                    settings.theme,
                )
            }
            RestoreSelection::Snapshot { name } => {
                let (image, version, at) = self.stage_named_snapshot(&name)?;
                let db = open_connection(image.path(), OpenFlags::SQLITE_OPEN_READ_ONLY)
                    .map_err(|_| Error::InvalidSnapshot)?;
                snapshot::check_image(&db, version, at)?;
                let created = self
                    .directory
                    .join("backups")
                    .join(&name)
                    .metadata()?
                    .modified()?;
                let created =
                    crate::db::timestamps::format_posted_at(time::OffsetDateTime::from(created));
                (image, version, at, name, Some(created), None)
            }
        };

        let safety_backup = self.create_backup(BackupKind::Safety)?;
        let preview = RestorePreview {
            token: Uuid::new_v4(),
            backup_label: name,
            backup_created_at: created,
            backup_schema_version: version,
            backup_data_revision: at.to_string(),
            current: safety_backup.metadata.clone(),
            current_database: self.directory.join(DATABASE_FILE),
            safety_backup,
            theme,
        };
        *self
            .artifacts
            .restore_plan
            .lock()
            .map_err(|_| Error::Storage)? = Some(RestorePlan {
            preview: preview.clone(),
            image,
            at,
        });
        Ok(preview)
    }

    pub fn cancel_recovery_restore(&self, token: Uuid) -> Result<()> {
        let mut pending = self
            .artifacts
            .restore_plan
            .lock()
            .map_err(|_| Error::Storage)?;
        if pending
            .as_ref()
            .is_some_and(|plan| plan.preview.token == token)
        {
            *pending = None;
        }
        Ok(())
    }

    pub fn confirm_recovery_restore(
        &self,
        token: Uuid,
        confirmation: &str,
    ) -> Result<RestoreResult> {
        if confirmation != "RESTORE" {
            return Err(Error::InvalidInput(
                "Type RESTORE to confirm the database replacement.",
            ));
        }
        let _job = self
            .artifacts
            .backup_job
            .try_lock()
            .map_err(|_| Error::BackupInProgress)?;
        let plan = {
            let mut pending = self
                .artifacts
                .restore_plan
                .lock()
                .map_err(|_| Error::Storage)?;
            if !pending
                .as_ref()
                .is_some_and(|plan| plan.preview.token == token)
            {
                return Err(Error::InvalidInput(
                    "Prepare the backup again before restoring.",
                ));
            }
            pending.take().ok_or(Error::Storage)?
        };
        let preview = plan.preview;
        if self.verify_recovery_backup(preview.safety_backup.backup_id)? != preview.safety_backup {
            return Err(Error::InvalidSnapshot);
        }
        self.activate_staged(
            &plan.image,
            preview.backup_schema_version,
            plan.at,
            Some(&preview.current),
        )?;
        Ok(RestoreResult {
            restored_data_revision: preview.backup_data_revision,
            theme: preview.theme,
        })
    }
}
