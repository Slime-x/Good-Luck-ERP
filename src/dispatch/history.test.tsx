import { render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, expect, it, vi } from 'vitest'
import { database } from '../native/database'
import { dispatch, type DispatchHistoryRow } from '../native/dispatch'
import { DispatchHistory } from './history'

afterEach(() => vi.restoreAllMocks())

it('searches branches, sorts exact revenue, applies BS date ranges and opens the dispatch tab', async () => {
  const common = {
    customerId: 'shop',
    customerName: 'Test shop',
    cartons: '1',
    loosePairs: '0',
    pairs: '20',
    estimatedCost: '800.00',
    estimatedGrossMargin: '200.00',
  }
  const first: DispatchHistoryRow = {
    ...common,
    eventId: 'one',
    reference: 'D-83/0001',
    branchName: 'North outlet',
    dates: { ad: '2026-07-18', bs: '2083-04-02' },
    revenue: '1000.00',
  }
  const second: DispatchHistoryRow = {
    ...common,
    eventId: 'two',
    reference: 'D-83/0002',
    branchName: null,
    dates: { ad: '2026-07-19', bs: '2083-04-03' },
    revenue: '950.00',
  }
  const history = vi
    .spyOn(dispatch, 'history')
    .mockImplementation(async ({ fromDate }) =>
      fromDate ? [first] : [second, first],
    )
  vi.spyOn(database, 'convertDate').mockResolvedValue(first.dates)
  const open = vi.fn()
  render(<DispatchHistory onOpen={open} />)
  const user = userEvent.setup()
  await screen.findByRole('button', { name: first.reference })
  await user.selectOptions(
    screen.getByRole('combobox', { name: 'Sort dispatches' }),
    'revenue',
  )
  expect(
    within(screen.getByRole('table')).getAllByRole('button')[0],
  ).toHaveTextContent(first.reference)
  const search = screen.getByRole('textbox', { name: 'Search dispatches' })
  await user.type(search, 'north')
  expect(
    screen.queryByRole('button', { name: second.reference }),
  ).not.toBeInTheDocument()
  await user.clear(search)
  await user.selectOptions(
    screen.getByRole('combobox', { name: 'Dispatch period' }),
    'custom',
  )
  await user.type(screen.getByLabelText('From date'), first.dates.bs)
  await user.type(screen.getByLabelText('Through date'), first.dates.bs)
  await user.click(screen.getByRole('button', { name: 'Apply dates' }))
  await user.click(await screen.findByRole('button', { name: first.reference }))
  expect(history).toHaveBeenLastCalledWith({
    fromDate: first.dates.ad,
    throughDate: first.dates.ad,
  })
  expect(open).toHaveBeenCalledWith('dispatch:one')
})
