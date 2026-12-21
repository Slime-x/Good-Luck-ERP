import { render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { expect, it, vi } from 'vitest'
import { ReportRows } from './workspace'
import { customerBalances } from './tables'
import type { ReportSummary } from '../native/reporting'

it('sorts exact dues and keeps the designated collection location', () => {
  const account = (
    id: string,
    name: string,
    due: string,
    region: 'east' | 'west',
  ) => {
    const balance = { outstanding: due, advance: '0.00' }
    return {
      customer: {
        id,
        name,
        archived: false,
        collectionLocation: { id: region, name: region, region },
      },
      balances: {
        current: balance,
        broughtForward: balance,
        periodMovement: balance,
        closing: balance,
      },
    } satisfies ReportSummary['customers'][number]
  }
  const rows = [
    account('a', 'A', '9007199254740992.01', 'east'),
    account('b', 'B', '9007199254740992.02', 'east'),
    account('c', 'C', '0.00', 'west'),
  ]
  expect(
    customerBalances(rows, {
      region: 'east',
      location: '',
      status: 'due',
      search: '',
      order: 'dueDesc',
    }).map((row) => row.customer.id),
  ).toEqual(['b', 'a'])
  expect(
    customerBalances(rows, {
      region: 'west',
      location: 'west',
      status: 'zero',
      search: 'C',
      order: 'nameAsc',
    }).map((row) => row.customer.id),
  ).toEqual(['c'])
})

it('shows 100 stable rows by default and can click through a filtered result', async () => {
  const user = userEvent.setup()
  const open = vi.fn()
  render(
    <ReportRows
      onOpen={open}
      data={{
        columns: ['Customer'],
        rows: Array.from({ length: 101 }, (_, index) => ({
          key: String(index),
          cells: ['Synthetic ' + index],
          target: 'customers',
        })),
      }}
    />,
  )
  expect(screen.getAllByRole('row')).toHaveLength(101)
  expect(screen.getByRole('status')).toHaveTextContent('101 rows · Page 1 of 2')
  await user.click(screen.getByRole('button', { name: 'Next page' }))
  await user.click(screen.getByRole('button', { name: 'Synthetic 100' }))
  expect(open).toHaveBeenCalledWith('customers')
  await user.type(screen.getByLabelText('Search rows'), 'Synthetic 100')
  expect(screen.getByRole('status')).toHaveTextContent('1 rows · Page 1 of 1')
})

it('reconciles closing totals across matching rows, independent of page size', async () => {
  const user = userEvent.setup()
  render(
    <ReportRows
      onOpen={vi.fn()}
      data={{
        columns: ['Customer'],
        rows: [
          {
            key: 'A',
            cells: ['East customer'],
            closing: { outstanding: '9007199254740992.01', advance: '2.00' },
          },
          {
            key: 'B',
            cells: ['West customer'],
            closing: { outstanding: '0.02', advance: '5.00' },
          },
        ],
      }}
    />,
  )
  expect(screen.getByText(/Closing for matching accounts/)).toHaveTextContent(
    'NPR 9007199254740992.03 due / NPR 7.00 advance',
  )
  await user.type(screen.getByLabelText('Search rows'), 'East')
  expect(screen.getByText(/Closing for matching accounts/)).toHaveTextContent(
    'NPR 9007199254740992.01 due / NPR 2.00 advance',
  )
})

it('orders same-day customer activity by numeric posting sequence', async () => {
  const { ledgerTable } = await import('./tables')
  const cells = (sequence: string, reference: string, revision: string) =>
    ({
      sequence,
      reference,
      revision,
      eventId: reference,
      dates: { ad: '2026-07-18', bs: '2083-04-02' },
      kind: 'payment',
      charged: '0.00',
      cashReceived: '1.00',
      cashRefunded: '0.00',
      returnCredit: '0.00',
      allocatedCash: '1.00',
      waived: '0.00',
      advanceCreated: '0.00',
      advanceApplied: '0.00',
      realisedMarginChange: '0.00',
      unknownCash: '0.00',
      unknownWaiver: '0.00',
      unknownReturnCostPairs: '0',
      original: null,
      audit: null,
      balance: { outstanding: '0.00', advance: '0.00' },
    }) as const
  const report = ledgerTable(
    {
      kind: 'customerActivity',
      rows: [
        {
          customerId: 'c',
          customerName: 'C',
          entries: [cells('9', 'Newest revision only', '130')],
        },
        {
          customerId: 'b',
          customerName: 'B',
          entries: [cells('11', 'Later posting', '99')],
        },
        {
          customerId: 'a',
          customerName: 'A',
          entries: [cells('10', 'Middle posting', '86')],
        },
      ],
    },
    'ad',
  )
  expect(report.rows.map((row) => row.cells[1])).toEqual([
    'Later posting',
    'Middle posting',
    'Newest revision only',
  ])
})
