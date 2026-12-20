import { render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, expect, it, vi } from 'vitest'
import { database } from '../native/database'
import { openingInventory } from '../native/opening-inventory'
import { suppliers } from '../native/suppliers'
import { SupplierLedger } from './supplier-ledger'

afterEach(() => vi.restoreAllMocks())

it('displays the opening due in the selected ledger calendar', async () => {
  const dates = { ad: '2026-07-17', bs: '2083-04-01' }
  vi.spyOn(database, 'convertDate').mockResolvedValue(dates)
  vi.spyOn(suppliers, 'history').mockResolvedValue([])
  vi.spyOn(suppliers, 'balance').mockResolvedValue({
    dataRevision: '2',
    supplierId: 'supplier',
    outstanding: '50000.00',
    advance: '0.00',
    actualCashPaid: '0.00',
    obligations: [],
    advances: [],
  })
  vi.spyOn(openingInventory, 'accountHistory').mockResolvedValue([
    {
      effective: true,
      partyId: 'supplier',
      partyKind: 'supplier',
      balanceKind: 'due',
      amount: '50000.00',
      historicalCost: null,
      collectionLocationId: null,
      source: {
        posting: {
          eventId: 'opening',
          reference: 'OPEN-83/0001',
          revision: '2',
        },
        eventRevision: '2',
        businessDate: dates.ad,
        postedAtUtc: '2026-07-17T00:00:00Z',
        reason: null,
      },
    },
  ])
  render(<SupplierLedger id="supplier" onOpen={vi.fn()} />)
  expect(await screen.findByRole('cell', { name: '2083-04-01' })).toBeVisible()
  await userEvent
    .setup()
    .selectOptions(screen.getByRole('combobox', { name: 'Calendar' }), 'ad')
  expect(await screen.findByRole('cell', { name: '2026-07-17' })).toBeVisible()
})
