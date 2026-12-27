import { useCallback, useRef, useState } from 'react'
import { Button } from '../components/ui/button'
import { DispatchSnapshots } from '../corrections/dispatch-edit'
import {
  CustomerImpact,
  HistoricalStockImpact,
  customerConfirmation,
  dispatchShortages,
  stockConfirmations,
} from '../corrections/impact'
import {
  CustomerInstructionFields,
  EvidenceField,
  advanceAmendments,
  manualReplacements,
} from '../corrections/instructions'
import { useList, useQuery, type RecordOf } from '../master/data'
import {
  money,
  optional,
  requestId,
  useDraftChange,
  value,
} from '../master/editor'
import { Details, Field, Load, Picker, Select, Table, Text } from '../master/ui'
import { accounting } from '../native/accounting'
import {
  dispatch,
  type DispatchLine,
  type DispatchPreview,
} from '../native/dispatch'
import { openingInventory, type Posting } from '../native/opening-inventory'
import { historical, reviewed } from '../native/historical'
import { DatedPostingEditor, exact, npr, whole } from '../opening/posting'

type Article = RecordOf<'article'>
type Colour = RecordOf<'colour'>
type Customer = RecordOf<'customer'>
type Branch = RecordOf<'branch'>

export const sourceLabel = {
  override: 'One-time override',
  customer: 'Customer default',
  catalogue: 'Catalogue default',
  colour: 'Colour default',
}

const labelled = (label: string, archived: boolean) =>
  archived ? `${label} (archived)` : label

function quantity(form: FormData, name: string, label: string) {
  return exact(value(form, name) || '0', 0, label).toString()
}

function override(form: FormData, name: string, label: string) {
  const amount = optional(form, name)
  if (amount !== null) exact(amount, 2, label)
  return amount
}

function LineFields({
  id,
  number,
  customerId,
  articles,
  colours,
  remove,
}: {
  id: number
  number: number
  customerId: string
  articles: Article[]
  colours: Colour[]
  remove?: () => void
}) {
  const [articleId, setArticle] = useState('')
  const [colourId, setColour] = useState('')
  const article = articles.find((row) => row.id === articleId)
  const colour = colours.find((row) => row.id === colourId)
  const stock = useQuery(
    useCallback(
      async () =>
        colourId
          ? ((await openingInventory.finishedBalances([colourId]))[0] ?? null)
          : null,
      [colourId],
    ),
  )
  const prices = useQuery(
    useCallback(
      async () =>
        customerId && colourId ? dispatch.pricing(customerId, colourId) : null,
      [customerId, colourId],
    ),
  )

  return (
    <fieldset className="grid gap-2 rounded-lg border border-border p-3">
      <legend className="px-1 text-sm font-medium">Line {number}</legend>
      <div className="grid gap-2 sm:grid-cols-2">
        <Picker
          label={`Article ${number}`}
          name={`article-${id}`}
          value={articleId}
          options={articles.map((row) => ({
            id: row.id,
            label: labelled(row.articleNumber, row.archived),
          }))}
          required
          onSelect={(next) => {
            if (next !== articleId) setColour('')
            setArticle(next)
          }}
        />
        <Picker
          label={`Colour ${number}`}
          name={`colour-${id}`}
          value={colourId}
          options={colours
            .filter((row) => row.articleId === articleId)
            .map((row) => ({
              id: row.id,
              label: labelled(row.name, row.archived),
            }))}
          required
          disabled={!articleId}
          onSelect={setColour}
        />
      </div>
      {colour && (
        <Load queries={[stock]}>
          {() =>
            stock.data && (
              <p className="text-xs text-muted-foreground">
                Available · {stock.data.packedCartons} packed cartons ·{' '}
                {stock.data.unpackedPairs} unpacked pairs ·{' '}
                {stock.data.sellablePairs} net sellable pairs
                {(article?.archived || colour.archived) && ' · Archived stock'}
              </p>
            )
          }
        </Load>
      )}
      <div className="grid grid-cols-2 items-end gap-2 sm:grid-cols-4">
        <Field
          label={`Full cartons ${number}${article ? ` · ${article.packing.pairsPerCarton} pairs each` : ''}`}
        >
          <Text
            name={`cartons-${id}`}
            inputMode="numeric"
            pattern={whole}
            placeholder="0"
          />
        </Field>
        <Field label={`Additional pairs ${number}`}>
          <Text
            name={`loose-${id}`}
            inputMode="numeric"
            pattern={whole}
            placeholder="0"
          />
        </Field>
        <Field label={`Selling price override ${number} (NPR per pair)`}>
          <Text
            key={`${customerId}:${colourId}`}
            name={`price-${id}`}
            inputMode="decimal"
            pattern={money}
            disabled={!customerId || !colourId}
            placeholder={prices.data?.sellingPricePerPair ?? 'Use default'}
          />
        </Field>
        <Field label={`Estimated cost override ${number} (NPR per pair)`}>
          <Text
            key={colourId}
            name={`cost-${id}`}
            inputMode="decimal"
            pattern={money}
            disabled={!colourId}
            placeholder={prices.data?.estimatedCostPerPair ?? 'Use default'}
          />
        </Field>
      </div>
      {colourId && customerId && (
        <Load queries={[prices]}>
          {() =>
            prices.data && (
              <p className="text-xs text-muted-foreground">
                {sourceLabel[prices.data.priceSource]}{' '}
                {npr(prices.data.sellingPricePerPair)} · Estimated cost{' '}
                {npr(prices.data.estimatedCostPerPair)} (
                {sourceLabel[prices.data.costSource].toLowerCase()})
              </p>
            )
          }
        </Load>
      )}
      {remove && (
        <Button
          className="justify-self-end"
          aria-label={`Remove line ${number}`}
          onClick={remove}
        >
          Remove line
        </Button>
      )}
    </fieldset>
  )
}

function DispatchReview({
  preview,
  customer,
  branch,
  articleName,
  colourName,
}: {
  preview: DispatchPreview
  customer: string
  branch?: string
  articleName: (id: string) => string
  colourName: (id: string) => string
}) {
  const variantNames = new Map(
    preview.lines.map((line) => [
      line.colourId,
      `${articleName(line.articleId)} · ${colourName(line.colourId)}`,
    ]),
  )
  return (
    <>
      <Details
        entries={[
          ['Customer', customer],
          ['Delivery branch', branch ?? 'No delivery branch'],
          ['Total dispatch revenue', npr(preview.totals.revenue)],
          ['Estimated gross margin', npr(preview.totals.estimatedGrossMargin)],
          ['Current outstanding', npr(preview.account.outstanding)],
          ['Resulting outstanding', npr(preview.resultingOutstanding)],
        ]}
      />
      {preview.account.availableAdvance !== '0.00' && (
        <Details
          entries={[
            [
              'Available advance before dispatch',
              npr(preview.account.availableAdvance),
            ],
            ['Advance applied', npr(preview.appliedAdvance)],
            ['Remaining advance', npr(preview.remainingAdvance)],
          ]}
        />
      )}
      <Table
        columns={[
          'Article and colour',
          'Quantity',
          'Price per pair',
          'Estimated cost per pair',
          'Revenue',
        ]}
      >
        {preview.lines.map((line, index) => (
          <tr key={index}>
            <td>{variantNames.get(line.colourId)}</td>
            <td>
              {line.cartons} cartons + {line.loosePairs} pairs ·{' '}
              {line.totals.pairs} pairs
            </td>
            <td>
              {npr(line.sellingPricePerPair)}
              <br />
              {sourceLabel[line.priceSource]}
            </td>
            <td>
              {npr(line.estimatedCostPerPair)}
              <br />
              {sourceLabel[line.costSource]}
            </td>
            <td>{npr(line.totals.revenue)}</td>
          </tr>
        ))}
      </Table>
      <Table
        columns={['Inventory', 'Current stock', 'Requested', 'Resulting stock']}
      >
        {preview.stock.map((stock) => (
          <tr key={stock.colourId}>
            <td>
              {variantNames.get(stock.colourId)}
              {stock.archived && <div>Archived sell-through</div>}
            </td>
            <td>
              {stock.before.packedCartons} cartons +{' '}
              {stock.before.unpackedPairs} loose · {stock.before.sellablePairs}{' '}
              net pairs
            </td>
            <td>
              {stock.requestedCartons} cartons + {stock.requestedLoosePairs}{' '}
              loose · {stock.requestedPairs} pairs
            </td>
            <td>
              {stock.after.packedCartons} cartons + {stock.after.unpackedPairs}{' '}
              loose · {stock.after.sellablePairs} net pairs
              {stock.requiresShortageConfirmation && (
                <div className="font-semibold">
                  Shortage · {stock.addedShortagePairs} new pairs,{' '}
                  {stock.after.shortagePairs} total
                </div>
              )}
            </td>
          </tr>
        ))}
      </Table>
    </>
  )
}

function Lines({
  rows,
  add,
  remove,
  customerId,
  articles,
  colours,
}: {
  rows: number[]
  add: () => void
  remove: (id: number) => void
  customerId: string
  articles: Article[]
  colours: Colour[]
}) {
  const markDirty = useDraftChange()
  const lines = useRef<HTMLDivElement>(null)
  return (
    <div ref={lines} className="grid gap-3">
      {rows.map((id, index) => (
        <LineFields
          key={id}
          id={id}
          number={index + 1}
          customerId={customerId}
          articles={articles}
          colours={colours}
          remove={
            rows.length > 1
              ? () => {
                  markDirty()
                  remove(id)
                  requestAnimationFrame(() =>
                    lines.current
                      ?.querySelector<HTMLButtonElement>('[data-add-line]')
                      ?.focus(),
                  )
                }
              : undefined
          }
        />
      ))}
      <Button
        data-add-line
        variant="outline"
        className="justify-self-start"
        onClick={() => {
          markDirty()
          add()
          requestAnimationFrame(() =>
            Array.from(
              lines.current?.querySelectorAll<HTMLInputElement>(
                'fieldset input[role="combobox"]',
              ) ?? [],
            )
              .at(-2)
              ?.focus(),
          )
        }}
      >
        Add dispatch line
      </Button>
    </div>
  )
}

export function DispatchEditor({
  customers,
  articles,
  colours,
  onDismiss,
  onPosted,
  historicalEntry = false,
}: {
  customers: Customer[]
  articles: Article[]
  colours: Colour[]
  onDismiss: () => void
  onPosted: (posting: Posting) => void
  historicalEntry?: boolean
}) {
  const [customerId, setCustomer] = useState('')
  const advance = useQuery(
    useCallback(
      async () =>
        customerId
          ? (await accounting.customer(customerId)).availableAdvance
          : null,
      [customerId],
    ),
  )
  const branches = useList('branch', customerId || undefined, false)
  const activeBranches: Branch[] =
    customerId && branches.data
      ? branches.data.filter((row) => row.customerId === customerId)
      : []
  const [rows, setRows] = useState([1])
  const [historicalId] = useState(() => (historicalEntry ? requestId() : ''))
  const next = useRef(2)

  return (
    <DatedPostingEditor
      title={historicalEntry ? 'Record historical dispatch' : 'New dispatch'}
      className="dispatch-dialog"
      onDismiss={onDismiss}
      onPosted={onPosted}
      fields={
        <>
          <div className="grid gap-2 sm:grid-cols-2">
            <Picker
              initialFocus
              label="Dispatch customer"
              name="customer"
              value={customerId}
              onSelect={setCustomer}
              required
              options={customers.map((row) => ({
                id: row.id,
                label: `${row.name} · ${row.pan}`,
              }))}
            />
            {customerId && (
              <Load queries={[branches]}>
                {() =>
                  activeBranches.length > 0 && (
                    <Field label="Delivery branch">
                      <Select key={customerId} name="branch">
                        <option value="">No delivery branch</option>
                        {activeBranches.map((row) => (
                          <option key={row.id} value={row.id}>
                            {row.name}
                          </option>
                        ))}
                      </Select>
                    </Field>
                  )
                }
              </Load>
            )}
          </div>
          {advance.data && advance.data !== '0.00' && (
            <Field label="Advance to apply (NPR, optional)">
              <Text
                name="advanceOverride"
                pattern={money}
                inputMode="decimal"
                placeholder="Automatic. Enter 0 to keep the advance."
              />
            </Field>
          )}
          <Lines
            rows={rows}
            add={() => {
              const id = next.current++
              setRows((current) => [...current, id])
            }}
            remove={(id) =>
              setRows((current) => current.filter((row) => row !== id))
            }
            customerId={customerId}
            articles={articles}
            colours={colours}
          />
          {historicalEntry && (
            <>
              <EvidenceField label="Historical shipment and price evidence" />
              <p className="text-sm">
                Enter the documented selling price and estimated cost for each
                line.
              </p>
              {customerId && (
                <CustomerInstructionFields
                  customerId={customerId}
                  additionalObligation={{
                    id: historicalId,
                    reference: 'New historical dispatch',
                  }}
                />
              )}
            </>
          )}
        </>
      }
      prepare={async (form, businessDate, allowBackdate) => {
        const customerId = value(form, 'customer')
        if (!customerId) throw new Error('Select a customer.')
        const branchId = optional(form, 'branch')
        const lines: DispatchLine[] = rows.map((id, index) => {
          const articleId = value(form, `article-${id}`)
          const colourId = value(form, `colour-${id}`)
          if (!articleId || !colourId)
            throw new Error(
              `Select the article and colour for line ${index + 1}.`,
            )
          return {
            articleId,
            colourId,
            cartons: quantity(form, `cartons-${id}`, 'carton quantity'),
            loosePairs: quantity(form, `loose-${id}`, 'pair quantity'),
            sellingPriceOverride: override(
              form,
              `price-${id}`,
              'selling price',
            ),
            estimatedCostOverride: override(
              form,
              `cost-${id}`,
              'estimated cost',
            ),
          }
        })
        const advanceOverride = override(
          form,
          'advanceOverride',
          'advance amount',
        )
        const draft = {
          businessDate,
          customerId,
          branchId,
          lines,
          ...(advanceOverride !== null && { advanceOverride }),
        }
        if (historicalEntry) {
          const history = {
            dispatchId: historicalId,
            dispatch: draft,
            evidence: value(form, 'evidence'),
            manualReplacements: manualReplacements(form),
            advanceAmendments: advanceAmendments(form),
          }
          const result = await historical.historicalDispatch.preview(history)
          const id = requestId()
          return {
            summary: (
              <>
                <Details
                  entries={[
                    ['Dispatch reference', result.reference],
                    ['Dispatch revenue', npr(result.totals.revenue)],
                    ['Pairs', result.totals.pairs],
                    ['Estimated cost', npr(result.totals.estimatedCost)],
                  ]}
                />
                <DispatchSnapshots lines={result.lines} />
                <CustomerImpact
                  plan={result.accounting}
                  customerId={customerId}
                />
                <HistoricalStockImpact
                  stock={result.stock}
                  target={result.dispatchStock}
                />
              </>
            ),
            confirmations: [
              ...customerConfirmation(result.accounting),
              ...stockConfirmations(result.stock, result.stockShortages),
              ...(result.requiresArchiveConfirmation
                ? ['Confirm dispatch of the recorded archived stock.']
                : []),
            ],
            commit: () =>
              historical.historicalDispatch.commit({
                ...reviewed(result, id, history),
                confirmed: true,
                allowArchivedStock: result.requiresArchiveConfirmation,
                stockShortages: result.stockShortages,
                cartonShortages: result.stock.shortages,
                historicalDispatchShortages: dispatchShortages(result.stock),
                manualMaterialShortages:
                  result.stock.manualMaterialShortages ?? [],
                manualReceipts: result.accounting.affectedManualReceipts,
                advanceDispatches: result.accounting.approvedAdvanceChanges.map(
                  (row) => row.dispatchId,
                ),
              }),
          }
        }
        const preview = await dispatch.preview(draft)
        const archived = preview.stock.some((row) => row.archived)
        const shortage = preview.stock.some(
          (row) => row.requiresShortageConfirmation,
        )
        const warning = [
          archived && 'archived sell-through',
          shortage && 'the stock shortage',
        ]
          .filter(Boolean)
          .join(' and ')
        const id = requestId()
        return {
          summary: (
            <DispatchReview
              preview={preview}
              customer={
                customers.find((row) => row.id === customerId)?.name ??
                customerId
              }
              branch={activeBranches.find((row) => row.id === branchId)?.name}
              articleName={(id) =>
                articles.find((row) => row.id === id)?.articleNumber ?? id
              }
              colourName={(id) =>
                colours.find((row) => row.id === id)?.name ?? id
              }
            />
          ),
          confirmation: warning ? `I confirm ${warning}.` : undefined,
          confirmationError:
            'Confirm the dispatch stock warnings before posting.',
          commit: (confirmed: boolean) =>
            dispatch.write({
              requestId: id,
              expectedDataRevision: preview.dataRevision,
              allowBackdate,
              allowArchivedStock: confirmed && archived,
              allowStockShortage: confirmed && shortage,
              draft,
            }),
        }
      }}
    />
  )
}
