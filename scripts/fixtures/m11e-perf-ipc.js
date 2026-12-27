import { artifacts } from '../../src/native/artifacts'
import { exportAt, waitForArtifact } from './m12e-artifacts'
import { reporting } from '../../src/native/reporting'
import { ledgerTable } from '../../src/reporting/tables'
import { internalReport } from '../../src/reporting/print/model'
import { createLayout, renderPage } from '../../src/reporting/print/render'
import { encodeInWorker } from '../../src/reporting/print/files'

const result = document.querySelector('#result')
const period = { mode: 'all' }
const time = async (label, job) => {
  const started = performance.now()
  let previous = started
  let maxGap = 0
  let ticks = 0
  const timer = setInterval(() => {
    const time = performance.now()
    maxGap = Math.max(maxGap, time - previous)
    ticks++
    previous = time
  }, 16)
  try {
    const data = await job()
    const elapsed = performance.now() - started
    maxGap = Math.max(maxGap, performance.now() - previous)
    const line = document.createElement('p')
    line.textContent =
      label +
      ' ' +
      elapsed.toFixed(1) +
      ' ms, ' +
      ticks +
      ' timer ticks, max gap ' +
      maxGap.toFixed(1) +
      ' ms'
    document.body.append(line)
    return data
  } finally {
    clearInterval(timer)
  }
}

async function workbookPerformance() {
  const initial = await exportAt('6735', 0)
  await time('Full workbook export', async () => {
    await artifacts.queueExport()
    const overview = await reporting.summary(period)
    if (
      overview.dataRevision !== '6735' ||
      overview.data.customers.length !== 240
    )
      throw new Error('Concurrent reporting missed the workload')
    await waitForArtifact(
      artifacts.exportStatus,
      ({ export: state }) =>
        state.phase === 'ready' &&
        state.attempts > initial.export.attempts &&
        state.lastSuccess?.metadata.dataRevision === '6735',
      'Timed workbook',
    )
  })
  document.body.append(
    Object.assign(document.createElement('p'), {
      textContent:
        'Workload at revision 6735, 240 customers, 4800 dispatches, 960 receipts, 576 purchases and 60 production days',
    }),
  )
}

async function reportPerformance() {
  const overview = await time('Overview IPC', () => reporting.summary(period))
  const expectedDue = document.body.hasAttribute('data-m14d-perf')
    ? '19201.00'
    : '19200.00'
  if (
    overview.data.customers.length !== 240 ||
    overview.data.customerBalances.current.outstanding !== expectedDue
  )
    throw new Error('The performance fixture balances do not match')
  const customer = await time('Customer activity IPC', () =>
    reporting.globalLedger({ view: 'customerActivity', period }),
  )
  const fullTable = await time('Format and sort customer rows', () =>
    ledgerTable(customer.data, 'bs'),
  )
  if (fullTable.rows.length !== 5760) throw new Error('Unexpected row count')
  const layout = await time('Full layout and first preview page', async () => {
    const layout = await createLayout(
      internalReport(
        'Synthetic activity performance',
        'All dates (BS)',
        fullTable,
      ),
      'landscape',
    )
    renderPage(layout, 0)
    return layout
  })
  const sample = await createLayout(
    internalReport('Synthetic activity performance', 'All dates (BS)', {
      ...fullTable,
      rows: fullTable.rows.slice(0, 300),
    }),
    'landscape',
  )
  await time('PDF encoding of 300 rows', () =>
    encodeInWorker({ layout: sample, format: 'pdf' }),
  )
  const [pdf] = await time('PDF encoding of all 5760 rows', () =>
    encodeInWorker({ layout, format: 'pdf' }),
  )
  const png = await time('PNG encoding of three pages', () =>
    encodeInWorker({
      layout: { ...sample, pages: sample.pages.slice(0, 3) },
      format: 'png',
    }),
  )
  if (
    !pdf.startsWith('JVBERi0') ||
    png.length !== 3 ||
    !png.every((page) => page.startsWith('iVBORw0KGgo'))
  ) {
    throw new Error('The worker returned an incomplete or invalid document')
  }
  const info = document.createElement('p')
  info.textContent =
    'Full layout ' +
    layout.pages.length +
    ' pages, ' +
    fullTable.rows.length +
    ' rows, revision ' +
    customer.dataRevision +
    ', encoded full PDF ' +
    pdf.length +
    ' bytes'
  document.body.append(info)
}
const workbook = document.body.hasAttribute('data-m12-perf')
const stage = workbook ? 'M12' : 'M11'
try {
  if (workbook) await workbookPerformance()
  else await reportPerformance()
  if (document.body.hasAttribute('data-m14d-perf')) await exportAt('6736', 0)
  result.textContent = stage + ' performance IPC checks passed'
} catch (cause) {
  result.textContent = stage + ' performance IPC check failed'
  const line = document.createElement('p')
  line.textContent = cause.message ?? String(cause)
  document.body.append(line)
}
