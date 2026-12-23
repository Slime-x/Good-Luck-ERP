import { useEffect, useState } from 'react'
import { Button } from '../components/ui/button'
import { Field, Section, Text } from '../master/ui'
import { artifacts, type ArtifactExportStatus } from '../native/artifacts'
import { storageErrorMessage } from '../native/database'

export function useArtifactStatus<T>(load: () => Promise<T>) {
  const [data, setData] = useState<T>()
  const [problem, setProblem] = useState('')
  useEffect(() => {
    let alive = true
    let next: ReturnType<typeof setTimeout>
    async function read() {
      try {
        const result = await load()
        if (alive) {
          setData(result)
          setProblem('')
        }
      } catch (error) {
        if (alive) setProblem(storageErrorMessage(error))
      } finally {
        if (alive) next = setTimeout(read, 1500)
      }
    }
    void read()
    return () => {
      alive = false
      clearTimeout(next)
    }
  }, [load])
  return { data, problem }
}

export function exportMessage(status: ArtifactExportStatus) {
  const { current, export: job } = status
  if (job.failure === 'replacement')
    return job.alternate
      ? `The main workbook could not be replaced. Revision ${job.alternate.metadata.dataRevision} is available as ${job.alternate.name}. Close the workbook to let the app retry.`
      : 'The main workbook could not be replaced. Close the workbook or check folder access. The app will retry.'
  if (job.failure === 'destination')
    return 'The export folder is unavailable. Check folder access and available space. The app will retry.'
  if (job.failure)
    return 'The workbook could not be generated. The app will retry.'
  if (!job.lastSuccess) return 'Preparing the workbook.'
  const { metadata, name } = job.lastSuccess
  const pending =
    job.phase === 'pending' ||
    job.phase === 'running' ||
    metadata.dataRevision !== current?.dataRevision ||
    metadata.origin.databaseId !== current?.origin.databaseId ||
    metadata.origin.restoreGeneration !== current?.origin.restoreGeneration
  return `Revision ${metadata.dataRevision} saved as ${name}.${pending ? ' An update is pending.' : ''}`
}

export function ExcelExports() {
  const { data, problem } = useArtifactStatus(artifacts.exportStatus)
  const [draft, setDraft] = useState<{ directory: string; delay: string }>()
  const [error, setError] = useState('')
  const [notice, setNotice] = useState('')
  const [busy, setBusy] = useState(false)
  const directory = draft?.directory ?? data?.settings.directory ?? ''
  const delay = draft?.delay ?? String(data?.settings.debounceMs ?? 750)

  async function act(save: boolean) {
    setBusy(true)
    setError('')
    setNotice('')
    try {
      if (save) {
        await artifacts.configureExport({
          directory: directory.trim() || null,
          debounceMs: Number(delay),
        })
        setNotice('Export settings saved.')
      } else {
        await artifacts.queueExport()
        setNotice('Workbook export requested.')
      }
    } catch (failure) {
      setError(storageErrorMessage(failure))
    } finally {
      setBusy(false)
    }
  }

  return (
    <Section title="Excel export">
      <p role="status" className="mb-3 text-sm text-muted-foreground">
        {problem || (data ? exportMessage(data) : 'Reading export status.')}
      </p>
      {data && <p className="mb-3 text-xs break-all">{data.directory}</p>}
      <form
        className="space-y-3"
        onSubmit={(event) => {
          event.preventDefault()
          void act(true)
        }}
      >
        <div className="grid gap-3 sm:grid-cols-[2fr_1fr]">
          <Field label="Export folder path">
            <Text
              value={directory}
              placeholder="Use managed export folder"
              onChange={(event) =>
                setDraft({ directory: event.target.value, delay })
              }
            />
          </Field>
          <Field label="Export delay (milliseconds)">
            <Text
              type="number"
              min={1}
              max={5000}
              required
              value={delay}
              onChange={(event) =>
                setDraft({ directory, delay: event.target.value })
              }
            />
          </Field>
        </div>
        <div className="flex flex-wrap gap-2">
          <Button type="submit" variant="outline" disabled={busy || !data}>
            Save export settings
          </Button>
          <Button
            variant="primary"
            disabled={busy || !data}
            onClick={() => void act(false)}
          >
            Export now
          </Button>
        </div>
      </form>
      {notice && (
        <p role="status" className="mt-2 text-sm">
          {notice}
        </p>
      )}
      {error && (
        <p role="alert" className="mt-2 text-sm">
          {error}
        </p>
      )}
    </Section>
  )
}
