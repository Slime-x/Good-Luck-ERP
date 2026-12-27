import { internalReport } from '../../src/reporting/print/model'
import { createLayout } from '../../src/reporting/print/render'
import { exportReport } from '../../src/reporting/print/files'
import { ledgerTable } from '../../src/reporting/tables'
import { exportAt } from './m12e-artifacts'

const ipc = window.__TAURI_INTERNALS__.invoke
const status = () => ipc('database_status')
const summary = () => ipc('reporting_summary', { period: { mode: 'all' } })

function equal(actual, expected, label) {
  if (JSON.stringify(actual) !== JSON.stringify(expected))
    throw new Error(
      `${label} expected ${JSON.stringify(expected)}, received ${JSON.stringify(actual)}`,
    )
}

async function correction(kind, draft, flags, previous, reject) {
  const start = performance.now()
  const preview = await ipc(`preview_${kind}`, { input: draft })
  const previewMs = performance.now() - start
  const input = {
    requestId: crypto.randomUUID(),
    origin: preview.origin,
    expectedDataRevision: preview.dataRevision,
    review: preview.review,
    draft,
    ...flags(preview),
  }
  if (reject) {
    let failed = false
    try {
      await ipc(`write_${kind}`, { input: { ...input, ...reject } })
    } catch {
      failed = true
    }
    equal(failed, true, `${kind} rejects unapproved effects`)
    equal(
      (await status()).dataRevision,
      preview.dataRevision,
      `${kind} failed confirmation revision`,
    )
  }
  const commitStart = performance.now()
  const posted = await ipc(`write_${kind}`, { input })
  const commitMs = performance.now() - commitStart
  equal(
    [posted.eventId, posted.reference],
    [previous.eventId, previous.reference],
    `${kind} identity`,
  )
  equal(
    await ipc(`write_${kind}`, { input }),
    posted,
    `${kind} duplicate submission`,
  )
  document.body.append(
    Object.assign(document.createElement('p'), {
      textContent: `Synthetic correction ${kind} preview ${previewMs.toFixed(1)} ms, commit ${commitMs.toFixed(1)} ms`,
    }),
  )
  return posted
}

const result = document.querySelector('#result')
try {
  const f = await (await fetch('/fixture.json')).json()
  equal(
    (await status()).dataRevision,
    '103',
    'Native GUI dispatch and receipt revision',
  )
  const coverage = await ipc('calendar_coverage')
  equal(coverage.lastDate.ad, '2027-04-13', 'Final published AD mapping')

  const opened = await correction(
    'customer_opening_correction',
    {
      openingId: f[19].eventId,
      customerId: f.parties['PRIVATE-OTHER-M11E'],
      expectedOpeningRevision: '19',
      amount: '95',
      reason: 'Verified synthetic opening register entry',
    },
    () => ({
      confirmed: true,
      confirmHistoricalCost: false,
      manualReceipts: [],
      advanceDispatches: [],
    }),
    f[19],
  )
  await correction(
    'supplier_opening_correction',
    {
      openingId: f[19].eventId,
      supplierId: f.parties['Evidence Supplies'],
      expectedOpeningRevision: opened.revision,
      amount: '450',
      reason: 'Verified synthetic supplier opening invoice',
    },
    () => ({ confirmed: true, manualPayments: [] }),
    f[19],
  )
  await correction(
    'refund_correction',
    {
      refundId: f[38].eventId,
      expectedRefundRevision: '38',
      correctedCashOut: '50',
      reason: 'Synthetic entry differs from bank evidence',
      evidence: 'M14C SYNTHETIC BANK 01',
      sources: [{ receiptId: f[34].eventId, amount: '50' }],
    },
    () => ({ confirmedEntryError: true, manualReceipts: [] }),
    f[38],
    { confirmedEntryError: false },
  )

  await correction(
    'dispatch_edit',
    {
      dispatchId: f[32].eventId,
      expectedDispatchRevision: '32',
      businessDate: f[32].businessDate,
      reason: 'Verified synthetic historical cost and credit document M14C-02',
      lines: [
        {
          priorPosition: 1,
          line: {
            ...f.line,
            cartons: '0',
            loosePairs: '5',
            sellingPriceOverride: '95',
            estimatedCostOverride: '64',
          },
        },
      ],
      returnCredits: [
        {
          returnId: f[37].eventId,
          position: 1,
          creditPerPair: '95',
          reason: 'Verified synthetic credit note',
          evidence: 'M14C SYNTHETIC CREDIT 02',
        },
      ],
      recalculateDispatchStock: true,
    },
    (p) => ({
      confirmEstimatedCost: true,
      confirmArchivedStock: false,
      stockShortages: p.stockShortages,
      cartonShortages: p.stock.shortages,
      historicalDispatchShortages: (p.stock.dispatchDeductions ?? [])
        .filter((row) => row.requiresShortageConfirmation)
        .map(({ eventId, colourId }) => ({ eventId, colourId })),
      manualMaterialShortages: p.stock.manualMaterialShortages ?? [],
      confirmReturnCredits: true,
    }),
    f[32],
    { confirmEstimatedCost: false },
  )

  const tape = f.materials['Evidence Tape']
  const film = f.materials['Evidence Film']
  const supplierId = f.parties['Evidence Supplies']
  async function supply(revision, date, transaction, reject) {
    const prior = f[revision]
    await correction(
      'historical_supplier_correction',
      {
        transaction: {
          businessDate: date,
          change: {
            operation: 'correct',
            eventId: prior.eventId,
            expectedRevision: String(revision),
            reason: 'Verified synthetic supplier and material record',
            transaction,
          },
        },
        evidence: 'M14C DOCUMENTED SYNTHETIC MOVEMENT',
      },
      (p) => ({
        confirmed: true,
        confirmHistoricalPrice: p.requiresHistoricalPriceConfirmation,
        confirmCashEntryError: p.requiresCashEntryConfirmation,
        manualPayments: [],
        manualShortages: p.stock.manualShortages,
        cartonShortages: p.stock.production.shortages,
      }),
      prior,
      reject,
    )
  }
  await supply(87, f[87].businessDate, {
    kind: 'purchase',
    supplierId,
    pricing: { mode: 'totalOnly', total: '300' },
    lines: [{ ...tape, quantity: '1.75' }],
  })
  await supply(88, '2026-07-21', {
    kind: 'payment',
    supplierId,
    amount: '250',
    method: 'Synthetic account',
  })
  await supply(
    92,
    f[92].businessDate,
    {
      kind: 'consumption',
      lines: [
        { ...tape, quantity: '2.125' },
        { ...film, quantity: '1.000002' },
      ],
    },
    { manualShortages: [] },
  )

  await correction(
    'dispatch_edit',
    {
      dispatchId: f[42].eventId,
      expectedDispatchRevision: '42',
      businessDate: f[42].businessDate,
      reason: 'Verified synthetic carton dispatch count',
      recalculateDispatchStock: true,
      lines: [
        {
          priorPosition: 1,
          line: { ...f.bulk, cartons: '0', loosePairs: '2' },
        },
      ],
    },
    (p) => {
      equal(
        p.stock.dispatchDeductions.length > 0,
        true,
        'Later carton deductions reviewed',
      )
      return {
        confirmEstimatedCost: false,
        confirmArchivedStock: false,
        stockShortages: p.stockShortages,
        cartonShortages: p.stock.shortages,
        historicalDispatchShortages: p.stock.dispatchDeductions
          .filter((row) => row.requiresShortageConfirmation)
          .map(({ eventId, colourId }) => ({ eventId, colourId })),
      }
    },
    f[42],
  )

  const before = await summary()
  const revision = (await status()).dataRevision
  const period = { mode: 'all' }
  const [sales, customer, supplier, materials, wages] = await Promise.all([
    ipc('reporting_global_ledger', { input: { view: 'sales', period } }),
    ipc('reporting_customer_ledger', {
      input: { customerId: f.parties['PRIVATE-OTHER-M11E'], period },
    }),
    ipc('reporting_supplier_ledger', { input: { supplierId, period } }),
    ipc('reporting_inventory_ledger', {
      input: {
        target: { kind: 'material', materialId: tape.materialId },
        period,
      },
    }),
    ipc('reporting_global_ledger', {
      input: { view: 'wageSettlements', period },
    }),
  ])
  for (const report of [before, sales, customer, supplier, materials, wages])
    equal(report.dataRevision, revision, 'Native report revision coherence')
  equal(
    before.data.customerActivity.dispatchRevenue,
    '2267.00',
    'Corrected sales',
  )
  equal(before.data.customerActivity.returnCredits, '315.00', 'Return credits')
  equal(
    before.data.customerActivity.cashRefunds,
    '50.00',
    'Mistaken refund correction',
  )
  equal(
    before.data.financial.salesBasedEstimatedGrossMargin,
    '307.00',
    'Historical margin',
  )
  equal(
    customer.data.balances.closing.outstanding,
    '65.00',
    'Customer opening replay',
  )
  equal(
    supplier.data.balances.closing,
    { outstanding: '50.00', advance: '50.00' },
    'Supplier replay',
  )
  equal(
    wages.data.rows.map((row) => row.coveredPairs),
    ['27', '22'],
    'Existing wage coverage',
  )
  equal(
    before.data.materialStock.find(
      (row) => row.level.materialId === tape.materialId,
    ).level.quantity,
    '4.875000',
    'Scaled material closing stock',
  )
  const model = internalReport(
    'M14c corrected sales ledger',
    'All dates (AD)',
    ledgerTable(sales.data, 'ad'),
    [],
  )
  const layout = await createLayout(model, 'landscape')
  await exportReport(layout, 'pdf')
  await exportReport(layout, 'png')
  equal(
    (await status()).dataRevision,
    revision,
    'Report generation is read-only',
  )
  await ipc('configure_artifact_export', {
    settings: { directory: null, debounceMs: 250 },
  })
  await ipc('queue_artifact_export')
  const artifact = await exportAt(revision, 0)
  equal(
    artifact.export.lastSuccess.metadata.schemaVersion,
    22,
    'Automatic correction export schema',
  )
  const snapshot = await ipc('create_database_snapshot')
  equal(snapshot.dataRevision, revision, 'Correction snapshot revision')
  const backup = await ipc('create_recovery_backup')
  await ipc('verify_recovery_backup', { backupId: backup.backupId })
  await ipc('write_wage', {
    input: {
      requestId: crypto.randomUUID(),
      expectedDataRevision: revision,
      allowBackdate: true,
      confirmed: true,
      draft: {
        businessDate: '2026-08-21',
        change: {
          operation: 'payment',
          department: 'packing',
          payment: { amount: '12.34', paymentType: 'ordinary' },
        },
      },
    },
  })
  const restore = await ipc('prepare_recovery_restore', {
    selection: {
      type: 'recovery',
      backupId: backup.backupId,
      location: 'local',
    },
  })
  const restored = await ipc('confirm_recovery_restore', {
    token: restore.token,
    confirmation: 'RESTORE',
  })
  equal(restored.restoredDataRevision, revision, 'Recovered corrected revision')
  equal(
    (await summary()).data,
    before.data,
    'Recovered dashboard balances, stock, margins and wages',
  )
  await exportAt(revision, 1)
  result.textContent = 'M14c synthetic corrections and recovery passed'
  document.body.append(
    Object.assign(document.createElement('p'), {
      textContent: `M14c fixture revision ${revision}`,
    }),
  )
} catch (error) {
  result.textContent = 'M14c synthetic corrections and recovery failed'
  document.body.append(
    Object.assign(document.createElement('p'), {
      textContent: error.message ?? String(error),
    }),
  )
}
