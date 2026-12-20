const invoke = (command, args) =>
  window.__TAURI_INTERNALS__.invoke(command, args)
const result = document.querySelector('#result')

function check(condition, message) {
  if (!condition) throw new Error(message)
}

async function rejects(command, input, code) {
  try {
    await invoke(command, { input })
  } catch (error) {
    check(error?.code === code, `Expected ${code}, received ${error?.code}`)
    return
  }
  throw new Error(`Unexpected success from ${command}`)
}

try {
  const sales = await invoke('dispatch_history', { input: {} })
  const original = sales.find((sale) => sale.pairs === '100')
  const customerId = original.customerId
  const input = {
    dispatchId: original.eventId,
    customerId,
    businessDate: '2026-07-22',
    lines: [
      {
        position: 1,
        packedCartons: '1',
        unpackedPairs: '0',
        damagedPairs: '2',
      },
    ],
  }
  const before = await invoke('database_status')
  const quote = await invoke('quote_linked_return', { input })
  check(
    quote.dispatch.posting.reference === original.reference &&
      quote.lines[0].original.totals.pairs === '100' &&
      quote.lines[0].totalPairs === '22' &&
      quote.currentDispatchAccount.allocatedCash === '90000.00' &&
      quote.currentDispatchAccount.waived === '5000.00' &&
      quote.requestedCredit === '20900.00' &&
      quote.sellableCostToReverse === '15000.00' &&
      quote.damagedCostToRetain === '1500.00',
    'Return quote failed physical and historical reconciliation',
  )
  await rejects(
    'quote_linked_return',
    { ...input, lines: [{ ...input.lines[0], damagedPairs: '81' }] },
    'invalidInput',
  )
  const status = await invoke('database_status')
  check(status.dataRevision === before.dataRevision, 'The quote wrote data')
  const voidStock = await invoke('preview_dispatch_void_stock', {
    eventId: original.eventId,
  })
  check(
    voidStock.dataRevision === before.dataRevision &&
      voidStock.removedMovements[0].before.packedPairs === '-100' &&
      voidStock.stock.balances[0].after.packedPairs === '100',
    'Dispatch stock replay failed to restore the original cartons',
  )

  const history = await invoke('customer_receipt_history', {
    input: { customerId },
  })
  const receipt = history.find((row) => row.settlement)
  const draft = {
    eventId: receipt.eventId,
    reason: 'Correct the synthetic payment method',
    metadata: { method: 'Synthetic cash', notes: null },
  }
  const preview = await invoke('preview_receipt_metadata_correction', {
    input: draft,
  })
  check(
    preview.before.method === 'Synthetic transfer' &&
      preview.after.method === 'Synthetic cash' &&
      preview.actualCash === '42500.00' &&
      preview.dates.ad === '2026-07-20',
    'Receipt correction preview failed',
  )
  const write = {
    requestId: crypto.randomUUID(),
    expectedDataRevision: preview.dataRevision,
    expectedReceiptRevision: preview.receipt.revision,
    confirmed: true,
    draft,
  }
  await rejects(
    'write_receipt_metadata_correction',
    { ...write, confirmed: false },
    'invalidInput',
  )
  const posted = await invoke('write_receipt_metadata_correction', {
    input: write,
  })
  const repeat = await invoke('write_receipt_metadata_correction', {
    input: write,
  })
  check(
    posted.eventId === receipt.eventId &&
      posted.reference === receipt.reference &&
      repeat.revision === posted.revision,
    'Correction changed the original identity or duplicated the write',
  )
  await rejects(
    'write_receipt_metadata_correction',
    { ...write, requestId: crypto.randomUUID() },
    'staleRevision',
  )
  const edits = await invoke('receipt_metadata_history', {
    eventId: receipt.eventId,
  })
  const record = await invoke('customer_receipt', { eventId: receipt.eventId })
  const account = await invoke('customer_account', { customerId })
  check(
    edits.length === 1 &&
      edits[0].before.method === 'Synthetic transfer' &&
      edits[0].after.method === record.method &&
      record.accounting.actualCash === '42500.00' &&
      record.accounting.waived === '5000.00' &&
      account.actualCash === '110000.00' &&
      account.outstanding === '10000.00' &&
      account.realisedMargin.known === '19000.00',
    'Correction affected cash, allocations or margin',
  )
  const waivedReturn = {
    customerId,
    businessDate: '2026-07-22',
    source: {
      kind: 'linked',
      dispatchId: original.eventId,
      lines: input.lines,
    },
  }
  await rejects('preview_customer_return', waivedReturn, 'invalidInput')
  const paidSale = sales.find((sale) => sale.pairs === '1')
  const damage = {
    customerId,
    businessDate: '2026-07-22',
    source: {
      kind: 'linked',
      dispatchId: paidSale.eventId,
      lines: [
        {
          position: 1,
          packedCartons: '0',
          unpackedPairs: '0',
          damagedPairs: '1',
        },
      ],
    },
  }
  const returnReview = await invoke('preview_customer_return', {
    input: damage,
  })
  check(
    returnReview.credit === '30000.00' &&
      returnReview.knownDamagedCostToRetain === '24000.00' &&
      returnReview.accounting.debtReduction === '10000.00' &&
      returnReview.accounting.advanceCreated === '20000.00',
    'Damaged return debt and advance review failed',
  )
  const returnPost = await invoke('write_customer_return', {
    input: {
      requestId: crypto.randomUUID(),
      expectedDataRevision: returnReview.dataRevision,
      confirmed: true,
      allowBackdate: true,
      draft: damage,
    },
  })
  const refundDraft = {
    returnId: returnPost.eventId,
    customerId,
    amount: '20000',
    businessDate: '2026-07-23',
    method: 'Synthetic transfer',
  }
  const refundReview = await invoke('preview_customer_refund', {
    input: refundDraft,
  })
  check(
    refundReview.availableRefundable === '20000.00' &&
      refundReview.advanceAfter === '0.00',
    'Refund review failed',
  )
  const refund = await invoke('write_customer_refund', {
    input: {
      requestId: crypto.randomUUID(),
      expectedDataRevision: refundReview.dataRevision,
      confirmed: true,
      allowBackdate: true,
      draft: refundDraft,
    },
  })
  const updated = await invoke('customer_account', { customerId })
  check(
    returnPost.reference === 'RET-83/0001' &&
      refund.reference === 'REF-83/0001' &&
      updated.actualCash === '110000.00' &&
      updated.actualRefunds === '20000.00' &&
      updated.realisedMargin.known === '-9000.00' &&
      updated.outstanding === '0.00',
    'Posted return and cash refund failed reconciliation',
  )
  const create = (data) =>
    invoke('write_master', {
      input: {
        requestId: crypto.randomUUID(),
        change: { operation: 'create', data },
      },
    })
  const location = await create({
    kind: 'location',
    name: 'Synthetic M08 cash correction',
  })
  const buyer = await create({
    kind: 'customer',
    name: 'Synthetic cash correction buyer',
    pan: '000000002',
    collectionLocationId: location.id,
  })
  const originalPayment = await invoke('write_customer_receipt', {
    input: {
      requestId: crypto.randomUUID(),
      expectedDataRevision: (await invoke('database_status')).dataRevision,
      allowBackdate: true,
      draft: {
        customerId: buyer.id,
        businessDate: '2026-07-19',
        cash: '10',
        method: 'Synthetic cash',
      },
    },
  })
  const newCash = {
    receiptId: originalPayment.eventId,
    reason: 'Synthetic cash entry error',
    correctedCash: '6',
  }
  const cashReview = await invoke('preview_receipt_cash_correction', {
    input: newCash,
  })
  const cashCorrection = await invoke('write_receipt_cash_correction', {
    input: {
      requestId: crypto.randomUUID(),
      expectedDataRevision: cashReview.dataRevision,
      confirmed: true,
      draft: newCash,
    },
  })
  const originalCash = await invoke('customer_receipt', {
    eventId: originalPayment.eventId,
  })
  const effectiveCash = await invoke('customer_account', {
    customerId: buyer.id,
  })
  check(
    cashReview.advanceBefore === '10.00' &&
      cashReview.advanceAfter === '6.00' &&
      cashCorrection.reference === 'COR-83/0001' &&
      originalCash.accounting.actualCash === '10.00' &&
      effectiveCash.actualCash === '6.00' &&
      effectiveCash.actualRefunds === '0.00',
    'Cash correction changed original receipt history or created a refund',
  )
  const postDraft = async (command, draft, extra = {}) =>
    invoke(command, {
      input: {
        requestId: crypto.randomUUID(),
        expectedDataRevision: (await invoke('database_status')).dataRevision,
        confirmed: true,
        allowBackdate: true,
        draft,
        ...extra,
      },
    })
  const { articleId, colourId } = quote.lines[0].original
  const legacyDraft = {
    customerId,
    businessDate: '2026-07-23',
    source: {
      kind: 'legacy',
      reason: 'Synthetic paper transaction',
      lines: [
        {
          articleId,
          colourId,
          packedCartons: '0',
          unpackedPairs: '1',
          damagedPairs: '0',
          credit: '0',
        },
      ],
    },
  }
  const legacy = await postDraft('write_customer_return', legacyDraft)
  const mistaken = await invoke('write_dispatch', {
    input: {
      requestId: crypto.randomUUID(),
      expectedDataRevision: (await invoke('database_status')).dataRevision,
      allowBackdate: true,
      draft: {
        customerId: buyer.id,
        businessDate: '2026-07-24',
        advanceOverride: '0',
        lines: [
          {
            articleId,
            colourId,
            cartons: '0',
            loosePairs: '1',
            sellingPriceOverride: '1',
            estimatedCostOverride: '0.50',
          },
        ],
      },
    },
  })
  const reversalDraft = {
    dispatchId: mistaken.eventId,
    operation: 'reverse',
    reason: 'Synthetic dispatch error',
  }
  const reversalReview = await invoke('preview_dispatch_cancellation', {
    input: reversalDraft,
  })
  const reversal = await invoke('write_dispatch_cancellation', {
    input: {
      requestId: crypto.randomUUID(),
      expectedDataRevision: reversalReview.stock.dataRevision,
      expectedDispatchRevision: mistaken.revision,
      confirmed: true,
      draft: reversalDraft,
    },
  })
  const voidDraft = {
    returnId: legacy.eventId,
    reason: 'Synthetic duplicate legacy intake',
  }
  const voidReview = await invoke('preview_customer_return_void', {
    input: voidDraft,
  })
  const voided = await invoke('write_customer_return_void', {
    input: {
      requestId: crypto.randomUUID(),
      expectedDataRevision: voidReview.dataRevision,
      expectedReturnRevision: legacy.revision,
      confirmed: true,
      draft: voidDraft,
    },
  })
  check(
    reversalReview.outstandingBefore === '1.00' &&
      reversalReview.outstandingAfter === '0.00' &&
      reversal.reference === 'D-83/0004' &&
      voided.eventId === legacy.eventId &&
      voided.reference === legacy.reference,
    'Dispatch reversal or audited return void failed',
  )
  const snapshot = await invoke('create_database_snapshot')
  check(snapshot.schemaVersion === 12, 'Corrected snapshot failed')
  result.textContent = 'Returns and corrections IPC checks passed'
} catch (error) {
  result.textContent = `Returns and corrections IPC check failed: ${error.message ?? error}`
}
