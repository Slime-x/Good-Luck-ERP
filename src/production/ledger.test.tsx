import { render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, expect, it, vi } from 'vitest'
import { database } from '../native/database'
import { master, type MasterRecord } from '../native/master'
import { production, type ProductionRecord } from '../native/production'
import { ProductionWorkspace } from './ledger'

const base = { archived: false, revision: '1' }
const catalogue: MasterRecord[] = [
  {
    ...base,
    id: 'shoe',
    kind: 'article',
    articleNumber: '701',
    sizeRange: '40',
    packingMode: 'boxed',
    packing: { pairsPerCarton: 20, cartonMaterialId: 'box' },
    productionCost: '0.00',
    sellingPrice: '0.00',
  },
  {
    ...base,
    id: 'white',
    kind: 'colour',
    articleId: 'shoe',
    name: 'White',
    productionCost: null,
  },
  {
    ...base,
    id: 'blue',
    kind: 'colour',
    articleId: 'shoe',
    name: 'Blue',
    productionCost: null,
  },
]
const record: ProductionRecord = {
  source: {
    posting: { eventId: 'day', revision: '4', reference: 'SHOE-83/0001' },
    eventRevision: '4',
    businessDate: '2026-07-17',
    postedAtUtc: '2026-07-18T10:00:00Z',
    reason: null,
  },
  businessDateBs: '2083-04-01',
  action: 'post',
  effective: true,
  totalPairs: '30',
  matchingPairs: '30',
  shortageConfirmed: false,
  lines: ['white', 'white', 'blue'].map((colourId) => ({
    articleId: 'shoe',
    colourId,
    pairs: '10',
    packing: { pairsPerCarton: 20, cartonMaterialId: 'box' },
  })),
}

function fixtures(records: ProductionRecord[] = []) {
  vi.spyOn(master, 'list').mockImplementation(async ({ kind }) =>
    catalogue.filter((item) => item.kind === kind),
  )
  vi.spyOn(database, 'convertDate').mockResolvedValue({
    ad: '2026-07-17',
    bs: '2083-04-01',
  })
  const history = vi
    .spyOn(production, 'history')
    .mockResolvedValue({ records, totalPairs: records[0]?.totalPairs ?? '0' })
  const preview = vi.spyOn(production, 'preview').mockResolvedValue({
    totalPairs: '20',
    dataRevision: '5',
    stock: {
      balances: [],
      movements: [],
      shortages: [
        {
          materialId: 'box',
          reference: 'SHOE-83/0001',
          businessDate: '2026-07-17',
          cartonsUsed: '1',
          resultingQuantity: '-1',
        },
      ],
    },
  })
  const write = vi.spyOn(production, 'write').mockResolvedValue({
    eventId: 'day',
    revision: '6',
    reference: 'SHOE-83/0001',
  })
  return { history, preview, write }
}

afterEach(() => vi.restoreAllMocks())

it('reviews whole-pair entry and requires separate confirmation for cartons', async () => {
  const { preview, write } = fixtures()
  const user = userEvent.setup()
  render(<ProductionWorkspace />)
  await screen.findByText('Period total · 0 pairs')
  await user.click(
    screen.getByRole('button', { name: 'Record shoe production' }),
  )
  const dialog = within(screen.getByRole('dialog'))
  await user.type(
    dialog.getByRole('combobox', { name: 'Article 1' }),
    '701{Enter}',
  )
  await user.type(
    dialog.getByRole('combobox', { name: 'Colour 1' }),
    'white{Enter}',
  )
  await user.type(dialog.getByLabelText('Pairs 1'), '20')
  const manual = dialog.getByLabelText('Daily total pairs (optional)')
  await user.type(manual, '21')
  await user.click(dialog.getByRole('button', { name: 'Review entry' }))
  expect(
    await dialog.findByText('The daily total must equal the line total.'),
  ).toBeVisible()
  expect(preview).not.toHaveBeenCalled()
  await user.clear(manual)
  await user.click(dialog.getByRole('button', { name: 'Review entry' }))
  expect(await dialog.findByText('Carton shortage')).toBeVisible()
  await user.click(
    dialog.getByRole('checkbox', { name: 'I confirm this backdated entry.' }),
  )
  await user.click(dialog.getByRole('button', { name: 'Confirm and post' }))
  expect(
    await dialog.findByText('Confirm the stock shortage to post this entry.'),
  ).toBeVisible()
  expect(write).not.toHaveBeenCalled()
  await user.click(
    dialog.getByRole('checkbox', {
      name: 'I confirm posting with negative carton stock.',
    }),
  )
  await user.click(dialog.getByRole('button', { name: 'Confirm and post' }))
  expect(
    await screen.findByText('Production saved · SHOE-83/0001'),
  ).toBeVisible()
  expect(write).toHaveBeenCalledWith(
    expect.objectContaining({
      allowCartonShortage: true,
      expectedDataRevision: '5',
      draft: expect.objectContaining({
        department: 'shoe',
        change: {
          operation: 'post',
          totalPairs: null,
          lines: [{ articleId: 'shoe', colourId: 'white', pairs: '20' }],
        },
      }),
    }),
  )
})

it('keeps three lines distinct and filters daily history by inclusive dates', async () => {
  const { history } = fixtures([record])
  const user = userEvent.setup()
  render(<ProductionWorkspace />)
  expect(await screen.findByText('Period total · 30 pairs')).toBeVisible()
  expect(screen.queryByText('Blue · 10 pairs')).toBeNull()
  await user.click(screen.getByRole('button', { name: '+1 lines' }))
  expect(screen.getByText('Blue · 10 pairs')).toBeVisible()
  await user.selectOptions(screen.getByLabelText('Production period'), 'custom')
  await user.type(screen.getByLabelText('From date'), '2083-04-01')
  await user.type(screen.getByLabelText('Through date'), '2083-04-01')
  await user.click(screen.getByRole('button', { name: 'Apply dates' }))
  expect(await screen.findByText('2083-04-01 to 2083-04-01 BS')).toBeVisible()
  expect(history).toHaveBeenLastCalledWith({
    department: 'shoe',
    fromDate: '2026-07-17',
    throughDate: '2026-07-17',
    includeHistory: false,
  })
  await user.type(
    screen.getByRole('searchbox', { name: 'Search production' }),
    'no match',
  )
  expect(
    screen.getByText('No production records match this view.'),
  ).toBeVisible()
})

it('opens a separate upper ledger and posts without carton confirmation', async () => {
  const { history, preview, write } = fixtures()
  preview.mockResolvedValue({
    totalPairs: '50',
    dataRevision: '8',
    stock: null,
  })
  const user = userEvent.setup()
  render(<ProductionWorkspace />)
  await screen.findByText('Period total · 0 pairs')
  await user.click(screen.getByRole('button', { name: 'Uppers' }))
  expect(
    await screen.findByRole('heading', { name: 'Upper production' }),
  ).toBeVisible()
  expect(history).toHaveBeenLastCalledWith({
    department: 'upper',
    includeHistory: false,
  })
  await user.click(
    screen.getByRole('button', { name: 'Record upper production' }),
  )
  const dialog = within(screen.getByRole('dialog'))
  await user.type(
    dialog.getByRole('combobox', { name: 'Article 1' }),
    '701{Enter}',
  )
  await user.type(
    dialog.getByRole('combobox', { name: 'Colour 1' }),
    'blue{Enter}',
  )
  await user.type(dialog.getByLabelText('Pairs 1'), '50')
  await user.click(dialog.getByRole('button', { name: 'Review entry' }))
  expect(await dialog.findByText('Daily production · 50 pairs')).toBeVisible()
  expect(dialog.getByText('Article 701 · Blue · 50 pairs')).toBeVisible()
  expect(dialog.queryByText('Carton shortage')).toBeNull()
  await user.click(
    dialog.getByRole('checkbox', { name: 'I confirm this backdated entry.' }),
  )
  await user.click(dialog.getByRole('button', { name: 'Confirm and post' }))
  expect(write).toHaveBeenCalledWith(
    expect.objectContaining({
      allowCartonShortage: false,
      draft: expect.objectContaining({ department: 'upper' }),
    }),
  )
})

it('filters current paid production and opens its settlement from the compact ledger', async () => {
  const settlement = {
    source: {
      ...record.source,
      posting: {
        eventId: 'settlement',
        reference: 'WSET-83/0001',
        revision: '6',
      },
    },
    dates: { ad: '2026-07-19', bs: '2083-04-03' },
  }
  const paid = { ...record, settlement }
  const unpaid = {
    ...record,
    source: {
      ...record.source,
      posting: { eventId: 'day-2', reference: 'SHOE-83/0002', revision: '5' },
    },
  }
  const { history } = fixtures()
  history.mockResolvedValue({
    records: [paid, unpaid],
    totalPairs: '60',
    unsettledPairs: '30',
  })
  const open = vi.fn()
  render(<ProductionWorkspace onOpen={open} />)
  const user = userEvent.setup()
  expect(await screen.findByText('Unpaid production · 30 pairs')).toBeVisible()
  await user.selectOptions(
    screen.getByLabelText('Production settlement status'),
    'paid',
  )
  expect(screen.queryByText('SHOE-83/0002')).toBeNull()
  await user.click(screen.getByRole('button', { name: 'WSET-83/0001' }))
  expect(open).toHaveBeenCalledWith('wageSettlement:settlement')
  await user.selectOptions(
    screen.getByLabelText('Production settlement status'),
    'unpaid',
  )
  expect(screen.getByText('SHOE-83/0002')).toBeVisible()
  expect(screen.queryByText('SHOE-83/0001')).toBeNull()
})
