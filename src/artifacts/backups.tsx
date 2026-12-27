import { useState } from 'react'
import { Button } from '../components/ui/button'
import { Field, Section, Text } from '../master/ui'
import { artifacts, type BackupManifest } from '../native/artifacts'
import { database, storageErrorMessage } from '../native/database'
import { useArtifactStatus } from './exports'
import { useRestoreFlow } from './restore'

export function backupSummary(backup: BackupManifest) {
  const size = backup.files.reduce((total, file) => total + file.sizeBytes, 0)
  return `${new Date(backup.metadata.generatedAtUtc).toLocaleString()} · Revision ${backup.metadata.dataRevision} · Schema ${backup.metadata.schemaVersion} · ${size.toLocaleString()} bytes`
}

export function BackupManagement() {
  const { data, problem } = useArtifactStatus(artifacts.recoveryWorkspace)
  const [draft, setDraft] = useState<{
    interval: string
    retain: string
    external: string | undefined
  }>()
  const [message, setMessage] = useState('')
  const [error, setError] = useState('')
  const [pending, setPending] = useState<'snapshot' | 'backup' | 'settings'>()
  const busy = !!pending
  const [limit, setLimit] = useState(10)
  const restore = useRestoreFlow()

  async function run(
    kind: NonNullable<typeof pending>,
    operation: () => Promise<string>,
  ) {
    if (pending) return
    setPending(kind)
    setMessage('')
    setError('')
    try {
      setMessage(await operation())
    } catch (failure) {
      setError(storageErrorMessage(failure))
    } finally {
      setPending(undefined)
    }
  }

  const interval = draft?.interval ?? String(data?.policy.intervalHours ?? 24)
  const retain = draft?.retain ?? String(data?.policy.retainAutomatic ?? 14)
  const external = draft?.external
  const status = data?.status
  return (
    <Section title="Recovery backups">
      <div className="space-y-3 text-sm">
        {problem && <p role="alert">{problem}</p>}
        <p className="break-all">Local folder {data?.localDirectory ?? '…'}</p>
        <p>
          {status?.lastVerified
            ? `Latest verified local backup · ${backupSummary(status.lastVerified)}`
            : 'Waiting for a verified local backup.'}
        </p>
        {status?.failureCode && (
          <p role="alert">
            Local backup failed. Check storage space and folder access.
          </p>
        )}
        {data?.externalDirectory && (
          <>
            <p className="break-all">
              External folder {data.externalDirectory}
            </p>
            <p>
              {status?.lastExternal
                ? `Latest verified external backup · ${backupSummary(status.lastExternal)}`
                : 'Waiting for external delivery.'}
            </p>
            {status?.externalFailureCode && (
              <p role="alert">
                External copy failed. Reconnect the selected drive or check
                space and write access. The app will retry.
              </p>
            )}
          </>
        )}
        <div className="flex flex-wrap gap-2">
          <Button
            variant="primary"
            disabled={busy || status?.running}
            onClick={() =>
              void run('backup', async () => {
                const manifest = await artifacts.createRecoveryBackup()
                return `Local backup verified · ${backupSummary(manifest)}`
              })
            }
          >
            Backup now
          </Button>
          <Button
            variant="outline"
            disabled={busy}
            onClick={() =>
              void run('snapshot', async () => {
                const snapshot = await database.snapshot()
                return `SQLite transfer snapshot saved · revision ${snapshot.dataRevision} · ${snapshot.name}`
              })
            }
          >
            Create SQLite transfer snapshot
          </Button>
        </div>
        {pending === 'snapshot' && (
          <p role="status">
            Creating and verifying the SQLite transfer snapshot. Large histories
            can take several minutes.
          </p>
        )}
        <form
          className="space-y-3"
          onSubmit={(event) => {
            event.preventDefault()
            void run('settings', async () => {
              const savedFolder = data?.externalDirectory?.replace(
                /[/\\]Good Luck Footwear Recovery$/,
                '',
              )
              await artifacts.configureBackups({
                intervalHours: Number(interval),
                retainAutomatic: Number(retain),
                external: (external ?? savedFolder)?.trim() || null,
              })
              return 'Backup settings saved.'
            })
          }}
        >
          <div className="grid gap-3 sm:grid-cols-2">
            <Field label="Automatic backup interval (hours)">
              <Text
                type="number"
                required
                min={1}
                max={720}
                value={interval}
                onChange={(event) =>
                  setDraft({ interval: event.target.value, retain, external })
                }
              />
            </Field>
            <Field label="Automatic backups to keep">
              <Text
                type="number"
                required
                min={1}
                max={365}
                value={retain}
                onChange={(event) =>
                  setDraft({ interval, retain: event.target.value, external })
                }
              />
            </Field>
          </div>
          <Field label="External drive folder path">
            <Text
              value={
                external ??
                data?.externalDirectory?.replace(
                  /[/\\]Good Luck Footwear Recovery$/,
                  '',
                ) ??
                ''
              }
              placeholder="Local backups only"
              onChange={(event) =>
                setDraft({ interval, retain, external: event.target.value })
              }
            />
          </Field>
          <Button type="submit" variant="outline" disabled={busy || !data}>
            Save backup settings
          </Button>
        </form>
        {message && <p role="status">{message}</p>}
        {error && <p role="alert">{error}</p>}
        {restore.dialog}
        {!!data?.history.length && (
          <div>
            <h3 className="my-2 font-semibold">Recovery backup history</h3>
            <ul className="divide-y divide-border">
              {data.history.slice(0, limit).map((backup) => (
                <li
                  key={backup.backupId}
                  className="flex flex-wrap items-center justify-between gap-2 py-2"
                >
                  <div>
                    <p>{backupSummary(backup)}</p>
                    <p className="text-xs text-muted-foreground">
                      {backup.kind} · {backup.backupId}
                    </p>
                  </div>
                  <div className="flex gap-2">
                    <Button
                      variant="outline"
                      disabled={busy}
                      aria-label={`Verify backup ${backup.backupId}`}
                      onClick={() =>
                        void run('backup', async () => {
                          const verified = await artifacts.verifyRecoveryBackup(
                            backup.backupId,
                          )
                          return `Backup verified · ${backupSummary(verified)}`
                        })
                      }
                    >
                      Verify
                    </Button>
                    <Button
                      variant="outline"
                      disabled={busy || restore.busy}
                      aria-label={`Review restore of backup ${backup.backupId}`}
                      onClick={() =>
                        void restore.prepare({
                          type: 'recovery',
                          backupId: backup.backupId,
                          location: 'local',
                        })
                      }
                    >
                      Review restore
                    </Button>
                  </div>
                </li>
              ))}
            </ul>
            {limit < data.history.length && (
              <Button onClick={() => setLimit(limit + 10)}>
                Show older backups
              </Button>
            )}
          </div>
        )}
        {!!data?.externalHistory?.length && (
          <details>
            <summary>External recovery backups</summary>
            <ul className="my-2 space-y-2">
              {data.externalHistory.map((backup) => (
                <li
                  key={backup.backupId}
                  className="flex flex-wrap items-center justify-between gap-2"
                >
                  <span>
                    {backupSummary(backup)} · {backup.backupId}
                  </span>
                  <Button
                    variant="outline"
                    disabled={busy || restore.busy}
                    aria-label={`Review restore of external backup ${backup.backupId}`}
                    onClick={() =>
                      void restore.prepare({
                        type: 'recovery',
                        backupId: backup.backupId,
                        location: 'external',
                      })
                    }
                  >
                    Review restore
                  </Button>
                </li>
              ))}
            </ul>
          </details>
        )}
        {!!data?.sqliteSnapshots.length && (
          <details>
            <summary>
              SQLite snapshots and pre-migration recovery copies
            </summary>
            <ul className="my-2 space-y-2 break-all">
              {data.sqliteSnapshots.map((snapshot) => (
                <li key={snapshot.name}>
                  {snapshot.name} · Revision {snapshot.dataRevision} · Schema{' '}
                  {snapshot.schemaVersion}
                  <Button
                    variant="outline"
                    disabled={busy || restore.busy}
                    aria-label={`Review restore of snapshot ${snapshot.name}`}
                    onClick={() =>
                      void restore.prepare({
                        type: 'snapshot',
                        name: snapshot.name,
                      })
                    }
                  >
                    Review restore
                  </Button>
                </li>
              ))}
            </ul>
          </details>
        )}
      </div>
    </Section>
  )
}
