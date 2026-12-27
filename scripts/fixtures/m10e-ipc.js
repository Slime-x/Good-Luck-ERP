const invoke = (command, input) =>
  window.__TAURI_INTERNALS__.invoke(
    command,
    input === undefined ? undefined : { input },
  )
const result = document.querySelector('#result')
const BOXED = '00000000-0000-4000-8000-000000000002'
const LOOSE = '00000000-0000-4000-8000-000000000003'
const CARTON = '00000000-0000-4000-8000-000000000001'
const date = (day) => `2026-07-${day}`
const revision = async () => (await invoke('database_status')).dataRevision
function equal(actual, expected, label) {
  if (JSON.stringify(actual) !== JSON.stringify(expected))
    throw new Error(
      `${label}: expected ${JSON.stringify(expected)}, received ${JSON.stringify(actual)}`,
    )
}

const create = async (data) =>
  (
    await invoke('write_master', {
      requestId: crypto.randomUUID(),
      change: { operation: 'create', data },
    })
  ).id

async function inputFor(draft) {
  return {
    requestId: crypto.randomUUID(),
    expectedDataRevision: await revision(),
    allowBackdate: true,
    draft,
  }
}
async function post(command, draft, flags = {}) {
  return invoke(command, { ...(await inputFor(draft)), ...flags })
}
const supplierPost = (day, transaction) => ({
  businessDate: date(day),
  change: { operation: 'post', transaction },
})

async function rejected(code, input) {
  const before = await revision()
  let failure
  try {
    await invoke('write_supplier_material', input)
  } catch (error) {
    failure = error?.code
  }
  equal(failure, code, 'Rejected supplier write')
  equal(await revision(), before, 'Rejected write revision')
}

async function expectAccount(supplierId, expected, throughDate) {
  const { outstanding, advance, actualCashPaid } = await invoke(
    'supplier_balance',
    { supplierId, throughDate },
  )
  equal([outstanding, advance, actualCashPaid], expected, 'Supplier account')
}

async function expectMargins() {
  const summary = await invoke('wage_financial_summary', {})
  equal(
    [
      summary.salesBasedEstimatedGrossMargin,
      summary.realisedEstimatedGrossMargin.known,
      summary.realisedEstimatedGrossMarginLessPacking.known,
    ],
    ['4800.00', '1800.00', '1500.00'],
    'Nonzero customer margins',
  )
}

async function seed() {
  const principal = await create({
    kind: 'supplier',
    name: 'Review Components',
    supplierType: 'business',
  })
  const miscellaneous = await create({
    kind: 'supplier',
    name: 'Review Miscellaneous',
    supplierType: 'miscellaneous',
  })
  await create({
    kind: 'supplier',
    name: 'Review Individual',
    supplierType: 'individual',
  })
  const roll = await create({ kind: 'unit', name: 'Review roll' })
  const mass = await create({ kind: 'unit', name: 'Review kg' })
  const tape = await create({
    kind: 'material',
    name: 'Review Tape',
    unitId: roll,
    minimumStock: '80',
  })
  const paper = await create({
    kind: 'material',
    name: 'Review Paper',
    unitId: mass,
    minimumStock: '0',
  })
  const location = await create({ kind: 'location', name: 'Review collection' })
  const customerId = await create({
    kind: 'customer',
    name: 'Review Synthetic Buyer',
    collectionLocationId: location,
    pan: '000000991',
  })
  const boxed = await create({
    kind: 'article',
    articleNumber: 'M10E-B',
    sizeRange: '39–43',
    productionCost: '90',
    sellingPrice: '150',
  })
  const loose = await create({
    kind: 'article',
    articleNumber: 'M10E-L',
    sizeRange: '39–43',
    productionCost: '120',
    sellingPrice: '200',
    packingMode: 'loose',
  })
  const blue = await create({
    kind: 'colour',
    articleId: boxed,
    name: 'Review Blue',
  })
  const grey = await create({
    kind: 'colour',
    articleId: loose,
    name: 'Review Grey',
  })
  const line = (materialId, unitId, quantity) => ({
    materialId,
    unitId,
    quantity,
  })
  const openingStock = (materialId, unitId, quantity) => ({
    kind: 'stock',
    count: { kind: 'material', ...line(materialId, unitId, quantity) },
  })
  await invoke('write_opening_inventory', {
    requestId: crypto.randomUUID(),
    businessDate: date(17),
    allowBackdate: true,
    change: {
      operation: 'open',
      lines: [
        { kind: 'supplier', supplierId: principal, amount: '50000' },
        { kind: 'supplier', supplierId: miscellaneous, amount: '2' },
        openingStock(tape, roll, '5.25'),
        openingStock(paper, mass, '0.1'),
        openingStock(BOXED, CARTON, '20'),
        openingStock(LOOSE, CARTON, '12'),
      ],
    },
  })
  await expectAccount(principal, ['50000.00', '0.00', '0.00'])
  await post('write_production', {
    department: 'shoe',
    businessDate: date(18),
    change: {
      operation: 'post',
      lines: [
        { articleId: boxed, colourId: blue, pairs: '45' },
        { articleId: loose, colourId: grey, pairs: '65' },
      ],
    },
  })
  await post('write_dispatch', {
    customerId,
    businessDate: date(19),
    lines: [
      { articleId: boxed, colourId: blue, cartons: '2', loosePairs: '0' },
      { articleId: loose, colourId: grey, cartons: '1', loosePairs: '0' },
    ],
  })
  await post('write_customer_receipt', {
    customerId,
    businessDate: date(20),
    cash: '4500',
    method: 'Review transfer',
  })
  await post(
    'write_wage',
    {
      businessDate: date(21),
      change: {
        operation: 'payment',
        department: 'packing',
        payment: { amount: '300', paymentType: 'ordinary' },
      },
    },
    { confirmed: true },
  )
  await expectMargins()

  const buy = (day, total, lines) =>
    supplierPost(day, {
      kind: 'purchase',
      supplierId: principal,
      pricing: { mode: 'totalOnly', total },
      lines,
    })
  const first = buy(21, '30000', [
    line(tape, roll, '100.5'),
    line(paper, mass, '1.25'),
  ])
  const firstRequest = await inputFor(first)
  const purchased = await invoke('write_supplier_material', firstRequest)
  equal(
    await invoke('write_supplier_material', firstRequest),
    purchased,
    'Identical purchase retry',
  )
  equal(
    await revision(),
    purchased.revision,
    'Purchase retry does not advance revision',
  )
  await rejected('requestConflict', {
    ...firstRequest,
    draft: buy(21, '30001', first.change.transaction.lines),
  })
  await expectAccount(principal, ['80000.00', '0.00', '0.00'])
  const cash = (day, amount, supplierId = principal, allocation) =>
    supplierPost(day, {
      kind: 'payment',
      supplierId,
      amount,
      method: 'Review transfer',
      allocation,
    })
  const stale = await inputFor(cash(22, '25000'))
  await post('write_supplier_material', cash(22, '25000'))
  await expectAccount(principal, ['55000.00', '0.00', '25000.00'])
  await rejected('staleRevision', stale)
  const payment = await post('write_supplier_material', cash(23, '70000'))
  await expectAccount(principal, ['0.00', '15000.00', '95000.00'])
  const purchase = await post(
    'write_supplier_material',
    buy(24, '20000', [line(tape, roll, '10.25'), line(paper, mass, '0.125')]),
  )
  await expectAccount(principal, ['20000.00', '15000.00', '95000.00'])
  const apply = (amount) =>
    supplierPost(24, {
      kind: 'advanceApplication',
      supplierId: principal,
      paymentId: payment.eventId,
      purchaseId: purchase.eventId,
      amount,
    })
  await rejected('invalidInput', await inputFor(apply('15000.01')))
  await post('write_supplier_material', apply('15000'))
  await expectAccount(principal, ['5000.00', '0.00', '95000.00'])
  await expectAccount(principal, ['0.00', '15000.00', '95000.00'], date(23))
  await rejected(
    'supplierDependency',
    await inputFor({
      businessDate: date(21),
      change: {
        operation: 'void',
        eventId: purchased.eventId,
        expectedRevision: purchased.revision,
        reason: 'Review dependent payment',
      },
    }),
  )

  const independentlyPriced = await post(
    'write_supplier_material',
    supplierPost(25, {
      kind: 'purchase',
      supplierId: miscellaneous,
      pricing: { mode: 'individual' },
      lines: [
        { ...line(tape, roll, '1.005'), unitPrice: '1.00' },
        { ...line(paper, mass, '0.300001'), unitPrice: '2.50' },
      ],
    }),
  )
  const manual = (obligationId) =>
    cash(25, '1', miscellaneous, {
      mode: 'manual',
      allocations: [{ obligationId, amount: '1' }],
    })
  await rejected('invalidInput', await inputFor(manual(purchase.eventId)))
  await post('write_supplier_material', manual(independentlyPriced.eventId))
  await expectAccount(miscellaneous, ['2.76', '0.00', '1.00'])
  await expectMargins()

  const use = supplierPost(26, {
    kind: 'consumption',
    lines: [line(tape, roll, '42.005'), line(paper, mass, '0.3')],
  })
  const preview = await invoke('preview_supplier_material', use)
  const tapeImpact = preview.stock.balances.find(
    ({ item }) => item.materialId === tape,
  )
  equal(
    [
      tapeImpact.before,
      tapeImpact.after,
      tapeImpact.belowMinimum,
      preview.stock.shortages.length,
    ],
    ['117.005000', '75.000000', true, 0],
    'Positive stock below minimum',
  )
  await post('write_supplier_material', use)
  await rejected(
    'materialShortage',
    await inputFor(
      supplierPost(27, {
        kind: 'consumption',
        lines: [line(tape, roll, '75.000001')],
      }),
    ),
  )
}

async function snapshot() {
  const overview = await invoke('materials_overview')
  equal(
    [overview.supplierOutstanding, overview.supplierAdvances],
    ['5002.76', '0.00'],
    'Final overview',
  )
  equal(
    overview.stock
      .filter((row) => row.belowMinimum || row.negative)
      .map((row) => [row.quantity, row.belowMinimum, row.negative]),
    [['77.125000', true, false]],
    'Final positive low stock',
  )
  await expectMargins()
  const saved = await invoke('create_database_snapshot')
  equal(
    [saved.schemaVersion, saved.dataRevision],
    [22, overview.dataRevision],
    'Verified snapshot',
  )
}

try {
  if (document.body.hasAttribute('data-snapshot')) {
    await snapshot()
    result.textContent = 'M10 review IPC snapshot checks passed'
  } else {
    await seed()
    result.textContent = 'M10 review IPC seed checks passed'
  }
} catch (error) {
  result.textContent = `M10 review IPC check failed: ${error?.message ?? error}`
}
