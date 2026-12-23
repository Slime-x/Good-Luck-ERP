import {
  customerStatement,
  internalReport,
} from '../../src/reporting/print/model'
import { createLayout } from '../../src/reporting/print/render'
import { exportReport } from '../../src/reporting/print/files'
import { ledgerTable } from '../../src/reporting/tables'
import { reviewArtifacts, restoreArtifacts } from './m12e-artifacts'

const result = document.querySelector('#result')
const ipc = window.__TAURI_INTERNALS__.invoke
const invoke = (command, input) =>
  ipc(
    command,
    command === 'reporting_summary'
      ? { period: input }
      : input === undefined
        ? undefined
        : { input },
  )
const status = () => invoke('database_status')
const july = (day) => '2026-07-' + day
const august = '2026-08-20'
const all = { mode: 'all' }
const boxed = '00000000-0000-4000-8000-000000000002'
const carton = '00000000-0000-4000-8000-000000000001'

function equal(actual, expected, label) {
  if (JSON.stringify(actual) !== JSON.stringify(expected))
    throw new Error(
      label +
        ' expected ' +
        JSON.stringify(expected) +
        ' but received ' +
        JSON.stringify(actual),
    )
}
const create = async (data) =>
  (
    await invoke('write_master', {
      requestId: crypto.randomUUID(),
      change: { operation: 'create', data },
    })
  ).id

async function post(command, draft, flags = {}) {
  try {
    return await invoke(command, {
      requestId: crypto.randomUUID(),
      expectedDataRevision: (await status()).dataRevision,
      allowBackdate: true,
      ...flags,
      draft,
    })
  } catch (cause) {
    throw new Error(
      command + ' ' + draft.businessDate + ' ' + (cause.message ?? cause),
    )
  }
}
const account = (name, pan, collectionLocationId) =>
  create({ kind: 'customer', name, pan, collectionLocationId })
const location = (name, region) => create({ kind: 'location', name, region })
async function variant(articleNumber, productionCost, sellingPrice, name) {
  const articleId = await create({
    kind: 'article',
    articleNumber,
    sizeRange: '39-43',
    productionCost,
    sellingPrice,
  })
  return {
    articleId,
    colourId: await create({ kind: 'colour', articleId, name }),
  }
}
const balance = (x) => [x.outstanding, x.advance]
const sum = (values) =>
  values.reduce((total, x) => total + BigInt(x.replace('.', '')), 0n).toString()
const costProof = 'INTERNAL-NOTE-M11E'
const otherName = 'PRIVATE-OTHER-M11E'

async function seed() {
  const east = await location('Evidence East', 'east')
  const west = await location('Evidence West', 'west')
  const ng = await location('Evidence NG', 'notGiven')
  const alpha = await account('Evidence Alpha', '000000971', east)
  const beta = await account('Evidence Beta', '000000972', west)
  const legacy = await account(otherName, '000000973', ng)
  const branch = (name, locationId) =>
    create({ kind: 'branch', name, locationId, customerId: alpha })
  const firstBranch = await branch('Evidence East counter', east)
  const otherBranch = await branch('Evidence West counter', west)
  const stock = await variant('M11E-901', '60', '100', 'Ivory')
  const shortage = await variant('M11E-902', '140', '100', 'Black')
  const bulk = await variant('M11E-903', '1.50', '2', 'White')
  const supplierId = await create({
    kind: 'supplier',
    name: 'Evidence Supplies',
    supplierType: 'business',
  })
  const unitId = await create({ kind: 'unit', name: 'Evidence roll' })
  const tape = await create({
    kind: 'material',
    name: 'Evidence Tape',
    unitId,
    minimumStock: '5',
  })
  const film = await create({
    kind: 'material',
    name: 'Evidence Film',
    unitId,
    minimumStock: '1',
  })
  const material = (materialId, quantity, id = unitId) => ({
    materialId,
    unitId: id,
    quantity,
  })
  const openMaterial = (...args) => ({
    kind: 'stock',
    count: { kind: 'material', ...material(...args) },
  })
  const openFinished = (
    target,
    packedCartons,
    unpackedPairs,
    damagedPairs,
  ) => ({
    kind: 'stock',
    count: {
      kind: 'finished',
      ...target,
      packedCartons,
      unpackedPairs,
      damagedPairs,
    },
  })
  await invoke('write_opening_inventory', {
    requestId: crypto.randomUUID(),
    businessDate: july(17),
    allowBackdate: true,
    change: {
      operation: 'open',
      lines: [
        { kind: 'customer', customerId: alpha, amount: '50' },
        { kind: 'customer', customerId: legacy, amount: '90' },
        { kind: 'supplier', supplierId, amount: '500' },
        openFinished(stock, '2', '3', '1'),
        openFinished(bulk, '3', '0', '0'),
        openMaterial(boxed, '10', carton),
        openMaterial(tape, '3.25'),
        openMaterial(film, '0.5'),
      ],
    },
  })
  const production = (day, department, pairs) =>
    post('write_production', {
      department,
      businessDate: july(day),
      change: { operation: 'post', lines: [{ ...stock, pairs }] },
    })
  const shoe = await production(18, 'shoe', '27')
  const upper = await production(18, 'upper', '22')
  const sale = (
    day,
    customerId,
    target,
    loosePairs,
    extra = {},
    options = {},
  ) =>
    post(
      'write_dispatch',
      {
        customerId,
        businessDate: july(day),
        lines: [{ ...target, cartons: '0', loosePairs, ...extra }],
        ...options,
      },
      { allowStockShortage: true },
    )
  const a1 = await sale(18, alpha, stock, '10', {}, { branchId: firstBranch })
  await production(19, 'shoe', '13')
  await production(19, 'upper', '18')
  const receipt = (day, customerId, cash, allocation, notes) =>
    post(
      'write_customer_receipt',
      {
        customerId,
        businessDate: july(day),
        cash,
        method: 'Synthetic transfer',
        allocation,
        notes,
      },
      { confirmWaiver: true },
    )
  await receipt(19, alpha, '350')
  await receipt(19, legacy, '10')
  await receipt(20, alpha, '650', {
    mode: 'settlement',
    lines: [{ obligationId: a1.eventId, cash: '650', waiver: '50' }],
  })
  const wage = (businessDate, change) =>
    post('write_wage', { businessDate, change }, { confirmed: true })
  const wagePay = (department, amount) =>
    wage(july(19), {
      operation: 'payment',
      department,
      payment: { amount, paymentType: 'partial' },
    })
  const shoeCash = await wagePay('shoe', '30')
  const upperCash = await wagePay('upper', '40')
  const coverage = (department, productionId, paymentId) =>
    wage(july(20), {
      operation: 'settle',
      department,
      paymentId,
      selection: { mode: 'records', eventIds: [productionId] },
    })
  await coverage('shoe', shoe.eventId, shoeCash.eventId)
  await coverage('upper', upper.eventId, upperCash.eventId)
  const a2 = await sale(21, alpha, stock, '5', {}, { branchId: otherBranch })
  await sale(21, beta, shortage, '2')
  const clearance = await receipt(22, alpha, '600', undefined, costProof)
  await receipt(22, beta, '50')
  await sale(22, beta, shortage, '1', { sellingPriceOverride: '0' })
  const linked = (day, saleRecord, unpackedPairs, damagedPairs) =>
    post(
      'write_customer_return',
      {
        customerId: alpha,
        businessDate: july(day),
        source: {
          kind: 'linked',
          dispatchId: saleRecord.eventId,
          lines: [
            { position: 1, packedCartons: '0', unpackedPairs, damagedPairs },
          ],
        },
      },
      { confirmed: true },
    )
  const paidReturn = await linked(23, a2, '1', '0')
  await post(
    'write_customer_refund',
    {
      returnId: paidReturn.eventId,
      customerId: alpha,
      amount: '60',
      businessDate: july(23),
      method: 'Synthetic transfer',
    },
    { confirmed: true },
  )
  const a3 = await sale(24, alpha, stock, '4')
  await linked(24, a3, '0', '2')
  await post(
    'write_customer_return',
    {
      customerId: legacy,
      businessDate: july(25),
      source: {
        kind: 'legacy',
        reason: 'Synthetic legacy cost unavailable',
        lines: [
          {
            ...stock,
            packedCartons: '0',
            unpackedPairs: '0',
            damagedPairs: '1',
            credit: '20',
          },
        ],
      },
    },
    { confirmed: true },
  )
  for (let index = 0; index < 45; index++) await sale(25, alpha, bulk, '1')
  const beforeSupply = await invoke('reporting_summary', all)
  const supply = (day, transaction) =>
    post(
      'write_supplier_material',
      {
        businessDate: july(day),
        change: { operation: 'post', transaction },
      },
      { confirmShortage: true },
    )
  const buy = (day, total, quantity) =>
    supply(day, {
      kind: 'purchase',
      supplierId,
      pricing: { mode: 'totalOnly', total },
      lines: [material(tape, quantity)],
    })
  const paySupplier = (day, amount) =>
    supply(day, {
      kind: 'payment',
      supplierId,
      amount,
      method: 'Synthetic account',
    })
  await buy(19, '300', '1.5')
  await paySupplier(20, '250')
  const advance = await paySupplier(21, '700')
  const payable = await buy(22, '200', '2')
  await supply(23, {
    kind: 'advanceApplication',
    supplierId,
    paymentId: advance.eventId,
    purchaseId: payable.eventId,
    amount: '150',
  })
  await supply(25, {
    kind: 'consumption',
    lines: [material(tape, '2.5'), material(film, '1.000001')],
  })
  const afterSupply = await invoke('reporting_summary', all)
  equal(
    afterSupply.data.financial,
    beforeSupply.data.financial,
    'Supplier activity altered customer margin',
  )
  await wage(august, {
    operation: 'payment',
    department: 'packing',
    payment: {
      amount: '75.25',
      paymentType: 'ordinary',
      coveredPeriod: { fromDate: july(18), throughDate: july(31) },
    },
  })
  await ipc('set_fiscal_policy', {
    input: {
      requestId: crypto.randomUUID(),
      expectedVersion: '1',
      startMonth: 4,
      startDay: 5,
    },
  })
  return {
    alpha,
    beta,
    legacy,
    clearance,
    stock,
    shortage,
    bulk,
    supplierId,
    tape,
    film,
  }
}

function financial(data) {
  const a = data.customerActivity,
    f = data.financial
  return [
    a.dispatchRevenue,
    a.returnCredits,
    a.returnedSellableEstimatedCost,
    a.netSales,
    a.actualCash,
    a.cashRefunds,
    a.netActualCash,
    a.waived,
    f.salesBasedEstimatedGrossMargin,
    f.unknownReturnCostPairs,
    f.realisedEstimatedGrossMargin.known,
    f.realisedEstimatedGrossMargin.unknownCash,
    f.payments.packing,
    f.realisedEstimatedGrossMarginLessPacking.known,
  ]
}
async function verify(fixture) {
  const {
    alpha,
    beta,
    legacy,
    clearance,
    stock,
    shortage,
    bulk,
    supplierId,
    tape,
    film,
  } = fixture
  const range = { mode: 'range', fromDate: july(21), throughDate: july(24) }
  const fiscal = { mode: 'fiscalYear', startYearBs: 2083, throughDate: august }
  const read = (period) => invoke('reporting_summary', period)
  const ledger = (customerId, period) =>
    invoke('reporting_customer_ledger', { customerId, period })
  const global = (view, period = all) =>
    invoke('reporting_global_ledger', { view, period })
  const now = (await status()).dataRevision
  const [
    full,
    window,
    year,
    packing,
    alphaAll,
    current,
    betaCurrent,
    vendor,
    sales,
    receipts,
    wages,
    coverage,
    inventory,
  ] = await Promise.all([
    read(all),
    read(range),
    read(fiscal),
    read({ mode: 'range', fromDate: august, throughDate: august }),
    ledger(alpha, all),
    ledger(alpha, { mode: 'toCurrent' }),
    ledger(beta, { mode: 'toCurrent' }),
    invoke('reporting_supplier_ledger', { supplierId, period: all }),
    global('sales'),
    global('customerActivity'),
    global('wagePayments'),
    global('wageSettlements'),
    invoke('reporting_inventory_ledger', {
      target: { kind: 'article', articleId: stock.articleId },
      period: range,
    }),
  ])
  for (const report of [
    full,
    window,
    year,
    packing,
    alphaAll,
    current,
    betaCurrent,
    vendor,
    sales,
    receipts,
    wages,
    coverage,
    inventory,
  ])
    equal(report.dataRevision, now, 'Snapshot coherence')
  equal(
    financial(full.data),
    [
      '2190.00',
      '320.00',
      '60.00',
      '1870.00',
      '1660.00',
      '60.00',
      '1600.00',
      '50.00',
      '302.50',
      '1',
      '322.00',
      '60.00',
      '75.25',
      '246.75',
    ],
    'Lifetime figures',
  )
  equal(
    financial(window.data),
    [
      '1100.00',
      '300.00',
      '60.00',
      '800.00',
      '650.00',
      '60.00',
      '590.00',
      '0.00',
      '-100.00',
      '0',
      '-28.00',
      '0.00',
      '0.00',
      '-28.00',
    ],
    'Bounded financial figures',
  )
  equal(
    [
      window.fromDates.bs,
      window.throughDates.bs,
      year.fromDates.ad,
      year.fromDates.bs,
    ],
    ['2083-04-05', '2083-04-08', july(21), '2083-04-05'],
    'BS and custom fiscal boundaries',
  )
  equal(
    [
      year.data.financial.salesBasedEstimatedGrossMargin,
      year.data.financial.realisedEstimatedGrossMarginLessPacking.known,
    ],
    ['-97.50', '-103.25'],
    'Fiscal estimates',
  )
  equal(
    [
      packing.data.financial.payments,
      packing.data.financial.realisedEstimatedGrossMarginLessPacking.known,
    ],
    [{ shoe: '0.00', upper: '0.00', packing: '75.25' }, '-75.25'],
    'Packing date rather than coverage',
  )
  equal(
    [
      balance(window.data.customerBalances.current),
      balance(window.data.customerBalances.broughtForward),
      balance(window.data.customerBalances.closing),
    ],
    [
      ['360.00', '0.00'],
      ['80.00', '0.00'],
      ['290.00', '0.00'],
    ],
    'Date-bounded customer balances',
  )
  equal(
    full.data.regions.map((row) => [
      row.region,
      row.balances.current.outstanding,
    ]),
    [
      ['east', '150.00'],
      ['west', '150.00'],
      ['others', '0.00'],
      ['notGiven', '60.00'],
    ],
    'One customer per collection region',
  )
  equal(
    [
      vendor.data.actualCashPaid,
      vendor.data.purchases,
      vendor.data.balances.closing.outstanding,
      vendor.data.balances.closing.advance,
    ],
    ['950.00', '500.00', '50.00', '0.00'],
    'Supplier payments and application',
  )
  equal(
    [
      current.data.startEventId,
      current.data.balances.broughtForward.outstanding,
      current.data.ledger.rows.length,
      current.data.balances.closing.outstanding,
    ],
    [clearance.eventId, '500.00', 50, '150.00'],
    'Exact To current transition',
  )
  equal(
    [
      betaCurrent.data.startEventId,
      betaCurrent.data.ledger.rows.length,
      betaCurrent.data.balances.closing.outstanding,
    ],
    [null, 3, '150.00'],
    'Never cleared account',
  )
  const resolved = await read({ mode: 'fiscalToDate', throughDate: august })
  equal(
    [
      resolved.period.fromDate,
      resolved.period.throughDate,
      resolved.dataRevision,
    ],
    [year.period.fromDate, year.period.throughDate, now],
    'Fiscal year resolved in the pinned snapshot',
  )
  equal(
    financial(resolved.data),
    financial(year.data),
    'Resolved fiscal report totals',
  )
  const ledgerApi = await ipc('customer_account', { customerId: alpha })
  equal(
    [ledgerApi.outstanding, ledgerApi.availableAdvance],
    [
      alphaAll.data.balances.closing.outstanding,
      alphaAll.data.balances.closing.advance,
    ],
    'Individual customer view parity',
  )
  equal(
    (await ledger(legacy, all)).data.ledger.lifetime.obligations[0]
      .estimatedCost,
    null,
    'Unknown opening cost',
  )
  equal(
    [
      full.data.shoes.totalPairs,
      full.data.shoes.settledPairs,
      full.data.shoes.unpaidPairs,
      full.data.uppers.totalPairs,
      full.data.uppers.settledPairs,
      full.data.uppers.unpaidPairs,
    ],
    ['40', '27', '13', '40', '22', '18'],
    'Explicit wage coverage',
  )
  equal(
    coverage.data.rows.map((x) => [x.department, x.coveredPairs]),
    [
      ['shoe', '27'],
      ['upper', '22'],
    ],
    'Historical coverage',
  )
  equal(wages.data.rows.length, 3, 'Wage cash rows')
  equal(
    [sales.data.rows.length, sum(sales.data.rows.map((x) => x.revenue))],
    [50, '219000'],
    'Global sales rows',
  )
  const entries = receipts.data.rows.flatMap((x) => x.entries)
  equal(
    [
      sum(entries.map((x) => x.cashReceived)),
      sum(entries.map((x) => x.cashRefunded)),
    ],
    ['166000', '6000'],
    'Global cash and refund rows',
  )
  const finished = (id) =>
    full.data.finishedStock.find((x) => x.variant.colourId === id).balance
  equal(
    [
      finished(stock.colourId).packedPairs,
      finished(stock.colourId).unpackedPairs,
      finished(stock.colourId).damagedPairs,
      finished(shortage.colourId).sellablePairs,
      finished(bulk.colourId).sellablePairs,
    ],
    ['60', '5', '4', '-3', '15'],
    'Finished stock states',
  )
  const mat = (id) =>
    full.data.materialStock.find((x) => x.level.materialId === id).level
  equal(
    [
      mat(tape).quantity,
      mat(tape).belowMinimum,
      mat(tape).negative,
      mat(film).quantity,
      mat(film).negative,
      mat(boxed).quantity,
    ],
    ['4.250000', true, false, '-0.500001', true, '9.000000'],
    'Material movements and alerts',
  )
  const windowStock = inventory.data.variants[0].window
  equal(
    [
      windowStock.broughtForward.unpackedPairs,
      windowStock.closing.quantity.unpackedPairs,
      windowStock.closing.quantity.damagedPairs,
    ],
    ['13', '5', '3'],
    'Dated stock closing and anchor',
  )
  return { current, now, sales }
}
async function documents({ current, sales, now }) {
  const safe = customerStatement(current, 'bs')
  for (const secret of [
    otherName,
    costProof,
    'estimatedCost',
    'unknownCash',
    'audit',
    'pan',
  ])
    if (JSON.stringify(safe).includes(secret))
      throw new Error('Private data in statement projection')
  const internal = internalReport(
    'Internal sales ledger',
    'All dates (AD)',
    ledgerTable(sales.data, 'ad'),
    [costProof],
  )
  for (const [model, orientation] of [
    [safe, 'landscape'],
    [internal, 'portrait'],
  ]) {
    const layout = await createLayout(model, orientation)
    if (layout.pages.length < 2)
      throw new Error('Expected a multi-page document')
    await exportReport(layout, 'pdf')
    await exportReport(layout, 'png')
  }
  equal((await status()).dataRevision, now, 'Export was read only')
}
try {
  equal(
    (await invoke('reporting_summary', all)).data.customerBalances.current
      .outstanding,
    '0.00',
    'Empty dataset',
  )
  const fixture = await seed()
  const verified = await verify(fixture)
  await documents(verified)
  if (document.body.hasAttribute('data-m12-review')) {
    const recovery = await reviewArtifacts(post, fixture)
    await restoreArtifacts(recovery)
    result.textContent = 'M12 independent IPC checks passed'
  } else {
    result.textContent = 'M11 independent IPC checks passed'
  }
} catch (cause) {
  result.textContent = document.body.hasAttribute('data-m12-review')
    ? 'M12 independent IPC check failed'
    : 'M11 independent IPC check failed'
  const detail = document.createElement('p')
  detail.textContent = cause.message ?? String(cause)
  document.body.append(detail)
}
