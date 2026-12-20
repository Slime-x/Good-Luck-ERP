const invoke = (command, input) =>
  window.__TAURI_INTERNALS__.invoke(
    command,
    input === undefined ? undefined : { input },
  )
const result = document.querySelector('#result')

function equal(actual, expected, label) {
  if (actual !== expected)
    throw new Error(`${label}: expected ${expected}, received ${actual}`)
}

const create = (data) =>
  invoke('write_master', {
    requestId: crypto.randomUUID(),
    change: { operation: 'create', data },
  })

const post = async (command, draft) =>
  invoke(command, {
    requestId: crypto.randomUUID(),
    expectedDataRevision: (await invoke('database_status')).dataRevision,
    allowBackdate: true,
    draft,
  })

async function seed() {
  const location = await create({
    kind: 'location',
    name: 'Synthetic wage review',
  })
  const customer = await create({
    kind: 'customer',
    name: 'Synthetic wage buyer',
    collectionLocationId: location.id,
    pan: '000000902',
  })
  const article = await create({
    kind: 'article',
    articleNumber: 'M09E',
    sizeRange: '39–43',
    productionCost: '750',
    sellingPrice: '950',
  })
  const colour = await create({
    kind: 'colour',
    articleId: article.id,
    name: 'Synthetic blue',
  })
  await invoke('write_opening_inventory', {
    requestId: crypto.randomUUID(),
    businessDate: '2026-07-17',
    allowBackdate: true,
    change: {
      operation: 'open',
      lines: [
        {
          kind: 'stock',
          count: {
            kind: 'finished',
            articleId: article.id,
            colourId: colour.id,
            packedCartons: '5',
            unpackedPairs: '0',
            damagedPairs: '7',
          },
        },
        {
          kind: 'stock',
          count: {
            kind: 'material',
            materialId: '00000000-0000-4000-8000-000000000002',
            unitId: '00000000-0000-4000-8000-000000000001',
            quantity: '50',
          },
        },
      ],
    },
  })
  for (const [department, day, pairs] of [
    ['shoe', '18', '200'],
    ['shoe', '19', '300'],
    ['shoe', '20', '250'],
    ['upper', '20', '400'],
  ]) {
    await post('write_production', {
      department,
      businessDate: `2026-07-${day}`,
      change: {
        operation: 'post',
        lines: [{ articleId: article.id, colourId: colour.id, pairs }],
      },
    })
  }
  await post('write_dispatch', {
    customerId: customer.id,
    businessDate: '2026-07-21',
    lines: [
      {
        articleId: article.id,
        colourId: colour.id,
        cartons: '37',
        loosePairs: '10',
      },
    ],
  })
  await post('write_customer_receipt', {
    customerId: customer.id,
    businessDate: '2026-07-22',
    cash: '475000',
    method: 'Synthetic transfer',
  })
  const summary = await invoke('wage_financial_summary', {})
  equal(summary.salesBasedEstimatedGrossMargin, '150000.00', 'Sales margin')
  equal(
    summary.realisedEstimatedGrossMargin.known,
    '100000.00',
    'Realised margin',
  )
  equal(summary.payments.shoe, '0.00', 'Starting shoe cash')
}

async function checkReopened() {
  const july = { fromDate: '2026-07-01', throughDate: '2026-07-31' }
  const summary = await invoke('wage_financial_summary', july)
  equal(
    summary.salesBasedEstimatedGrossMargin,
    '150000.00',
    'July sales margin',
  )
  equal(
    summary.realisedEstimatedGrossMargin.known,
    '100000.00',
    'July realised margin',
  )
  equal(
    summary.realisedEstimatedGrossMarginLessPacking.known,
    '85000.00',
    'July packing-adjusted margin',
  )
  equal(summary.payments.shoe, '60000.00', 'July shoe cash')
  equal(summary.payments.upper, '30000.00', 'July upper cash')
  equal(summary.payments.packing, '15000.00', 'July packing cash')
  const august = await invoke('wage_financial_summary', {
    fromDate: '2026-08-01',
    throughDate: '2026-08-31',
  })
  equal(august.payments.packing, '700.03', 'August packing cash')
  equal(
    august.realisedEstimatedGrossMarginLessPacking.known,
    '-700.03',
    'August packing-adjusted margin',
  )
  const shoe = await invoke('wage_department_summary', {
    department: 'shoe',
    period: july,
  })
  equal(shoe.totalPairs, '770', 'Edited shoe output')
  equal(shoe.settledPairs, '300', 'Effective settled shoe output')
  equal(shoe.unsettledPairs, '470', 'Effective unpaid shoe output')
  equal(shoe.unsettledDays, 2, 'Unpaid shoe production dates')
  equal(
    (await invoke('create_database_snapshot')).schemaVersion,
    12,
    'Verified snapshot schema',
  )
}

try {
  if (document.body.hasAttribute('data-snapshot')) {
    await checkReopened()
    result.textContent = 'M09 review IPC snapshot checks passed'
  } else {
    await seed()
    result.textContent = 'M09 review IPC seed checks passed'
  }
} catch (error) {
  result.textContent = `M09 review IPC check failed: ${error?.message ?? error}`
}
