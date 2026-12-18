import { useState } from 'react'
import { Button } from '../components/ui/button'
import { type RecordOf, recordLabel } from '../master/data'
import { requestId, useDraftChange, value } from '../master/editor'
import { Field, Picker, Table, Text, panel } from '../master/ui'
import type { StockItem, StockQuantity } from '../native/opening-inventory'
import {
  production,
  type Department,
  type ProductionDraft,
  type ProductionLine,
  type ProductionPreview,
  type ProductionRecord,
} from '../native/production'
import { DatedPostingEditor, exact, whole } from '../opening/posting'

export type ProductionChoices = {
  articles: RecordOf<'article'>[]
  colours: RecordOf<'colour'>[]
  materials: RecordOf<'material'>[]
}
export type ProductionEdit =
  | { operation: 'post' }
  | { operation: 'edit' | 'void'; record: ProductionRecord }

export function productionNames(choices: ProductionChoices) {
  return {
    articles: new Map(
      choices.articles.map((item) => [item.id, recordLabel(item)]),
    ),
    colours: new Map(choices.colours.map((item) => [item.id, item.name])),
    materials: new Map(choices.materials.map((item) => [item.id, item.name])),
  }
}
export type ProductionNames = ReturnType<typeof productionNames>

function VariantFields({
  line,
  choices,
  index,
  onChange,
}: {
  line: ProductionLine
  choices: ProductionChoices
  index: number
  onChange: (line: ProductionLine) => void
}) {
  return (
    <>
      <Picker
        label={`Article ${index}`}
        name={`article-${index}`}
        value={line.articleId}
        options={choices.articles.map((item) => ({
          id: item.id,
          label: recordLabel(item) + (item.archived ? ' (archived)' : ''),
        }))}
        onSelect={(articleId) => {
          if (articleId !== line.articleId)
            onChange({ ...line, articleId, colourId: '' })
        }}
      />
      <Picker
        key={line.articleId}
        label={`Colour ${index}`}
        name={`colour-${index}`}
        value={line.colourId}
        disabled={!line.articleId}
        options={choices.colours
          .filter((item) => item.articleId === line.articleId)
          .map((item) => ({
            id: item.id,
            label: item.name + (item.archived ? ' (archived)' : ''),
          }))}
        onSelect={(colourId) => onChange({ ...line, colourId })}
      />
      <Field label={`Pairs ${index}`}>
        <Text
          value={line.pairs}
          inputMode="numeric"
          pattern={whole}
          required
          onChange={(event) => onChange({ ...line, pairs: event.target.value })}
        />
      </Field>
    </>
  )
}

function LineFields({
  lines,
  choices,
  onChange,
  onAdd,
  onRemove,
}: {
  lines: (ProductionLine & { key: string })[]
  choices: ProductionChoices
  onChange: (key: string, line: ProductionLine) => void
  onAdd: () => void
  onRemove: (key: string) => void
}) {
  const markDirty = useDraftChange()
  return (
    <>
      {lines.map(({ key, ...line }, index) => (
        <div
          key={key}
          className={`${panel} grid items-end gap-3 p-3 sm:grid-cols-[2fr_2fr_1fr_auto]`}
        >
          <VariantFields
            line={line}
            choices={choices}
            index={index + 1}
            onChange={(next) => onChange(key, next)}
          />
          <Button
            variant="outline"
            aria-label={`Remove line ${index + 1}`}
            disabled={lines.length === 1}
            onClick={() => {
              markDirty()
              onRemove(key)
            }}
          >
            Remove
          </Button>
        </div>
      ))}
      <div>
        <Button
          variant="outline"
          onClick={() => {
            markDirty()
            onAdd()
          }}
        >
          Add production line
        </Button>
      </div>
    </>
  )
}

function stockName(item: StockItem, names: ProductionNames) {
  return item.kind === 'material'
    ? (names.materials.get(item.materialId) ?? 'Big cartons')
    : `${names.articles.get(item.articleId) ?? 'Article'} · ${names.colours.get(item.colourId) ?? 'Colour'}`
}

function stockText(item: StockItem, quantity: StockQuantity) {
  if (item.kind === 'finished' && quantity.kind === 'finished') {
    const carton = BigInt(item.packing.pairsPerCarton)
    return `${BigInt(quantity.packedPairs) / carton} packed cartons · ${quantity.unpackedPairs} unpacked pairs`
  }
  return quantity.kind === 'material' ? `${quantity.quantity} cartons` : '—'
}

function Review({
  preview,
  names,
  operation,
  lines,
}: {
  preview: ProductionPreview
  names: ProductionNames
  operation: ProductionEdit['operation']
  lines: ProductionLine[]
}) {
  const stock = preview.stock
  return (
    <>
      <p className="font-medium">
        {operation === 'void'
          ? 'Void this daily production record'
          : `Daily production · ${preview.totalPairs} pairs`}
      </p>
      <ul
        className="list-disc space-y-1 pl-5 text-sm"
        aria-label="Production lines being reviewed"
      >
        {lines.map((line, index) => (
          <li key={index}>
            {`${names.articles.get(line.articleId) ?? 'Article'} · ${names.colours.get(line.colourId) ?? 'Colour'} · ${line.pairs} pairs`}
          </li>
        ))}
      </ul>
      {preview.settlementWarning && (
        <div
          role="alert"
          className="rounded-md border border-border bg-accent p-3 text-sm"
        >
          <strong>Settled production</strong>
          <p>
            {preview.settlementWarning.settlement.source.posting.reference}{' '}
            covers {preview.settlementWarning.coveredPairs} pairs on{' '}
            {preview.settlementWarning.coveredProductionDate.bs} BS (
            {preview.settlementWarning.coveredProductionDate.ad} AD).
          </p>
          <p>
            {operation === 'void'
              ? 'Voiding removes this record from current production totals.'
              : 'The edited record will require explicit settlement coverage.'}{' '}
            The original coverage and cash payment history are retained.
          </p>
        </div>
      )}
      {stock && (
        <>
          {stock.shortages.length > 0 && (
            <div
              role="alert"
              className="rounded-md border border-border bg-accent p-3 text-sm"
            >
              <strong>Carton shortage</strong>
              <ul className="mt-1 list-disc pl-5">
                {stock.shortages.map((row) => (
                  <li key={`${row.reference}-${row.materialId}`}>
                    {names.materials.get(row.materialId) ?? 'Big cartons'} ·{' '}
                    {row.reference} ({row.businessDate} AD) · use{' '}
                    {row.cartonsUsed} · balance {row.resultingQuantity}
                  </li>
                ))}
              </ul>
            </div>
          )}
          {stock.balances.length > 0 && (
            <Table columns={['Stock', 'Current balance', 'Resulting balance']}>
              {stock.balances.map((row) => (
                <tr
                  key={
                    row.item.kind === 'material'
                      ? row.item.materialId
                      : row.item.colourId
                  }
                >
                  <td>{stockName(row.item, names)}</td>
                  <td>{stockText(row.item, row.before)}</td>
                  <td>
                    {stockText(row.item, row.after)}
                    {row.belowMinimum && (
                      <div className="text-xs font-medium">
                        Below recommended minimum
                      </div>
                    )}
                  </td>
                </tr>
              ))}
            </Table>
          )}
          {stock.movements.length > 0 && (
            <details>
              <summary className="cursor-pointer text-sm font-medium">
                Production and carton movements
              </summary>
              <Table
                columns={[
                  'Reference and date (AD)',
                  'Stock',
                  'Previous movement',
                  'Proposed movement',
                ]}
              >
                {stock.movements.map((row) => (
                  <tr
                    key={`${row.eventId}-${row.businessDate}-${row.item.kind === 'material' ? row.item.materialId : row.item.colourId}`}
                  >
                    <td>
                      {row.reference} · {row.businessDate}
                    </td>
                    <td>{stockName(row.item, names)}</td>
                    <td>{stockText(row.item, row.before)}</td>
                    <td>{stockText(row.item, row.after)}</td>
                  </tr>
                ))}
              </Table>
            </details>
          )}
        </>
      )}
    </>
  )
}

const blankLine = () => ({
  key: requestId(),
  articleId: '',
  colourId: '',
  pairs: '',
})
export function ProductionEditor({
  department,
  edit,
  choices,
  onDismiss,
  onPosted,
}: {
  department: Department
  edit: ProductionEdit
  choices: ProductionChoices
  onDismiss: () => void
  onPosted: (reference: string) => void
}) {
  const previous = edit.operation === 'post' ? undefined : edit.record
  const [lines, setLines] = useState(
    () =>
      previous?.lines.map((line) => ({
        key: requestId(),
        articleId: line.articleId,
        colourId: line.colourId,
        pairs: line.pairs,
      })) ?? [blankLine()],
  )
  const eligible = {
    ...choices,
    articles: choices.articles.filter(
      (item) =>
        !item.archived ||
        previous?.lines.some((line) => line.articleId === item.id),
    ),
    colours: choices.colours.filter((item) => {
      const article = choices.articles.find(
        (article) => article.id === item.articleId,
      )
      return (
        (!item.archived && article && !article.archived) ||
        previous?.lines.some((line) => line.colourId === item.id)
      )
    }),
  }
  const total = lines.reduce(
    (sum, line) =>
      sum + (/^[0-9]+$/.test(line.pairs) ? BigInt(line.pairs) : 0n),
    0n,
  )
  const departmentName = department === 'shoe' ? 'shoe' : 'upper'
  const operation = edit.operation
  return (
    <DatedPostingEditor
      title={`${operation === 'post' ? 'Record' : operation === 'edit' ? 'Edit' : 'Void'} ${departmentName} production`}
      initialDate={previous?.source.businessDate}
      fixedDate={operation === 'void'}
      onDismiss={onDismiss}
      onPosted={(result) => onPosted(result.reference)}
      fields={
        <>
          {operation !== 'void' && (
            <>
              <div className="grid items-end gap-3 sm:grid-cols-2">
                <Field label="Daily total pairs (optional)">
                  <Text name="total" inputMode="numeric" pattern={whole} />
                </Field>
                <p className="pb-2 text-sm tabular-nums">
                  Line total · {total.toString()} pairs
                </p>
              </div>
              <LineFields
                lines={lines}
                choices={eligible}
                onChange={(key, line) =>
                  setLines((rows) =>
                    rows.map((row) =>
                      row.key === key ? { key, ...line } : row,
                    ),
                  )
                }
                onAdd={() => setLines((rows) => [...rows, blankLine()])}
                onRemove={(key) =>
                  setLines((rows) => rows.filter((row) => row.key !== key))
                }
              />
            </>
          )}
          {previous && (
            <Field label="Correction reason">
              <Text name="reason" required maxLength={500} />
            </Field>
          )}
        </>
      }
      prepare={async (form, businessDate, allowBackdate) => {
        const correction = previous && {
          eventId: previous.source.posting.eventId,
          expectedRevision: previous.source.eventRevision,
          reason: value(form, 'reason'),
        }
        let change: ProductionDraft['change']
        if (operation === 'void' && correction)
          change = { operation, ...correction }
        else {
          const quantities = lines.map(
            ({ articleId, colourId, pairs }, index) => {
              if (!articleId || !colourId)
                throw new Error(
                  `Select an article and colour for line ${index + 1}.`,
                )
              const quantity = exact(
                pairs,
                0,
                `pair quantity on line ${index + 1}`,
              )
              if (quantity === 0n)
                throw new Error(`Enter positive pairs on line ${index + 1}.`)
              return { articleId, colourId, pairs: quantity.toString() }
            },
          )
          const declared = value(form, 'total')
          const totalPairs = declared
            ? exact(declared, 0, 'daily total').toString()
            : null
          if (totalPairs !== null && BigInt(totalPairs) !== total)
            throw new Error('The daily total must equal the line total.')
          change =
            operation === 'edit' && correction
              ? { operation, ...correction, totalPairs, lines: quantities }
              : { operation: 'post', totalPairs, lines: quantities }
        }
        const draft = { businessDate, department, change }
        const preview = await production.preview(draft)
        const request = {
          requestId: requestId(),
          expectedDataRevision: preview.dataRevision,
          allowBackdate,
          draft,
        }
        const shortage = Boolean(preview.stock?.shortages.length)
        const settled = Boolean(preview.settlementWarning)
        return {
          summary: (
            <Review
              preview={preview}
              names={productionNames(choices)}
              operation={operation}
              lines={
                change.operation === 'void'
                  ? (previous?.lines ?? [])
                  : change.lines
              }
            />
          ),
          confirmation: settled
            ? shortage
              ? 'I confirm the settlement change and negative carton stock.'
              : 'I confirm the change to settlement coverage.'
            : shortage
              ? 'I confirm posting with negative carton stock.'
              : undefined,
          confirmationError: settled
            ? 'Confirm the settlement change before posting.'
            : undefined,
          commit: (confirmed) =>
            production.write({
              ...request,
              allowCartonShortage: shortage && confirmed,
              ...(settled && { confirmSettledCorrection: confirmed }),
            }),
        }
      }}
    />
  )
}
