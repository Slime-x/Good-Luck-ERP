const invoke = (command, input) =>
  window.__TAURI_INTERNALS__.invoke(command, { input })
const result = document.querySelector('#result')

function check(condition, message) {
  if (!condition) throw new Error(message)
}

try {
  const businessDate = '2026-07-20'
  const period = { fromDate: '2026-07-18', throughDate: businessDate }
  const summary = () =>
    invoke('wage_department_summary', { department: 'upper', period })
  const before = await summary()
  check(
    before.totalPairs === '10' && before.unsettledPairs === '10',
    'Upper production should start unsettled',
  )

  async function post(change) {
    const draft = { businessDate, change }
    const preview = await invoke('preview_wage', draft)
    const input = {
      requestId: crypto.randomUUID(),
      expectedDataRevision: preview.dataRevision,
      confirmed: true,
      allowBackdate: true,
      draft,
    }
    const posting = await invoke('write_wage', input)
    check(
      (await invoke('write_wage', input)).revision === posting.revision,
      'Wage request replay created another revision',
    )
    return { posting, preview }
  }

  const pay = (department, paymentType, amount) =>
    post({ operation: 'payment', department, payment: { paymentType, amount } })
  await pay('shoe', 'partial', '30.02')
  const upper = await pay('upper', 'advance', '20.03')
  await pay('packing', 'ordinary', '15.01')
  check(
    (await summary()).unsettledPairs === '10',
    'An advance changed coverage',
  )
  const { posting, preview } = await post({
    operation: 'settle',
    department: 'upper',
    selection: {
      mode: 'records',
      eventIds: [before.production[0].source.posting.eventId],
    },
    paymentId: upper.posting.eventId,
  })
  const after = await summary()
  const detail = await invoke('wage_settlement_record', posting.eventId)
  const payment = await invoke('wage_payment_record', upper.posting.eventId)
  const financial = await invoke('wage_financial_summary', period)
  check(
    preview.effect.totalPairs === '10' &&
      after.settledPairs === '10' &&
      after.actualPayments === '20.03' &&
      payment.settlements.length === 1 &&
      detail.linkedPayment.source.posting.reference === upper.posting.reference,
    'Production coverage and its payment link failed to reconcile',
  )
  check(
    financial.salesBasedEstimatedGrossMargin === '0.00' &&
      financial.realisedEstimatedGrossMargin.known === '0.00' &&
      financial.realisedEstimatedGrossMarginLessPacking.known === '-15.01',
    'Packing adjustment applied the wrong payments',
  )
  check(
    (await invoke('create_database_snapshot')).schemaVersion === 22,
    'Wage snapshot failed verification',
  )
  result.textContent = 'Wage and settlement IPC checks passed'
} catch (error) {
  result.textContent = `Wage and settlement IPC check failed: ${error?.message ?? error}`
}
