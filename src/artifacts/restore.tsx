import { useState } from 'react'
import { Button } from '../components/ui/button'
import { Dialog } from '../components/ui/dialog'
import { Field, Text } from '../master/ui'
import {
  artifacts,
  restoreDraftCheck,
  type RestorePreview,
  type RestoreSelection,
} from '../native/artifacts'
import { storageErrorMessage } from '../native/database'
import {
  themeKey,
  workspaceKey,
  writePreference,
} from '../workspace/preferences'

function protectDrafts() {
  return window.dispatchEvent(
    new Event(restoreDraftCheck, { cancelable: true }),
  )
}

export function useRestoreFlow() {
  const [preview, setPreview] = useState<RestorePreview>()
  const [confirmation, setConfirmation] = useState('')
  const [error, setError] = useState('')
  const [busy, setBusy] = useState(false)
  const draftMessage =
    'Save or discard open transaction drafts before restoring.'

  async function prepare(selection: RestoreSelection) {
    setError('')
    if (!protectDrafts()) {
      setError(draftMessage)
      return
    }
    setBusy(true)
    setConfirmation('')
    try {
      setPreview(await artifacts.prepareRestore(selection))
    } catch (failure) {
      setError(storageErrorMessage(failure))
    } finally {
      setBusy(false)
    }
  }

  async function confirm() {
    if (!preview || confirmation !== 'RESTORE') return
    setError('')
    if (!protectDrafts()) {
      setError(draftMessage)
      return
    }
    setBusy(true)
    try {
      const restored = await artifacts.confirmRestore(
        preview.token,
        confirmation,
      )
      if (restored.theme) writePreference(themeKey, restored.theme)
      writePreference(
        workspaceKey,
        JSON.stringify({ tabs: ['overview', 'data'], active: 'overview' }),
      )
      try {
        sessionStorage.setItem(
          'glf.restore.notice',
          `Database restored to revision ${restored.restoredDataRevision}.`,
        )
      } catch {
        // Restoration has committed and the workspace still needs to reload.
      }
      window.location.reload()
    } catch (failure) {
      setError(storageErrorMessage(failure))
      setBusy(false)
    }
  }

  function dismiss() {
    if (busy || !preview) return
    void artifacts.cancelRestore(preview.token).catch(() => {})
    setPreview(undefined)
    setError('')
  }

  const dialog = preview ? (
    <Dialog title="Review database restore" onDismiss={dismiss}>
      <div className="space-y-4 px-5 py-4 text-sm">
        <p>
          Restoring replaces the active database with the selected backup.
          Records posted after its revision will be available in the safety
          backup.
        </p>
        <dl className="space-y-1.5 break-all">
          <dt className="font-semibold">Selected backup</dt>
          <dd>{preview.backupLabel}</dd>
          {preview.backupCreatedAt && (
            <dd>{new Date(preview.backupCreatedAt).toLocaleString()}</dd>
          )}
          <dd>
            Revision {preview.backupDataRevision} · Schema{' '}
            {preview.backupSchemaVersion}
          </dd>
          <dd>
            Compatible. SQLite, accounting history and the staged image were
            verified.
          </dd>
          <dt className="font-semibold">Active database</dt>
          <dd>{preview.currentDatabase}</dd>
          <dd>
            Revision {preview.current.dataRevision} · Schema{' '}
            {preview.current.schemaVersion}
          </dd>
          <dt className="font-semibold">Verified safety backup</dt>
          <dd>{preview.safetyBackup.backupId}</dd>
        </dl>
        <form
          onSubmit={(event) => {
            event.preventDefault()
            void confirm()
          }}
          className="space-y-3"
        >
          <Field label="Type RESTORE to confirm">
            <Text
              value={confirmation}
              onChange={(event) => setConfirmation(event.target.value)}
              disabled={busy}
              autoComplete="off"
            />
          </Field>
          {error && <p role="alert">{error}</p>}
          <div className="flex flex-wrap gap-2">
            <Button
              variant="outline"
              onClick={dismiss}
              data-initial-focus
              disabled={busy}
            >
              Cancel
            </Button>
            <Button
              type="submit"
              variant="primary"
              disabled={busy || confirmation !== 'RESTORE'}
            >
              {busy ? 'Restoring…' : 'Restore database'}
            </Button>
          </div>
        </form>
      </div>
    </Dialog>
  ) : error ? (
    <p role="alert">{error}</p>
  ) : null

  return { prepare, busy: busy || !!preview, dialog }
}
