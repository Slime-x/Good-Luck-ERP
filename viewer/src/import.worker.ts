import { createReportReader } from './report-query'
import { importDataset } from './import'
import type { StockAlert, WorkerReply, WorkerRequest } from './protocol'
import type { Projection } from './reporting'
import { asIssue, requireValue } from './validation'

const worker = self as unknown as DedicatedWorkerGlobalScope
const send = (data: WorkerReply) => worker.postMessage(data)
let dataset: Projection | undefined
let readReport: ReturnType<typeof createReportReader> | undefined
let alerts: StockAlert[] = []

worker.onmessage = async ({ data }: MessageEvent<WorkerRequest>) => {
  try {
    if (data.kind === 'import') {
      dataset = await importDataset(data.file)
      const report = dataset.report()
      readReport = createReportReader(dataset)
      alerts = [
        ...report.finished
          .filter((row) => row.sellablePairs < 0n)
          .map((row): StockAlert => ({
            id: row.colour.id,
            kind: 'Finished',
            name: `${row.article.article_number} · ${row.colour.name}`,
            quantity: row.sellablePairs,
            unit: 'pairs',
            minimum: null,
          })),
        ...report.materials
          .filter((row) => row.low || row.negative)
          .map((row): StockAlert => ({
            id: row.material.id,
            kind: 'Material',
            name: row.material.name,
            quantity: row.quantity,
            unit: row.unit.name,
            minimum: row.material.minimum_stock_millionths,
          })),
      ]
      send({
        kind: 'loaded',
        data: {
          metadata: dataset.dataset.metadata,
          totals: report.totals,
        },
      })
    } else {
      requireValue(
        dataset,
        'unavailable',
        'Open an ERP export before requesting a report.',
      )
      if (data.kind === 'report') {
        requireValue(
          readReport,
          'unavailable',
          'Open an ERP export before requesting a report.',
        )
        send({ kind: 'report', id: data.id, result: readReport(data.query) })
        return
      }
      if (data.kind === 'alerts') {
        const search = data.search.trim().toLowerCase()
        const rows = alerts.filter((row) =>
          `${row.name} ${row.kind}`.toLowerCase().includes(search),
        )
        send({
          kind: 'alerts',
          id: data.id,
          page: {
            rows: rows.slice(data.page * 100, (data.page + 1) * 100),
            count: rows.length,
          },
        })
        return
      }
      send({
        kind: 'summary',
        id: data.id,
        totals: dataset.report(data.period).totals,
      })
    }
  } catch (error) {
    send({
      kind: 'error',
      issue: asIssue(error),
      id: data.kind === 'import' ? undefined : data.id,
    })
  }
}
