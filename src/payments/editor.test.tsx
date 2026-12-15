import { render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, expect, it, vi } from 'vitest'
import {
  accounting,
  type AccountObligation,
  type ReceiptPreview,
} from '../native/accounting'
import { database } from '../native/database'
import { PaymentEditor } from './editor'

afterEach(() => vi.restoreAllMocks())

const dates = { ad: '2026-07-22', bs: '2083-04-06' }
const customer = {
  kind: 'customer',
  id: 'buyer',
  revision: '1',
  archived: false,
  name: 'Test shop',
  pan: '000000009',
  collectionLocationId: 'place',
} as const
const obligation: AccountObligation = {
  eventId: 'opening',
  reference: 'OPEN-83/0001',
  businessDate: dates.ad,
  kind: 'opening',
  face: '30.00',
  estimatedCost: null,
  allocatedCash: '0.00',
  waived: '0.00',
  outstanding: '30.00',
}
const preview: ReceiptPreview = {
  dataRevision: '5',
  dates,
  customerId: customer.id,
  actualCash: '45.00',
  outstandingBefore: '30.00',
  outstandingAfter: '0.00',
  allocatedCash: '30.00',
  waived: '0.00',
  waiverMarginEffect: '0.00',
  newAdvance: '15.00',
  availableAdvanceAfter: '15.00',
  realisedMargin: {
    known: '0.00',
    unknownCash: '30.00',
    unknownWaiver: '0.00',
  },
  eligibleObligations: [obligation],
  allocations: [
    {
      obligationId: obligation.eventId,
      reference: obligation.reference,
      cash: '30.00',
      waiver: '0.00',
      outstandingAfter: '0.00',
      realisedMargin: null,
    },
  ],
}

it('reviews FIFO by default, keeps manual inputs, and posts from the confirmed review', async () => {
  vi.spyOn(database, 'convertDate').mockResolvedValue(dates)
  vi.spyOn(accounting, 'options').mockResolvedValue({
    outstanding: '30.00',
    availableAdvance: '0.00',
    eligibleObligations: [obligation],
  })
  const review = vi.spyOn(accounting, 'preview').mockResolvedValue(preview)
  const write = vi.spyOn(accounting, 'write').mockResolvedValue({
    revision: '6',
    eventId: 'payment',
    reference: 'P-83/0001',
  })
  const posted = vi.fn()
  render(
    <PaymentEditor
      customers={[customer]}
      onDismiss={vi.fn()}
      onPosted={posted}
    />,
  )
  const user = userEvent.setup()
  await user.type(
    screen.getByRole('combobox', { name: 'Payment customer' }),
    'shop{Enter}',
  )
  await screen.findByText('OPEN-83/0001 · Opening due')
  await user.type(
    screen.getByRole('textbox', { name: 'Actual cash received (NPR)' }),
    '45',
  )
  await user.selectOptions(
    screen.getByRole('combobox', { name: 'Payment method' }),
    'Cash',
  )
  await user.click(screen.getByRole('button', { name: 'Review entry' }))
  expect(review).toHaveBeenLastCalledWith(
    expect.objectContaining({ allocation: undefined, cash: '45' }),
  )
  expect(screen.getByText('Unknown cost')).toBeVisible()
  expect(
    screen.getByText('Unknown margin on NPR 30.00 allocated cash'),
  ).toBeVisible()
  await user.click(screen.getByRole('button', { name: 'Edit entry' }))
  await user.selectOptions(
    screen.getByRole('combobox', { name: 'Allocation' }),
    'manual',
  )
  await user.type(
    screen.getByRole('textbox', { name: 'Allocate cash to OPEN-83/0001' }),
    '30',
  )
  await user.click(screen.getByRole('button', { name: 'Review entry' }))
  expect(review).toHaveBeenLastCalledWith(
    expect.objectContaining({
      allocation: {
        mode: 'manual',
        lines: [{ obligationId: 'opening', cash: '30', waiver: '0' }],
      },
    }),
  )
  await user.click(screen.getByRole('button', { name: 'Confirm and post' }))
  expect(write).not.toHaveBeenCalled()
  await user.click(screen.getByLabelText('I confirm this backdated entry.'))
  await user.click(screen.getByRole('button', { name: 'Confirm and post' }))
  expect(write).toHaveBeenCalledTimes(1)
  expect(write).toHaveBeenCalledWith(
    expect.objectContaining({ expectedDataRevision: '5', allowBackdate: true }),
  )
  expect(posted).toHaveBeenCalledWith(
    expect.objectContaining({ reference: 'P-83/0001' }),
  )
})

it('requires explicit consent to a waiver and posts a zero-cash settlement', async () => {
  vi.spyOn(database, 'convertDate').mockResolvedValue(dates)
  vi.spyOn(accounting, 'options').mockResolvedValue({
    outstanding: '30.00',
    availableAdvance: '0.00',
    eligibleObligations: [obligation],
  })
  const review = vi.spyOn(accounting, 'preview').mockResolvedValue({
    ...preview,
    actualCash: '0.00',
    allocatedCash: '0.00',
    waived: '10.00',
    outstandingAfter: '20.00',
    newAdvance: '0.00',
    availableAdvanceAfter: '0.00',
    realisedMargin: {
      known: '0.00',
      unknownCash: '0.00',
      unknownWaiver: '10.00',
    },
    allocations: [
      {
        ...preview.allocations[0]!,
        cash: '0.00',
        waiver: '10.00',
        outstandingAfter: '20.00',
      },
    ],
  })
  const write = vi.spyOn(accounting, 'write').mockResolvedValue({
    revision: '6',
    eventId: 'settlement',
    reference: 'P-83/0001',
  })
  render(
    <PaymentEditor
      customers={[customer]}
      settlement
      onDismiss={vi.fn()}
      onPosted={vi.fn()}
    />,
  )
  const user = userEvent.setup()
  await user.type(
    screen.getByRole('combobox', { name: 'Settlement customer' }),
    'shop{Enter}',
  )
  await user.type(
    await screen.findByRole('textbox', { name: 'Waive debt on OPEN-83/0001' }),
    '10',
  )
  expect(
    screen.getByRole('combobox', { name: 'Payment method' }),
  ).toBeDisabled()
  await user.click(screen.getByRole('button', { name: 'Review entry' }))
  expect(review).toHaveBeenLastCalledWith(
    expect.objectContaining({
      cash: '0',
      method: null,
      allocation: {
        mode: 'settlement',
        lines: [{ obligationId: 'opening', cash: '0', waiver: '10' }],
      },
    }),
  )
  expect(
    screen.getByText('Unknown margin on NPR 10.00 waived debt'),
  ).toBeVisible()
  await user.click(screen.getByLabelText('I confirm this backdated entry.'))
  await user.click(screen.getByRole('button', { name: 'Confirm and post' }))
  expect(write).not.toHaveBeenCalled()
  expect(
    screen.getByText(
      'Confirm the amount to waive before posting the settlement.',
    ),
  ).toBeVisible()
  await user.click(
    screen.getByLabelText('I confirm waiving NPR 10.00 of outstanding debt.'),
  )
  await user.click(screen.getByRole('button', { name: 'Confirm and post' }))
  expect(write).toHaveBeenCalledWith(
    expect.objectContaining({ confirmWaiver: true }),
  )
})

it('requires clearing manual waivers that become ineligible after a date change', async () => {
  const prior = { ad: '2026-07-21', bs: '2083-04-05' }
  const older = {
    ...obligation,
    eventId: 'older',
    reference: 'OPEN-83/0002',
    businessDate: prior.ad,
  }
  vi.spyOn(database, 'convertDate').mockImplementation(async (_, date) =>
    date === prior.bs ? prior : dates,
  )
  vi.spyOn(accounting, 'options').mockImplementation(async (_, date) => ({
    outstanding: '60.00',
    availableAdvance: '0.00',
    eligibleObligations: date === prior.ad ? [older] : [older, obligation],
  }))
  const review = vi.spyOn(accounting, 'preview').mockResolvedValue({
    ...preview,
    dates: prior,
    actualCash: '0.00',
    allocatedCash: '0.00',
    waived: '1.00',
    allocations: [],
  })
  render(
    <PaymentEditor
      customers={[customer]}
      settlement
      onDismiss={vi.fn()}
      onPosted={vi.fn()}
    />,
  )
  const user = userEvent.setup()
  await user.type(
    screen.getByRole('combobox', { name: 'Settlement customer' }),
    'shop{Enter}',
  )
  await user.type(
    await screen.findByRole('textbox', { name: 'Waive debt on OPEN-83/0001' }),
    '15',
  )
  await user.type(
    screen.getByRole('textbox', { name: 'Waive debt on OPEN-83/0002' }),
    '1',
  )
  const field = screen.getByRole('textbox', { name: 'Business date' })
  await user.clear(field)
  await user.type(field, prior.bs)
  await screen.findByRole('alert')
  await user.click(screen.getByRole('button', { name: 'Review entry' }))
  expect(review).not.toHaveBeenCalled()
  await user.click(
    screen.getByRole('button', { name: 'Clear ineligible allocations' }),
  )
  await user.click(screen.getByRole('button', { name: 'Review entry' }))
  expect(review).toHaveBeenCalledWith(
    expect.objectContaining({
      businessDate: prior.ad,
      allocation: {
        mode: 'settlement',
        lines: [{ obligationId: older.eventId, cash: '0', waiver: '1' }],
      },
    }),
  )
})
