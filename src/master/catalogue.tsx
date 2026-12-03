import { useState } from 'react'
import { Button } from '../components/ui/button'
import { cn } from '../components/ui/cn'
import { type PackingMode } from '../native/master'
import { type TabId } from '../workspace/record-tabs'
import { type RecordOf, useList, useRecord } from './data'
import { Archive, Editor, money, optional, value } from './editor'
import { Photo, PhotoFields, readPhoto } from './photos'
import {
  Details,
  Field,
  filters,
  Heading,
  Load,
  Message,
  Page,
  panel,
  Section,
  Select,
  SortSelect,
  StatusSelect,
  Text,
  useListFilters,
} from './ui'

type Article = RecordOf<'article'>
type Colour = RecordOf<'colour'>
const packing = { boxed: 'Boxed', loose: 'Loose' }
const grid =
  'grid grid-cols-[repeat(auto-fill,minmax(min(100%,13rem),1fr))] gap-4'

function ArticleEditor({
  article,
  onDismiss,
  onSaved,
}: {
  article?: Article
  onDismiss: () => void
  onSaved?: (article: Article) => void
}) {
  return (
    <Editor
      title={article ? 'Edit article' : 'New article'}
      record={article}
      onDismiss={onDismiss}
      onSaved={(record) => {
        if (record.kind === 'article') onSaved?.(record)
      }}
      readPhoto={readPhoto}
      fields={
        <>
          <Field label="Article number">
            <Text
              name="number"
              data-initial-focus
              required
              maxLength={80}
              defaultValue={article?.articleNumber}
            />
          </Field>
          <Field label="Size range">
            <Text
              name="sizes"
              required
              maxLength={80}
              defaultValue={article?.sizeRange}
            />
          </Field>
          <div className="grid gap-3 sm:grid-cols-2">
            <Field label="Production cost per pair (NPR)">
              <Text
                name="cost"
                required
                inputMode="decimal"
                pattern={money}
                maxLength={23}
                defaultValue={article?.productionCost}
              />
            </Field>
            <Field label="Selling price per pair (NPR)">
              <Text
                name="price"
                required
                inputMode="decimal"
                pattern={money}
                maxLength={23}
                defaultValue={article?.sellingPrice}
              />
            </Field>
          </div>
          <Field label="Packing mode">
            <Select
              name="mode"
              disabled={!!article}
              defaultValue={article?.packingMode ?? 'boxed'}
            >
              <option value="boxed">Boxed · 20 pairs per big carton</option>
              <option value="loose">Loose · 30 pairs per big carton</option>
            </Select>
          </Field>
          {article && (
            <p className="text-xs text-muted-foreground">
              Packing is fixed after creation.
            </p>
          )}
          <PhotoFields current={article?.photoId} />
        </>
      }
      read={(form) => ({
        kind: 'article',
        articleNumber: value(form, 'number'),
        sizeRange: value(form, 'sizes'),
        productionCost: value(form, 'cost'),
        sellingPrice: value(form, 'price'),
        packingMode:
          article?.packingMode ?? (value(form, 'mode') as PackingMode),
      })}
    />
  )
}

export function Catalogue({ onOpen }: { onOpen: (id: TabId) => void }) {
  const articles = useList('article')
  const colours = useList('colour')
  const filter = useListFilters()
  const [mode, setMode] = useState('')
  const [create, setCreate] = useState(false)
  return (
    <>
      <Heading title="Catalogue">
        <Button variant="primary" onClick={() => setCreate(true)}>
          New article
        </Button>
      </Heading>
      <div className={filters}>
        <Field label="Search catalogue">
          <Text
            type="search"
            value={filter.search}
            onChange={(e) => filter.setSearch(e.target.value)}
          />
        </Field>
        <Field label="Packing">
          <Select value={mode} onChange={(e) => setMode(e.target.value)}>
            <option value="">All packing</option>
            <option value="boxed">Boxed</option>
            <option value="loose">Loose</option>
          </Select>
        </Field>
        <StatusSelect value={filter.status} onChange={filter.setStatus} />
        <SortSelect value={filter.sort} onChange={filter.setSort} />
      </div>
      <Load queries={[articles, colours]}>
        {() => {
          const names = new Map<string, string[]>()
          for (const colour of colours.data ?? []) {
            if (colour.archived && filter.status === 'active') continue
            const entries = names.get(colour.articleId) ?? []
            entries.push(colour.name)
            names.set(colour.articleId, entries)
          }
          const visible = (articles.data ?? [])
            .filter(
              (article) =>
                (!mode || article.packingMode === mode) &&
                filter.matches(
                  article.archived,
                  article.articleNumber,
                  article.sizeRange,
                  ...(names.get(article.id) ?? []),
                ),
            )
            .sort(
              (a, b) =>
                filter.compare(a.articleNumber, b.articleNumber) ||
                a.id.localeCompare(b.id),
            )
          if (visible.length === 0)
            return (
              <Message>
                {articles.data?.length
                  ? 'No articles match your filters.'
                  : 'Add an article to start the shoe catalogue.'}
              </Message>
            )
          return (
            <Page
              key={JSON.stringify([
                filter.search,
                filter.status,
                filter.sort,
                mode,
              ])}
              rows={visible}
            >
              {(page) => (
                <div className={grid}>
                  {page.map((article) => (
                    <button
                      type="button"
                      key={article.id}
                      aria-label={`Open article ${article.articleNumber}`}
                      className={cn(
                        panel,
                        'cursor-pointer overflow-hidden text-left hover:border-primary/45',
                      )}
                      onClick={() => onOpen(`article:${article.id}`)}
                    >
                      <Photo
                        id={article.photoId}
                        alt={`Article ${article.articleNumber}`}
                      />
                      <div className="space-y-2 px-3.5 py-3">
                        <div className="flex items-start justify-between gap-2">
                          <span className="font-semibold break-all">
                            {article.articleNumber}
                          </span>
                          <span className="text-xs whitespace-nowrap text-muted-foreground">
                            {article.archived
                              ? 'Archived'
                              : packing[article.packingMode]}
                          </span>
                        </div>
                        <div className="flex flex-wrap justify-between gap-2 text-xs text-muted-foreground">
                          <span>Sizes {article.sizeRange}</span>
                          <span className="tabular-nums">
                            NPR {article.sellingPrice}
                          </span>
                        </div>
                      </div>
                    </button>
                  ))}
                </div>
              )}
            </Page>
          )
        }}
      </Load>
      {create && (
        <ArticleEditor
          onDismiss={() => setCreate(false)}
          onSaved={(article) => onOpen(`article:${article.id}`)}
        />
      )}
    </>
  )
}

export function ArticleDetail({ article }: { article: Article }) {
  const carton = useRecord(article.packing.cartonMaterialId)
  const colours = useList('colour', article.id)
  const [edit, setEdit] = useState(false)
  const [archive, setArchive] = useState<Article | Colour>()
  const [colour, setColour] = useState<{ row?: Colour }>()
  const [showArchived, setShowArchived] = useState(false)
  const rows = (colours.data ?? [])
    .filter((row) => article.archived || showArchived || !row.archived)
    .sort((a, b) => a.name.localeCompare(b.name))

  return (
    <>
      <Heading title={`Article ${article.articleNumber}`}>
        {!article.archived && (
          <div className="flex flex-wrap gap-2">
            <Button variant="outline" onClick={() => setArchive(article)}>
              Archive article
            </Button>
            <Button variant="primary" onClick={() => setEdit(true)}>
              Edit article
            </Button>
          </div>
        )}
        {article.archived && (
          <span className="rounded-md bg-accent px-2.5 py-1 text-sm">
            Archived
          </span>
        )}
      </Heading>
      <div className="mb-7 grid items-start gap-4 md:grid-cols-[minmax(0,18rem)_1fr]">
        <div className={cn(panel, 'overflow-hidden')}>
          <Photo
            id={article.photoId}
            alt={`Article ${article.articleNumber}`}
          />
        </div>
        <Load queries={[carton]}>
          {() => (
            <Details
              entries={[
                ['Size range', article.sizeRange],
                [
                  'Packing',
                  `${packing[article.packingMode]} · ${article.packing.pairsPerCarton} pairs per carton`,
                ],
                ['Production cost per pair', `NPR ${article.productionCost}`],
                ['Selling price per pair', `NPR ${article.sellingPrice}`],
                [
                  'Big carton SKU',
                  carton.data?.kind === 'material' ? carton.data.name : null,
                ],
              ]}
            />
          )}
        </Load>
      </div>
      <Section
        title="Colours"
        action={
          !article.archived && (
            <div className="flex flex-wrap items-center gap-3">
              <label className="flex items-center gap-1.5 text-sm">
                <input
                  type="checkbox"
                  checked={showArchived}
                  onChange={(event) => setShowArchived(event.target.checked)}
                />{' '}
                Show archived colours
              </label>
              <Button variant="outline" onClick={() => setColour({})}>
                New colour
              </Button>
            </div>
          )
        }
      >
        <Load queries={[colours]}>
          {() =>
            rows.length ? (
              <div className={grid}>
                {rows.map((row) => (
                  <article
                    key={row.id}
                    className={cn(panel, 'overflow-hidden')}
                  >
                    <Photo
                      id={row.photoId ?? article.photoId}
                      alt={
                        row.photoId ? row.name : `${row.name} · article photo`
                      }
                    />
                    <div className="space-y-1 p-3">
                      <h3 className="font-semibold">
                        {row.name}
                        {row.archived && (
                          <span className="ml-2 text-xs font-normal text-muted-foreground">
                            {' '}
                            Archived
                          </span>
                        )}
                      </h3>
                      <p className="text-xs text-muted-foreground tabular-nums">
                        NPR {row.productionCost ?? article.productionCost} per
                        pair
                        {row.productionCost === null
                          ? ' · Article default'
                          : ' · Colour cost'}
                      </p>
                      {!row.archived && !article.archived && (
                        <div className="flex gap-1 pt-1">
                          <Button
                            aria-label={`Edit colour ${row.name}`}
                            onClick={() => setColour({ row })}
                          >
                            Edit
                          </Button>
                          <Button
                            aria-label={`Archive colour ${row.name}`}
                            onClick={() => setArchive(row)}
                          >
                            Archive
                          </Button>
                        </div>
                      )}
                    </div>
                  </article>
                ))}
              </div>
            ) : (
              <Message>
                {showArchived || article.archived
                  ? 'No colours have been added.'
                  : 'No active colours.'}
              </Message>
            )
          }
        </Load>
      </Section>
      {edit && (
        <ArticleEditor article={article} onDismiss={() => setEdit(false)} />
      )}
      {colour && (
        <Editor
          title={colour.row ? 'Edit colour' : 'New colour'}
          record={colour.row}
          onDismiss={() => setColour(undefined)}
          readPhoto={readPhoto}
          fields={
            <>
              <Field label="Colour name">
                <Text
                  name="name"
                  data-initial-focus
                  required
                  maxLength={80}
                  defaultValue={colour.row?.name}
                />
              </Field>
              <Field label="Production cost override (NPR per pair)">
                <Text
                  name="cost"
                  inputMode="decimal"
                  pattern={money}
                  maxLength={23}
                  defaultValue={colour.row?.productionCost ?? ''}
                />
              </Field>
              <PhotoFields current={colour.row?.photoId} />
            </>
          }
          read={(form) => ({
            kind: 'colour',
            articleId: article.id,
            name: value(form, 'name'),
            productionCost: optional(form, 'cost'),
          })}
        />
      )}
      {archive && (
        <Archive
          title={
            archive.kind === 'article'
              ? 'Archive article'
              : `Archive colour ${archive.name}`
          }
          record={archive}
          description={
            archive.kind === 'article'
              ? 'The article and its colours will stay in history. The article will leave the active catalogue.'
              : 'The colour will leave the active list and stay in history.'
          }
          onDismiss={() => setArchive(undefined)}
        />
      )}
    </>
  )
}
