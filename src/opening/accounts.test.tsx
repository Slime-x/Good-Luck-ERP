import { render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, expect, it, vi } from 'vitest'
import { MasterProvider } from '../master/data'
import { database } from '../native/database'
import { master, type MasterRecord } from '../native/master'
import {
  openingInventory,
  type OpeningAccount,
} from '../native/opening-inventory'
import { AccountHistory, OpeningAccounts } from './accounts'

const customer = {
  kind: 'customer',
  id: 'customer',
  name: 'Synthetic Shop',
  pan: '000000001',
  revision: '1',
  archived: false,
  collectionLocationId: 'location',
} satisfies MasterRecord
const location = {
  kind: 'location',
  id: 'location',
  name: 'Synthetic Junction',
  region: 'east',
  revision: '2',
  archived: false,
} satisfies MasterRecord
const supplier = {
  kind: 'supplier',
  id: 'supplier',
  name: 'Synthetic Supply',
  supplierType: 'business',
  revision: '3',
  archived: false,
} satisfies MasterRecord
const date = { ad: '2026-07-17', bs: '2083-04-01' }
const posting = { eventId: 'opening', revision: '9', reference: 'OPEN-83/0001' }
const initial: OpeningAccount = {
  partyId: customer.id,
  partyKind: 'customer',
  balanceKind: 'due',
  amount: '20000.00',
  historicalCost: null,
  collectionLocationId: location.id,
  effective: true,
  source: {
    posting,
    eventRevision: '9',
    businessDate: date.ad,
    postedAtUtc: '',
    reason: null,
  },
}

afterEach(() => vi.restoreAllMocks())

it('selects a customer by keyboard and posts an opening only after reviewing and confirming the backdate', async () => {
  const user = userEvent.setup()
  let saved = false
  vi.spyOn(master, 'list').mockImplementation(async ({ kind }) =>
    kind === 'customer'
      ? [customer, { ...customer, id: 'other-customer', pan: '000000002' }]
      : kind === 'supplier'
        ? [supplier]
        : [location],
  )
  vi.spyOn(openingInventory, 'accountHistory').mockImplementation(async () =>
    saved ? [initial] : [],
  )
  const write = vi
    .spyOn(openingInventory, 'write')
    .mockImplementation(async () => {
      saved = true
      return posting
    })
  vi.spyOn(database, 'convertDate').mockResolvedValue(date)
  render(
    <MasterProvider>
      <OpeningAccounts />
    </MasterProvider>,
  )
  await user.type(
    await screen.findByRole('combobox', { name: 'Customer' }),
    'shop',
  )
  expect(
    screen.getAllByRole('option', { name: /Synthetic Shop · PAN/ }),
  ).toHaveLength(2)
  await user.keyboard('{Enter}')
  await user.click(
    await screen.findByRole('button', { name: 'Enter opening balance' }),
  )
  const dialog = within(screen.getByRole('dialog'))
  await user.type(dialog.getByLabelText('Customer due (NPR)'), '20000.00')
  await user.click(dialog.getByRole('button', { name: 'Review entry' }))
  expect(await dialog.findByText('NPR 20,000.00')).toBeVisible()
  expect(dialog.getByText('Unknown')).toBeVisible()
  expect(dialog.getByText(location.name)).toBeVisible()
  expect(dialog.getByText(customer.pan)).toBeVisible()
  await user.click(dialog.getByRole('button', { name: 'Confirm and post' }))
  expect(write).not.toHaveBeenCalled()
  await user.click(dialog.getByRole('checkbox', { name: /backdated entry/ }))
  await user.click(dialog.getByRole('button', { name: 'Confirm and post' }))
  expect(write).toHaveBeenCalledOnce()
  expect(write.mock.calls[0]?.[0]).toMatchObject({
    businessDate: date.ad,
    allowBackdate: true,
    change: {
      operation: 'open',
      lines: [
        {
          kind: 'customer',
          customerId: customer.id,
          amount: '20000.00',
          historicalCost: null,
        },
      ],
    },
  })
  expect(await screen.findByRole('cell', { name: 'Unknown' })).toBeVisible()
})

it('keeps correction identity and reason and preserves an explicit zero cost', async () => {
  const user = userEvent.setup()
  vi.spyOn(openingInventory, 'accountHistory').mockResolvedValue([initial])
  const write = vi.spyOn(openingInventory, 'write').mockResolvedValue(posting)
  vi.spyOn(database, 'convertDate').mockResolvedValue(date)
  render(<AccountHistory party={customer} locations={[location]} />)
  await user.click(
    await screen.findByRole('button', { name: 'Correct opening balance' }),
  )
  const dialog = within(screen.getByRole('dialog'))
  await user.type(dialog.getByLabelText(/Historical production cost/), '0')
  await user.type(dialog.getByLabelText('Correction reason'), 'Paper tally')
  await user.click(dialog.getByRole('button', { name: 'Review entry' }))
  expect(await dialog.findByText('NPR 0.00')).toBeVisible()
  await user.click(dialog.getByRole('checkbox'))
  await user.click(dialog.getByRole('button', { name: 'Confirm and post' }))
  expect(write.mock.calls[0]?.[0].change).toMatchObject({
    operation: 'correctOpening',
    eventId: 'opening',
    expectedRevision: '9',
    reason: 'Paper tally',
    line: { historicalCost: '0' },
  })
})

it('posts a supplier payable through the same preview and retains the request ID on retry', async () => {
  const user = userEvent.setup()
  vi.spyOn(openingInventory, 'accountHistory').mockResolvedValue([])
  const write = vi
    .spyOn(openingInventory, 'write')
    .mockRejectedValueOnce(new Error('Temporary failure'))
    .mockResolvedValueOnce(posting)
  vi.spyOn(database, 'convertDate').mockResolvedValue(date)
  render(<AccountHistory party={supplier} locations={[]} />)
  await user.click(
    await screen.findByRole('button', { name: 'Enter opening balance' }),
  )
  const dialog = within(screen.getByRole('dialog'))
  await user.type(dialog.getByLabelText('Supplier payable (NPR)'), '1200.01')
  await user.click(dialog.getByRole('button', { name: 'Review entry' }))
  expect(await dialog.findByText('NPR 1,200.01')).toBeVisible()
  await user.click(dialog.getByRole('checkbox'))
  await user.click(dialog.getByRole('button', { name: 'Confirm and post' }))
  expect(await dialog.findByRole('alert')).toHaveTextContent(
    'Temporary failure',
  )
  await user.click(dialog.getByRole('button', { name: 'Confirm and post' }))
  expect(write.mock.calls[0]?.[0]).toEqual(write.mock.calls[1]?.[0])
  expect(write.mock.calls[0]?.[0].change).toEqual({
    operation: 'open',
    lines: [{ kind: 'supplier', supplierId: supplier.id, amount: '1200.01' }],
  })
})
