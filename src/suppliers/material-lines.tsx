import { useRef, useState } from 'react'
import { Button } from '../components/ui/button'
import type { RecordOf } from '../master/data'
import { money, quantity, useDraftChange, value } from '../master/editor'
import { Field, Picker, Text, panel } from '../master/ui'
import type { QuantityLine } from '../native/suppliers'
import { exact, npr } from '../opening/posting'

export type Material = RecordOf<'material'>
export type Unit = RecordOf<'unit'>
type Line = QuantityLine & { unitPrice?: string | null }

export const labelOf = <T extends { id: string; name: string }>(
  records: T[],
  id: string,
) => records.find((entry) => entry.id === id)?.name ?? id

export function paisaText(total: bigint) {
  const magnitude = (total < 0n ? -total : total).toString().padStart(3, '0')
  return `${total < 0n ? '-' : ''}${magnitude.slice(0, -2)}.${magnitude.slice(-2)}`
}

export function MaterialLines({
  materials,
  units,
  individual,
  initial = [],
}: {
  materials: Material[]
  units: Unit[]
  individual?: boolean
  initial?: Line[]
}) {
  const [rows, setRows] = useState(() =>
    (initial.length
      ? initial
      : [{ materialId: '', quantity: '', unitId: '', unitPrice: '' }]
    ).map((row, key) => ({ ...row, key })),
  )
  const nextKey = useRef(rows.length)
  const markDirty = useDraftChange()
  type Row = (typeof rows)[number]
  function update(key: number, change: Partial<Row>) {
    setRows((items) =>
      items.map((row) => (row.key === key ? { ...row, ...change } : row)),
    )
  }
  function estimate(row: Row) {
    try {
      return (
        (exact(row.quantity, 6, 'quantity') *
          exact(row.unitPrice ?? '', 2, 'unit price') +
          500000n) /
        1000000n
      )
    } catch {
      return null
    }
  }
  const total = rows.reduce<bigint | null>((sum, row) => {
    const amount = estimate(row)
    return sum === null || amount === null ? null : sum + amount
  }, 0n)
  return (
    <div className="space-y-3">
      {rows.map((row, index) => {
        const material = materials.find((item) => item.id === row.materialId)
        const unit = material ? labelOf(units, material.unitId) : null
        const amount = individual ? estimate(row) : null
        return (
          <div key={row.key} className={`${panel} space-y-2 p-3`}>
            <input type="hidden" name="materialLineKey" value={row.key} />
            <div
              className={`grid gap-3 ${individual ? 'sm:grid-cols-3' : 'sm:grid-cols-2'}`}
            >
              <Picker
                label={`Material ${index + 1}`}
                name={`material-${row.key}`}
                value={row.materialId}
                onSelect={(materialId) => update(row.key, { materialId })}
                required
                options={materials
                  .filter(
                    (item) =>
                      item.id === row.materialId ||
                      (!item.archived &&
                        !rows.some((other) => other.materialId === item.id)),
                  )
                  .map((item) => ({
                    id: item.id,
                    label: `${item.name} · ${labelOf(units, item.unitId)}${item.archived ? ' · Archived' : ''}`,
                  }))}
              />
              <Field label={`Quantity ${index + 1}${unit ? ` (${unit})` : ''}`}>
                <Text
                  name={`quantity-${row.key}`}
                  inputMode="decimal"
                  pattern={quantity}
                  maxLength={26}
                  required
                  value={row.quantity}
                  onChange={(event) =>
                    update(row.key, { quantity: event.target.value })
                  }
                />
              </Field>
              {individual && (
                <Field label={`Unit price ${index + 1} (NPR)`}>
                  <Text
                    name={`price-${row.key}`}
                    inputMode="decimal"
                    pattern={money}
                    maxLength={23}
                    required
                    value={row.unitPrice ?? ''}
                    onChange={(event) =>
                      update(row.key, { unitPrice: event.target.value })
                    }
                  />
                </Field>
              )}
            </div>
            <div className="flex flex-wrap items-center justify-between gap-2">
              {amount !== null && (
                <span className="text-sm">
                  Line amount {npr(paisaText(amount))}
                </span>
              )}
              {rows.length > 1 && (
                <Button
                  aria-label={`Remove material line ${index + 1}`}
                  onClick={() => {
                    markDirty()
                    setRows((items) =>
                      items.filter((item) => item.key !== row.key),
                    )
                  }}
                >
                  Remove
                </Button>
              )}
            </div>
          </div>
        )
      })}
      <div className="flex flex-wrap items-center justify-between gap-2">
        <Button
          variant="outline"
          disabled={rows.length >= 1000}
          onClick={() => {
            markDirty()
            const key = nextKey.current++
            setRows((items) => [
              ...items,
              { key, materialId: '', unitId: '', quantity: '', unitPrice: '' },
            ])
          }}
        >
          Add material line
        </Button>
        {individual && total !== null && (
          <strong>Purchase total {npr(paisaText(total))}</strong>
        )}
      </div>
    </div>
  )
}

export function readMaterialLines(
  form: FormData,
  materials: Material[],
  individual = false,
) {
  const seen = new Set<string>()
  return form.getAll('materialLineKey').map((key, index) => {
    const id = value(form, `material-${key}`)
    const material = materials.find((item) => item.id === id && !item.archived)
    if (!material || seen.has(id))
      throw new Error('Select a different active material for each line.')
    seen.add(id)
    const quantity = value(form, `quantity-${key}`)
    if (exact(quantity, 6, `quantity on line ${index + 1}`) <= 0n)
      throw new Error(`Enter a positive quantity on line ${index + 1}.`)
    const unitPrice = individual ? value(form, `price-${key}`) : null
    if (unitPrice !== null)
      exact(unitPrice, 2, `unit price on line ${index + 1}`)
    return { materialId: id, unitId: material.unitId, quantity, unitPrice }
  })
}
