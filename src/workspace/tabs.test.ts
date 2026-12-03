import { expect, it } from 'vitest'
import { startTabs, updateTabs } from './tabs'

const article = 'article:413d2e27-de38-4655-9c27-4cb6b232fe19'
const customer = 'customer:1fbde804-92a4-4de9-959b-e129861daa01'
const supplier = 'supplier:2c27d61a-5b4d-42fb-afd5-9a7812c74a9c'

it('traverses visits to modules and record tabs in order, reusing tab IDs', () => {
  const initial = startTabs()
  const catalogue = updateTabs(initial, { type: 'open', id: 'catalogue' })
  const product = updateTabs(catalogue, { type: 'open', id: article })
  const party = updateTabs(product, { type: 'open', id: customer })
  const stock = updateTabs(party, { type: 'open', id: supplier })
  const visitedAgain = updateTabs(stock, { type: 'open', id: 'catalogue' })
  const backToSupplier = updateTabs(visitedAgain, {
    type: 'travel',
    direction: 'back',
  })
  const backToCustomer = updateTabs(backToSupplier, {
    type: 'travel',
    direction: 'back',
  })
  const backToArticle = updateTabs(backToCustomer, {
    type: 'travel',
    direction: 'back',
  })
  expect([
    backToSupplier.active,
    backToCustomer.active,
    backToArticle.active,
  ]).toEqual([supplier, customer, article])
  expect(
    updateTabs(backToArticle, { type: 'travel', direction: 'forward' }).active,
  ).toBe(customer)
  expect(backToArticle.tabs).toEqual([
    'overview',
    'catalogue',
    article,
    customer,
    supplier,
  ])
})

it('revisits a closed destination and clears the forward stack on a new visit', () => {
  const initial = startTabs()
  expect(updateTabs(initial, { type: 'travel', direction: 'back' })).toBe(
    initial,
  )
  expect(updateTabs(initial, { type: 'travel', direction: 'forward' })).toBe(
    initial,
  )
  const product = updateTabs(initial, { type: 'open', id: article })
  const inventory = updateTabs(product, { type: 'open', id: 'inventory' })
  const closed = updateTabs(inventory, { type: 'close', id: article })
  expect(closed.tabs).not.toContain(article)
  const restored = updateTabs(closed, { type: 'travel', direction: 'back' })
  expect(restored.active).toBe(article)
  expect(restored.tabs.filter((id) => id === article)).toHaveLength(1)
  expect(updateTabs(restored, { type: 'open', id: article })).toBe(restored)
  const branch = updateTabs(restored, { type: 'open', id: 'reports' })
  expect(updateTabs(branch, { type: 'travel', direction: 'forward' })).toBe(
    branch,
  )
})
