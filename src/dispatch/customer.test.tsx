import { render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, expect, it, vi } from 'vitest'
import { accounting, type CustomerLedger } from '../native/accounting'
import { database } from '../native/database'
import { openingInventory } from '../native/opening-inventory'
import { CustomerDispatches } from './customer'

afterEach(() => vi.restoreAllMocks())

it('opens original entries and displays the Rust balances for a selected date range', async () => {
  const dates = { ad: '2026-07-22', bs: '2083-04-06' }
  const balance = { outstanding: '40.00', advance: '0.00' }
  const open = { eventId: 'opening', reference: 'OPEN-83/0001', revision: '1' }
  const ledger: CustomerLedger = {
    lifetime: {
      openingDue: '40.00',
      openingOutstanding: '40.00',
      dispatchOutstanding: '0.00',
      outstanding: balance.outstanding,
      availableAdvance: '0.00',
      actualCash: '0.00',
      allocatedCash: '0.00',
      waived: '0.00',
      dispatchRevenue: '0.00',
      dispatchEstimatedCost: '0.00',
      dispatchEstimatedGrossMargin: '0.00',
      realisedMargin: {
        known: '0.00',
        unknownCash: '0.00',
        unknownWaiver: '0.00',
      },
      obligations: [],
    },
    broughtForward: { outstanding: '0.00', advance: '25.00' },
    closingBalance: balance,
    period: {
      openingDue: '40.00',
      dispatchRevenue: '0.00',
      actualCash: '0.00',
      waived: '0.00',
      estimatedGrossMargin: '0.00',
      knownRealisedMargin: '0.00',
      unknownCash: '0.00',
      unknownWaiver: '0.00',
    },
    rows: [
      {
        eventId: open.eventId,
        reference: open.reference,
        dates,
        kind: 'opening',
        charged: '40.00',
        cashReceived: '0.00',
        waived: '0.00',
        advanceCreated: '0.00',
        advanceApplied: '0.00',
        balance,
      },
    ],
  }
  const read = vi.spyOn(accounting, 'ledger').mockResolvedValue(ledger)
  vi.spyOn(database, 'convertDate').mockResolvedValue(dates)
  vi.spyOn(openingInventory, 'accountHistory').mockResolvedValue([
    {
      partyId: 'customer',
      partyKind: 'customer',
      balanceKind: 'due',
      amount: '40.00',
      historicalCost: null,
      collectionLocationId: null,
      effective: true,
      source: {
        posting: open,
        eventRevision: '1',
        businessDate: dates.ad,
        postedAtUtc: '2026-07-22T10:00:00Z',
        reason: null,
      },
    },
  ])
  render(<CustomerDispatches customerId="customer" onOpen={vi.fn()} />)
  const user = userEvent.setup()
  await user.click(await screen.findByRole('button', { name: open.reference }))
  const dialog = screen.getByRole('dialog', { name: open.reference })
  expect(await within(dialog).findByText('Unknown')).toBeVisible()
  await user.click(within(dialog).getByRole('button', { name: 'Close dialog' }))
  await user.selectOptions(
    screen.getByRole('combobox', { name: 'Account period' }),
    'custom',
  )
  await user.type(screen.getByRole('textbox', { name: 'From date' }), dates.bs)
  await user.type(
    screen.getByRole('textbox', { name: 'Through date' }),
    dates.bs,
  )
  await user.click(screen.getByRole('button', { name: 'Apply dates' }))
  expect(await screen.findByText('Brought-forward advance')).toBeVisible()
  expect(screen.getByText('NPR 25.00')).toBeVisible()
  expect(read).toHaveBeenLastCalledWith({
    customerId: 'customer',
    fromDate: dates.ad,
    throughDate: dates.ad,
  })
})
