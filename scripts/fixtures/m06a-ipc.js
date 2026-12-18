const invoke = (command, args) =>
  window.__TAURI_INTERNALS__.invoke(command, args)
const result = document.querySelector('#result')
const check = (condition, message) => {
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
  const article = await create({
    kind: 'article',
    articleNumber: 'M06 synthetic',
    sizeRange: '39–43',
    productionCost: '750',
    sellingPrice: '950',
  })
  const colour = await create({
    kind: 'colour',
    articleId: article.id,
    name: 'Synthetic white',
  })
  const location = await create({
    kind: 'location',
    name: 'Synthetic collection',
  })
  const customer = await create({
    kind: 'customer',
    name: 'Synthetic dispatch customer',
    collectionLocationId: location.id,
    pan: '000000001',
  })
  const branch = await create({
    kind: 'branch',
    name: 'Synthetic delivery',
    customerId: customer.id,
    locationId: location.id,
  })
  const carton = '00000000-0000-4000-8000-000000000002'
  await invoke('write_opening_inventory', {
    input: {
      requestId: crypto.randomUUID(),
      businessDate: '2026-07-17',
      allowBackdate: true,
      change: {
        operation: 'open',
        lines: [
          { kind: 'customer', customerId: customer.id, amount: '50000' },
          {
            kind: 'stock',
            count: {
              kind: 'material',
              materialId: carton,
              unitId: '00000000-0000-4000-8000-000000000001',
              quantity: '20',
            },
          },
        ],
      },
    },
  })
  const produce = async (businessDate, pairs) => {
    const draft = {
      department: 'shoe',
      businessDate,
      change: {
        operation: 'post',
        lines: [{ articleId: article.id, colourId: colour.id, pairs }],
      },
    }
    const preview = await invoke('preview_production', { input: draft })
    await invoke('write_production', {
      input: {
        requestId: crypto.randomUUID(),
        expectedDataRevision: preview.dataRevision,
        allowBackdate: true,
        draft,
      },
    })
  }
  const stock = (target) => invoke('inventory_stock', { input: { target } })
  const cartonBalance = async () =>
    (await stock({ kind: 'material', materialId: carton })).quantity.quantity
  const target = { kind: 'finished', colourId: colour.id }

  await produce('2026-07-18', '210')
  check(
    (await cartonBalance()) === '10.000000',
    'First posting used 10 cartons',
  )
  const draft = {
    businessDate: '2026-07-19',
    customerId: customer.id,
    branchId: branch.id,
    lines: [
      {
        articleId: article.id,
        colourId: colour.id,
        cartons: '0',
        loosePairs: '10',
      },
    ],
  }
  const review = await invoke('preview_dispatch', { input: draft })
  check(
    review.dates.bs === '2083-04-03' &&
      review.stock[0].before.unpackedPairs === '10' &&
      review.stock[0].after.unpackedPairs === '0' &&
      review.totals.revenue === '9500.00' &&
      review.totals.estimatedCost === '7500.00' &&
      review.account.openingDue === '50000.00' &&
      review.resultingOutstanding === '59500.00',
    'Dispatch preview quantities or totals differ',
  )
  const input = {
    requestId: crypto.randomUUID(),
    expectedDataRevision: review.dataRevision,
    allowBackdate: true,
    draft,
  }
  await rejects(
    'write_dispatch',
    {
      input: {
        ...input,
        draft: { ...draft, lines: [{ ...draft.lines[0], loosePairs: '211' }] },
      },
    },
    'dispatchShortage',
  )
  check(
    (await stock(target)).sellablePairs === '210',
    'Rejected dispatch moved stock',
  )
  const receipt = await invoke('write_dispatch', { input })
  check(
    receipt.reference === 'D-83/0001',
    'Dispatch reference or rollback differs',
  )
  check(
    JSON.stringify(await invoke('write_dispatch', { input })) ===
      JSON.stringify(receipt),
    'Dispatch replay returned a different receipt',
  )
  const record = await invoke('dispatch_record', { eventId: receipt.eventId })
  const after = await stock(target)
  check(
    record.branchId === branch.id &&
      record.lines[0].costSource === 'catalogue' &&
      record.totals.estimatedGrossMargin === '2000.00' &&
      after.history.at(-1).kind === 'dispatch' &&
      after.history.at(-1).source.posting.eventId === receipt.eventId &&
      (await cartonBalance()) === '10.000000',
    'Posted dispatch history or carton count differs',
  )
  await produce('2026-07-20', '10')
  check((await cartonBalance()) === '10.000000', 'Third posting used a carton')
  await produce('2026-07-21', '10')
  check(
    (await cartonBalance()) === '9.000000',
    'Fourth posting used one carton',
  )
  check(
    (await stock(target)).sellablePairs === '220',
    'Wrong final finished stock',
  )
  const snapshot = await invoke('create_database_snapshot')
  check(snapshot.schemaVersion === 11, 'Dispatch snapshot failed')
  result.textContent = 'Dispatch IPC checks passed'
} catch (error) {
  result.textContent = `Dispatch IPC check failed · ${JSON.stringify(error)} ${String(error)}`
  console.error(error)
}
