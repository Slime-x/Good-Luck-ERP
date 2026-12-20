import { ConsumptionEditor } from '../suppliers/consumption'
import { MovementHistory, StockAdjustment } from './stock-adjustment'
import { useCallback, useState } from 'react'
import { Button } from '../components/ui/button'
import { useList, useQuery, type RecordOf } from '../master/data'
import { requestId, useDraftChange } from '../master/editor'
import { Details, Load, Message, Section, Table, panel } from '../master/ui'
import {
  openingInventory,
  type InventoryState,
  type OpeningLine,
} from '../native/opening-inventory'
import { exact, npr, PostingEditor } from './posting'
import type { TabId } from '../workspace/record-tabs'
import {
  materialText,
  readCost,
  readCount,
  StockFields,
  stockId,
  StockPicker,
  stockLabel,
  stockTarget,
  type StockChoices,
  type StockKind,
  type StockSelection,
} from './stock-fields'

export function StockWorkspace({
  kind,
  article,
  material,
  onOpen,
}: {
  kind: StockKind
  material?: RecordOf<'material'>
  article?: RecordOf<'article'>
  onOpen?: (tab: TabId) => void
}) {
  const articles = useList('article')
  const colours = useList('colour', article?.id)
  const materials = useList('material')
  const units = useList('unit')
  const [selection, setSelection] = useState<StockSelection>()
  const [opening, setOpening] = useState(false)
  const [notice, setNotice] = useState('')
  return (
    <Section
      title={
        article
          ? 'Stock counts and movements'
          : kind === 'finished'
            ? 'Finished stock'
            : 'Material stock'
      }
      action={
        !article?.archived && (
          <Button
            variant="primary"
            onClick={() => {
              setNotice('')
              setOpening(true)
            }}
          >
            Enter opening stock
          </Button>
        )
      }
    >
      {notice && (
        <p role="status" className="text-sm">
          {notice}
        </p>
      )}
      <Load
        queries={kind === 'finished' ? [articles, colours] : [materials, units]}
      >
        {() => {
          const choices = {
            articles: article ? [article] : (articles.data ?? []),
            colours: colours.data ?? [],
            materials: materials.data ?? [],
            units: units.data ?? [],
          }
          const active = {
            articles: choices.articles.filter((row) => !row.archived),
            colours: choices.colours.filter((row) => !row.archived),
            materials: choices.materials.filter((row) => !row.archived),
            units: choices.units,
          }
          const current: StockSelection | undefined = material
            ? {
                kind: 'material',
                material,
                unitName:
                  choices.units.find((unit) => unit.id === material.unitId)
                    ?.name ?? material.unitId,
              }
            : selection
          return (
            <div className="space-y-4">
              {!material && (
                <StockPicker
                  kind={kind}
                  choices={choices}
                  fixedArticle={article}
                  selection={selection}
                  onSelect={setSelection}
                />
              )}
              {current ? (
                <StockDetail
                  key={stockId(current)}
                  selection={current}
                  showSummary={!article}
                  onOpen={onOpen}
                />
              ) : (
                <Message>
                  {kind === 'finished'
                    ? article
                      ? 'Select a colour to review its movements or record a count.'
                      : 'Select an article and colour to view stock.'
                    : 'Select a material to view its stock and minimum.'}
                </Message>
              )}
              {opening && (
                <OpeningStockEditor
                  kind={kind}
                  choices={active}
                  initial={current}
                  onDismiss={() => setOpening(false)}
                  onPosted={(reference, item) => {
                    setSelection(item)
                    setNotice(`Opening stock saved · ${reference}`)
                  }}
                />
              )}
            </div>
          )
        }}
      </Load>
    </Section>
  )
}

function StockDetail({
  selection,
  showSummary,
  onOpen,
}: {
  selection: StockSelection
  showSummary: boolean
  onOpen?: (tab: TabId) => void
}) {
  const query = useQuery(
    useCallback(
      () => openingInventory.stock({ target: stockTarget(selection) }),
      [selection],
    ),
  )
  const [editing, setEditing] = useState<{
    state: InventoryState
    prior?: InventoryState['history'][number]
  }>()
  const [notice, setNotice] = useState('')
  const [using, setUsing] = useState(false)
  return (
    <Load queries={[query]}>
      {() => {
        const state = query.data
        if (!state) return null
        const prior = state.history.find(
          (row) =>
            (row.kind === 'opening' || row.kind === 'openingCorrection') &&
            row.effectiveDelta !== null,
        )
        return (
          <div className="space-y-4">
            {showSummary && (
              <StockSummary state={state} selection={selection} />
            )}
            <div className="flex flex-wrap gap-2">
              <Button
                variant="outline"
                onClick={() => {
                  setNotice('')
                  setEditing({ state })
                }}
              >
                Record physical count
              </Button>
              {selection.kind === 'material' &&
                !selection.material.archived &&
                onOpen && (
                  <Button variant="outline" onClick={() => setUsing(true)}>
                    Record material use
                  </Button>
                )}
              {prior && (
                <Button
                  variant="outline"
                  onClick={() => {
                    setNotice('')
                    setEditing({ state, prior })
                  }}
                >
                  Correct opening stock
                </Button>
              )}
            </div>
            {notice && (
              <p role="status" className="text-sm">
                {notice}
              </p>
            )}
            <MovementHistory
              state={state}
              selection={selection}
              onOpen={onOpen}
            />
            {using && selection.kind === 'material' && (
              <ConsumptionEditor
                material={selection.material}
                onDismiss={() => setUsing(false)}
                onPosted={({ eventId }) => onOpen?.(`consumption:${eventId}`)}
              />
            )}
            {editing && (
              <StockAdjustment
                selection={selection}
                state={editing.state}
                prior={editing.prior}
                onDismiss={() => setEditing(undefined)}
                onPosted={(reference) =>
                  setNotice(`Stock adjustment saved · ${reference}`)
                }
              />
            )}
          </div>
        )
      }}
    </Load>
  )
}

function StockSummary({
  state,
  selection,
}: {
  state: InventoryState
  selection: StockSelection
}) {
  const { item, quantity } = state
  if (
    item.kind === 'material' &&
    quantity.kind === 'material' &&
    selection.kind === 'material'
  ) {
    const balance = exact(quantity.quantity, 6, 'stock', true)
    const low = balance < exact(item.minimumStock, 6, 'minimum stock')
    return (
      <Details
        entries={[
          ['Current stock', `${quantity.quantity} ${selection.unitName}`],
          ...(balance < 0n
            ? [
                [
                  selection.material.cartonMode
                    ? 'Carton shortage'
                    : 'Stock shortage',
                  `${materialText(-balance)} ${selection.unitName}`,
                ] as [string, string],
              ]
            : []),
          ['Recommended minimum', `${item.minimumStock} ${selection.unitName}`],
          [
            'Stock level',
            low
              ? 'Below recommended minimum'
              : 'At or above recommended minimum',
          ],
        ]}
      />
    )
  }
  if (quantity.kind === 'finished') {
    return (
      <Details
        entries={[
          [
            'Packed cartons',
            `${state.packedCartons} cartons · ${quantity.packedPairs} pairs`,
          ],
          ['Unpacked sellable pairs', quantity.unpackedPairs],
          ['Total sellable pairs', state.sellablePairs],
          ['Damaged pairs', quantity.damagedPairs],
          ...(quantity.shortagePairs
            ? [['Shortage pairs', quantity.shortagePairs] as [string, string]]
            : []),
          [
            'Total physical pairs',
            (
              BigInt(quantity.packedPairs) +
              BigInt(quantity.unpackedPairs) +
              BigInt(quantity.damagedPairs)
            ).toString(),
          ],
        ]}
      />
    )
  }
  return null
}

type DraftLine = { key: string; selection?: StockSelection }

function BatchFields({
  kind,
  choices,
  drafts,
  onChange,
}: {
  kind: StockKind
  choices: StockChoices
  drafts: DraftLine[]
  onChange: (drafts: DraftLine[]) => void
}) {
  const markDirty = useDraftChange()
  return (
    <div className="space-y-3">
      {drafts.map(({ key, selection }, index) => (
        <fieldset key={key} className={`${panel} grid min-w-0 gap-3 p-3`}>
          <legend className="px-1 text-sm font-medium">
            Stock line {index + 1}
          </legend>
          <StockPicker
            kind={kind}
            choices={choices}
            selection={selection}
            onSelect={(item) =>
              onChange(
                drafts.map((line) =>
                  line.key === key ? { key, selection: item } : line,
                ),
              )
            }
          />
          {selection && (
            <StockFields
              key={stockId(selection)}
              selection={selection}
              prefix={key}
              historicalCost
            />
          )}
          {drafts.length > 1 && (
            <div>
              <Button
                variant="outline"
                onClick={() => {
                  markDirty()
                  onChange(drafts.filter((line) => line.key !== key))
                }}
              >
                Remove line {index + 1}
              </Button>
            </div>
          )}
        </fieldset>
      ))}
      <Button
        variant="outline"
        disabled={drafts.length >= 1000}
        onClick={() => {
          markDirty()
          onChange([...drafts, { key: requestId() }])
        }}
      >
        Add stock line
      </Button>
    </div>
  )
}

export function OpeningStockEditor({
  kind,
  choices,
  initial,
  onDismiss,
  onPosted,
}: {
  kind: StockKind
  choices: StockChoices
  initial?: StockSelection
  onDismiss: () => void
  onPosted: (reference: string, selection: StockSelection) => void
}) {
  const [drafts, setDrafts] = useState<DraftLine[]>(() => [
    {
      key: 'first',
      selection:
        initial &&
        (initial.kind === 'finished'
          ? choices.articles.some((row) => row.id === initial.article.id) &&
            choices.colours.some((row) => row.id === initial.colour.id)
          : choices.materials.some((row) => row.id === initial.material.id))
          ? initial
          : undefined,
    },
  ])
  return (
    <PostingEditor
      title="Enter opening stock"
      onDismiss={onDismiss}
      fields={
        <BatchFields
          kind={kind}
          choices={choices}
          drafts={drafts}
          onChange={setDrafts}
        />
      }
      onPosted={(posted) => {
        const item = drafts[0]?.selection
        if (item) onPosted(posted.reference, item)
      }}
      prepare={async (form) => {
        const seen = new Set<string>()
        const entries = drafts.map(({ key, selection }) => {
          if (!selection)
            throw new Error('Select a master item for every opening line.')
          const id = stockId(selection)
          if (seen.has(id))
            throw new Error(
              `${stockLabel(selection)} appears more than once in the batch.`,
            )
          seen.add(id)
          const count = readCount(form, selection, key)
          const line = {
            kind: 'stock',
            count,
            historicalCostPerPair: readCost(form, key),
          } satisfies OpeningLine
          return { selection, line }
        })
        for (const { selection } of entries) {
          const stock = await openingInventory.stock({
            target: stockTarget(selection),
          })
          if (stock.history.some((movement) => movement.kind === 'opening')) {
            throw new Error(
              `${stockLabel(selection)} already has an opening entry.`,
            )
          }
        }
        return {
          change: { operation: 'open', lines: entries.map(({ line }) => line) },
          summary: <OpeningTotals entries={entries} kind={kind} />,
        }
      }}
    />
  )
}

function OpeningTotals({
  entries,
  kind,
}: {
  entries: {
    selection: StockSelection
    line: Extract<OpeningLine, { kind: 'stock' }>
  }[]
  kind: StockKind
}) {
  let sellable = 0n
  let damaged = 0n
  let boxed = 0n
  let loose = 0n
  const units = new Map<string, { name: string; total: bigint }>()
  const rows = entries.map(
    ({ selection, line: { count, historicalCostPerPair } }) => {
      if (selection.kind === 'finished' && count.kind === 'finished') {
        const cartons = BigInt(count.packedCartons)
        const total =
          cartons * BigInt(selection.article.packing.pairsPerCarton) +
          BigInt(count.unpackedPairs)
        sellable += total
        damaged += BigInt(count.damagedPairs)
        if (selection.article.packingMode === 'boxed') boxed += cartons
        else loose += cartons
        return [
          count.packedCartons,
          count.unpackedPairs,
          total.toString(),
          count.damagedPairs,
          historicalCostPerPair == null
            ? 'Unknown'
            : npr(historicalCostPerPair),
        ]
      }
      if (selection.kind === 'material' && count.kind === 'material') {
        const previous = units.get(count.unitId)?.total ?? 0n
        units.set(count.unitId, {
          name: selection.unitName,
          total: previous + exact(count.quantity, 6, 'quantity'),
        })
        return [`${count.quantity} ${selection.unitName}`]
      }
      return []
    },
  )
  return (
    <>
      <Table
        columns={
          kind === 'finished'
            ? [
                'Item',
                'Packed cartons',
                'Unpacked pairs',
                'Sellable pairs',
                'Damaged pairs',
                'Cost per pair',
              ]
            : ['Material', 'Quantity']
        }
      >
        {entries.map(({ selection }, index) => (
          <tr key={stockId(selection)}>
            <td>{stockLabel(selection)}</td>
            {rows[index]?.map((cell, col) => (
              <td key={col}>{cell}</td>
            ))}
          </tr>
        ))}
      </Table>
      <Details
        entries={
          kind === 'finished'
            ? [
                ['Boxed cartons', boxed.toString()],
                ['Loose-mode cartons', loose.toString()],
                ['Sellable pairs', sellable.toString()],
                ['Damaged pairs', damaged.toString()],
                ['Total physical pairs', (sellable + damaged).toString()],
              ]
            : [...units.values()].map(({ name, total }) => [
                `Total (${name})`,
                materialText(total),
              ])
        }
      />
    </>
  )
}
