import { render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { expect, it, vi } from 'vitest'
import { master, type MasterRecord } from '../native/master'
import { ArticleDetail, Catalogue } from './catalogue'

const article = {
  id: '97aa97f7-c402-44a7-af28-a571429fc41d',
  revision: '4',
  archived: true,
  kind: 'article',
  articleNumber: '910',
  sizeRange: '38–42',
  productionCost: '12.00',
  sellingPrice: '25.00',
  packingMode: 'boxed',
  packing: {
    pairsPerCarton: 20,
    cartonMaterialId: '00000000-0000-4000-8000-000000000002',
  },
} satisfies MasterRecord
const colour = {
  id: 'cd18fd5c-ac5d-42ac-8b23-2c09c25531c5',
  revision: '3',
  archived: true,
  kind: 'colour',
  articleId: article.id,
  name: 'Synthetic Coral',
  productionCost: null,
} satisfies MasterRecord

it('finds an archived article by its archived colour and shows the retained variant in detail', async () => {
  const user = userEvent.setup()
  const list = vi
    .spyOn(master, 'list')
    .mockImplementation(async ({ kind }) =>
      kind === 'article' ? [article] : [colour],
    )
  const get = vi.spyOn(master, 'get').mockResolvedValue({
    kind: 'material',
    id: article.packing.cartonMaterialId,
    archived: false,
    revision: '0',
    name: 'Boxed big carton',
    unitId: '00000000-0000-4000-8000-000000000001',
    minimumStock: '0.000000',
    cartonMode: 'boxed',
  })
  try {
    const open = vi.fn()
    const catalogue = render(<Catalogue onOpen={open} />)
    await user.selectOptions(
      screen.getByRole('combobox', { name: 'Status' }),
      'archived',
    )
    await user.type(
      screen.getByRole('searchbox', { name: 'Search catalogue' }),
      'coral',
    )
    await user.click(
      await screen.findByRole('button', { name: 'Open article 910' }),
    )
    expect(open).toHaveBeenCalledWith(`article:${article.id}`)
    catalogue.unmount()
    render(<ArticleDetail article={article} />)
    expect(
      await screen.findByRole('heading', { name: /Synthetic Coral/ }),
    ).toBeVisible()
    expect(screen.queryByRole('button', { name: /Edit colour/ })).toBeNull()
  } finally {
    list.mockRestore()
    get.mockRestore()
  }
})
