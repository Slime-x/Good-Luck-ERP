import { fireEvent, render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, expect, it, vi } from 'vitest'
import { master, type MasterRecord } from '../native/master'
import { Customers } from './customers'
import { MasterProvider } from './data'

const junction = {
  id: 'cd18fd5c-ac5d-42ac-8b23-2c09c25531c5',
  revision: '1',
  archived: false,
  kind: 'location',
  name: 'Test Junction',
  region: 'east',
} satisfies MasterRecord
const customer = {
  id: '97aa97f7-c402-44a7-af28-a571429fc41d',
  revision: '2',
  archived: false,
  kind: 'customer',
  name: 'Sample Retail',
  pan: '000000001',
  collectionLocationId: junction.id,
} satisfies MasterRecord

afterEach(() => vi.restoreAllMocks())

it('creates and immediately selects a reusable location and submits the textual PAN', async () => {
  const user = userEvent.setup()
  const writes = vi
    .spyOn(master, 'write')
    .mockResolvedValueOnce(junction)
    .mockResolvedValueOnce(customer)
  vi.spyOn(master, 'list').mockResolvedValue([])
  const open = vi.fn()
  render(
    <MasterProvider>
      <Customers onOpen={open} />
    </MasterProvider>,
  )
  await user.click(await screen.findByRole('button', { name: 'New customer' }))
  const form = within(
    await screen.findByRole('dialog', { name: 'New customer' }),
  )
  await user.type(
    form.getByRole('textbox', { name: 'Business name' }),
    customer.name,
  )
  const pan = form.getByRole('textbox', { name: 'PAN' })
  await user.type(pan, '00000001')
  expect(pan).toBeInvalid()
  await user.clear(pan)
  await user.type(pan, customer.pan)
  await user.click(form.getByRole('button', { name: 'Add location' }))
  await user.type(
    form.getByRole('textbox', { name: 'Location name' }),
    junction.name,
  )
  await user.selectOptions(
    form.getByRole('combobox', { name: 'New location region' }),
    'east',
  )
  await user.keyboard('{Tab}')
  await user.click(form.getByRole('button', { name: 'Create location' }))
  expect(
    form.getByRole('combobox', { name: 'Collection location' }),
  ).toHaveValue(junction.name)
  await user.click(form.getByRole('button', { name: 'Save' }))
  expect(writes.mock.calls.map(([input]) => input.change)).toEqual([
    {
      operation: 'create',
      data: { kind: 'location', name: junction.name, region: 'east' },
    },
    {
      operation: 'create',
      data: {
        kind: 'customer',
        name: customer.name,
        pan: customer.pan,
        collectionLocationId: junction.id,
      },
      photo: undefined,
    },
  ])
  expect(open).toHaveBeenCalledWith(`customer:${customer.id}`)
})

it('looks up the current collection region and filters customers by region or PAN', async () => {
  const user = userEvent.setup()
  vi.spyOn(master, 'list').mockImplementation(async ({ kind }) =>
    kind === 'customer' ? [customer] : [junction],
  )
  render(<Customers onOpen={vi.fn()} />)
  expect(await screen.findByRole('cell', { name: 'East' })).toBeVisible()
  await user.selectOptions(
    screen.getByRole('combobox', { name: 'Region' }),
    'west',
  )
  expect(screen.queryByRole('button', { name: customer.name })).toBeNull()
  await user.selectOptions(
    screen.getByRole('combobox', { name: 'Region' }),
    'east',
  )
  const search = screen.getByRole('searchbox', { name: 'Search customers' })
  fireEvent.change(search, { target: { value: '9999' } })
  expect(screen.queryByRole('button', { name: customer.name })).toBeNull()
  await user.clear(search)
  await user.type(search, '00000000')
  expect(screen.getByRole('button', { name: customer.name })).toBeVisible()
})
