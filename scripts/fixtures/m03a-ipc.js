export const syntheticArticlePhoto = {
  operation: 'replace',
  pngBase64:
    'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAAAAAA6fptVAAAACklEQVR4nGOoBwAAgQCA05RTSgAAAABJRU5ErkJggg==',
}

export async function checkMasterIpc(invoke, check, rejects) {
  const materials = await invoke('list_master', { input: { kind: 'material' } })
  const cartons = new Map(materials.map((row) => [row.cartonMode, row.id]))
  check(
    cartons.size === 2 && cartons.get('boxed') !== cartons.get('loose'),
    'Cartons must be distinct',
  )

  const data = {
    kind: 'article',
    articleNumber: 'Synthetic A01',
    productionCost: '123.10',
    sellingPrice: '456.78',
    sizeRange: '39–43',
  }
  const input = {
    requestId: '797203eb-653e-4fac-984a-b7733ab1be44',
    change: { operation: 'create', data, photo: syntheticArticlePhoto },
  }
  const record = await invoke('write_master', { input })
  check(
    record.packingMode === 'boxed' &&
      record.packing.pairsPerCarton === 20 &&
      record.packing.cartonMaterialId === cartons.get('boxed') &&
      record.productionCost === '123.10' &&
      record.revision === '2',
    'Unexpected created article',
  )
  const read = await invoke('get_master', { id: record.id })
  check(
    read.id === record.id && read.photoId === record.photoId,
    'Article or photo reference changed',
  )
  const image = await invoke('get_master_photo', { id: record.photoId })
  check(
    image.id === record.photoId && atob(image.pngBase64).slice(1, 4) === 'PNG',
    'Missing managed photo',
  )
  await rejects('write_master', {
    input: {
      requestId: 'd6efc29c-f988-4288-b776-de473e2e5a6b',
      change: { operation: 'create', data: { ...data, productionCost: 123.1 } },
    },
  })
  await rejects(
    'write_master',
    {
      input: {
        requestId: 'd6efc29c-f988-4288-b776-de473e2e5a6b',
        change: { operation: 'create', data },
      },
    },
    'masterDuplicate',
  )
  const archived = await invoke('write_master', {
    input: {
      requestId: '675de809-0edd-4d34-a646-f5b56f48d3e6',
      change: {
        operation: 'archive',
        id: record.id,
        expectedRevision: record.revision,
      },
    },
  })
  check(
    archived.archived && archived.revision === '3',
    'Archive did not commit once',
  )
  const retry = await invoke('write_master', { input })
  check(
    !retry.archived && retry.id === record.id && retry.revision === '2',
    'Write replay returned newer state',
  )
  const history = await invoke('master_history', { id: record.id })
  check(
    history.length === 2 &&
      history[0].action === 'archive' &&
      history[0].previous.photoId === record.photoId &&
      history[1].action === 'create',
    'Incorrect article history',
  )
}
