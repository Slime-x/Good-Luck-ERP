const invoke = (command, args) =>
  window.__TAURI_INTERNALS__.invoke(command, args)
const result = document.querySelector('#result')

function check(condition, message) {
  if (!condition) throw new Error(message)
}

async function rejects(command, args, code) {
  try {
    await invoke(command, args)
  } catch (error) {
    check(error?.code === code, `Expected ${code}, received ${error?.code}`)
    return
  }
  throw new Error(`Unexpected success from ${command}`)
}

const create = (data) =>
  invoke('write_master', {
    input: {
      requestId: crypto.randomUUID(),
      change: { operation: 'create', data },
    },
  })

try {
  const location = await create({ kind: 'location', name: 'Synthetic M07' })
  const customer = await create({
    kind: 'customer',
    name: 'Synthetic M07 buyer',
    pan: '000000001',
    collectionLocationId: location.id,
  })
  const article = await create({
    kind: 'article',
    articleNumber: 'Synthetic M07 557',
    sizeRange: '39–43',
    productionCost: '750',
    sellingPrice: '950',
  })
  const colour = await create({
    kind: 'colour',
    name: 'Synthetic white',
    articleId: article.id,
  })
  const customerId = customer.id
  const account = () => invoke('customer_account', { customerId })
  const status = () => invoke('database_status')
  const dispatch = (businessDate, cartons, loosePairs, price, cost) => ({
    businessDate,
    customerId,
    lines: [
      {
        articleId: article.id,
        colourId: colour.id,
        cartons,
        loosePairs,
        sellingPriceOverride: price,
        estimatedCostOverride: cost,
      },
    ],
  })
  const post = async (command, draft, extra = {}) =>
    invoke(command, {
      input: {
        requestId: crypto.randomUUID(),
        expectedDataRevision: (await status()).dataRevision,
        allowBackdate: true,
        draft,
        ...extra,
      },
    })
  const payment = (businessDate, cash, allocation) => ({
    businessDate,
    customerId,
    cash,
    method: 'Synthetic transfer',
    allocation,
  })

  await invoke('write_opening_inventory', {
    input: {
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
              unpackedPairs: '1',
              damagedPairs: '0',
            },
          },
        ],
      },
    },
  })
  const sale = await post(
    'write_dispatch',
    dispatch('2026-07-18', '5', '0', '950', '750'),
  )
  const partial = payment('2026-07-19', '47500')
  const preview = await invoke('preview_customer_receipt', { input: partial })
  check(
    preview.outstandingBefore === '95000.00' &&
      preview.outstandingAfter === '47500.00' &&
      preview.realisedMargin.known === '10000.00',
    'Partial receipt preview mismatched',
  )
  const firstInput = {
    requestId: crypto.randomUUID(),
    expectedDataRevision: preview.dataRevision,
    allowBackdate: true,
    draft: partial,
  }
  const first = await invoke('write_customer_receipt', { input: firstInput })
  check(first.reference === 'P-83/0001', 'Missing payment reference')
  const duplicate = await invoke('write_customer_receipt', {
    input: firstInput,
  })
  check(duplicate.eventId === first.eventId, 'Duplicate receipt was posted')
  await rejects(
    'write_customer_receipt',
    { input: { ...firstInput, requestId: crypto.randomUUID() } },
    'staleRevision',
  )

  const settlement = payment('2026-07-20', '42500', {
    mode: 'settlement',
    lines: [{ obligationId: sale.eventId, cash: '42500', waiver: '5000' }],
  })
  const posted = await post('write_customer_receipt', settlement, {
    confirmWaiver: true,
  })
  const record = await invoke('customer_receipt', { eventId: posted.eventId })
  check(
    record.accounting.waived === '5000.00' &&
      record.accounting.actualCash === '42500.00' &&
      record.accounting.realisedMargin.known === '5000.00' &&
      record.accounting.dates.ad === '2026-07-20',
    'Waiver cash or dated margin mismatched',
  )
  const advance = await post(
    'write_customer_receipt',
    payment('2026-07-21', '20000'),
  )
  const nextDispatch = dispatch('2026-07-22', '0', '1', '30000', '24000')
  const application = await invoke('preview_dispatch', { input: nextDispatch })
  check(
    application.appliedAdvance === '20000.00' &&
      application.resultingOutstanding === '10000.00' &&
      application.advanceApplications[0].receiptId === advance.eventId &&
      application.advanceApplications[0].receiptDate === '2026-07-21' &&
      application.advanceApplications[0].realisedMargin === '4000.00',
    'Advance source, amount or margin mismatched',
  )
  await post('write_dispatch', nextDispatch)
  const balance = await account()
  check(
    balance.outstanding === '10000.00' &&
      balance.availableAdvance === '0.00' &&
      balance.actualCash === '110000.00' &&
      balance.waived === '5000.00' &&
      balance.dispatchRevenue === '125000.00' &&
      balance.realisedMargin.known === '19000.00',
    'Account failed reconciliation',
  )
  const snapshot = await invoke('create_database_snapshot')
  check(snapshot.schemaVersion === 11, 'Accounting snapshot failed')
  result.textContent = 'Accounting IPC checks passed'
} catch (error) {
  result.textContent = `Accounting IPC check failed: ${error.message ?? error}`
}
