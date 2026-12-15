import { render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, expect, it, vi } from 'vitest'
import { database } from '../native/database'
import { accounting } from '../native/accounting'
import { dispatch, type DispatchPreview } from '../native/dispatch'
import { master, type MasterRecord } from '../native/master'
import { openingInventory } from '../native/opening-inventory'
import { DispatchEditor } from './editor'

afterEach(() => vi.restoreAllMocks())

it('keeps the multiline draft through a shortage review and posts its confirmed values once', async () => {
  const dates = { ad: '2026-07-21', bs: '2083-04-05' }
  vi.spyOn(database, 'convertDate').mockResolvedValue(dates)
  const header = { revision: '1', archived: false }
  const customer = {
    ...header,
    kind: 'customer',
    id: 'buyer',
    name: 'Test shop',
    pan: '000000009',
    collectionLocationId: 'location',
  } as const
  const article = {
    ...header,
    kind: 'article',
    id: 'shoe',
    articleNumber: '555',
    sizeRange: '39–43',
    productionCost: '100.00',
    sellingPrice: '150.00',
    packingMode: 'boxed',
    packing: { pairsPerCarton: 20, cartonMaterialId: 'box' },
  } as const
  const colour = {
    ...header,
    kind: 'colour',
    id: 'red',
    articleId: 'shoe',
    name: 'Red',
    productionCost: null,
  } as const
  const other = { ...article, id: 'shoe-2', articleNumber: '556' }
  const otherRed = { ...colour, id: 'red-2', articleId: other.id }
  const branch: MasterRecord = {
    ...header,
    kind: 'branch',
    id: 'branch',
    customerId: 'buyer',
    name: 'Delivery shop',
    locationId: 'location',
  }
  vi.spyOn(master, 'list').mockResolvedValue([branch])
  const quantity = {
    packedCartons: '0',
    unpackedPairs: '1',
    sellablePairs: '1',
    damagedPairs: '2',
    shortagePairs: '0',
  }
  vi.spyOn(openingInventory, 'finishedBalances').mockResolvedValue([
    { colourId: 'red', ...quantity },
  ])
  const price = {
    sellingPricePerPair: '140.00',
    estimatedCostPerPair: '100.00',
    priceSource: 'customer',
    costSource: 'catalogue',
  } as const
  vi.spyOn(dispatch, 'pricing').mockResolvedValue(price)
  const totals = {
    pairs: '3',
    revenue: '280.00',
    estimatedCost: '300.01',
    estimatedGrossMargin: '-20.01',
  }
  const preview: DispatchPreview = {
    dates,
    customerId: 'buyer',
    branchId: 'branch',
    dataRevision: '12',
    totals,
    estimatedMarginAtPosting: null,
    lines: [
      {
        ...price,
        ...{
          articleId: 'shoe',
          colourId: 'red',
          cartons: '0',
          loosePairs: '3',
          archived: false,
          packing: article.packing,
          totals,
        },
      },
    ],
    stock: [
      {
        colourId: 'red',
        requestedCartons: '0',
        requestedLoosePairs: '3',
        requestedPairs: '3',
        addedShortagePairs: '2',
        before: quantity,
        after: {
          ...quantity,
          sellablePairs: '-2',
          unpackedPairs: '0',
          shortagePairs: '2',
        },
        archived: false,
        requiresShortageConfirmation: true,
      },
    ],
    account: {
      openingDue: '20.00',
      openingAdvance: '0.00',
      availableAdvance: '0.00',
      openingOutstanding: '20.00',
      dispatchOutstanding: '0.00',
      dispatchDue: '0.00',
      outstanding: '20.00',
    },
    resultingOutstanding: '300.00',
    appliedAdvance: '0.00',
    remainingAdvance: '0.00',
    advanceApplications: [],
  }
  const prepare = vi.spyOn(dispatch, 'preview').mockResolvedValue(preview)
  const write = vi.spyOn(dispatch, 'write').mockResolvedValue({
    eventId: 'event',
    reference: 'D-83/0001',
    revision: '13',
  })
  const posted = vi.fn()
  render(
    <DispatchEditor
      customers={[customer]}
      articles={[article, other]}
      colours={[colour, otherRed]}
      onDismiss={vi.fn()}
      onPosted={posted}
    />,
  )
  const user = userEvent.setup()
  await screen.findByDisplayValue(dates.bs)
  async function pick(label: string, search: string) {
    await user.type(screen.getByRole('combobox', { name: label }), search)
    await user.keyboard('{Enter}')
  }
  await pick('Dispatch customer', 'test')
  await user.selectOptions(
    await screen.findByRole('combobox', { name: 'Delivery branch' }),
    'branch',
  )
  await pick('Article 1', '555')
  await pick('Colour 1', 'red')
  expect(await screen.findByText(/Customer default NPR 140.00/)).toBeVisible()
  const selling = () =>
    screen.getByRole('textbox', { name: /Selling price override 1/ })
  const cost = () =>
    screen.getByRole('textbox', { name: /Estimated cost override 1/ })
  await user.type(selling(), '90')
  await user.type(cost(), '85')
  await pick('Article 1', '556')
  await pick('Colour 1', 'red')
  expect(selling()).toHaveValue('')
  expect(cost()).toHaveValue('')
  await pick('Article 1', '555')
  await pick('Colour 1', 'red')
  await user.type(
    screen.getByRole('textbox', { name: 'Additional pairs 1' }),
    '3',
  )
  await user.click(screen.getByRole('button', { name: 'Add dispatch line' }))
  await user.click(screen.getByRole('button', { name: 'Remove line 2' }))
  await user.click(screen.getByRole('button', { name: 'Review entry' }))
  expect(await screen.findByText(/Shortage · 2 new pairs/)).toBeVisible()
  const shortage = screen.getByRole('row', { name: /Shortage · 2 new pairs/ })
  expect(within(shortage).getByText('555 · Red')).toBeVisible()
  expect(screen.getByText('NPR -20.01')).toBeVisible()
  await user.click(screen.getByRole('button', { name: 'Edit entry' }))
  expect(
    screen.getByRole('textbox', { name: 'Additional pairs 1' }),
  ).toHaveValue('3')
  expect(write).not.toHaveBeenCalled()
  await user.click(screen.getByRole('button', { name: 'Review entry' }))
  expect(await screen.findByText('Review before posting')).toBeVisible()
  const post = screen.getByRole('button', { name: 'Confirm and post' })
  await user.click(
    await screen.findByRole('checkbox', { name: /confirm this backdated/ }),
  )
  await user.click(post)
  expect(await screen.findByRole('alert')).toHaveTextContent(
    'Confirm the dispatch stock warnings',
  )
  expect(write).not.toHaveBeenCalled()
  await user.click(
    screen.getByRole('checkbox', { name: /confirm the stock shortage/ }),
  )
  await user.click(post)
  expect(write).toHaveBeenCalledExactlyOnceWith(
    expect.objectContaining({
      expectedDataRevision: '12',
      allowStockShortage: true,
      allowArchivedStock: false,
      draft: expect.objectContaining({
        branchId: 'branch',
        lines: [expect.objectContaining({ loosePairs: '3' })],
      }),
    }),
  )
  expect(posted).toHaveBeenCalledOnce()
  expect(prepare).toHaveBeenCalledTimes(2)
})

it('shows the dispatch advance override for a customer with available credit', async () => {
  vi.spyOn(database, 'convertDate').mockResolvedValue({
    ad: '2026-07-22',
    bs: '2083-04-06',
  })
  vi.spyOn(master, 'list').mockResolvedValue([])
  const account = vi
    .spyOn(accounting, 'customer')
    .mockImplementation(async (id) => ({
      openingDue: '0.00',
      openingOutstanding: '0.00',
      dispatchOutstanding: '0.00',
      outstanding: '0.00',
      availableAdvance: id === 'advance' ? '50.00' : '0.00',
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
    }))
  const buyer = {
    kind: 'customer',
    id: 'plain',
    revision: '1',
    archived: false,
    name: 'Ordinary shop',
    pan: '000000008',
    collectionLocationId: 'place',
  } as const
  render(
    <DispatchEditor
      customers={[
        buyer,
        { ...buyer, id: 'advance', name: 'Advance shop', pan: '000000009' },
      ]}
      articles={[]}
      colours={[]}
      onDismiss={vi.fn()}
      onPosted={vi.fn()}
    />,
  )
  const user = userEvent.setup()
  const picker = screen.getByRole('combobox', { name: 'Dispatch customer' })
  await user.type(picker, 'ordinary{Enter}')
  expect(account).toHaveBeenLastCalledWith('plain')
  expect(
    screen.queryByRole('textbox', { name: 'Advance to apply (NPR, optional)' }),
  ).not.toBeInTheDocument()
  await user.click(picker)
  await user.type(picker, 'advance{Enter}')
  expect(
    await screen.findByRole('textbox', {
      name: 'Advance to apply (NPR, optional)',
    }),
  ).toBeVisible()
})
