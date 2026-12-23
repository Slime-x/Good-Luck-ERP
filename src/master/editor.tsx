import { restoreDraftCheck } from '../native/artifacts'
import { isTauri } from '@tauri-apps/api/core'
import {
  getCurrentWindow,
  type CloseRequestedEvent,
} from '@tauri-apps/api/window'
import {
  createContext,
  useContext,
  type FormEvent,
  type ReactNode,
  type Ref,
  useId,
  useEffect,
  useEffectEvent,
  useRef,
  useState,
} from 'react'
import { Button } from '../components/ui/button'
import { Dialog } from '../components/ui/dialog'
import {
  type MasterData,
  type MasterRecord,
  type MasterWrite,
} from '../native/master'
import { errorMessage, useMasterWrite } from './data'

type EditChange = Exclude<MasterWrite['change'], { operation: 'archive' }>

export const value = (form: FormData, name: string) =>
  String(form.get(name) ?? '').trim()
export const optional = (form: FormData, name: string) =>
  value(form, name) || null
export const money = '[0-9]+([.][0-9]{1,2})?'
export const quantity = '[0-9]+([.][0-9]{1,6})?'

export function requestId() {
  const bytes = crypto.getRandomValues(new Uint8Array(16))
  bytes[6] = ((bytes[6] ?? 0) & 15) | 64
  bytes[8] = ((bytes[8] ?? 0) & 63) | 128
  const id = Array.from(bytes, (byte) =>
    byte.toString(16).padStart(2, '0'),
  ).join('')
  return `${id.slice(0, 8)}-${id.slice(8, 12)}-${id.slice(12, 16)}-${id.slice(16, 20)}-${id.slice(20)}`
}

export function useSave() {
  const write = useMasterWrite()
  const sent = useRef<{ key: string; id: string }>(null)
  return (change: MasterWrite['change']) => {
    const key = JSON.stringify(change)
    if (sent.current?.key !== key) sent.current = { key, id: requestId() }
    return write({ requestId: sent.current.id, change })
  }
}

const Draft = createContext(() => {})

export function useDraftChange() {
  return useContext(Draft)
}

export function FormError({
  message,
  focus,
}: {
  message: string
  focus?: Ref<HTMLParagraphElement>
}) {
  const label = useId()
  return (
    <div
      role="alert"
      aria-labelledby={label}
      className="rounded-md bg-accent p-3 text-sm"
    >
      <p id={label} ref={focus} tabIndex={focus ? -1 : undefined}>
        {message}
      </p>
    </div>
  )
}

export function Editor({
  title,
  record,
  fields,
  read,
  readPhoto,
  onDismiss,
  onSaved,
}: {
  title: string
  record?: MasterRecord
  fields: ReactNode
  read: (form: FormData) => MasterData
  readPhoto?: (form: FormData) => Promise<EditChange['photo']>
  onDismiss: () => void
  onSaved?: (record: MasterRecord) => void
}) {
  const save = useSave()
  const [initial] = useState(record)
  return (
    <DraftDialog
      title={title}
      fields={fields}
      onDismiss={onDismiss}
      submitLabel="Save"
      onSubmit={async (form) => {
        const data = read(form)
        const photo = await readPhoto?.(form)
        const saved = await save(
          initial
            ? {
                operation: 'update',
                id: initial.id,
                expectedRevision: initial.revision,
                data,
                photo,
              }
            : { operation: 'create', data, photo },
        )
        onDismiss()
        onSaved?.(saved)
      }}
    />
  )
}

export function DraftDialog({
  title,
  className,
  fields,
  review,
  onEdit,
  onDismiss,
  onSubmit,
  submitLabel,
}: {
  title: string
  className?: string
  fields: ReactNode
  review?: ReactNode
  onEdit?: () => void
  onDismiss: () => void
  onSubmit: (form: FormData) => Promise<void>
  submitLabel: string
}) {
  const [dirty, setDirty] = useState(false)
  const hasDraft = dirty || !!review
  const [confirm, setConfirm] = useState<'form' | 'window'>()
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  const saving = useRef(false)
  const keep = useRef<HTMLButtonElement>(null)
  const lastFocus = useRef<HTMLElement>(null)
  const errorText = useRef<HTMLParagraphElement>(null)

  useEffect(() => {
    if (isTauri() || (!hasDraft && !busy)) return
    function guard(event: BeforeUnloadEvent) {
      event.preventDefault()
      event.returnValue = true
    }
    window.addEventListener('beforeunload', guard)
    return () => window.removeEventListener('beforeunload', guard)
  }, [hasDraft, busy])

  useEffect(() => {
    function protectRestore(event: Event) {
      if (saving.current || hasDraft || busy) event.preventDefault()
    }
    window.addEventListener(restoreDraftCheck, protectRestore)
    return () => window.removeEventListener(restoreDraftCheck, protectRestore)
  }, [hasDraft, busy])

  const protectWindow = useEffectEvent((event: CloseRequestedEvent) => {
    if (saving.current || hasDraft) {
      event.preventDefault()
      if (!saving.current) warn('window')
    }
  })

  useEffect(() => {
    if (!isTauri()) return
    let active = true
    const listening = getCurrentWindow().onCloseRequested((event) => {
      if (active) protectWindow(event)
      else event.preventDefault()
    })
    void listening.catch((failure: unknown) => {
      if (active) setError(errorMessage(failure))
    })
    return () => {
      active = false
      void listening.then((unlisten) => unlisten()).catch(() => {})
    }
  }, [])

  useEffect(() => {
    if (confirm) keep.current?.focus()
  }, [confirm])
  useEffect(() => {
    if (error) errorText.current?.focus()
  }, [error])

  function warn(source: 'form' | 'window') {
    if (!confirm)
      lastFocus.current =
        document.activeElement instanceof HTMLElement
          ? document.activeElement
          : null
    setConfirm(source)
  }

  function dismiss() {
    if (saving.current) return
    if (confirm) continueEditing()
    else if (hasDraft) warn('form')
    else onDismiss()
  }

  function continueEditing() {
    setConfirm(undefined)
    requestAnimationFrame(() => lastFocus.current?.focus())
  }

  function discard() {
    if (confirm !== 'window') {
      onDismiss()
      return
    }
    void getCurrentWindow()
      .destroy()
      .catch((failure: unknown) => {
        setConfirm(undefined)
        setError(errorMessage(failure))
      })
  }

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    if (saving.current) return
    const form = new FormData(event.currentTarget)
    saving.current = true
    setBusy(true)
    setError('')
    try {
      await onSubmit(form)
    } catch (error) {
      setError(errorMessage(error))
    } finally {
      saving.current = false
      setBusy(false)
    }
  }

  return (
    <Dialog title={title} className={className} onDismiss={dismiss}>
      <form
        hidden={!!confirm}
        className="p-5"
        noValidate={!!review}
        onSubmit={(event) => void submit(event)}
        onChange={() => setDirty(true)}
      >
        <fieldset disabled={busy} className="grid gap-4">
          <div hidden={!!review} className={review ? '' : 'grid gap-4'}>
            <Draft.Provider value={() => setDirty(true)}>
              {fields}
            </Draft.Provider>
          </div>
          {review}
          {error && <FormError message={error} focus={errorText} />}
          <div className="flex justify-end gap-2 pt-1">
            <Button variant="outline" onClick={dismiss}>
              Cancel
            </Button>
            {review && (
              <Button
                variant="outline"
                onClick={() => {
                  setError('')
                  onEdit?.()
                }}
              >
                Edit entry
              </Button>
            )}
            <Button variant="primary" type="submit">
              {busy ? 'Working…' : submitLabel}
            </Button>
          </div>
        </fieldset>
      </form>
      {confirm && (
        <div className="space-y-4 p-5">
          <p>Discard unsaved changes?</p>
          <div className="flex flex-wrap justify-end gap-2">
            <Button variant="outline" ref={keep} onClick={continueEditing}>
              Keep editing
            </Button>
            <Button variant="primary" onClick={discard}>
              {confirm === 'window'
                ? 'Discard changes and close'
                : 'Discard changes'}
            </Button>
          </div>
        </div>
      )}
    </Dialog>
  )
}

export function Archive({
  title,
  record,
  description,
  onDismiss,
}: {
  title: string
  record: MasterRecord
  description: string
  onDismiss: () => void
}) {
  const save = useSave()
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')
  async function archive() {
    setBusy(true)
    setError('')
    try {
      await save({
        operation: 'archive',
        id: record.id,
        expectedRevision: record.revision,
      })
      onDismiss()
    } catch (error) {
      setError(errorMessage(error))
      setBusy(false)
    }
  }
  return (
    <Dialog
      title={title}
      onDismiss={() => {
        if (!busy) onDismiss()
      }}
    >
      <div className="space-y-4 p-5">
        <p className="text-sm">{description}</p>
        {error && <FormError message={error} />}
        <div className="flex justify-end gap-2">
          <Button
            data-initial-focus
            variant="outline"
            disabled={busy}
            onClick={onDismiss}
          >
            Cancel
          </Button>
          <Button
            variant="primary"
            disabled={busy}
            onClick={() => void archive()}
          >
            {busy ? 'Archiving…' : 'Archive'}
          </Button>
        </div>
      </div>
    </Dialog>
  )
}
