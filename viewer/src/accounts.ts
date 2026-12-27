import type { Bounds } from './calendar'
import type { Records } from './model'
import {
  effectiveSupplierAllocations,
  endedDispatches,
  groupBy,
  indexBy,
  latestBy,
  needed,
  postingOrder,
  type Posting,
  type Postings,
} from './postings'
import { requireValue } from './validation'

export interface Balance {
  readonly outstanding: bigint
  readonly advance: bigint
}

export const zeroBalance: Balance = { outstanding: 0n, advance: 0n }

export function sumBalances(a: Balance, b: Balance): Balance {
  return {
    outstanding: a.outstanding + b.outstanding,
    advance: a.advance + b.advance,
  }
}

interface AccountRow {
  readonly balance: Balance
  readonly posting: Posting
}
export interface AccountWindow<T> {
  readonly current: Balance
  readonly broughtForward: Balance
  readonly closing: Balance
  readonly rows: readonly T[]
}

export function accountWindow<T extends AccountRow>(
  rows: readonly T[],
  bounds: Bounds,
  toCurrent = false,
): AccountWindow<T> {
  let start = 0,
    end = 0
  let broughtForward = zeroBalance,
    closing = zeroBalance
  let balance = zeroBalance
  for (const [i, row] of rows.entries()) {
    const date = row.posting.dates.ad
    if (bounds.through && date > bounds.through) break
    if (bounds.from && date < bounds.from) {
      broughtForward = row.balance
      start = i + 1
    } else if (
      toCurrent &&
      balance.outstanding > 0n &&
      row.balance.outstanding === 0n
    ) {
      start = i
      broughtForward = balance
    }
    balance = row.balance
    closing = balance
    end = i + 1
  }
  return {
    current: rows.at(-1)?.balance ?? zeroBalance,
    broughtForward,
    closing,
    rows: rows.slice(start, end),
  }
}

type CustomerKind =
  | 'opening'
  | 'dispatch'
  | 'payment'
  | 'settlement'
  | 'return'
  | 'refund'
  | 'dispatchCorrection'
  | 'receiptCorrection'
  | 'returnVoid'

interface CustomerEvent {
  readonly customerId: string
  readonly posting: Posting
  readonly kind: CustomerKind
  readonly charged: bigint
  readonly cost: bigint
  readonly cash: bigint
  readonly returnCredit: bigint
  readonly recoveredCost: bigint
  readonly unknownReturnCostPairs: bigint
  readonly original: Posting | null
}
export interface CustomerRow extends CustomerEvent, AccountRow {
  readonly allocated: bigint
  readonly waived: bigint
  readonly knownRealisedChange: bigint
  readonly unknownCash: bigint
  readonly unknownWaiver: bigint
  readonly advanceApplied: bigint
  readonly advanceCreated: bigint
}

function customerEvents(r: Records, p: Postings) {
  const events: CustomerEvent[] = []
  const add = (
    customerId: string,
    revision: bigint,
    kind: CustomerKind,
    details: Partial<CustomerEvent> = {},
  ) =>
    events.push({
      customerId,
      posting: p.source(revision),
      kind,
      charged: 0n,
      cash: 0n,
      cost: 0n,
      returnCredit: 0n,
      recoveredCost: 0n,
      unknownReturnCostPairs: 0n,
      original: null,
      ...details,
    })
  const returns = indexBy(r.customer_returns, (row) => row.revision)
  const dispatches = indexBy(r.dispatches, (row) => row.revision)
  const receipts = indexBy(r.customer_receipts, (row) => row.revision)
  const returnLines = groupBy(r.customer_return_lines, (row) => row.revision)
  const returnLineChanges = groupBy(
    r.customer_return_replay.filter((row) => row.kind === 'line'),
    (row) => `${row.return_revision}:${row.line_position}`,
  )
  const voidedReturns = indexBy(
    r.customer_return_voids,
    (row) => row.return_revision,
  )
  const cancelled = endedDispatches(r)
  const refunds = latestBy(
    r.customer_refund_corrections,
    (row) => row.refund_revision,
  )
  const corrected = latestBy(
    r.customer_receipt_financial_corrections,
    (row) => row.receipt_revision,
  )
  for (const row of latestBy(
    r.opening_accounts,
    (row) => row.party_id,
  ).values()) {
    if (row.party_kind === 'customer' && row.balance_kind === 'due') {
      add(row.party_id, row.revision, 'opening', { charged: row.amount_paisa })
    }
  }
  for (const row of r.dispatches) {
    if (!cancelled.has(row.revision))
      add(row.customer_id, row.revision, 'dispatch', {
        charged: row.revenue_paisa,
        cost: row.estimated_cost_paisa,
      })
  }
  for (const row of r.customer_receipts) {
    const correction = corrected.get(row.revision)
    if (correction?.is_void !== 1n) {
      add(
        row.customer_id,
        row.revision,
        row.mode === 'settlement' ? 'settlement' : 'payment',
        {
          cash: correction?.cash_paisa ?? row.cash_paisa,
          posting: p.receipt(row.revision),
        },
      )
    }
  }
  for (const row of r.customer_returns) {
    if (voidedReturns.has(row.revision)) continue
    let returnCredit = 0n,
      recoveredCost = 0n,
      unknownReturnCostPairs = 0n
    for (const line of needed(returnLines, row.revision, 'Customer Returns')) {
      returnCredit += line.credit_paisa
      const sellable = line.packed_pairs + line.unpacked_pairs
      const changes =
        returnLineChanges.get(`${line.revision}:${line.position}`) ?? []
      returnCredit += changes.reduce(
        (total, row) => total + row.amount_paisa,
        0n,
      )
      if (line.cost_per_pair_paisa === null)
        unknownReturnCostPairs += sellable + line.damaged_pairs
      else {
        const cost = changes.reduce(
          (total, row) => total + row.cost_paisa,
          line.cost_per_pair_paisa,
        )
        recoveredCost += sellable * cost
      }
    }
    add(row.customer_id, row.revision, 'return', {
      returnCredit,
      recoveredCost,
      unknownReturnCostPairs,
      original:
        row.dispatch_revision === null ? null : p.source(row.dispatch_revision),
    })
  }
  for (const row of r.customer_refunds) {
    add(
      needed(returns, row.return_revision, 'Customer Refunds').customer_id,
      row.revision,
      'refund',
      {
        cash: -(refunds.get(row.revision)?.cash_paisa ?? row.cash_paisa),
        original: p.source(row.return_revision),
      },
    )
  }
  for (const row of r.customer_return_voids) {
    add(
      needed(returns, row.return_revision, 'Return Voids').customer_id,
      row.revision,
      'returnVoid',
      { original: p.source(row.return_revision) },
    )
  }
  for (const row of r.dispatch_cancellations) {
    add(
      needed(dispatches, row.dispatch_revision, 'Dispatch Cancellations')
        .customer_id,
      row.revision,
      'dispatchCorrection',
      { original: p.source(row.dispatch_revision) },
    )
  }
  for (const corrections of [
    r.customer_receipt_financial_corrections,
    r.customer_receipt_metadata_corrections,
    r.customer_receipt_date_corrections,
  ]) {
    for (const row of corrections) {
      add(
        needed(receipts, row.receipt_revision, 'Receipt Corrections')
          .customer_id,
        row.revision,
        'receiptCorrection',
        { original: p.source(row.receipt_revision) },
      )
    }
  }
  return events.sort(postingOrder)
}

function customerEffects(r: Records) {
  type Effect = {
    allocated: bigint
    waived: bigint
    known: bigint
    unknownCash: bigint
    unknownWaiver: bigint
  }
  const empty = (): Effect => ({
    allocated: 0n,
    waived: 0n,
    known: 0n,
    unknownCash: 0n,
    unknownWaiver: 0n,
  })
  const effects = new Map<bigint, Map<string, Effect>>()
  function at(revision: bigint, id: string) {
    let byCustomer = effects.get(revision)
    if (!byCustomer) {
      byCustomer = new Map()
      effects.set(revision, byCustomer)
    }
    let effect = byCustomer.get(id)
    if (!effect) {
      effect = empty()
      byCustomer.set(id, effect)
    }
    return effect
  }
  function allocate(
    revision: bigint,
    row: {
      customer_id: string
      cash_paisa: bigint
      waiver_paisa: bigint
      realised_margin_paisa: bigint | null
    },
  ) {
    const effect = at(revision, row.customer_id)
    effect.allocated += row.cash_paisa
    effect.waived += row.waiver_paisa
    if (row.realised_margin_paisa === null) {
      effect.unknownCash += row.cash_paisa
      effect.unknownWaiver += row.waiver_paisa
    } else effect.known += row.realised_margin_paisa
  }
  // Activity sums the original rows and signed correction deltas on their assigned business dates.
  // The effective-allocation view is for obligations, not the dated margin history.
  for (const row of r.customer_allocations) allocate(row.revision, row)
  for (const row of r.customer_allocation_replay)
    allocate(row.event_revision, row)
  for (const row of r.dispatch_allocation_replay)
    allocate(row.event_revision, row)
  const knownOpenings = new Set(
    r.opening_accounts
      .filter((row) => row.historical_cost_paisa !== null)
      .map((row) => `${row.revision}:${row.party_id}`),
  )
  for (const row of r.customer_return_cash_effects) {
    const effect = at(row.revision, row.customer_id)
    effect.allocated += row.cash_paisa
    if (
      row.opening_revision !== null &&
      !knownOpenings.has(`${row.opening_revision}:${row.customer_id}`)
    ) {
      effect.unknownCash += row.cash_paisa
    }
  }
  for (const row of r.customer_return_obligation_effects) {
    if (row.realised_margin_paisa !== null)
      at(row.revision, row.customer_id).known += row.realised_margin_paisa
  }
  const returns = indexBy(r.customer_returns, (row) => row.revision)
  for (const row of r.customer_return_replay) {
    if (row.kind !== 'cash' && row.kind !== 'obligation') continue
    const customer = needed(
      returns,
      row.return_revision,
      'Return Reconciliation',
    ).customer_id
    const effect = at(row.return_revision, customer)
    if (row.kind === 'cash') {
      effect.allocated += row.amount_paisa
      if (
        row.opening_revision !== null &&
        !knownOpenings.has(`${row.opening_revision}:${customer}`)
      )
        effect.unknownCash += row.amount_paisa
    } else if (row.realised_margin_paisa !== null)
      effect.known += row.realised_margin_paisa
  }
  return (revision: bigint, id: string) =>
    effects.get(revision)?.get(id) ?? empty()
}

export function customers(r: Records, p: Postings) {
  const effects = customerEffects(r)
  const balances = new Map<string, Balance>()
  const rows: CustomerRow[] = customerEvents(r, p).map((event) => {
    const { allocated, waived, known, unknownCash, unknownWaiver } = effects(
      event.posting.revision,
      event.customerId,
    )
    const previous = balances.get(event.customerId) ?? zeroBalance
    const balance = {
      outstanding:
        previous.outstanding +
        event.charged -
        event.returnCredit -
        allocated -
        waived,
      advance: previous.advance + event.cash - allocated,
    }
    balances.set(event.customerId, balance)
    const isDispatch = event.kind === 'dispatch'
    const createsAdvance =
      event.kind === 'payment' ||
      event.kind === 'settlement' ||
      event.kind === 'return'
    const remainingCash = event.cash - allocated
    return {
      ...event,
      balance,
      allocated,
      waived,
      unknownCash,
      unknownWaiver,
      knownRealisedChange:
        known - (isDispatch && event.charged === 0n ? event.cost : 0n),
      advanceApplied: isDispatch ? allocated : 0n,
      advanceCreated: createsAdvance && remainingCash > 0n ? remainingCash : 0n,
    }
  })
  return { rows, byId: groupBy(rows, (row) => row.customerId) }
}

type SupplierKind = 'opening' | 'purchase' | 'payment' | 'advanceApplication'
export interface SupplierRow extends AccountRow {
  readonly supplierId: string
  readonly kind: SupplierKind
  readonly amount: bigint
  readonly allocated: bigint
}

export function suppliers(r: Records, p: Postings) {
  const source = r.supplier_material_writes.filter(
    (row) =>
      row.supplier_id !== null &&
      p.current(row.revision) &&
      p.source(row.revision).action !== 'void',
  )
  const activities: Omit<SupplierRow, 'balance' | 'allocated'>[] = []
  for (const row of latestBy(
    r.opening_accounts,
    (row) => row.party_id,
  ).values()) {
    if (row.party_kind === 'supplier') {
      activities.push({
        supplierId: row.party_id,
        posting: p.source(row.revision),
        kind: 'opening',
        amount: row.amount_paisa,
      })
    }
  }
  for (const row of source) {
    const kind = row.kind
    requireValue(
      row.amount_paisa !== null &&
        (kind === 'purchase' ||
          kind === 'payment' ||
          kind === 'advanceApplication'),
      'invalid_record',
      'Invalid supplier transaction kind.',
      'Supplier Transactions',
    )
    activities.push({
      supplierId: row.supplier_id!,
      posting: p.source(row.revision),
      kind,
      amount: row.amount_paisa,
    })
  }
  const byRevision = indexBy(activities, (row) => row.posting.revision)
  const applied = new Map<bigint, bigint>()
  const remaining = new Map(
    activities.map((row) => [row.posting.revision, row.amount]),
  )
  for (const row of effectiveSupplierAllocations(r)) {
    if (!p.current(row.revision)) continue
    const payment = needed(
      byRevision,
      row.payment_revision,
      'Supplier Allocations',
    )
    const target = needed(
      byRevision,
      (row.purchase_revision ?? row.opening_revision)!,
      'Supplier Allocations',
    )
    requireValue(
      payment.kind === 'payment' &&
        (target.kind === 'purchase' || target.kind === 'opening') &&
        payment.supplierId === row.supplier_id &&
        target.supplierId === row.supplier_id,
      'invalid_record',
      'A supplier allocation refers to the wrong account or transaction type.',
      'Supplier Allocations',
    )
    for (const item of [payment, target]) {
      const key = item.posting.revision
      const value =
        needed(remaining, key, 'Supplier Allocations') - row.amount_paisa
      requireValue(
        value >= 0n,
        'invalid_record',
        'A supplier allocation exceeds its source balance.',
        'Supplier Allocations',
      )
      remaining.set(key, value)
    }
    applied.set(
      row.revision,
      (applied.get(row.revision) ?? 0n) + row.amount_paisa,
    )
  }

  const balances = new Map<string, Balance>()
  const rows: SupplierRow[] = activities.sort(postingOrder).map((row) => {
    const allocated = applied.get(row.posting.revision) ?? 0n
    const previous = balances.get(row.supplierId) ?? zeroBalance
    const balance = {
      outstanding:
        previous.outstanding +
        (row.kind === 'purchase' || row.kind === 'opening' ? row.amount : 0n) -
        allocated,
      advance:
        previous.advance +
        (row.kind === 'payment' ? row.amount : 0n) -
        allocated,
    }
    balances.set(row.supplierId, balance)
    return { ...row, balance, allocated }
  })
  return { rows, byId: groupBy(rows, (row) => row.supplierId) }
}
