import type { Bounds } from './calendar'
import type { Records } from './model'
import {
  endedDispatches,
  groupBy,
  indexBy,
  latestBy,
  needed,
  postingOrder,
  type Posting,
  type Postings,
} from './postings'
import { i64Max, i64Min, requireValue } from './validation'

export interface Quantity {
  readonly packed: bigint
  readonly unpacked: bigint
  readonly damaged: bigint
  readonly shortage: bigint
  readonly material: bigint
}
const zero: Quantity = {
  packed: 0n,
  unpacked: 0n,
  damaged: 0n,
  shortage: 0n,
  material: 0n,
}

interface StockEvent {
  readonly targetId: string
  readonly posting: Posting
  readonly kind:
    | 'opening'
    | 'openingCorrection'
    | 'count'
    | 'production'
    | 'dispatch'
    | 'return'
    | 'materialPurchase'
    | 'manualConsumption'
  readonly effective: boolean
  readonly observed: boolean
  readonly quantity: Quantity
  readonly originalQuantity?: Quantity
  readonly historicalCostPerPair: bigint | null
}
interface Movement extends StockEvent {
  readonly before: Quantity
  readonly after: Quantity
}

const movementKey = (revision: bigint, targetId: string) =>
  `${revision}:${targetId}`
const add = (a: Quantity, b: Quantity): Quantity => ({
  packed: a.packed + b.packed,
  unpacked: a.unpacked + b.unpacked,
  damaged: a.damaged + b.damaged,
  shortage: a.shortage + b.shortage,
  material: a.material + b.material,
})
const sellable = (balance: Quantity) =>
  balance.packed + balance.unpacked - balance.shortage

function timeline(r: Records, p: Postings) {
  const events: StockEvent[] = []
  const opening = latestBy(
    r.inventory_movements.filter((row) => row.kind !== 'count'),
    (row) => row.target_id,
  )
  for (const row of r.inventory_movements) {
    const kind = row.kind
    requireValue(
      kind === 'opening' || kind === 'openingCorrection' || kind === 'count',
      'invalid_record',
      'Unknown stock observation.',
      'Inventory Movements',
    )
    events.push({
      targetId: row.target_id,
      posting: p.source(row.revision),
      kind,
      observed: true,
      effective:
        kind === 'count' ||
        opening.get(row.target_id)?.revision === row.revision,
      historicalCostPerPair: row.historical_cost_per_pair_paisa,
      quantity: {
        packed: row.packed_pairs,
        unpacked: row.unpacked_pairs,
        damaged: row.damaged_pairs,
        shortage: 0n,
        material: row.material_millionths,
      },
    })
  }
  const production = latestBy(r.production_stock_movements, (row) =>
    movementKey(row.production_revision, row.target_id),
  )
  for (const row of production.values()) {
    events.push({
      targetId: row.target_id,
      posting: p.source(row.production_revision),
      kind: 'production',
      observed: false,
      effective: p.current(row.production_revision),
      historicalCostPerPair: null,
      quantity: {
        ...zero,
        packed: row.packed_pairs,
        unpacked: row.unpacked_pairs,
        shortage: row.shortage_pairs,
        material: row.material_millionths,
      },
    })
  }
  const cancellations = endedDispatches(r)
  const reconciled = latestBy(r.dispatch_stock_reconciliations, (row) =>
    movementKey(row.dispatch_revision, row.colour_id),
  )
  const dispatchQuantity = (row: {
    packed_pairs: bigint
    unpacked_pairs: bigint
    shortage_pairs: bigint
  }): Quantity => ({
    ...zero,
    packed: row.packed_pairs,
    unpacked: row.unpacked_pairs,
    shortage: row.shortage_pairs,
  })
  for (const row of r.dispatch_stock_movements) {
    const correction = reconciled.get(movementKey(row.revision, row.colour_id))
    events.push({
      targetId: row.colour_id,
      posting: p.source(row.revision),
      kind: 'dispatch',
      observed: false,
      effective: !cancellations.has(row.revision),
      historicalCostPerPair: null,
      quantity: dispatchQuantity(correction ?? row),
      ...(correction ? { originalQuantity: dispatchQuantity(row) } : {}),
    })
  }
  const voids = new Set(
    r.customer_return_voids.map((row) => row.return_revision),
  )
  for (const lines of groupBy(r.customer_return_lines, (row) =>
    movementKey(row.revision, row.colour_id),
  ).values()) {
    const row = lines[0]!
    const quantity = lines.reduce(
      (prior, line) =>
        add(prior, {
          ...zero,
          packed: line.packed_pairs,
          unpacked: line.unpacked_pairs,
          damaged: line.damaged_pairs,
        }),
      zero,
    )
    events.push({
      targetId: row.colour_id,
      posting: p.source(row.revision),
      kind: 'return',
      observed: false,
      effective: !voids.has(row.revision),
      historicalCostPerPair: null,
      quantity,
    })
  }
  const headers = indexBy(r.supplier_material_writes, (row) => row.revision)
  for (const line of r.material_transaction_lines) {
    const row = needed(headers, line.revision, 'Material Transaction Lines')
    requireValue(
      row.kind === 'purchase' || row.kind === 'consumption',
      'invalid_record',
      'Material movement has an invalid source.',
      'Material Transaction Lines',
    )
    events.push({
      targetId: line.material_id,
      posting: p.source(row.revision),
      observed: false,
      kind: row.kind === 'purchase' ? 'materialPurchase' : 'manualConsumption',
      effective: p.current(row.revision),
      historicalCostPerPair: null,
      quantity: { ...zero, material: line.quantity_millionths },
    })
  }
  return events.sort(postingOrder)
}

export function inventory(r: Records, p: Postings) {
  const balances = new Map<string, Quantity>()
  const finishedIds = new Set(r.article_colours.map((row) => row.id))
  const materialIds = new Set(r.materials.map((row) => row.id))
  const movements: Movement[] = timeline(r, p).map((row) => {
    const before = balances.get(row.targetId) ?? zero
    const after = !row.effective
      ? before
      : row.observed
        ? row.quantity
        : add(before, row.quantity)
    const { packed, unpacked, damaged, shortage, material } = after
    const finished = finishedIds.has(row.targetId)
    requireValue(
      (finished
        ? row.quantity.material === 0n
        : materialIds.has(row.targetId) &&
          row.quantity.packed === 0n &&
          row.quantity.unpacked === 0n &&
          row.quantity.damaged === 0n &&
          row.quantity.shortage === 0n) &&
        packed >= 0n &&
        unpacked >= 0n &&
        damaged >= 0n &&
        shortage >= 0n &&
        packed + unpacked + damaged <= i64Max &&
        shortage <= i64Max &&
        material >= i64Min &&
        material <= i64Max,
      'invalid_record',
      'A stock movement produces an invalid physical balance.',
      'Stock Movements',
    )
    balances.set(row.targetId, after)
    return { ...row, before, after }
  })

  const articles = indexBy(r.articles, (row) => row.id)
  const entities = indexBy(r.master_entities, (row) => row.id)
  const units = indexBy(r.material_units, (row) => row.id)
  const finished = r.article_colours.map((colour) => {
    const article = needed(articles, colour.article_id, 'Article Colours')
    const colourEntity = needed(entities, colour.id, 'Article Colours')
    const articleEntity = needed(entities, article.id, 'Articles')
    const balance = balances.get(colour.id) ?? zero
    return {
      article,
      colour,
      balance,
      archived: colourEntity.archived === 1n || articleEntity.archived === 1n,
      packedCartons: balance.packed / article.pairs_per_carton,
      sellablePairs: sellable(balance),
    }
  })
  const materials = r.materials.map((material) => {
    const unit = needed(units, material.unit_id, 'Materials')
    const entity = needed(entities, material.id, 'Materials')
    const quantity = balances.get(material.id)?.material ?? 0n
    return {
      material,
      unit,
      quantity,
      archived: entity.archived === 1n,
      low: quantity < material.minimum_stock_millionths,
      negative: quantity < 0n,
    }
  })
  const byTarget = groupBy(movements, (row) => row.targetId)
  return {
    finished,
    materials,
    movements,
    materialIds,
    history(id: string, bounds: Bounds) {
      const rows: Movement[] = []
      let opening = zero,
        closing = zero
      for (const row of byTarget.get(id) ?? []) {
        const date = row.posting.dates.ad
        if (bounds.through && date > bounds.through) break
        closing = row.after
        if (bounds.from && date < bounds.from) opening = row.after
        else rows.push(row)
      }
      return { opening, closing, current: balances.get(id) ?? zero, rows }
    },
  }
}
