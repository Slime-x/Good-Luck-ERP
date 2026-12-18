import { render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, expect, it, vi } from 'vitest'
import { database } from '../native/database'
import { wages, type ProductionWageRow } from '../native/wages'
import { WagesWorkspace } from './workspace'

afterEach(() => vi.restoreAllMocks())

const dates = { ad: '2026-07-22', bs: '2083-04-06' }
const row: ProductionWageRow = {
  source: {
    posting: { eventId: 'day', revision: '3', reference: 'SHOE-83/0001' },
    eventRevision: '3',
    businessDate: dates.ad,
    postedAtUtc: '2026-07-22T12:00:00Z',
    reason: null,
  },
  dates,
  pairs: '200',
  current: true,
  settlement: null,
}

it('confirms a partial cash payment and a linked settlement as separate writes', async () => {
  vi.spyOn(database, 'convertDate').mockResolvedValue(dates)
  vi.spyOn(wages, 'departmentSummary').mockResolvedValue({
    dataRevision: '3',
    totalPairs: '200',
    settledPairs: '0',
    unsettledPairs: '200',
    unsettledDays: 1,
    actualPayments: '0.00',
    production: [row],
  })
  const payment = {
    amount: '123.01',
    paymentType: 'partial' as const,
    notes: '',
  }
  const posting = {
    eventId: 'payment',
    reference: 'WAGE-83/0001',
    revision: '4',
  }
  const version = {
    department: 'shoe' as const,
    source: { ...row.source, posting },
    dates,
    payment,
    reversed: false,
  }
  vi.spyOn(wages, 'settlementHistory').mockResolvedValue([])
  vi.spyOn(wages, 'paymentHistory').mockResolvedValue([
    { ...version, settlementCount: 0 },
  ])
  const preview = vi
    .spyOn(wages, 'preview')
    .mockResolvedValueOnce({
      dataRevision: '3',
      dates,
      effect: {
        kind: 'payment',
        department: 'shoe',
        previous: null,
        replacement: payment,
      },
    })
    .mockResolvedValueOnce({
      dataRevision: '4',
      dates,
      effect: {
        kind: 'settlement',
        department: 'shoe',
        production: [row],
        totalPairs: '200',
        payment: version,
      },
    })
  const write = vi
    .spyOn(wages, 'write')
    .mockResolvedValueOnce(posting)
    .mockResolvedValueOnce({
      eventId: 'settlement',
      reference: 'WSET-83/0001',
      revision: '5',
    })

  const user = userEvent.setup()
  render(<WagesWorkspace onOpen={vi.fn()} />)
  await user.click(
    await screen.findByRole('checkbox', {
      name: 'Select production SHOE-83/0001',
    }),
  )
  await user.click(screen.getByRole('button', { name: 'Record wage payment' }))
  let dialog = within(screen.getByRole('dialog'))
  await user.type(dialog.getByLabelText('Actual amount paid (NPR)'), '123.01')
  await user.selectOptions(dialog.getByLabelText('Payment type'), 'partial')
  await user.click(dialog.getByRole('button', { name: 'Review entry' }))
  expect(await dialog.findByText('NPR 123.01')).toBeVisible()
  expect(write).not.toHaveBeenCalled()
  await user.click(dialog.getByLabelText('I confirm this backdated entry.'))
  await user.click(dialog.getByRole('button', { name: 'Confirm and post' }))
  expect(
    await screen.findByText('Wage payment recorded · WAGE-83/0001'),
  ).toBeVisible()
  expect(preview).toHaveBeenNthCalledWith(1, {
    businessDate: dates.ad,
    change: { operation: 'payment', department: 'shoe', payment },
  })
  expect(screen.getByRole('cell', { name: 'Unpaid' })).toBeVisible()

  await user.click(
    screen.getByRole('button', {
      name: 'Review selected coverage for WAGE-83/0001',
    }),
  )
  dialog = within(screen.getByRole('dialog'))
  expect(
    await dialog.findByLabelText('Related wage payment (optional)'),
  ).toHaveValue('payment')
  await user.click(dialog.getByRole('button', { name: 'Review entry' }))
  expect(
    await dialog.findByText('200 pairs to settle · 1 production day'),
  ).toBeVisible()
  await user.click(dialog.getByLabelText('I confirm this backdated entry.'))
  await user.click(dialog.getByRole('button', { name: 'Confirm and post' }))
  expect(write).toHaveBeenCalledTimes(1)
  await user.click(
    dialog.getByLabelText('I confirm settlement of these production records.'),
  )
  await user.click(dialog.getByRole('button', { name: 'Confirm and post' }))
  expect(
    await screen.findByText('Production settled · WSET-83/0001'),
  ).toBeVisible()
  expect(write).toHaveBeenNthCalledWith(
    2,
    expect.objectContaining({
      expectedDataRevision: '4',
      confirmed: true,
      draft: {
        businessDate: dates.ad,
        change: {
          operation: 'settle',
          department: 'shoe',
          selection: { mode: 'records', eventIds: ['day'] },
          paymentId: 'payment',
        },
      },
    }),
  )
})

it('posts a packing payment with a covered period independent of the payment date', async () => {
  vi.spyOn(database, 'convertDate').mockImplementation(
    async (_calendar, input) => {
      if (input === '2083-03-01') return { bs: input, ad: '2026-06-15' }
      if (input === '2083-03-30') return { bs: input, ad: '2026-07-14' }
      return dates
    },
  )
  vi.spyOn(wages, 'departmentSummary').mockResolvedValue({
    dataRevision: '3',
    totalPairs: '0',
    settledPairs: '0',
    unsettledPairs: '0',
    unsettledDays: 0,
    actualPayments: '0.00',
    production: [],
  })
  const empty = { known: '0.00', unknownCash: '0.00', unknownWaiver: '0.00' }
  vi.spyOn(wages, 'financialSummary').mockResolvedValue({
    payments: { shoe: '100.00', upper: '20.00', packing: '0.00' },
    salesBasedEstimatedGrossMargin: '0.00',
    unknownReturnCostPairs: '0',
    realisedEstimatedGrossMargin: empty,
    realisedEstimatedGrossMarginLessPacking: empty,
  })
  vi.spyOn(wages, 'settlementHistory').mockResolvedValue([])
  vi.spyOn(wages, 'paymentHistory').mockResolvedValue([])
  const payment = {
    amount: '50.01',
    paymentType: 'ordinary' as const,
    notes: '',
    coveredPeriod: { fromDate: '2026-06-15', throughDate: '2026-07-14' },
  }
  const preview = vi.spyOn(wages, 'preview').mockResolvedValue({
    dataRevision: '3',
    dates,
    effect: {
      kind: 'payment',
      department: 'packing',
      previous: null,
      replacement: payment,
    },
  })
  const write = vi.spyOn(wages, 'write').mockResolvedValue({
    eventId: 'packing',
    reference: 'WAGE-83/0001',
    revision: '4',
  })

  const user = userEvent.setup()
  render(<WagesWorkspace onOpen={vi.fn()} />)
  await user.click(screen.getByRole('button', { name: 'Packing' }))
  expect(
    screen.queryByRole('heading', { name: 'Production coverage' }),
  ).toBeNull()
  await user.click(
    screen.getByRole('button', { name: 'Record packing payment' }),
  )
  const dialog = within(screen.getByRole('dialog'))
  await user.type(dialog.getByLabelText('Actual amount paid (NPR)'), '50.01')
  await user.type(dialog.getByLabelText('Covered from'), '2083-03-01')
  await user.type(dialog.getByLabelText('Covered through'), '2083-03-30')
  await user.click(dialog.getByRole('button', { name: 'Review entry' }))
  expect(
    await dialog.findByText('Covered period (AD) 2026-06-15 to 2026-07-14'),
  ).toBeVisible()
  expect(preview).toHaveBeenCalledWith({
    businessDate: dates.ad,
    change: { operation: 'payment', department: 'packing', payment },
  })
  await user.click(dialog.getByLabelText('I confirm this backdated entry.'))
  await user.click(dialog.getByRole('button', { name: 'Confirm and post' }))
  expect(
    await screen.findByRole('button', { name: 'Open WAGE-83/0001' }),
  ).toBeVisible()
  expect(write).toHaveBeenCalledTimes(1)
})
