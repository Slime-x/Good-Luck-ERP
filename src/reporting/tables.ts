import type {
  GlobalLedger,
  InventoryReport,
  ReportSummary,
} from '../native/reporting'
import type { LedgerBalance } from '../native/accounting'
import type { TabId } from '../workspace/record-tabs'
import type { ReportCalendar } from './period'

export type ReportRow = {
  key: string
  cells: string[]
  target?: TabId
  closing?: LedgerBalance
  sequence?: string
  revision?: string
}
export type ReportTable = { columns: string[]; rows: ReportRow[] }
const row = (key: string, cells: string[], target?: TabId): ReportRow => ({
  key,
  cells,
  target,
})
const table = (columns: string[], rows: ReportRow[]): ReportTable => ({
  columns,
  rows,
})
const ref = (prefix: string, id: string) => (prefix + ':' + id) as TabId

export function ledgerTable(
  data: GlobalLedger,
  calendar: ReportCalendar,
): ReportTable {
  switch (data.kind) {
    case 'sales':
      return table(
        [
          'Date',
          'Reference',
          'Customer',
          'Articles',
          'Pairs',
          'Revenue (NPR)',
          'Est. cost (NPR)',
          'Est. margin (NPR)',
        ],
        data.rows
          .filter((x) => x.effective !== false)
          .map((x) =>
            row(
              x.eventId,
              [
                x.dates[calendar],
                x.reference,
                x.customerName,
                x.articleNumbers ?? '',
                x.pairs,
                x.revenue,
                x.estimatedCost,
                x.estimatedGrossMargin,
              ],
              ref('dispatch', x.eventId),
            ),
          ),
      )
    case 'customerActivity':
      return table(
        [
          'Date',
          'Reference',
          'Customer',
          'Activity',
          'Charge (NPR)',
          'Cash in',
          'Refund',
          'Return credit',
          'Allocated cash',
          'Waiver',
          'Advance created',
          'Advance applied',
        ],
        data.rows
          .flatMap(({ customerName, customerId, entries }) =>
            entries.map((x) => ({
              ...row(
                customerId + x.eventId + (x.revision ?? ''),
                [
                  x.dates[calendar],
                  x.reference,
                  customerName,
                  x.kind,
                  x.charged,
                  x.cashReceived,
                  x.cashRefunded,
                  x.returnCredit,
                  x.allocatedCash,
                  x.waived,
                  x.advanceCreated,
                  x.advanceApplied,
                ],
                x.kind === 'dispatch'
                  ? ref('dispatch', x.eventId)
                  : x.kind === 'refund'
                    ? ref('refund', x.eventId)
                    : x.kind === 'return'
                      ? ref('return', x.eventId)
                      : x.kind === 'payment' || x.kind === 'settlement'
                        ? ref('payment', x.eventId)
                        : undefined,
              ),
              sequence: x.sequence,
              revision: x.revision,
            })),
          )
          .sort(byDate),
      )
    case 'supplierTransactions':
      return table(
        [
          'Date',
          'Reference',
          'Supplier',
          'Activity',
          'Posted amount (NPR)',
          'Allocations (NPR)',
        ],
        data.rows
          .filter((x) => x.effective)
          .map((x) =>
            row(
              x.source.posting.eventId,
              [
                x.dates[calendar],
                x.source.posting.reference,
                x.supplierName ?? '',
                x.kind,
                x.amount ?? '',
                x.allocations.map((a) => a.amount).join(', '),
              ],
              ref(
                {
                  purchase: 'purchase',
                  payment: 'supplierPayment',
                  advanceApplication: 'advanceApplication',
                  consumption: 'consumption',
                }[x.kind],
                x.source.posting.eventId,
              ),
            ),
          ),
      )
    case 'production':
      return table(
        ['Date', 'Reference', 'Pairs', 'Coverage'],
        data.rows.records.map((x) =>
          row(
            x.source.posting.eventId,
            [
              calendar === 'bs' ? x.businessDateBs : x.source.businessDate,
              x.source.posting.reference,
              x.totalPairs,
              x.settlement?.source.posting.reference ?? 'Unpaid',
            ],
            x.settlement
              ? ref('wageSettlement', x.settlement.source.posting.eventId)
              : 'production',
          ),
        ),
      )
    case 'wagePayments':
      return table(
        [
          'Date',
          'Reference',
          'Department',
          'Type',
          'Cash paid (NPR)',
          'Settlements',
        ],
        data.rows
          .filter((x) => !x.reversed)
          .map((x) =>
            row(
              x.source.posting.eventId,
              [
                x.dates[calendar],
                x.source.posting.reference,
                x.department,
                x.payment.paymentType,
                x.payment.amount,
                String(x.settlementCount),
              ],
              ref('wagePayment', x.source.posting.eventId),
            ),
          )
          .sort(byDate),
      )
    case 'wageSettlements':
      return table(
        [
          'Date',
          'Reference',
          'Department',
          'Production records',
          'Covered pairs',
        ],
        data.rows
          .map((x) =>
            row(
              x.source.posting.eventId,
              [
                x.dates[calendar],
                x.source.posting.reference,
                x.department,
                String(x.productionRecords),
                x.coveredPairs,
              ],
              ref('wageSettlement', x.source.posting.eventId),
            ),
          )
          .sort(byDate),
      )
  }
}
function numericDescending(a = '0', b = '0') {
  return b.length - a.length || b.localeCompare(a)
}

function byDate(a: ReportRow, b: ReportRow) {
  return (
    (b.cells[0] ?? '').localeCompare(a.cells[0] ?? '') ||
    numericDescending(a.sequence, b.sequence) ||
    numericDescending(a.revision, b.revision) ||
    a.key.localeCompare(b.key)
  )
}

type Customer = ReportSummary['customers'][number]
export type BalanceOrder = 'nameAsc' | 'nameDesc' | 'dueAsc' | 'dueDesc'
export const regions = {
  east: 'East',
  west: 'West',
  others: 'Others',
  notGiven: 'NG',
} as const

export function customerBalances(
  customers: Customer[],
  options: {
    region: string
    location: string
    status: string
    search: string
    order: BalanceOrder
  },
): Customer[] {
  const { region, location, status, search, order } = options
  return customers
    .filter(({ customer, balances }) => {
      const { outstanding, advance } = balances.closing
      const collection = customer.collectionLocation
      return (
        (!region || collection.region === region) &&
        (!location || collection.id === location) &&
        (status === 'all' ||
          (status === 'due' && outstanding !== '0.00') ||
          (status === 'advance' && advance !== '0.00') ||
          (status === 'zero' &&
            outstanding === '0.00' &&
            advance === '0.00')) &&
        (customer.name + ' ' + collection.name)
          .toLocaleLowerCase()
          .includes(search.trim().toLocaleLowerCase())
      )
    })
    .sort((a, b) => {
      const byName = a.customer.name.localeCompare(b.customer.name)
      const left = BigInt(a.balances.closing.outstanding.replace('.', ''))
      const right = BigInt(b.balances.closing.outstanding.replace('.', ''))
      const due = left === right ? 0 : left < right ? -1 : 1
      const ordered =
        order === 'nameAsc'
          ? byName
          : order === 'nameDesc'
            ? -byName
            : order === 'dueAsc'
              ? due
              : -due
      return ordered || a.customer.id.localeCompare(b.customer.id)
    })
}

export function collectionTable(
  customers: Customer[],
  regional = false,
): ReportTable {
  const columns = [
    'Customer',
    'Collection location',
    ...(regional ? ['Region'] : []),
    'Brought forward due',
    'Movement in due',
    'Closing due',
    'Closing advance',
  ]
  return table(
    columns,
    customers.map(({ customer, balances }) => ({
      ...row(
        customer.id,
        [
          customer.name,
          customer.collectionLocation.name,
          ...(regional ? [regions[customer.collectionLocation.region]] : []),
          balances.broughtForward.outstanding,
          balances.periodMovement.outstanding,
          balances.closing.outstanding,
          balances.closing.advance,
        ],
        ref('customer', customer.id),
      ),
      closing: balances.closing,
    })),
  )
}

export function inventoryWindows(data: InventoryReport) {
  return data.kind === 'material'
    ? [{ name: data.material.name, window: data.window }]
    : data.variants.map(({ variant, window }) => ({
        name: variant.colourName,
        window,
      }))
}

export function stockQuantity(
  delta: import('../native/opening-inventory').StockQuantity,
) {
  return delta.kind === 'material'
    ? delta.quantity
    : [
        'Packed ' + delta.packedPairs,
        'Unpacked ' + delta.unpackedPairs,
        'Damaged ' + delta.damagedPairs,
        'Shortage ' + (delta.shortagePairs ?? '0'),
      ].join(' · ')
}

export function inventoryTable(
  data: InventoryReport,
  calendar: ReportCalendar,
): ReportTable {
  const windows = inventoryWindows(data)
  const movements = windows
    .flatMap(({ name, window }) =>
      window.closing.history.map((x) =>
        row(x.source.posting.revision + name, [
          x.dates[calendar],
          x.source.posting.reference,
          name,
          x.kind,
          x.effectiveDelta ? stockQuantity(x.effectiveDelta) : 'Superseded',
          stockQuantity(x.postedDelta),
          x.historicalCostPerPair ??
            (data.kind === 'article' &&
            (x.kind === 'opening' || x.kind === 'openingCorrection')
              ? 'Unknown'
              : ''),
        ]),
      ),
    )
    .sort(byDate)
  const edge = (label: string, opening: boolean) =>
    windows.map(({ name, window }) =>
      row(label + name, [
        '',
        '',
        name,
        label,
        stockQuantity(
          opening ? window.broughtForward : window.closing.quantity,
        ),
        '',
        '',
      ]),
    )
  return table(
    [
      'Date',
      'Reference',
      'Item',
      'Movement',
      'Effective quantity',
      'Posted quantity',
      'Historical cost per pair (NPR)',
    ],
    [...edge('Brought forward', true), ...movements, ...edge('Closing', false)],
  )
}

export function closingTotals(rows: ReportRow[]): string | undefined {
  const amounts = rows.flatMap((row) => (row.closing ? [row.closing] : []))
  if (!amounts.length) return undefined
  const sum = (key: keyof LedgerBalance) =>
    amounts.reduce(
      (total, amount) => total + BigInt(amount[key].replace('.', '')),
      0n,
    )
  const money = (value: bigint) => {
    const sign = value < 0n ? '-' : ''
    const digits = String(value < 0n ? -value : value).padStart(3, '0')
    return sign + digits.slice(0, -2) + '.' + digits.slice(-2)
  }
  return (
    'Closing for matching accounts: NPR ' +
    money(sum('outstanding')) +
    ' due / NPR ' +
    money(sum('advance')) +
    ' advance.'
  )
}
