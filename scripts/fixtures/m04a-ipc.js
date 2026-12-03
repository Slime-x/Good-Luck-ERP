export async function checkOpeningInventoryIpc(invoke, check, rejects) {
  const create = (data) =>
    invoke('write_master', {
      input: {
        requestId: crypto.randomUUID(),
        change: { operation: 'create', data },
      },
    })
  const article = await create({
    kind: 'article',
    articleNumber: 'Synthetic opening article',
    sizeRange: '39–43',
    productionCost: '200.00',
    sellingPrice: '300.00',
  })
  const colour = await create({
    kind: 'colour',
    articleId: article.id,
    name: 'White',
  })
  const location = await create({ kind: 'location', name: 'Synthetic East' })
  const customer = await create({
    kind: 'customer',
    name: 'Synthetic Shop',
    pan: '000000042',
    collectionLocationId: location.id,
  })
  const supplier = await create({
    kind: 'supplier',
    name: 'Synthetic Supplier',
    supplierType: 'business',
  })
  const write = (input) => invoke('write_opening_inventory', { input })
  const openingDate = '2026-07-17'
  const countDate = '2026-07-18'
  const count = {
    kind: 'finished',
    articleId: article.id,
    colourId: colour.id,
    packedCartons: '10',
    unpackedPairs: '10',
    damagedPairs: '2',
  }
  const customerLine = {
    kind: 'customer',
    customerId: customer.id,
    amount: '20000.00',
    historicalCost: null,
  }
  const opening = {
    requestId: crypto.randomUUID(),
    businessDate: openingDate,
    allowBackdate: true,
    change: {
      operation: 'open',
      lines: [
        customerLine,
        { kind: 'supplier', supplierId: supplier.id, amount: '500.25' },
        { kind: 'stock', count, historicalCostPerPair: null },
      ],
    },
  }
  const posted = await write(opening)
  check(
    posted.revision === '9' && posted.reference.startsWith('OPEN-'),
    'Unexpected opening receipt',
  )
  check(
    JSON.stringify(await write(opening)) === JSON.stringify(posted),
    'Opening replay changed the receipt',
  )
  await rejects(
    'write_opening_inventory',
    { input: { ...opening, requestId: crypto.randomUUID() } },
    'openingDuplicate',
  )
  const target = { kind: 'finished', colourId: colour.id }
  const readStock = () => invoke('inventory_stock', { input: { target } })
  const initialStock = await readStock()
  check(
    initialStock.packedCartons === '10' &&
      initialStock.sellablePairs === '210' &&
      initialStock.quantity.damagedPairs === '2',
    'Incorrect opening physical stock',
  )
  const carton = await invoke('inventory_stock', {
    input: {
      target: {
        kind: 'material',
        materialId: article.packing.cartonMaterialId,
      },
    },
  })
  check(carton.quantity.quantity === '0.000000', 'Opening used a carton')
  await write({
    requestId: crypto.randomUUID(),
    businessDate: countDate,
    allowBackdate: true,
    change: {
      operation: 'count',
      expectedStockRevision: initialStock.stockRevision,
      reason: 'Synthetic stock count',
      count: { ...count, unpackedPairs: '8' },
    },
  })
  const counted = await readStock()
  check(
    counted.sellablePairs === '208' &&
      counted.history[1].postedDelta.unpackedPairs === '-2',
    'Incorrect stock count adjustment',
  )
  await write({
    requestId: crypto.randomUUID(),
    businessDate: openingDate,
    allowBackdate: true,
    change: {
      operation: 'correctOpening',
      eventId: posted.eventId,
      expectedRevision: posted.revision,
      reason: 'Synthetic estimated cost reconciliation',
      line: { ...customerLine, historicalCost: '0.00' },
    },
  })
  const history = await invoke('opening_account_history', { id: customer.id })
  check(
    history[0].effective &&
      history[0].source.posting.reference === posted.reference &&
      history[0].collectionLocationId === location.id &&
      history[0].historicalCost === '0.00' &&
      history[1].historicalCost === null &&
      !history[1].effective,
    'Incorrect opening correction and audit',
  )
}
