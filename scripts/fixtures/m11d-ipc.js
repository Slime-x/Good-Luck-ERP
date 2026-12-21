import {
  customerStatement,
  internalReport,
} from '../../src/reporting/print/model'
import { createLayout } from '../../src/reporting/print/render'
import { exportReport } from '../../src/reporting/print/files'

const invoke = (name, input) =>
  window.__TAURI_INTERNALS__.invoke(name, { input })
const result = document.querySelector('#result')

async function create(data) {
  const record = await invoke('write_master', {
    requestId: crypto.randomUUID(),
    change: { operation: 'create', data },
  })
  return record.id
}

try {
  const businessDate = '2026-07-18'
  const collectionLocationId = await create({
    kind: 'location',
    name: 'Synthetic East',
    region: 'east',
  })
  const customerId = await create({
    kind: 'customer',
    name: 'Synthetic Statement Customer',
    pan: '000000001',
    collectionLocationId,
  })
  await create({
    kind: 'customer',
    name: 'Other Customer Sentinel',
    pan: '000000002',
    collectionLocationId,
  })
  const articleId = await create({
    kind: 'article',
    articleNumber: 'Synthetic 757',
    sizeRange: '39-43',
    sellingPrice: '99.99',
    productionCost: '77.77',
  })
  const colourId = await create({ kind: 'colour', articleId, name: 'White' })
  const opening = await invoke('write_opening_inventory', {
    requestId: crypto.randomUUID(),
    businessDate,
    allowBackdate: true,
    change: {
      operation: 'open',
      lines: [
        { kind: 'customer', customerId, amount: '5.00' },
        {
          kind: 'stock',
          count: {
            kind: 'finished',
            articleId,
            colourId,
            packedCartons: '3',
            unpackedPairs: '0',
            damagedPairs: '0',
          },
        },
      ],
    },
  })
  let revision = opening.revision
  for (let index = 0; index < 52; index++) {
    const sale = await invoke('write_dispatch', {
      requestId: crypto.randomUUID(),
      expectedDataRevision: revision,
      allowBackdate: true,
      draft: {
        customerId,
        businessDate,
        lines: [{ articleId, colourId, cartons: '0', loosePairs: '1' }],
      },
    })
    revision = sale.revision
  }
  const snapshot = await invoke('reporting_customer_ledger', {
    customerId,
    period: { mode: 'all' },
  })
  const sales = await invoke('reporting_global_ledger', {
    view: 'sales',
    period: { mode: 'all' },
  })
  if (sales.dataRevision !== revision || sales.data.rows.length !== 52)
    throw new Error('The sales report did not reconcile to the fixture')
  const statement = await createLayout(
    customerStatement(snapshot, 'bs'),
    'landscape',
  )
  const table = internalReport(
    'Internal production estimate evidence',
    'All dates (BS)',
    {
      columns: ['Reference', 'Dispatch face (NPR)', 'Production cost (NPR)'],
      rows: snapshot.data.ledger.lifetime.obligations
        .filter((x) => x.kind === 'dispatch')
        .map((x) => ({ cells: [x.reference, x.face, x.estimatedCost] })),
    },
    ['Internal Notes Sentinel'],
  )
  const internal = await createLayout(table, 'portrait')
  if (statement.pages.length < 2 || internal.pages.length < 2)
    throw new Error('Expected multi-page reports')
  for (const layout of [statement, internal]) {
    await exportReport(layout, 'pdf')
    await exportReport(layout, 'png')
  }
  const databaseStatus =
    await window.__TAURI_INTERNALS__.invoke('database_status')
  if (databaseStatus.dataRevision !== revision)
    throw new Error('Report changed the transaction revision')
  result.textContent = 'M11 document IPC checks passed'
} catch (error) {
  result.textContent = 'M11 document IPC check failed'
  const detail = document.createElement('p')
  detail.textContent = error.message ?? String(error)
  document.body.append(detail)
}
