import { useEffect, useRef, useState } from 'react'
import { Dialog } from '../../components/ui/dialog'
import { Button } from '../../components/ui/button'
import { Field, Select } from '../../master/ui'
import { errorMessage } from '../../master/data'
import type { Printable } from './model'
import type { DocumentLayout, Orientation } from './layout'
import { createLayout, renderPage } from './render'
import { exportReport } from './files'

export function PrintPreview({
  model,
  onDismiss,
}: {
  model: Printable
  onDismiss: () => void
}) {
  const [orientation, setOrientation] = useState<Orientation>(
    model.kind === 'customerStatement' || model.columns.length > 6
      ? 'landscape'
      : 'portrait',
  )
  const [page, setPage] = useState(0)
  const [notice, setNotice] = useState('')
  const [error, setError] = useState('')
  const [busy, setBusy] = useState(false)
  const [result, setResult] = useState<{
    model: Printable
    orientation: Orientation
    layout?: DocumentLayout
    error?: string
  }>()
  useEffect(() => {
    const controller = new AbortController()
    void createLayout(model, orientation, controller.signal).then(
      (layout) => {
        if (!controller.signal.aborted)
          setResult({ model, orientation, layout })
      },
      (cause: unknown) => {
        if (!controller.signal.aborted)
          setResult({ model, orientation, error: errorMessage(cause) })
      },
    )
    return () => controller.abort()
  }, [model, orientation])
  const current =
    result?.model === model && result.orientation === orientation
      ? result
      : undefined
  const layout = current?.layout
  const preview = useRef<HTMLCanvasElement>(null)
  useEffect(() => {
    if (!layout || !preview.current) return
    const image = renderPage(layout, page)
    const canvas = preview.current
    canvas.width = image.width
    canvas.height = image.height
    canvas.getContext('2d')?.drawImage(image, 0, 0)
  }, [layout, page])
  async function save(format: 'pdf' | 'png') {
    if (!layout) return
    setBusy(true)
    setNotice('')
    setError('')
    try {
      const { directory, files } = await exportReport(layout, format)
      setNotice(
        'Saved ' +
          files.length +
          ' file' +
          (files.length === 1 ? '' : 's') +
          ' in ' +
          directory,
      )
    } catch (cause) {
      setError(errorMessage(cause))
    } finally {
      setBusy(false)
    }
  }
  return (
    <Dialog
      title="A4 report preview"
      onDismiss={() => {
        if (!busy) onDismiss()
      }}
      className="w-[min(960px,95vw)] max-w-none"
    >
      <div className="space-y-3 p-4">
        <div className="flex flex-wrap items-end gap-2">
          <Field label="A4 orientation">
            <Select
              value={orientation}
              disabled={busy}
              onChange={(event) => {
                setPage(0)
                setOrientation(event.target.value as Orientation)
              }}
            >
              <option value="portrait">Portrait</option>
              <option value="landscape">Landscape</option>
            </Select>
          </Field>
          <Button
            variant="outline"
            disabled={!layout || busy}
            onClick={() => void save('pdf')}
          >
            Save PDF
          </Button>
          <Button
            variant="outline"
            disabled={!layout || busy}
            onClick={() => void save('png')}
          >
            Save PNG pages
          </Button>
        </div>
        {notice && (
          <p role="status" className="break-all text-sm">
            {notice}
          </p>
        )}
        {!current && <p role="status">Preparing pages…</p>}
        {(current?.error || error) && (
          <p role="alert">{current?.error || error}</p>
        )}
        {layout && (
          <>
            <div className="flex items-center gap-3 text-sm">
              <Button
                variant="outline"
                onClick={() => setPage(page - 1)}
                disabled={page === 0}
              >
                Previous preview page
              </Button>
              <span role="status">
                Page {page + 1} of {layout.pages.length}
              </span>
              <Button
                variant="outline"
                onClick={() => setPage(page + 1)}
                disabled={page + 1 === layout.pages.length}
              >
                Next preview page
              </Button>
            </div>
            <canvas
              ref={preview}
              role="img"
              aria-label={'Report preview page ' + (page + 1)}
              className="mx-auto block max-h-[65vh] max-w-full border border-border object-contain"
            />
          </>
        )}
      </div>
    </Dialog>
  )
}
