import { render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, expect, it, vi } from 'vitest'
import { dispatch } from '../native/dispatch'
import { master, type MasterRecord } from '../native/master'
import { openingInventory } from '../native/opening-inventory'
import { production } from '../native/production'
import { App } from '../workspace/app'

const article = {
  kind: 'article',
  id: 'f56be223-9c65-4d6d-b835-3b70acb84b67',
  revision: '1',
  archived: false,
  articleNumber: '705',
  sizeRange: '40',
  packingMode: 'boxed',
  packing: { pairsPerCarton: 20, cartonMaterialId: 'carton' },
  productionCost: '0.00',
  sellingPrice: '0.00',
} satisfies MasterRecord
const colour = {
  kind: 'colour',
  id: 'white',
  revision: '1',
  archived: false,
  articleId: article.id,
  name: 'White',
  productionCost: null,
} satisfies MasterRecord

afterEach(() => vi.restoreAllMocks())

it('shows packed cartons on the card and opens audited article inventory in its own tab', async () => {
  vi.spyOn(master, 'list').mockImplementation(async ({ kind }) =>
    [article, colour].filter((item) => item.kind === kind),
  )
  vi.spyOn(master, 'get').mockResolvedValue(article)
  vi.spyOn(dispatch, 'article').mockResolvedValue([
    {
      eventId: 'sale',
      reference: 'D-83/0001',
      dates: { ad: '2026-07-19', bs: '2083-04-03' },
      customerId: 'shop',
      customerName: 'Test shop',
      colours: [{ colourId: colour.id, pairs: '10' }],
    },
  ])
  vi.spyOn(openingInventory, 'finishedBalances').mockResolvedValue([
    {
      colourId: colour.id,
      packedCartons: '10',
      unpackedPairs: '10',
      damagedPairs: '8',
      sellablePairs: '210',
    },
  ])
  vi.spyOn(production, 'history').mockResolvedValue({
    totalPairs: '30',
    records: [
      {
        source: {
          posting: {
            eventId: 'production',
            reference: 'SHOE-83/0001',
            revision: '7',
          },
          eventRevision: '7',
          businessDate: '2026-07-18',
          postedAtUtc: '2026-07-18T10:00:00Z',
          reason: null,
        },
        businessDateBs: '2083-04-02',
        action: 'post',
        effective: true,
        totalPairs: '60',
        matchingPairs: '30',
        shortageConfirmed: false,
        lines: [
          {
            articleId: article.id,
            colourId: colour.id,
            pairs: '30',
            packing: article.packing,
          },
          {
            articleId: 'other',
            colourId: 'other',
            pairs: '30',
            packing: article.packing,
          },
        ],
      },
    ],
  })
  const user = userEvent.setup()
  render(<App initialTheme="light" />)
  await user.click(
    within(screen.getByRole('navigation', { name: 'Modules' })).getByRole(
      'button',
      { name: 'Inventory' },
    ),
  )
  const card = await screen.findByRole('button', {
    name: 'Open stock for article 705',
  })
  const stockCard = within(screen.getByRole('article'))
  expect(stockCard.getByText('10 cartons')).toBeVisible()
  expect(stockCard.queryByText('210')).toBeNull()
  await user.click(card)
  expect(
    await screen.findByRole('tab', {
      name: 'Article 705 stock',
      selected: true,
    }),
  ).toBeVisible()
  const physical = within(
    await screen.findByRole('region', { name: 'Physical stock by colour' }),
  )
  expect(await physical.findByRole('cell', { name: '210' })).toBeVisible()
  expect(physical.getByRole('cell', { name: '8' })).toBeVisible()
  const history = within(
    screen.getByRole('region', { name: 'Shoe production history' }),
  )
  expect(
    await history.findByText('All recorded production · 30 pairs'),
  ).toBeVisible()
  expect(history.getAllByRole('row')).toHaveLength(2)
  expect(history.getAllByText('White · 30 pairs')).toHaveLength(1)
  const sales = within(screen.getByRole('region', { name: 'Dispatch history' }))
  expect(await sales.findByText('All dispatched · 10 pairs')).toBeVisible()
  expect(sales.getByText('White · 10 pairs')).toBeVisible()
  expect(sales.getByRole('button', { name: 'D-83/0001' })).toBeVisible()
  expect(sales.getByRole('button', { name: 'Test shop' })).toBeVisible()
  expect(history.queryByText('White · 10 pairs')).toBeNull()
})
