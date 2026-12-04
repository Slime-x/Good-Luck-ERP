import { useCallback, useState } from 'react'
import { Button } from '../components/ui/button'
import { useList, useQuery, type RecordOf } from '../master/data'
import { Photo } from '../master/photos'
import {
  Field,
  Heading,
  Load,
  Message,
  Page,
  StatusSelect,
  Text,
  filters,
  panel,
  useListFilters,
} from '../master/ui'
import { openingInventory } from '../native/opening-inventory'
import { OpeningStockEditor } from '../opening/stock'
import type { TabId } from '../workspace/record-tabs'

type Article = RecordOf<'article'>
type Colour = RecordOf<'colour'>

export function useFinishedBalances(colours: Colour[]) {
  const ids = colours.map((colour) => colour.id).join(',')
  return useQuery(
    useCallback(
      () =>
        ids
          ? openingInventory.finishedBalances(ids.split(','))
          : Promise.resolve([]),
      [ids],
    ),
  )
}

export function packingLabel(article: Article) {
  return `${article.packingMode === 'boxed' ? 'Boxed' : 'Loose'} · ${article.packing.pairsPerCarton} pairs/carton`
}

function InventoryCards({
  page,
  colours,
  onOpen,
}: {
  page: Article[]
  colours: Map<string, Colour[]>
  onOpen: (id: TabId) => void
}) {
  const stock = useFinishedBalances(
    page.flatMap((article) => colours.get(article.id) ?? []),
  )
  const balances = new Map(stock.data?.map((item) => [item.colourId, item]))
  return (
    <Load queries={[stock]}>
      {() => (
        <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
          {page.map((article) => (
            <article
              key={article.id}
              className={`${panel} relative overflow-hidden hover:border-primary/45`}
            >
              <Photo
                id={article.photoId}
                alt={`Article ${article.articleNumber}`}
              />
              <div className="space-y-2 px-4 py-3">
                <div className="flex flex-wrap items-baseline justify-between gap-2">
                  <button
                    type="button"
                    aria-label={`Open stock for article ${article.articleNumber}`}
                    className="cursor-pointer rounded font-semibold after:absolute after:inset-0"
                    onClick={() => onOpen(`stock:${article.id}`)}
                  >
                    Article {article.articleNumber}
                  </button>
                  <span className="text-xs text-muted-foreground">
                    {packingLabel(article)}
                  </span>
                </div>
                {article.archived && (
                  <p className="text-xs text-muted-foreground">Archived</p>
                )}
                <dl className="space-y-1 text-sm">
                  {(colours.get(article.id) ?? []).map((colour) => (
                    <div
                      key={colour.id}
                      className="flex items-baseline justify-between gap-2"
                    >
                      <dt>
                        {colour.name}
                        {colour.archived && ' (archived)'}
                      </dt>
                      <dd className="tabular-nums">
                        {balances.get(colour.id)?.packedCartons ?? '—'} cartons
                      </dd>
                    </div>
                  ))}
                </dl>
              </div>
            </article>
          ))}
        </div>
      )}
    </Load>
  )
}

export function InventoryCatalogue({
  onOpen,
}: {
  onOpen: (id: TabId) => void
}) {
  const articles = useList('article')
  const colours = useList('colour')
  const filter = useListFilters()
  const [opening, setOpening] = useState(false)
  const [notice, setNotice] = useState('')
  const colourGroups = new Map<string, Colour[]>()
  for (const colour of colours.data ?? []) {
    const group = colourGroups.get(colour.articleId) ?? []
    group.push(colour)
    colourGroups.set(colour.articleId, group)
  }
  const visible = (articles.data ?? [])
    .filter((article) =>
      filter.matches(
        article.archived,
        article.articleNumber,
        ...(colourGroups.get(article.id) ?? []).map((colour) => colour.name),
      ),
    )
    .sort(
      (a, b) =>
        filter.compare(a.articleNumber, b.articleNumber) ||
        a.id.localeCompare(b.id),
    )
  return (
    <>
      <Heading title="Inventory">
        <Button
          variant="primary"
          disabled={!articles.data || !colours.data}
          onClick={() => setOpening(true)}
        >
          Enter opening stock
        </Button>
      </Heading>
      <h2 className="mb-3 text-lg font-semibold">Finished stock</h2>
      <div className={filters}>
        <Field label="Search inventory">
          <Text
            type="search"
            value={filter.search}
            onChange={(event) => filter.setSearch(event.target.value)}
          />
        </Field>
        <StatusSelect value={filter.status} onChange={filter.setStatus} />
      </div>
      {notice && (
        <p role="status" className="mb-3 text-sm">
          {notice}
        </p>
      )}
      <Load queries={[articles, colours]}>
        {() =>
          visible.length ? (
            <Page
              key={JSON.stringify([filter.search, filter.status])}
              rows={visible}
            >
              {(page) => (
                <InventoryCards
                  page={page}
                  colours={colourGroups}
                  onOpen={onOpen}
                />
              )}
            </Page>
          ) : (
            <Message>No articles match this inventory view.</Message>
          )
        }
      </Load>
      {opening && (
        <OpeningStockEditor
          kind="finished"
          choices={{
            articles: (articles.data ?? []).filter((item) => !item.archived),
            colours: (colours.data ?? []).filter((item) => !item.archived),
            units: [],
            materials: [],
          }}
          onDismiss={() => setOpening(false)}
          onPosted={(reference) =>
            setNotice(`Opening stock saved · ${reference}`)
          }
        />
      )}
    </>
  )
}
