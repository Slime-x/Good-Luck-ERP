import { useState } from 'react'
import { type RecordOf } from '../master/data'
import {
  money,
  optional,
  quantity as decimalQuantity,
  value,
} from '../master/editor'
import { Field, Picker, Text } from '../master/ui'
import {
  type InventoryTarget,
  type StockCount,
} from '../native/opening-inventory'
import { exact, whole } from './posting'

export type StockSelection =
  | {
      kind: 'finished'
      article: RecordOf<'article'>
      colour: RecordOf<'colour'>
    }
  | { kind: 'material'; material: RecordOf<'material'>; unitName: string }

export type StockKind = StockSelection['kind']

export type StockChoices = {
  articles: RecordOf<'article'>[]
  colours: RecordOf<'colour'>[]
  materials: RecordOf<'material'>[]
  units: RecordOf<'unit'>[]
}

export function stockTarget(selection: StockSelection): InventoryTarget {
  return selection.kind === 'finished'
    ? { kind: 'finished', colourId: selection.colour.id }
    : { kind: 'material', materialId: selection.material.id }
}

export function stockId(selection: StockSelection) {
  return selection.kind === 'finished'
    ? selection.colour.id
    : selection.material.id
}

export function stockLabel(selection: StockSelection) {
  return selection.kind === 'finished'
    ? `Article ${selection.article.articleNumber} · ${selection.colour.name}`
    : selection.material.name
}

export function StockPicker({
  kind,
  choices,
  selection,
  fixedArticle,
  onSelect,
}: {
  kind: StockKind
  choices: StockChoices
  selection?: StockSelection
  fixedArticle?: RecordOf<'article'>
  onSelect: (selection: StockSelection | undefined) => void
}) {
  const [pickedArticleId, setArticleId] = useState(
    selection?.kind === 'finished' ? selection.article.id : '',
  )
  const articleId =
    fixedArticle?.id ??
    (selection?.kind === 'finished' ? selection.article.id : pickedArticleId)
  const article = choices.articles.find((row) => row.id === articleId)
  const option = (id: string, label: string, archived: boolean) => ({
    id,
    label: archived ? `${label} (archived)` : label,
  })
  return kind === 'finished' ? (
    <div className="grid gap-3 sm:grid-cols-2">
      {!fixedArticle && (
        <Picker
          label="Article"
          name="article"
          value={articleId}
          options={choices.articles.map((row) =>
            option(row.id, `Article ${row.articleNumber}`, row.archived),
          )}
          onSelect={(id) => {
            if (id !== articleId) {
              setArticleId(id)
              onSelect(undefined)
            }
          }}
        />
      )}
      <Picker
        key={articleId}
        label="Colour"
        name="colour"
        disabled={!article}
        value={selection?.kind === 'finished' ? selection.colour.id : ''}
        options={choices.colours
          .filter((row) => row.articleId === articleId)
          .map((row) => option(row.id, row.name, row.archived))}
        onSelect={(id) => {
          const colour = choices.colours.find((row) => row.id === id)
          if (article && colour) onSelect({ kind: 'finished', article, colour })
        }}
      />
    </div>
  ) : (
    <Picker
      label="Material"
      name="material"
      value={selection?.kind === 'material' ? selection.material.id : ''}
      options={choices.materials.map((row) =>
        option(row.id, row.name, row.archived),
      )}
      onSelect={(id) => {
        const material = choices.materials.find((row) => row.id === id)
        if (material)
          onSelect({
            kind: 'material',
            material,
            unitName:
              choices.units.find((unit) => unit.id === material.unitId)?.name ??
              'unit',
          })
      }}
    />
  )
}

export function StockFields({
  selection,
  prefix,
  historicalCost = false,
  initial,
  initialCost,
}: {
  selection: StockSelection
  prefix: string
  historicalCost?: boolean
  initial?: StockCount
  initialCost?: string | null
}) {
  return selection.kind === 'finished' ? (
    <>
      <div className="grid gap-3 sm:grid-cols-3">
        <Field
          label={`Packed cartons (${selection.article.packing.pairsPerCarton} pairs each)`}
        >
          <Text
            name={`${prefix}-cartons`}
            pattern={whole}
            inputMode="numeric"
            required
            defaultValue={
              initial?.kind === 'finished' ? initial.packedCartons : '0'
            }
          />
        </Field>
        <Field label="Unpacked sellable pairs">
          <Text
            name={`${prefix}-unpacked`}
            pattern={whole}
            inputMode="numeric"
            required
            defaultValue={
              initial?.kind === 'finished' ? initial.unpackedPairs : '0'
            }
          />
        </Field>
        <Field label="Damaged pairs">
          <Text
            name={`${prefix}-damaged`}
            pattern={whole}
            inputMode="numeric"
            required
            defaultValue={
              initial?.kind === 'finished' ? initial.damagedPairs : '0'
            }
          />
        </Field>
      </div>
      {historicalCost && (
        <Field label="Historical cost per pair (NPR, blank if unknown)">
          <Text
            name={`${prefix}-cost`}
            pattern={money}
            inputMode="decimal"
            defaultValue={initialCost ?? ''}
          />
        </Field>
      )}
    </>
  ) : (
    <Field label={`Quantity (${selection.unitName})`}>
      <Text
        name={`${prefix}-quantity`}
        pattern={decimalQuantity}
        inputMode="decimal"
        required
        defaultValue={initial?.kind === 'material' ? initial.quantity : '0'}
      />
    </Field>
  )
}

export function readCount(
  form: FormData,
  selection: StockSelection,
  prefix: string,
): StockCount {
  if (selection.kind === 'material') {
    const quantity = value(form, `${prefix}-quantity`)
    exact(quantity, 6, 'material quantity')
    return {
      kind: 'material',
      materialId: selection.material.id,
      unitId: selection.material.unitId,
      quantity,
    }
  }
  const count = {
    kind: 'finished' as const,
    articleId: selection.article.id,
    colourId: selection.colour.id,
    packedCartons: value(form, `${prefix}-cartons`),
    unpackedPairs: value(form, `${prefix}-unpacked`),
    damagedPairs: value(form, `${prefix}-damaged`),
  }
  const total =
    exact(count.packedCartons, 0, 'carton count') *
      BigInt(selection.article.packing.pairsPerCarton) +
    exact(count.unpackedPairs, 0, 'unpacked pair count') +
    exact(count.damagedPairs, 0, 'damaged pair count')
  exact(total.toString(), 0, 'total pair count')
  return count
}

export function readCost(form: FormData, prefix: string) {
  const cost = optional(form, `${prefix}-cost`)
  if (cost !== null) exact(cost, 2, 'historical cost')
  return cost
}

export function materialText(scaled: bigint) {
  const abs = scaled < 0n ? -scaled : scaled
  return `${scaled < 0n ? '-' : ''}${abs / 1000000n}.${(abs % 1000000n).toString().padStart(6, '0')}`
}
