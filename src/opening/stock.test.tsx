import { render, screen, within } from '@testing-library/react'
import userEvent, { type UserEvent } from '@testing-library/user-event'
import { afterEach, expect, it, vi } from 'vitest'
import { database } from '../native/database'
import { master, type MasterRecord } from '../native/master'
import {
  openingInventory,
  type InventoryState,
} from '../native/opening-inventory'
import { StockWorkspace } from './stock'

const base = { archived: false, revision: '1' }
const boxed = {
  ...base,
  id: 'boxed',
  kind: 'article',
  articleNumber: '557',
  packingMode: 'boxed',
  packing: { pairsPerCarton: 20, cartonMaterialId: 'box-carton' },
  sizeRange: '40',
  productionCost: '0.00',
  sellingPrice: '0.00',
} satisfies MasterRecord
const loose = {
  ...boxed,
  id: 'loose',
  articleNumber: '558',
  packingMode: 'loose',
  packing: { pairsPerCarton: 30, cartonMaterialId: 'loose-carton' },
} satisfies MasterRecord
const white = {
  ...base,
  kind: 'colour',
  id: 'white',
  articleId: boxed.id,
  name: 'White',
  productionCost: null,
} satisfies MasterRecord
const black = {
  ...white,
  id: 'black',
  articleId: loose.id,
  name: 'Black',
} satisfies MasterRecord
const material = {
  ...base,
  kind: 'material',
  id: 'tape',
  unitId: 'roll',
  name: 'Tape',
  minimumStock: '2.500000',
} satisfies MasterRecord
const roll = {
  ...base,
  kind: 'unit',
  id: 'roll',
  name: 'roll',
} satisfies MasterRecord

const noStock: InventoryState = {
  item: {
    kind: 'finished',
    articleId: boxed.id,
    colourId: white.id,
    packing: boxed.packing,
  },
  stockRevision: '0',
  quantity: {
    kind: 'finished',
    packedPairs: '0',
    unpackedPairs: '0',
    damagedPairs: '0',
  },
  packedCartons: '0',
  sellablePairs: '0',
  history: [],
}
const materialStock: InventoryState = {
  item: {
    kind: 'material',
    materialId: material.id,
    unitId: roll.id,
    minimumStock: material.minimumStock,
  },
  stockRevision: '0',
  quantity: { kind: 'material', quantity: '1.234567' },
  packedCartons: null,
  sellablePairs: null,
  history: [],
}

function fixtures() {
  const records = [boxed, loose, white, black, material, roll]
  vi.spyOn(master, 'list').mockImplementation(async ({ kind }) =>
    records.filter((record) => record.kind === kind),
  )
  vi.spyOn(database, 'convertDate').mockResolvedValue({
    ad: '2026-07-17',
    bs: '2083-04-01',
  })
  vi.spyOn(openingInventory, 'stock').mockImplementation(async ({ target }) =>
    target.kind === 'finished' ? noStock : materialStock,
  )
  return vi.spyOn(openingInventory, 'write').mockResolvedValue({
    eventId: 'opening',
    reference: 'OPEN-83/0001',
    revision: '2',
  })
}

async function choose(
  user: UserEvent,
  container: HTMLElement,
  name: string,
  query: string,
) {
  await user.type(within(container).getByRole('combobox', { name }), query)
  await user.keyboard('{Enter}')
}

async function setNumber(
  user: UserEvent,
  container: HTMLElement,
  label: string,
  text: string,
) {
  const field = within(container).getByLabelText(label)
  await user.clear(field)
  await user.type(field, text)
}

afterEach(() => vi.restoreAllMocks())

it('previews exact packed, unpacked and damaged quantities for both modes and posts a single batch', async () => {
  const user = userEvent.setup()
  const write = fixtures()
  render(<StockWorkspace kind="finished" />)
  await screen.findByRole('combobox', { name: 'Article' })
  await user.click(screen.getByRole('button', { name: 'Enter opening stock' }))
  const dialog = await screen.findByRole('dialog')
  const first = within(dialog).getByRole('group', { name: 'Stock line 1' })
  await choose(user, first, 'Article', '557')
  await choose(user, first, 'Colour', 'white')
  await setNumber(user, first, 'Packed cartons (20 pairs each)', '10')
  await setNumber(user, first, 'Unpacked sellable pairs', '10')
  await setNumber(user, first, 'Damaged pairs', '2')
  await user.click(
    within(dialog).getByRole('button', { name: 'Add stock line' }),
  )
  const second = within(dialog).getByRole('group', { name: 'Stock line 2' })
  await choose(user, second, 'Article', '558')
  await choose(user, second, 'Colour', 'black')
  await setNumber(user, second, 'Packed cartons (30 pairs each)', '2')
  await setNumber(user, second, 'Unpacked sellable pairs', '30')
  await user.click(within(dialog).getByRole('button', { name: 'Review entry' }))
  expect(await within(dialog).findByRole('cell', { name: '210' })).toBeVisible()
  expect(within(dialog).getByRole('cell', { name: '90' })).toBeVisible()
  expect(within(dialog).getByText('302')).toBeVisible()
  expect(write).not.toHaveBeenCalled()
  await user.click(within(dialog).getByRole('checkbox'))
  await user.click(
    within(dialog).getByRole('button', { name: 'Confirm and post' }),
  )
  expect(write).toHaveBeenCalledOnce()
  expect(write.mock.calls[0]?.[0].change).toMatchObject({
    operation: 'open',
    lines: [
      {
        count: {
          kind: 'finished',
          articleId: boxed.id,
          colourId: white.id,
          packedCartons: '10',
          unpackedPairs: '10',
          damagedPairs: '2',
        },
      },
      {
        count: {
          kind: 'finished',
          articleId: loose.id,
          colourId: black.id,
          packedCartons: '2',
          unpackedPairs: '30',
        },
      },
    ],
  })
  expect(screen.getByRole('combobox', { name: 'Article' })).toHaveValue(
    'Article 557',
  )
})

it('shows material stock and its threshold, and rejects duplicate lines before review', async () => {
  const user = userEvent.setup()
  const write = fixtures()
  render(<StockWorkspace kind="material" />)
  await screen.findByRole('combobox', { name: 'Material' })
  await choose(user, document.body, 'Material', 'tape')
  expect(await screen.findByText('Below recommended minimum')).toBeVisible()
  await user.click(screen.getByRole('button', { name: 'Enter opening stock' }))
  const dialog = within(await screen.findByRole('dialog'))
  await setNumber(
    user,
    dialog.getByRole('group', { name: 'Stock line 1' }),
    'Quantity (roll)',
    '0.123456',
  )
  await user.click(dialog.getByRole('button', { name: 'Add stock line' }))
  await choose(
    user,
    dialog.getByRole('group', { name: 'Stock line 2' }),
    'Material',
    'tape',
  )
  await user.click(dialog.getByRole('button', { name: 'Review entry' }))
  expect(await dialog.findByRole('alert')).toHaveTextContent(
    'appears more than once',
  )
  await user.click(dialog.getByRole('button', { name: 'Remove line 2' }))
  await user.click(dialog.getByRole('button', { name: 'Review entry' }))
  expect(
    await dialog.findByRole('cell', { name: '0.123456 roll' }),
  ).toBeVisible()
  await user.click(dialog.getByRole('checkbox'))
  await user.click(dialog.getByRole('button', { name: 'Confirm and post' }))
  expect(write.mock.calls[0]?.[0].change).toMatchObject({
    operation: 'open',
    lines: [
      {
        count: {
          kind: 'material',
          materialId: material.id,
          unitId: roll.id,
          quantity: '0.123456',
        },
      },
    ],
  })
})

it('previews a physical count against the chosen date and submits the reviewed stock revision', async () => {
  const user = userEvent.setup()
  const write = fixtures()
  const read = vi.mocked(openingInventory.stock)
  read.mockImplementation(async ({ throughDate }) => ({
    ...noStock,
    stockRevision: throughDate ? '9' : '10',
    packedCartons: '4',
    sellablePairs: '100',
    quantity: {
      kind: 'finished',
      packedPairs: '80',
      unpackedPairs: '20',
      damagedPairs: '2',
    },
  }))
  render(<StockWorkspace kind="finished" />)
  await screen.findByRole('combobox', { name: 'Article' })
  await choose(user, document.body, 'Article', '557')
  await choose(user, document.body, 'Colour', 'white')
  await user.click(
    await screen.findByRole('button', { name: 'Record physical count' }),
  )
  const dialog = within(screen.getByRole('dialog'))
  await user.clear(dialog.getByLabelText('Unpacked sellable pairs'))
  await user.type(dialog.getByLabelText('Unpacked sellable pairs'), '18')
  await user.type(
    dialog.getByLabelText('Correction reason'),
    'Physical recount',
  )
  await user.click(dialog.getByRole('button', { name: 'Review entry' }))
  expect(await dialog.findByRole('cell', { name: '98' })).toBeVisible()
  const unpacked = within(
    dialog.getByRole('row', { name: /^Unpacked sellable pairs/ }),
  )
  expect(unpacked.getAllByRole('cell').map((cell) => cell.textContent)).toEqual(
    ['Unpacked sellable pairs', '20', '18', '-2'],
  )
  expect(read).toHaveBeenCalledWith({
    target: { kind: 'finished', colourId: white.id },
    throughDate: '2026-07-17',
  })
  await user.click(dialog.getByRole('checkbox'))
  await user.click(dialog.getByRole('button', { name: 'Confirm and post' }))
  expect(write.mock.calls[0]?.[0].change).toMatchObject({
    operation: 'count',
    expectedStockRevision: '9',
    reason: 'Physical recount',
    count: { packedCartons: '4', unpackedPairs: '18', damagedPairs: '2' },
  })
})

it('shows an exact material adjustment and a separate minimum warning', async () => {
  const user = userEvent.setup()
  const write = fixtures()
  render(<StockWorkspace kind="material" />)
  await screen.findByRole('combobox', { name: 'Material' })
  await choose(user, document.body, 'Material', 'tape')
  await user.click(
    await screen.findByRole('button', { name: 'Record physical count' }),
  )
  const dialog = within(screen.getByRole('dialog'))
  await user.clear(dialog.getByLabelText('Quantity (roll)'))
  await user.type(dialog.getByLabelText('Quantity (roll)'), '-1')
  expect(dialog.getByLabelText('Quantity (roll)')).toBeInvalid()
  await user.clear(dialog.getByLabelText('Quantity (roll)'))
  await user.type(dialog.getByLabelText('Quantity (roll)'), '0.934567')
  await user.type(
    dialog.getByLabelText('Correction reason'),
    'Physical recount',
  )
  await user.click(dialog.getByRole('button', { name: 'Review entry' }))
  expect(await dialog.findByRole('cell', { name: '-0.300000' })).toBeVisible()
  expect(
    dialog.getByText('Actual quantity is below the recommended minimum.'),
  ).toBeVisible()
  await user.click(dialog.getByRole('checkbox'))
  await user.click(dialog.getByRole('button', { name: 'Confirm and post' }))
  expect(write.mock.calls[0]?.[0].change).toMatchObject({
    operation: 'count',
    reason: 'Physical recount',
    count: { kind: 'material', unitId: roll.id, quantity: '0.934567' },
  })
})

it('shows original and reconciled adjustments and corrects the opening at its own event revision', async () => {
  const user = userEvent.setup()
  const write = fixtures()
  vi.mocked(openingInventory.stock).mockResolvedValue({
    ...noStock,
    stockRevision: '13',
    packedCartons: '4',
    sellablePairs: '98',
    quantity: {
      kind: 'finished',
      packedPairs: '80',
      unpackedPairs: '18',
      damagedPairs: '2',
    },
    history: [
      {
        kind: 'openingCorrection',
        counted: {
          kind: 'finished',
          packedPairs: '80',
          unpackedPairs: '21',
          damagedPairs: '2',
        },
        postedDelta: {
          kind: 'finished',
          packedPairs: '80',
          unpackedPairs: '21',
          damagedPairs: '2',
        },
        effectiveDelta: {
          kind: 'finished',
          packedPairs: '80',
          unpackedPairs: '21',
          damagedPairs: '2',
        },
        historicalCostPerPair: null,
        source: {
          posting: {
            eventId: 'opening',
            reference: 'OPEN-83/0001',
            revision: '13',
          },
          eventRevision: '13',
          businessDate: '2026-07-17',
          postedAtUtc: '',
          reason: 'Reconciled opening',
        },
      },
      {
        kind: 'count',
        counted: {
          kind: 'finished',
          packedPairs: '80',
          unpackedPairs: '18',
          damagedPairs: '2',
        },
        postedDelta: {
          kind: 'finished',
          packedPairs: '0',
          unpackedPairs: '-2',
          damagedPairs: '0',
        },
        effectiveDelta: {
          kind: 'finished',
          packedPairs: '0',
          unpackedPairs: '-3',
          damagedPairs: '0',
        },
        historicalCostPerPair: null,
        source: {
          posting: {
            eventId: 'count',
            reference: 'COUNT-83/0001',
            revision: '12',
          },
          eventRevision: '12',
          businessDate: '2026-07-17',
          postedAtUtc: '',
          reason: 'Physical recount',
        },
      },
    ],
  })
  render(<StockWorkspace kind="finished" />)
  await screen.findByRole('combobox', { name: 'Article' })
  await choose(user, document.body, 'Article', '557')
  await choose(user, document.body, 'Colour', 'white')
  expect(
    await screen.findByText(/Posted adjustment · 0 cartons, -2 unpacked pairs/),
  ).toBeVisible()
  expect(
    screen.getByText('0 cartons, -3 unpacked pairs, 0 damaged pairs'),
  ).toBeVisible()
  await user.click(
    screen.getByRole('button', { name: 'Correct opening stock' }),
  )
  const dialog = within(screen.getByRole('dialog'))
  expect(dialog.getByLabelText('Unpacked sellable pairs')).toHaveValue('21')
  await user.type(
    dialog.getByLabelText('Correction reason'),
    'Paper inventory confirmed',
  )
  await user.click(dialog.getByRole('button', { name: 'Review entry' }))
  expect(
    await dialog.findByText(/Later physical counts stay recorded/),
  ).toBeVisible()
  await user.click(dialog.getByRole('checkbox'))
  await user.click(dialog.getByRole('button', { name: 'Confirm and post' }))
  expect(write.mock.calls[0]?.[0].change).toMatchObject({
    operation: 'correctOpening',
    eventId: 'opening',
    expectedRevision: '13',
    reason: 'Paper inventory confirmed',
    line: { count: { unpackedPairs: '21' }, historicalCostPerPair: null },
  })
})

it('shows negative carton balances and keeps production out of opening corrections', async () => {
  const user = userEvent.setup()
  fixtures()
  const deduction = { kind: 'material', quantity: '-1.000000' } as const
  vi.mocked(openingInventory.stock).mockResolvedValue({
    ...materialStock,
    stockRevision: '2',
    quantity: deduction,
    history: [
      {
        kind: 'production',
        counted: null,
        postedDelta: deduction,
        effectiveDelta: deduction,
        historicalCostPerPair: null,
        source: {
          posting: {
            eventId: 'production',
            reference: 'SHOE-83/0001',
            revision: '2',
          },
          eventRevision: '2',
          businessDate: '2026-07-17',
          postedAtUtc: '2026-07-17T08:15:00Z',
          reason: null,
        },
      },
    ],
  })
  render(<StockWorkspace kind="material" />)
  await screen.findByRole('combobox', { name: 'Material' })
  await choose(user, document.body, 'Material', 'tape')
  expect(await screen.findByText('Shoe production')).toBeVisible()
  expect(screen.getByText('-1.000000 roll', { selector: 'dd' })).toBeVisible()
  expect(screen.getByText('Below recommended minimum')).toBeVisible()
  expect(
    screen.queryByRole('button', { name: 'Correct opening stock' }),
  ).toBeNull()
  expect(
    screen.getByRole('button', { name: 'Record physical count' }),
  ).toBeEnabled()
})

it('keeps dispatch shortages separate from the physical count and previews their clearance', async () => {
  fixtures()
  const user = userEvent.setup()
  vi.mocked(openingInventory.stock).mockResolvedValue({
    ...noStock,
    stockRevision: '2',
    sellablePairs: '-5',
    quantity: {
      kind: 'finished',
      packedPairs: '0',
      unpackedPairs: '0',
      damagedPairs: '3',
      shortagePairs: '5',
    },
  })
  render(<StockWorkspace kind="finished" />)
  await screen.findByRole('combobox', { name: 'Article' })
  await choose(user, document.body, 'Article', '557')
  await choose(user, document.body, 'Colour', 'white')
  expect(await screen.findByText('Total physical pairs')).toBeVisible()
  expect(
    screen.getByText('Total physical pairs').nextElementSibling,
  ).toHaveTextContent('3')
  expect(
    screen.getByText('Total sellable pairs').nextElementSibling,
  ).toHaveTextContent('-5')
  await user.click(
    screen.getByRole('button', { name: 'Record physical count' }),
  )
  const dialog = within(screen.getByRole('dialog'))
  await user.type(dialog.getByLabelText('Correction reason'), 'Paper count')
  await user.click(dialog.getByRole('button', { name: 'Review entry' }))
  const shortage = await dialog.findByRole('row', { name: /Shortage pairs/ })
  expect(
    within(shortage)
      .getAllByRole('cell')
      .map((cell) => cell.textContent),
  ).toEqual(['Shortage pairs', '5', '0', '-5'])
})
