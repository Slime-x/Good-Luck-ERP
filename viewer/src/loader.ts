import type { ReportPage, ReportQuery } from './report-query'
import type { Period } from './calendar'
import type {
  AlertPage,
  LoadedDataset,
  WorkerReply,
  WorkerRequest,
} from './protocol'
import type { ReportTotals } from './reporting'
import { ImportError, limits } from './validation'

interface Pending {
  readonly worker: Worker
  readonly reject: (error: ImportError) => void
  readonly timer: ReturnType<typeof setTimeout>
}

function newWorker() {
  return new Worker(new URL('./import.worker.ts', import.meta.url), {
    type: 'module',
  })
}

export class DatasetLoader {
  private active?: Worker
  private pending?: Pending
  private nextId = 0
  private readonly requests = new Map<
    number,
    {
      resolve: (result: WorkerReply) => void
      reject: (error: ImportError) => void
    }
  >()

  constructor(private readonly createWorker: () => Worker = newWorker) {}

  load(file: File): Promise<LoadedDataset> {
    this.cancel()
    return new Promise((resolve, reject) => {
      let worker: Worker
      try {
        worker = this.createWorker()
      } catch {
        reject(
          new ImportError(
            'unavailable',
            'The local import worker could not start. Reload the viewer.',
          ),
        )
        return
      }
      const fail = (error: ImportError) => {
        if (this.pending?.worker !== worker) return
        clearTimeout(this.pending.timer)
        this.pending = undefined
        worker.terminate()
        reject(error)
      }
      const unavailable = () =>
        fail(
          new ImportError(
            'unavailable',
            'The local import worker stopped. Try a smaller export or reopen the viewer.',
          ),
        )
      const timer = setTimeout(
        () =>
          fail(
            new ImportError(
              'timed_out',
              'Import exceeded 90 seconds. Try a smaller export or use the desktop ERP.',
            ),
          ),
        limits.importMs,
      )
      this.pending = { worker, reject, timer }
      worker.onerror = unavailable
      worker.onmessageerror = unavailable
      worker.onmessage = ({ data }: MessageEvent<WorkerReply>) => {
        if (this.pending?.worker !== worker) return
        if (data.kind === 'error') {
          fail(
            new ImportError(
              data.issue.code,
              data.issue.message,
              data.issue.location,
            ),
          )
        } else if (data.kind === 'loaded') {
          clearTimeout(timer)
          this.pending = undefined
          this.releaseActive()
          this.active = worker
          worker.onerror = worker.onmessageerror = () => {
            if (this.active === worker) this.releaseActive()
          }
          worker.onmessage = (event: MessageEvent<WorkerReply>) => {
            if (this.active !== worker) return
            const reply = event.data
            if (reply.kind === 'loaded' || reply.id === undefined) return
            const pending = this.requests.get(reply.id)
            this.requests.delete(reply.id)
            if (reply.kind !== 'error') pending?.resolve(reply)
            else
              pending?.reject(
                new ImportError(
                  reply.issue.code,
                  reply.issue.message,
                  reply.issue.location,
                ),
              )
          }
          resolve(data.data)
        }
      }
      const request: WorkerRequest = { kind: 'import', file }
      try {
        worker.postMessage(request)
      } catch {
        unavailable()
      }
    })
  }

  async summary(period: Period): Promise<ReportTotals> {
    const reply = await this.read({
      kind: 'summary',
      id: ++this.nextId,
      period,
    })
    if (reply.kind === 'summary') return reply.totals
    throw new ImportError(
      'unavailable',
      'The local worker returned an unexpected result.',
    )
  }

  async alerts(search: string, page: number): Promise<AlertPage> {
    const reply = await this.read({
      kind: 'alerts',
      id: ++this.nextId,
      search,
      page,
    })
    if (reply.kind === 'alerts') return reply.page
    throw new ImportError(
      'unavailable',
      'The local worker returned an unexpected result.',
    )
  }

  async report(query: ReportQuery): Promise<ReportPage> {
    const reply = await this.read({ kind: 'report', id: ++this.nextId, query })
    if (reply.kind === 'report') return reply.result
    throw new ImportError(
      'unavailable',
      'The local worker returned an unexpected result.',
    )
  }

  private read(
    request: Exclude<WorkerRequest, { kind: 'import' }>,
  ): Promise<WorkerReply> {
    return new Promise((resolve, reject) => {
      const active = this.active
      if (!active)
        return reject(
          new ImportError(
            'unavailable',
            'Open an ERP export before requesting a report.',
          ),
        )
      const { id } = request
      this.requests.set(id, { resolve, reject })
      try {
        active.postMessage(request)
      } catch {
        this.requests.delete(id)
        reject(
          new ImportError(
            'unavailable',
            'The local worker could not read the report request.',
          ),
        )
      }
    })
  }

  cancel() {
    const pending = this.pending
    if (!pending) return
    this.pending = undefined
    clearTimeout(pending.timer)
    pending.worker.terminate()
    pending.reject(new ImportError('cancelled', 'Import cancelled.'))
  }

  clear() {
    this.cancel()
    this.releaseActive()
  }

  private releaseActive() {
    this.active?.terminate()
    this.active = undefined
    for (const { reject } of this.requests.values()) {
      reject(new ImportError('cancelled', 'The report dataset was closed.'))
    }
    this.requests.clear()
  }
}
