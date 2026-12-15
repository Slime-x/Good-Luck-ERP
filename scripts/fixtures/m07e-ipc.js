const invoke = (command, args) =>
  window.__TAURI_INTERNALS__.invoke(command, args)
const result = document.querySelector('#result')
const date = (day) => `2026-07-${day}`

const create = (data) =>
  invoke('write_master', {
    input: {
      requestId: crypto.randomUUID(),
      change: { operation: 'create', data },
    },
  })

const post = async (command, draft, extra = {}) =>
  invoke(command, {
    input: {
      requestId: crypto.randomUUID(),
      expectedDataRevision: (await invoke('database_status')).dataRevision,
      allowBackdate: true,
      draft,
      ...extra,
    },
  })

const open = (businessDate, lines) =>
  invoke('write_opening_inventory', {
    input: {
      requestId: crypto.randomUUID(),
      businessDate,
      allowBackdate: true,
      change: { operation: 'open', lines },
    },
  })

const receive = (customer, day, cash, allocation) =>
  post(
    'write_customer_receipt',
    {
      customerId: customer.id,
      businessDate: date(day),
      cash,
      method: 'Synthetic transfer',
      allocation,
    },
    { confirmWaiver: allocation?.mode === 'settlement' },
  )

const line = (source, cash, waiver = '0') => ({
  obligationId: source.eventId,
  cash,
  waiver,
})

try {
  const location = await create({ kind: 'location', name: 'Synthetic review' })
  const article = await create({
    kind: 'article',
    articleNumber: 'Synthetic review 07',
    sizeRange: '39–43',
    productionCost: '750',
    sellingPrice: '950',
  })
  const colour = await create({
    kind: 'colour',
    name: 'Synthetic review white',
    articleId: article.id,
  })
  const customers = {}
  for (const [index, letter] of Array.from('ABCDEF').entries()) {
    customers[letter] = await create({
      kind: 'customer',
      name: `Synthetic reconciliation ${letter}`,
      pan: String(index + 301).padStart(9, '0'),
      collectionLocationId: location.id,
    })
  }
  await open(date(17), [
    {
      kind: 'stock',
      count: {
        kind: 'finished',
        articleId: article.id,
        colourId: colour.id,
        packedCartons: '40',
        unpackedPairs: '30',
        damagedPairs: '0',
      },
    },
  ])
  const sale = (customer, day, price, cost, bulk = false, branchId) =>
    post('write_dispatch', {
      businessDate: date(day),
      customerId: customer.id,
      branchId,
      lines: [
        {
          articleId: article.id,
          colourId: colour.id,
          cartons: bulk ? '5' : '0',
          loosePairs: bulk ? '0' : '1',
          sellingPriceOverride: price,
          estimatedCostOverride: cost,
        },
      ],
    })
  const opening = (customer, amount, historicalCost) =>
    open(date(17), [
      { kind: 'customer', customerId: customer.id, amount, historicalCost },
    ])

  const { A, B, C, D, E, F } = customers
  await sale(A, 18, '950', '750', true)
  await receive(A, 19, '47500')
  await receive(A, 20, '47500')
  const settlement = await sale(B, 18, '950', '750', true)
  await receive(B, 19, '90000', {
    mode: 'settlement',
    lines: [line(settlement, '90000', '5000')],
  })
  await sale(C, 18, '400', '300', true)
  await receive(C, 19, '60000')
  await sale(C, 20, '300', '240', true)

  const branch = (name) =>
    create({ kind: 'branch', name, customerId: D.id, locationId: location.id })
  const east = await branch('Synthetic branch A')
  const west = await branch('Synthetic branch B')
  await sale(D, 21, '400', '300', false, east.id)
  await opening(D, '250', '100')
  const second = await sale(D, 21, '500', '350', false, west.id)
  await receive(D, 22, '350')
  await receive(D, 22, '200', { mode: 'manual', lines: [line(second, '200')] })

  await opening(E, '800')
  await receive(E, 19, '300')
  await receive(E, 20, '500')

  const split = await sale(F, 23, '0.05', '0.02')
  await receive(F, 23, '0.01')
  await receive(F, 24, '0.02')
  await receive(F, 24, '0.02')
  const single = await sale(F, 24, '0.05', '0.02')
  await receive(F, 24, '0.05')
  const loss = await sale(F, 24, '0.02', '0.03')
  await receive(F, 25, '0.01')
  const detail = (event) =>
    invoke('dispatch_record', { eventId: event.eventId })
  if (
    (await detail(split)).account.estimatedRealisedMargin !== '0.03' ||
    (await detail(single)).account.estimatedRealisedMargin !== '0.03' ||
    (await detail(loss)).account.estimatedRealisedMargin !== '-0.01'
  )
    throw new Error(
      'Split, single or negative rounding did not match the fixed paisa amounts',
    )

  const balance = await invoke('customer_ledger', {
    input: { customerId: C.id, fromDate: date(20), throughDate: date(20) },
  })
  if (
    balance.broughtForward.advance !== '20000.00' ||
    balance.period.actualCash !== '0.00' ||
    balance.period.knownRealisedMargin !== '4000.00' ||
    balance.closingBalance.outstanding !== '10000.00'
  )
    throw new Error(
      'Advance and dated margin projections failed reconciliation',
    )
  await invoke('create_database_snapshot')
  result.textContent = 'Accounting review IPC checks passed'
} catch (error) {
  result.textContent = `Accounting review IPC check failed: ${error.message ?? error}`
}
