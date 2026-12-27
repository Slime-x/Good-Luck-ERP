const invoke = (command, args = {}) =>
  window.__TAURI_INTERNALS__.invoke(command, args)
const result = document.querySelector('#result')

function check(condition, message) {
  if (!condition) throw new Error(message)
}

async function create(data) {
  const record = await invoke('write_master', {
    input: {
      requestId: crypto.randomUUID(),
      change: { operation: 'create', data },
    },
  })
  return record.id
}

try {
  const businessDate = '2026-07-18'
  const period = {
    mode: 'range',
    fromDate: businessDate,
    throughDate: businessDate,
  }
  const materialId = '00000000-0000-4000-8000-000000000002'
  const unitId = '00000000-0000-4000-8000-000000000001'
  const collectionLocationId = await create({
    kind: 'location',
    name: 'Synthetic M11 location',
    region: 'west',
  })
  const customerId = await create({
    kind: 'customer',
    name: 'Synthetic M11 customer',
    pan: '000000001',
    collectionLocationId,
  })
  const supplierId = await create({
    kind: 'supplier',
    name: 'Synthetic M11 supplier',
    supplierType: 'business',
  })
  const opening = await invoke('write_opening_inventory', {
    input: {
      requestId: crypto.randomUUID(),
      businessDate,
      allowBackdate: true,
      change: {
        operation: 'open',
        lines: [
          { kind: 'customer', customerId, amount: '20.01' },
          { kind: 'supplier', supplierId, amount: '30.02' },
          {
            kind: 'stock',
            count: { kind: 'material', materialId, unitId, quantity: '1' },
          },
        ],
      },
    },
  })
  const receipt = await invoke('write_customer_receipt', {
    input: {
      requestId: crypto.randomUUID(),
      expectedDataRevision: opening.revision,
      allowBackdate: true,
      draft: {
        customerId,
        businessDate,
        cash: '25.01',
        method: 'Synthetic cash',
      },
    },
  })
  const [summary, customer, supplier, material] = await Promise.all([
    invoke('reporting_summary', { period }),
    invoke('reporting_customer_ledger', {
      input: { customerId, period: { mode: 'toCurrent' } },
    }),
    invoke('reporting_supplier_ledger', { input: { supplierId, period } }),
    invoke('reporting_inventory_ledger', {
      input: { target: { kind: 'material', materialId }, period },
    }),
  ])
  for (const report of [summary, customer, supplier, material]) {
    check(
      report.contractVersion === 1 &&
        report.schemaVersion === 22 &&
        report.dataRevision === receipt.revision,
      'Report envelope or revision differs',
    )
    check(
      report.fromDates.ad === businessDate &&
        report.fromDates.bs === '2083-04-02',
      'Report dates differ',
    )
  }
  const west = summary.data.regions.find((row) => row.region === 'west')
  check(west.balances.current.advance === '5.00', 'Regional allocation differs')
  check(
    summary.data.customerActivity.actualCash === '25.01',
    'Actual cash differs',
  )
  check(
    customer.data.startEventId === receipt.eventId,
    'Customer clearance differs',
  )
  check(customer.data.ledger.rows.length === 1, 'Extra customer ledger rows')
  check(
    customer.data.balances.broughtForward.outstanding === '20.01',
    'Opening customer due differs',
  )
  check(
    supplier.data.balances.closing.outstanding === '30.02',
    'Closing supplier due differs',
  )
  check(
    material.data.window.periodMovement.quantity === '1.000000',
    'Material movement differs',
  )
  check(
    material.data.window.closing.history[0].dates.bs === '2083-04-02',
    'Material movement date differs',
  )
  check(
    (await invoke('database_status')).dataRevision === receipt.revision,
    'Report changed the database revision',
  )
  result.textContent = 'M11 reporting IPC checks passed'
} catch (error) {
  result.textContent = 'M11 reporting IPC check failed'
  const description = document.createElement('p')
  description.textContent = error.message ?? String(error)
  document.body.append(description)
}
