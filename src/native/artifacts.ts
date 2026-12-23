import { invoke } from '@tauri-apps/api/core'
import type { DatabaseSnapshot } from './database'

export type ArtifactMetadata = {
  origin: {
    databaseId: string
    restoreGeneration: number
  }
  schemaVersion: number
  dataRevision: string
  generatedAtUtc: string
}

export type ExportArtifact = {
  name: string
  exportFormatVersion: number
  metadata: ArtifactMetadata
}

export type ExportSettings = { directory: string | null; debounceMs: number }

export type ArtifactExportStatus = {
  settings: ExportSettings
  directory: string
  current: ArtifactMetadata | null
  export: {
    phase: 'pending' | 'running' | 'ready' | 'retryPending'
    lastSuccess: ExportArtifact | null
    alternate: ExportArtifact | null
    failure: 'snapshot' | 'workbook' | 'destination' | 'replacement' | null
    attempts: number
  }
}

export type BackupManifest = {
  backupFormatVersion: number
  backupId: string
  metadata: ArtifactMetadata
  kind: 'manual' | 'automatic' | 'safety'
  files: { name: string; sizeBytes: number; sha256: string }[]
}

export type ArtifactBackupStatus = {
  running: boolean
  lastVerified: BackupManifest | null
  failureCode: string | null
  lastExternal: BackupManifest | null
  externalFailureCode: string | null
}

export type BackupWorkspace = {
  status: ArtifactBackupStatus
  policy: {
    intervalHours: number
    retainAutomatic: number
    external: { folder: string } | null
  }
  localDirectory: string
  externalDirectory: string | null
  history: BackupManifest[]
  externalHistory: BackupManifest[]
  sqliteSnapshots: DatabaseSnapshot[]
}

export const restoreDraftCheck = 'glf:check-restore-drafts'

export type RestoreSelection =
  | { type: 'recovery'; backupId: string; location: 'local' | 'external' }
  | { type: 'snapshot'; name: string }

export type RestorePreview = {
  token: string
  backupLabel: string
  backupCreatedAt: string | null
  backupSchemaVersion: number
  backupDataRevision: string
  current: ArtifactMetadata
  currentDatabase: string
  safetyBackup: BackupManifest
  theme: 'light' | 'dark' | null
}

export const artifacts = {
  exportStatus: () => invoke<ArtifactExportStatus>('artifact_export_status'),
  configureExport: (settings: ExportSettings) =>
    invoke<void>('configure_artifact_export', { settings }),
  queueExport: () => invoke<void>('queue_artifact_export'),
  backupStatus: () => invoke<ArtifactBackupStatus>('artifact_backup_status'),
  recoveryWorkspace: () => invoke<BackupWorkspace>('recovery_workspace'),
  configureBackups: (input: {
    intervalHours: number
    retainAutomatic: number
    external: string | null
  }) => invoke<void>('configure_recovery_backups', input),
  saveTheme: (theme: 'light' | 'dark') =>
    invoke<void>('save_recovery_theme', { theme }),
  prepareRestore: (selection: RestoreSelection) =>
    invoke<RestorePreview>('prepare_recovery_restore', { selection }),
  confirmRestore: (token: string, confirmation: string) =>
    invoke<{ restoredDataRevision: string; theme: 'light' | 'dark' | null }>(
      'confirm_recovery_restore',
      { token, confirmation },
    ),
  cancelRestore: (token: string) =>
    invoke<void>('cancel_recovery_restore', { token }),
  createRecoveryBackup: () => invoke<BackupManifest>('create_recovery_backup'),
  verifyRecoveryBackup: (backupId: string) =>
    invoke<BackupManifest>('verify_recovery_backup', { backupId }),
}
