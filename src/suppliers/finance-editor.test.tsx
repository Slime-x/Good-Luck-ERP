import { render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, expect, it, vi } from 'vitest'
import { database } from '../native/database'
import { suppliers, type SupplierMaterialRecord } from '../native/suppliers'
import { FinanceEditor } from './finance-editor'

afterEach(() => vi.restoreAllMocks())

it('loads dated obligations, previews the manual allocation, and retains its reviewed revision', async () => {
  const dates = { ad: '2026-07-24', bs: '2083-04-08' }
  vi.spyOn(database, 'convertDate').mockResolvedValue(dates)
  const source = {
    posting: { eventId: 'due', reference: 'OPEN-83/0001', revision: '4' },
    eventRevision: '4',
    businessDate: dates.ad,
    postedAtUtc: '2026-07-24T00:00:00Z',
    reason: null,
  }
  const account = {
    dataRevision: '5',
    supplierId: 'supply',
    outstanding: '12.00',
    advance: '0.00',
    actualCashPaid: '0.00',
    obligations: [
      { source, opening: true, amount: '12.00', outstanding: '12.00' },
    ],
    advances: [],
  }
  const balance = vi.spyOn(suppliers, 'balance').mockResolvedValue(account)
  const posting = {
    eventId: 'payment',
    reference: 'SPAY-83/0001',
    revision: '6',
  }
  const transaction: SupplierMaterialRecord = {
    source: { ...source, posting },
    dates,
    kind: 'payment',
    action: 'post',
    effective: true,
    supplierId: 'supply',
    amount: '5.00',
    method: 'Cash',
    pricing: null,
    notes: null,
    allocationMode: 'manual',
    shortageConfirmed: false,
    lines: [],
    allocations: [
      {
        paymentId: 'payment',
        paymentRevision: '6',
        obligationId: 'due',
        obligationRevision: '4',
        opening: true,
        amount: '5.00',
      },
    ],
  }
  const review = vi.spyOn(suppliers, 'preview').mockResolvedValue({
    dataRevision: '5',
    dates,
    transaction,
    supplierBefore: account,
    supplierAfter: {
      ...account,
      outstanding: '7.00',
      actualCashPaid: '5.00',
    },
    stock: { balances: [], shortages: [] },
  })
  const write = vi.spyOn(suppliers, 'write').mockResolvedValue(posting)
  const posted = vi.fn()
  render(
    <FinanceEditor
      kind="payment"
      supplierId="supply"
      references={new Map([['due', 'OPEN-83/0001']])}
      onDismiss={vi.fn()}
      onPosted={posted}
    />,
  )
  const user = userEvent.setup()
  const fields = within(await screen.findByRole('dialog'))
  await user.type(
    fields.getByRole('textbox', { name: 'Actual cash paid (NPR)' }),
    '5',
  )
  await user.type(
    fields.getByRole('textbox', { name: 'Payment method' }),
    'Cash',
  )
  expect(
    fields.getByRole('combobox', { name: 'Allocation method' }),
  ).toHaveValue('fifo')
  await user.selectOptions(
    fields.getByRole('combobox', { name: 'Allocation method' }),
    'manual',
  )
  await user.type(
    await fields.findByRole('textbox', { name: 'Allocate to OPEN-83/0001' }),
    '5',
  )
  expect(balance).toHaveBeenCalledWith({
    supplierId: 'supply',
    throughDate: dates.ad,
  })
  await user.click(fields.getByRole('button', { name: 'Review entry' }))
  expect(review.mock.calls[0]?.[0].change).toEqual({
    operation: 'post',
    transaction: {
      kind: 'payment',
      supplierId: 'supply',
      amount: '5',
      method: 'Cash',
      notes: null,
      allocation: {
        mode: 'manual',
        allocations: [{ obligationId: 'due', amount: '5' }],
      },
    },
  })
  expect(
    await fields.findByRole('cell', { name: 'OPEN-83/0001 · Opening due' }),
  ).toBeVisible()
  await user.click(fields.getByRole('checkbox', { name: /backdated/ }))
  await user.click(fields.getByRole('button', { name: 'Confirm and post' }))
  expect(write.mock.calls[0]?.[0].expectedDataRevision).toBe('5')
  expect(posted).toHaveBeenCalledWith(posting)
})

it('requires review of a manual allocation that disappears after a date change', async () => {
  const later = { ad: '2026-07-24', bs: '2083-04-08' }
  const earlier = { ad: '2026-07-23', bs: '2083-04-07' }
  vi.spyOn(database, 'convertDate').mockImplementation(async (_, date) =>
    date === earlier.bs ? earlier : later,
  )
  vi.spyOn(suppliers, 'balance').mockImplementation(
    async ({ throughDate }) => ({
      dataRevision: '5',
      supplierId: 'supply',
      outstanding: throughDate === earlier.ad ? '0.00' : '12.00',
      advance: '0.00',
      actualCashPaid: '0.00',
      obligations:
        throughDate === earlier.ad
          ? []
          : [
              {
                source: {
                  posting: {
                    eventId: 'due',
                    reference: 'MPUR-83/0001',
                    revision: '4',
                  },
                  eventRevision: '4',
                  businessDate: later.ad,
                  postedAtUtc: '2026-07-24T00:00:00Z',
                  reason: null,
                },
                opening: false,
                amount: '12.00',
                outstanding: '12.00',
              },
            ],
      advances: [],
    }),
  )
  const preview = vi
    .spyOn(suppliers, 'preview')
    .mockRejectedValue(new Error('Unexpected preview'))
  render(
    <FinanceEditor
      kind="payment"
      supplierId="supply"
      references={new Map([['due', 'MPUR-83/0001']])}
      onDismiss={vi.fn()}
      onPosted={vi.fn()}
    />,
  )
  const user = userEvent.setup()
  const fields = within(await screen.findByRole('dialog'))
  await user.type(
    fields.getByRole('textbox', { name: 'Actual cash paid (NPR)' }),
    '5',
  )
  await user.type(
    fields.getByRole('textbox', { name: 'Payment method' }),
    'Cash',
  )
  await user.selectOptions(
    fields.getByRole('combobox', { name: 'Allocation method' }),
    'manual',
  )
  await user.type(
    await fields.findByRole('textbox', { name: 'Allocate to MPUR-83/0001' }),
    '5',
  )
  const date = fields.getByRole('textbox', { name: 'Business date' })
  await user.clear(date)
  await user.type(date, earlier.bs)
  await fields.findByText(
    'No outstanding obligations are eligible on this date.',
  )
  await user.click(fields.getByRole('button', { name: 'Review entry' }))
  expect(preview).not.toHaveBeenCalled()
  expect(await fields.findByRole('alert')).toHaveTextContent(
    'Clear allocations that are unavailable on this date',
  )
  await user.click(
    fields.getByRole('button', { name: 'Clear unavailable allocations' }),
  )
  await user.click(fields.getByRole('button', { name: 'Review entry' }))
  expect(preview).toHaveBeenCalledWith(
    expect.objectContaining({
      businessDate: earlier.ad,
      change: expect.objectContaining({
        transaction: expect.objectContaining({
          allocation: { mode: 'manual', allocations: [] },
        }),
      }),
    }),
  )
})
