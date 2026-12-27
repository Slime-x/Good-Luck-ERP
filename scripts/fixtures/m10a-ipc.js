const invoke = (command, input) =>
  window.__TAURI_INTERNALS__.invoke(command, { input })
const result = document.querySelector('#result')

function check(condition, message) {
  if (!condition) throw new Error(message)
}

try {
  const businessDate = '2026-07-23'
  async function create(data) {
    return (
      await invoke('write_master', {
        requestId: crypto.randomUUID(),
        change: { operation: 'create', data },
      })
    ).id
  }
  const supplierId = await create({
    kind: 'supplier',
    name: 'Synthetic material supplier',
    supplierType: 'individual',
  })
  const unitId = await create({ kind: 'unit', name: 'Fixture custom unit' })
  const materialId = await create({
    kind: 'material',
    name: 'Synthetic manual material',
    unitId,
    minimumStock: '2',
  })
  const buy = {
    kind: 'purchase',
    supplierId,
    pricing: { mode: 'totalOnly', total: '12.00' },
    lines: [{ materialId, unitId, quantity: '1.25' }],
  }
  async function prepare(transaction) {
    const draft = { businessDate, change: { operation: 'post', transaction } }
    const preview = await invoke('preview_supplier_material', draft)
    return {
      preview,
      input: {
        draft,
        requestId: crypto.randomUUID(),
        expectedDataRevision: preview.dataRevision,
        allowBackdate: true,
      },
    }
  }
  const purchase = await prepare(buy)
  const posted = await invoke('write_supplier_material', purchase.input)
  check(
    purchase.preview.stock.balances[0].belowMinimum &&
      purchase.preview.stock.shortages.length === 0 &&
      purchase.preview.transaction.lines[0].unitPrice === null &&
      (await invoke('write_supplier_material', purchase.input)).revision ===
        posted.revision,
    'Purchase preview or request replay did not reconcile',
  )
  const payment = await prepare({
    kind: 'payment',
    supplierId,
    amount: '20',
    method: 'Cash',
  })
  const paid = await invoke('write_supplier_material', payment.input)
  const newPurchase = await prepare({
    ...buy,
    pricing: { mode: 'totalOnly', total: '9.00' },
    lines: [{ materialId, unitId, quantity: '0.25' }],
  })
  const newPosted = await invoke('write_supplier_material', newPurchase.input)
  const application = await prepare({
    kind: 'advanceApplication',
    supplierId,
    paymentId: paid.eventId,
    purchaseId: newPosted.eventId,
    amount: '8',
  })
  await invoke('write_supplier_material', application.input)
  const account = await invoke('supplier_balance', { supplierId })
  const history = await invoke('supplier_material_history', { supplierId })
  check(
    account.outstanding === '1.00' &&
      account.advance === '0.00' &&
      account.actualCashPaid === '20.00' &&
      history[0].allocations[0].paymentId === paid.eventId,
    'Advance application changed cash or omitted its source',
  )
  const consumption = await prepare({
    kind: 'consumption',
    lines: [{ materialId, unitId, quantity: '1.500001' }],
  })
  check(
    consumption.preview.stock.shortages[0].after === '-0.000001',
    'Manual shortage preview did not show six decimal places',
  )
  let refused = false
  try {
    await invoke('write_supplier_material', consumption.input)
  } catch (error) {
    refused = error.code === 'materialShortage'
  }
  check(refused, 'Manual material deduction required shortage confirmation')
  await invoke('write_supplier_material', {
    ...consumption.input,
    confirmShortage: true,
  })
  const level = (await invoke('material_stock_levels')).find(
    (row) => row.materialId === materialId,
  )
  check(
    level?.quantity === '-0.000001' && level.negative && level.belowMinimum,
    'Material stock level did not match consumption',
  )
  check(
    (await invoke('create_database_snapshot')).schemaVersion === 22,
    'Snapshot verification failed',
  )
  result.textContent = 'Supplier and material IPC checks passed'
} catch (error) {
  result.textContent = `Supplier and material IPC check failed: ${error?.message ?? error}`
}
