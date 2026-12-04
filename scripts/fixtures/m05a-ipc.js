import { syntheticArticlePhoto } from './m03a-ipc.js'

export async function checkProductionIpc(invoke, check, rejects) {
  const create = (data, photo) =>
    invoke('write_master', {
      input: {
        requestId: crypto.randomUUID(),
        change: { operation: 'create', data, photo },
      },
    })
  const article = await create(
    {
      kind: 'article',
      articleNumber: '905',
      sizeRange: '39–43',
      productionCost: '200',
      sellingPrice: '300',
    },
    syntheticArticlePhoto,
  )
  const colour = await create({
    kind: 'colour',
    articleId: article.id,
    name: 'TestWhite',
  })
  const carton = '00000000-0000-4000-8000-000000000002'
  const preview = (input) => invoke('preview_production', { input })
  const write = (input) => invoke('write_production', { input })
  const query = (input) => invoke('production_history', { input })
  const stock = (target) => invoke('inventory_stock', { input: { target } })
  const lines = (pairs) => [
    { articleId: article.id, colourId: colour.id, pairs },
  ]
  const date = '2026-07-18'
  const draft = {
    department: 'shoe',
    businessDate: date,
    change: { operation: 'post', totalPairs: '210', lines: lines('210') },
  }
  const review = await preview(draft)
  check(
    review.dataRevision === '13' &&
      review.totalPairs === '210' &&
      review.stock.shortages[0].materialId === carton &&
      review.stock.shortages[0].resultingQuantity === '-10.000000',
    'Unexpected first production preview',
  )
  const request = {
    requestId: crypto.randomUUID(),
    expectedDataRevision: review.dataRevision,
    allowBackdate: true,
    draft,
  }
  await rejects('write_production', { input: request }, 'cartonShortage')
  check(
    (await query({ department: 'shoe' })).totalPairs === '0',
    'A rejected shortage posted production',
  )
  request.allowCartonShortage = true
  const first = await write(request)
  check(
    JSON.stringify(await write(request)) === JSON.stringify(first),
    'Production replay returned a different receipt',
  )
  const next = {
    ...draft,
    businessDate: '2026-07-19',
    change: { operation: 'post', lines: lines('10') },
  }
  const post = async (input, allowCartonShortage = false) => {
    const review = await preview(input)
    return write({
      requestId: crypto.randomUUID(),
      expectedDataRevision: review.dataRevision,
      allowBackdate: true,
      allowCartonShortage,
      draft: input,
    })
  }
  const second = await post(next, true)
  const target = { kind: 'finished', colourId: colour.id }
  const packed = await stock(target)
  check(
    packed.packedCartons === '11' && packed.quantity.unpackedPairs === '0',
    'Production failed to pack the carried remainder',
  )
  await post({ ...next, department: 'upper' })
  check(
    JSON.stringify(await stock(target)) === JSON.stringify(packed),
    'Upper production changed finished stock',
  )
  const edit = {
    ...draft,
    change: {
      operation: 'edit',
      eventId: first.eventId,
      expectedRevision: first.revision,
      reason: 'Synthetic tally correction',
      lines: lines('200'),
    },
  }
  const editReview = await preview(edit)
  check(
    editReview.stock.movements.some(
      ({ eventId, after }) =>
        eventId === second.eventId && after.quantity === '0.000000',
    ),
    'The edit preview did not reconcile later carton use',
  )
  const edited = await post(edit)
  check(edited.reference === first.reference, 'The edit lost its reference')
  const corrected = await stock(target)
  check(
    corrected.packedCartons === '10' &&
      corrected.quantity.unpackedPairs === '10' &&
      corrected.history.at(-1).reconciliationRevision === edited.revision,
    'Unexpected reconciled physical stock',
  )
  check(
    (await stock({ kind: 'material', materialId: carton })).quantity
      .quantity === '-10.000000',
    'Unexpected final carton balance',
  )
  check(
    (await query({ department: 'shoe', fromDate: next.businessDate }))
      .totalPairs === '10' &&
      (await query({ department: 'upper' })).totalPairs === '10',
    'Unexpected production totals by date or department',
  )
}
