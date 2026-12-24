import { expect, test } from 'vitest'
import { DatasetLoader } from '../src/loader'
import type { WorkerReply, WorkerRequest } from '../src/protocol'

class TestWorker {
  messages: WorkerRequest[] = []
  onmessage?: (event: MessageEvent<WorkerReply>) => void
  onerror?: () => void
  terminated = false

  postMessage(request: WorkerRequest) {
    this.messages.push(request)
  }
  terminate() {
    this.terminated = true
  }
  emit(reply: WorkerReply) {
    this.onmessage?.(new MessageEvent('message', { data: reply }))
  }
}

test('retains the previous dataset through errors and cancellation, then replaces or clears it', async () => {
  const workers: TestWorker[] = []
  const loader = new DatasetLoader(() => {
    const worker = new TestWorker()
    workers.push(worker)
    return worker as unknown as Worker
  })
  const file = new File([], 'synthetic.sqlite3')
  const ready = (worker: TestWorker) =>
    worker.emit({
      kind: 'loaded',
      data: {
        metadata: {
          source: 'sqlite',
          revision: 1n,
          schemaVersion: 12,
          exportFormatVersion: null,
          databaseId: null,
          generatedAtUtc: null,
          restoreGeneration: null,
          warnings: [],
        },
        totals: {} as Extract<WorkerReply, { kind: 'summary' }>['totals'],
      },
    })
  const load = loader.load(file)
  ready(workers[0]!)
  await expect(load).resolves.toMatchObject({ metadata: { revision: 1n } })

  const retry = loader.load(file)
  workers[1]!.emit({
    kind: 'error',
    issue: { code: 'corrupt_file', message: 'Bad snapshot.' },
  })
  await expect(retry).rejects.toMatchObject({ issue: { code: 'corrupt_file' } })
  expect(workers[0]!.terminated).toBe(false)
  expect(workers[1]!.terminated).toBe(true)

  const cancelled = loader.load(file)
  loader.cancel()
  await expect(cancelled).rejects.toMatchObject({
    issue: { code: 'cancelled' },
  })
  ready(workers[2]!)
  expect(workers[0]!.terminated).toBe(false)
  expect(workers[2]!.terminated).toBe(true)

  const replacement = loader.load(file)
  ready(workers[3]!)
  await replacement
  expect(workers[0]!.terminated).toBe(true)
  workers[0]!.onerror?.()
  expect(workers[3]!.terminated).toBe(false)
  const summary = loader.summary({ mode: 'all' })
  loader.clear()
  await expect(summary).rejects.toMatchObject({ issue: { code: 'cancelled' } })
  expect(workers[3]!.terminated).toBe(true)
  await expect(loader.summary({ mode: 'all' })).rejects.toMatchObject({
    issue: { code: 'unavailable' },
  })
})
