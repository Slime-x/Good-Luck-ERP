import { fromAd, type CalendarDate } from './calendar'
import type { Records, Row } from './model'
import { requireValue } from './validation'

export function indexBy<T, K>(rows: readonly T[], key: (row: T) => K) {
  return new Map(rows.map((row) => [key(row), row]))
}

export function groupBy<T, K>(rows: readonly T[], key: (row: T) => K) {
  const groups = new Map<K, T[]>()
  for (const row of rows) {
    const k = key(row)
    const group = groups.get(k)
    if (group) group.push(row)
    else groups.set(k, [row])
  }
  return groups
}

export function latestBy<T extends { readonly revision: bigint }, K>(
  rows: readonly T[],
  key: (row: T) => K,
) {
  const latest = new Map<K, T>()
  for (const row of rows) {
    const id = key(row)
    const previous = latest.get(id)
    if (!previous || row.revision > previous.revision) latest.set(id, row)
  }
  return latest
}

export function needed<K, V>(
  map: ReadonlyMap<K, V>,
  key: K,
  location: string,
): V {
  const value = map.get(key)
  requireValue(
    value !== undefined,
    'invalid_record',
    'An imported record is missing its referenced source.',
    location,
  )
  return value
}

export interface Posting {
  readonly eventId: string
  readonly revision: bigint
  readonly sequence: bigint
  readonly reference: string
  readonly dates: CalendarDate
  readonly postedAtUtc: string
  readonly action: string
  readonly reason: string | null
}

export function endedDispatches(records: Records) {
  return new Set([
    ...records.dispatch_cancellations.map((row) => row.dispatch_revision),
    ...records.dispatch_edits.map((row) => row.superseded_revision),
  ])
}

export function effectiveSupplierAllocations(records: Records) {
  const latest = latestBy(
    records.supplier_allocation_versions,
    (row) => row.event_revision,
  )
  const rows: Row<'supplier_allocations'>[] =
    records.supplier_allocations.filter((row) => !latest.has(row.revision))
  for (const row of records.supplier_allocation_replay) {
    if (latest.get(row.event_revision)?.revision === row.revision) {
      rows.push({
        revision: row.event_revision,
        position: row.position,
        supplier_id: row.supplier_id,
        payment_revision: row.payment_revision,
        opening_revision: row.opening_revision,
        purchase_revision: row.purchase_revision,
        amount_paisa: row.amount_paisa,
      })
    }
  }
  return rows
}

export function postings(records: Records) {
  const events = indexBy(records.posted_events, (row) => row.event_id)
  const dates = new Map<string, CalendarDate>()
  const rows: Posting[] = []
  for (const row of records.audit_log) {
    if (!row.event_id) continue
    const event = needed(events, row.event_id, 'Audit')
    requireValue(
      row.business_date,
      'invalid_record',
      'Posted event is missing a business date.',
      'Audit',
    )
    let date = dates.get(row.business_date)
    if (!date) {
      date = fromAd(row.business_date)
      dates.set(row.business_date, date)
    }
    rows.push({
      eventId: event.event_id,
      sequence: event.sequence,
      revision: row.revision,
      reference: event.reference,
      dates: date,
      postedAtUtc: row.posted_at_utc,
      action: row.action,
      reason: row.reason,
    })
  }
  const byRevision = indexBy(rows, (row) => row.revision)
  const latest = latestBy(rows, (row) => row.eventId)
  const source = (revision: bigint) => needed(byRevision, revision, 'Audit')
  const current = (revision: bigint) =>
    needed(latest, source(revision).eventId, 'Audit').revision === revision
  const receiptDates = latestBy(
    records.customer_receipt_date_corrections,
    (row) => row.receipt_revision,
  )
  const receipt = (revision: bigint) => {
    const original = source(revision)
    const correction = receiptDates.get(revision)
    return correction
      ? { ...original, dates: source(correction.revision).dates }
      : original
  }
  return { source, current, receipt }
}

export type Postings = ReturnType<typeof postings>
const order = <T extends bigint | string>(a: T, b: T) =>
  a < b ? -1 : a > b ? 1 : 0
export function postingOrder(a: { posting: Posting }, b: { posting: Posting }) {
  return (
    order(a.posting.dates.ad, b.posting.dates.ad) ||
    order(a.posting.sequence, b.posting.sequence) ||
    order(a.posting.revision, b.posting.revision)
  )
}
