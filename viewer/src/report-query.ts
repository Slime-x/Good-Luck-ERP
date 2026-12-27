import { fromAd, inPeriod } from './calendar'
import type { Bounds, Period } from './calendar'
import type { CustomerRow, SupplierRow } from './accounts'
import {
  money as formatMoney,
  quantity as formatQuantity,
  pairs as formatPairs,
  stockStatus,
} from './format'
import { groupBy, indexBy, postings } from './postings'
import type { Projection } from './reporting'

export type Calendar = 'bs' | 'ad'
export type View =
  | 'customers'
  | 'customerLedger'
  | 'customerDispatches'
  | 'branches'
  | 'catalogue'
  | 'finished'
  | 'stockHistory'
  | 'variantDispatches'
  | 'variantProduction'
  | 'production'
  | 'wages'
  | 'packing'
  | 'suppliers'
  | 'supplierLedger'
  | 'supplierPurchases'
  | 'materials'
  | 'materialHistory'
  | 'sales'
  | 'dispatchLines'
  | 'customerActivity'
  | 'supplierActivity'
  | 'regions'
  | 'materialMovements'
  | 'correctionHistory'

export interface ReportQuery {
  readonly view: View
  readonly selection?: string
  readonly period: Period | { readonly mode: 'toCurrent' }
  readonly calendar: Calendar
  readonly region: string
  readonly location: string
  readonly search: string
  readonly page: number
  readonly sort?: { readonly column: number; readonly descending: boolean }
}

type Cell = string | bigint | null
interface Row {
  readonly id: string
  readonly cells: readonly Cell[]
  readonly open?: string
}
interface Table {
  readonly headings: readonly string[]
  readonly rows: readonly Row[]
  readonly money?: readonly number[]
  readonly quantity?: readonly number[]
  readonly unknown?: readonly number[]
}
export interface ReportPage {
  readonly headings: readonly string[]
  readonly rows: readonly {
    id: string
    cells: readonly string[]
    open?: string
  }[]
  readonly count: number
  readonly locations?: readonly { value: string; label: string }[]
  readonly details?: {
    readonly title: string
    readonly fields: readonly (readonly [string, string])[]
    readonly photo?: Blob
  }
  readonly balances?: readonly { label: string; value: string }[]
  readonly bounds?: Bounds
}
type Details = ReportPage['details']
type Balances = NonNullable<ReportPage['balances']>
type Report = ReturnType<Projection['report']>

const regions: Record<string, string> = {
  east: 'East',
  west: 'West',
  others: 'Others',
  notGiven: 'NG',
}
const label = (kind: string) =>
  kind
    .replace(/[A-Z]/g, (letter) => ' ' + letter.toLowerCase())
    .replace(/^./, (letter) => letter.toUpperCase())
const record = (id: string, cells: readonly Cell[], open?: string): Row => ({
  id,
  cells,
  open,
})
const text = (value: string | null | undefined) => value ?? 'Unavailable'
const balance = (label: string, due: bigint, advance: bigint) => ({
  label,
  value: `${formatMoney(due)} due · ${formatMoney(advance)} advance`,
})

const customerHeadings = [
  'Date',
  'Reference',
  'Customer',
  'Activity',
  'Charged',
  'Cash received',
  'Cash refunded',
  'Return credit',
  'Allocated cash',
  'Waived',
  'Advance applied',
  'Advance created',
  'Outstanding',
  'Advance',
  'Known realised change',
  'Unknown cash',
  'Unknown waiver',
  'Unknown return pairs',
]
const supplierHeadings = [
  'Date',
  'Reference',
  'Supplier',
  'Activity',
  'Amount',
  'Allocated',
  'Payable',
  'Advance',
]

export function createReportReader(projection: Projection) {
  const { records: r, photos } = projection.dataset
  const locations = indexBy(r.locations, (row) => row.id)
  const clients = indexBy(r.customers, (row) => row.id)
  const vendors = indexBy(r.suppliers, (row) => row.id)
  const branches = indexBy(r.customer_branches, (row) => row.id)
  const articles = indexBy(r.articles, (row) => row.id)
  const colours = indexBy(r.article_colours, (row) => row.id)
  const materials = indexBy(r.materials, (row) => row.id)
  const phones = groupBy(r.customer_phones, (row) => row.customer_id)
  const entities = indexBy(r.master_entities, (row) => row.id)
  const editedDispatches = new Set(
    r.dispatch_edits.map((row) => row.superseded_revision),
  )
  const dispatchStatus = (revision: bigint, effective: boolean) =>
    effective
      ? 'Effective'
      : editedDispatches.has(revision)
        ? 'Superseded'
        : 'Cancelled'
  const variantName = (id: string) => {
    const colour = colours.get(id)
    return colour
      ? `${articles.get(colour.article_id)?.article_number} · ${colour.name}`
      : id
  }
  const photo = (id: string | null | undefined) => {
    const bytes = id ? photos.get(id) : undefined
    return bytes
      ? new Blob([Uint8Array.from(bytes)], { type: 'image/png' })
      : undefined
  }
  let cached: { key: string; report: Report } | undefined

  return (q: ReportQuery): ReportPage => {
    const { calendar, selection } = q
    const currentPeriod: Period =
      q.period.mode === 'toCurrent' ? { mode: 'all' } : q.period
    const key = JSON.stringify(currentPeriod)
    if (cached?.key !== key)
      cached = { key, report: projection.report(currentPeriod) }
    const report = cached.report
    const postingCell = (p: CustomerRow['posting']) =>
      [p.dates[calendar], p.reference] as const
    const customerRow = (row: CustomerRow) =>
      record(String(row.posting.revision), [
        ...postingCell(row.posting),
        clients.get(row.customerId)?.name ?? null,
        label(row.kind),
        row.charged,
        row.cash > 0n ? row.cash : 0n,
        row.cash < 0n ? -row.cash : 0n,
        row.returnCredit,
        row.allocated,
        row.waived,
        row.advanceApplied,
        row.advanceCreated,
        row.balance.outstanding,
        row.balance.advance,
        row.knownRealisedChange,
        row.unknownCash,
        row.unknownWaiver,
        row.unknownReturnCostPairs,
      ])
    const supplierRow = (row: SupplierRow) =>
      record(String(row.posting.revision), [
        ...postingCell(row.posting),
        vendors.get(row.supplierId)?.name ?? null,
        label(row.kind),
        row.amount,
        row.allocated,
        row.balance.outstanding,
        row.balance.advance,
      ])

    let table: Table
    let details: Details
    let balances: Balances | undefined
    let options: ReportPage['locations']
    if (
      (q.view === 'customerLedger' ||
        q.view === 'customerDispatches' ||
        q.view === 'branches') &&
      selection
    ) {
      const ledger = projection.customerLedger(selection, q.period)
      const opening = r.opening_accounts
        .filter((row) => row.party_id === selection)
        .at(-1)
      details = {
        title: ledger.record.name,
        fields: [
          ['PAN', ledger.record.pan],
          [
            'Collection location',
            text(locations.get(ledger.record.collection_location_id)?.name),
          ],
          [
            'Phone',
            phones
              .get(selection)
              ?.map((row) => row.phone)
              .join(', ') || 'Unavailable',
          ],
          [
            'Opening historical cost',
            !opening
              ? 'Unavailable'
              : opening.historical_cost_paisa === null
                ? 'Unknown'
                : formatMoney(opening.historical_cost_paisa),
          ],
        ],
      }
      if (q.view === 'customerLedger') {
        balances = [
          balance(
            'Brought forward',
            ledger.broughtForward.outstanding,
            ledger.broughtForward.advance,
          ),
          balance(
            'Closing balance',
            ledger.closing.outstanding,
            ledger.closing.advance,
          ),
          balance(
            'Current balance',
            ledger.current.outstanding,
            ledger.current.advance,
          ),
        ]
      }
      table =
        q.view === 'branches'
          ? {
              headings: ['Branch', 'Location', 'Address'],
              rows: ledger.branches.map((row) =>
                record(row.id, [
                  row.name,
                  locations.get(row.location_id)?.name ?? null,
                  row.address,
                ]),
              ),
            }
          : q.view === 'customerDispatches'
            ? sales((item) => item.row.customer_id === selection)
            : {
                headings: customerHeadings,
                rows: ledger.rows.map(customerRow),
                money: [4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16],
              }
    } else if (
      (q.view === 'supplierLedger' || q.view === 'supplierPurchases') &&
      selection
    ) {
      const ledger = projection.supplierLedger(selection, currentPeriod)
      const row = ledger.record
      details = {
        title: row.name,
        fields: [
          ['Type', label(row.supplier_type)],
          ['PAN', text(row.pan)],
          ['Phone', text(row.phone)],
          [
            'Location',
            text(row.location_id ? locations.get(row.location_id)?.name : null),
          ],
          ['Contact details', text(row.contact_details)],
        ],
      }
      if (q.view === 'supplierLedger')
        balances = [
          balance(
            'Brought forward',
            ledger.broughtForward.outstanding,
            ledger.broughtForward.advance,
          ),
          balance(
            'Closing balance',
            ledger.closing.outstanding,
            ledger.closing.advance,
          ),
          balance(
            'Current balance',
            ledger.current.outstanding,
            ledger.current.advance,
          ),
        ]
      table =
        q.view === 'supplierPurchases'
          ? {
              headings: [
                'Date',
                'Reference',
                'Material',
                'Quantity',
                'Line cost',
                'Purchase total',
                'Notes',
              ],
              quantity: [3],
              money: [4, 5],
              unknown: [4],
              rows: report.supplierTransactions
                .filter(
                  ({ row, posting }) =>
                    row.supplier_id === selection &&
                    row.kind === 'purchase' &&
                    posting.action !== 'void',
                )
                .flatMap(({ row, posting, lines }) =>
                  lines.map((line) =>
                    record(`${row.revision}:${line.position}`, [
                      ...postingCell(posting),
                      materials.get(line.material_id)?.name ?? null,
                      line.quantity_millionths,
                      line.line_amount_paisa,
                      row.amount_paisa,
                      row.notes,
                    ]),
                  ),
                ),
            }
          : {
              headings: supplierHeadings,
              rows: ledger.rows.map(supplierRow),
              money: [4, 5, 6, 7],
            }
    } else if (
      ['stockHistory', 'variantDispatches', 'variantProduction'].includes(
        q.view,
      ) &&
      selection
    ) {
      const colour = colours.get(selection)
      const article = colour
        ? articles.get(colour.article_id)
        : articles.get(selection)
      const stock = report.finished.find((row) => row.colour.id === selection)
      if (article) {
        const cost =
          colour?.production_cost_paisa ?? article.production_cost_paisa
        details = {
          title: colour ? variantName(colour.id) : article.article_number,
          photo: photo(colour?.photo_id) ?? photo(article.photo_id),
          fields: [
            ['Sizes', article.size_range],
            [
              'Packing',
              `${label(article.packing_mode)} · ${article.pairs_per_carton} pairs per carton`,
            ],
            ['Current estimated cost per pair', formatMoney(cost)],
            [
              'Catalogue price per pair',
              formatMoney(article.selling_price_paisa),
            ],
            ...(stock
              ? ([
                  ['Sellable pairs', formatPairs(stock.sellablePairs)],
                  ['Packed cartons', formatPairs(stock.packedCartons)],
                  ['Unpacked pairs', formatPairs(stock.balance.unpacked)],
                  ['Damaged pairs', formatPairs(stock.balance.damaged)],
                ] as const)
              : []),
          ],
        }
      }
      const history = projection.inventoryHistory(selection, currentPeriod)
      if (q.view === 'stockHistory' && colour) {
        const describe = (value: typeof history.current) =>
          `${formatPairs(value.packed + value.unpacked - value.shortage)} sellable · ${formatPairs(value.damaged)} damaged`
        balances = [
          { label: 'Brought forward', value: describe(history.opening) },
          { label: 'Closing stock', value: describe(history.closing) },
        ]
      }
      table =
        q.view === 'variantDispatches'
          ? dispatchLines(selection)
          : q.view === 'variantProduction'
            ? production(selection)
            : !colour
              ? {
                  headings: [
                    'Colour',
                    'Sellable pairs',
                    'Packed cartons',
                    'Unpacked pairs',
                    'Damaged pairs',
                  ],
                  rows: report.finished
                    .filter((row) => row.article.id === selection)
                    .map((row) =>
                      record(row.colour.id, [
                        row.colour.name,
                        row.sellablePairs,
                        row.packedCartons,
                        row.balance.unpacked,
                        row.balance.damaged,
                      ]),
                    ),
                }
              : {
                  headings: [
                    'Date',
                    'Reference',
                    'Movement',
                    'Status',
                    'Sellable after',
                    'Packed pairs after',
                    'Unpacked after',
                    'Damaged after',
                    'Historical cost per pair',
                    'Originally deducted (packed · loose · shortage)',
                    'Effective deduction (packed · loose · shortage)',
                  ],
                  money: [8],
                  unknown: [8],
                  rows: history.rows.map((row) =>
                    record(String(row.posting.revision), [
                      ...postingCell(row.posting),
                      label(row.kind),
                      row.effective ? 'Effective' : 'Superseded',
                      row.after.packed +
                        row.after.unpacked -
                        row.after.shortage,
                      row.after.packed,
                      row.after.unpacked,
                      row.after.damaged,
                      row.kind === 'opening' || row.kind === 'openingCorrection'
                        ? row.historicalCostPerPair
                        : 'Unavailable',
                      row.originalQuantity
                        ? [
                            row.originalQuantity.packed,
                            row.originalQuantity.unpacked,
                            row.originalQuantity.shortage,
                          ]
                            .map(formatPairs)
                            .join(' · ')
                        : '—',
                      row.originalQuantity
                        ? [
                            row.quantity.packed,
                            row.quantity.unpacked,
                            row.quantity.shortage,
                          ]
                            .map(formatPairs)
                            .join(' · ')
                        : '—',
                    ]),
                  ),
                }
    } else if (q.view === 'materialHistory' && selection) {
      const current = report.materials.find(
        (row) => row.material.id === selection,
      )
      const history = projection.inventoryHistory(selection, currentPeriod)
      if (current)
        details = {
          title: current.material.name,
          fields: [
            ['Unit', current.unit.name],
            ['Current stock', formatQuantity(current.quantity)],
            [
              'Recommended minimum',
              formatQuantity(current.material.minimum_stock_millionths),
            ],
            ['Alert', stockStatus(current.negative, current.low)],
          ],
        }
      balances = [
        {
          label: 'Brought forward',
          value: formatQuantity(history.opening.material),
        },
        {
          label: 'Closing stock',
          value: formatQuantity(history.closing.material),
        },
      ]
      table = materialMovements(history.rows)
    } else {
      switch (q.view) {
        case 'customers': {
          const eligible = report.customerBalances.filter(
            (row) => !q.region || q.region === row.collectionLocation.region,
          )
          options = [
            ...new Map(
              eligible.map(({ collectionLocation: location }) => [
                location.id,
                { value: location.id, label: location.name },
              ]),
            ).values(),
          ].sort((a, b) => a.label.localeCompare(b.label))
          table = {
            headings: [
              'Customer',
              'Location',
              'Region',
              'Outstanding',
              'Advance',
            ],
            money: [3, 4],
            rows: eligible
              .filter(
                (row) =>
                  !q.location || row.collectionLocation.id === q.location,
              )
              .map(
                ({ record: customer, collectionLocation, balance: amounts }) =>
                  record(
                    customer.id,
                    [
                      customer.name,
                      collectionLocation.name,
                      regions[collectionLocation.region] ??
                        collectionLocation.region,
                      amounts.current.outstanding,
                      amounts.current.advance,
                    ],
                    customer.id,
                  ),
              ),
          }
          break
        }
        case 'suppliers':
          table = {
            headings: ['Supplier', 'Location', 'Payable', 'Advance'],
            money: [2, 3],
            rows: report.supplierBalances.map(
              ({ record: row, balance: amounts }) =>
                record(
                  row.id,
                  [
                    row.name,
                    row.location_id
                      ? (locations.get(row.location_id)?.name ?? null)
                      : null,
                    amounts.current.outstanding,
                    amounts.current.advance,
                  ],
                  row.id,
                ),
            ),
          }
          break
        case 'catalogue':
          table = {
            headings: [
              'Article',
              'Sizes',
              'Packing',
              'Estimated cost per pair',
              'Catalogue price per pair',
              'Status',
            ],
            money: [3, 4],
            rows: r.articles.map((row) =>
              record(
                row.id,
                [
                  row.article_number,
                  row.size_range,
                  label(row.packing_mode),
                  row.production_cost_paisa,
                  row.selling_price_paisa,
                  entities.get(row.id)?.archived ? 'Archived' : 'Active',
                ],
                row.id,
              ),
            ),
          }
          break
        case 'finished':
          table = {
            headings: [
              'Article',
              'Colour',
              'Sellable pairs',
              'Packed cartons',
              'Unpacked pairs',
              'Damaged pairs',
              'Status',
            ],
            rows: report.finished.map(
              ({
                article,
                colour,
                balance,
                sellablePairs,
                packedCartons,
                archived,
              }) =>
                record(
                  colour.id,
                  [
                    article.article_number,
                    colour.name,
                    sellablePairs,
                    packedCartons,
                    balance.unpacked,
                    balance.damaged,
                    sellablePairs < 0n
                      ? 'Negative stock'
                      : archived
                        ? 'Archived'
                        : 'Active',
                  ],
                  colour.id,
                ),
            ),
          }
          break
        case 'materials':
          table = {
            headings: ['Material', 'Unit', 'On hand', 'Minimum', 'Alert'],
            quantity: [2, 3],
            rows: report.materials.map((row) =>
              record(
                row.material.id,
                [
                  row.material.name,
                  row.unit.name,
                  row.quantity,
                  row.material.minimum_stock_millionths,
                  stockStatus(row.negative, row.low),
                ],
                row.material.id,
              ),
            ),
          }
          break
        case 'sales':
          table = sales()
          break
        case 'dispatchLines':
          table = dispatchLines()
          break
        case 'production':
          table = production()
          break
        case 'wages':
        case 'packing':
          table = {
            headings: [
              'Date',
              'Reference',
              'Department',
              'Type',
              'Cash paid',
              'Covered from',
              'Covered through',
              'Status',
              'Notes',
            ],
            money: [4],
            rows: report.wages
              .filter(
                ({ row }) =>
                  q.view !== 'packing' || row.department === 'packing',
              )
              .map(({ row, posting }) =>
                record(String(row.revision), [
                  ...postingCell(posting),
                  label(row.department),
                  label(row.payment_type),
                  row.amount_paisa,
                  row.covered_from ? convert(row.covered_from) : null,
                  row.covered_through ? convert(row.covered_through) : null,
                  posting.action === 'void' ? 'Voided' : 'Effective',
                  row.notes,
                ]),
              ),
          }
          break
        case 'customerActivity':
          table = {
            headings: customerHeadings,
            rows: report.customerRows.map(customerRow),
            money: [4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16],
          }
          break
        case 'supplierActivity':
          table = {
            headings: supplierHeadings,
            rows: report.supplierRows.map(supplierRow),
            money: [4, 5, 6, 7],
          }
          break
        case 'regions':
          table = {
            headings: [
              'Region',
              'Current outstanding',
              'Current advance',
              'Brought-forward due',
              'Closing due',
              'Closing advance',
            ],
            money: [1, 2, 3, 4, 5],
            rows: report.regions.map((row) =>
              record(row.region, [
                regions[row.region]!,
                row.current.outstanding,
                row.current.advance,
                row.broughtForward.outstanding,
                row.closing.outstanding,
                row.closing.advance,
              ]),
            ),
          }
          break
        case 'materialMovements':
          table = materialMovements(report.materialMovements)
          break
        case 'correctionHistory':
          table = correctionHistory()
          break
        default:
          table = { headings: [], rows: [] }
      }
    }
    const search = q.search.trim().toLowerCase()
    const filtered = search
      ? table.rows.filter((row) =>
          row.cells.some((value, i) =>
            display(table, value, i).toLowerCase().includes(search),
          ),
        )
      : [...table.rows]
    if (q.sort) {
      const { column, descending } = q.sort
      filtered.sort((a, b) => {
        const x = a.cells[column],
          y = b.cells[column]
        if (x === null || x === undefined)
          return y === null || y === undefined ? 0 : 1
        if (y === null || y === undefined) return -1
        const compare =
          typeof x === 'bigint' && typeof y === 'bigint'
            ? x < y
              ? -1
              : x > y
                ? 1
                : 0
            : String(x).localeCompare(String(y), 'en', { numeric: true })
        return descending ? -compare : compare
      })
    }
    const offset = Math.max(0, q.page) * 100
    return {
      headings: table.headings,
      count: filtered.length,
      locations: options,
      details,
      balances,
      bounds: report.bounds,
      rows: filtered.slice(offset, offset + 100).map((row) => ({
        id: row.id,
        open: row.open,
        cells: row.cells.map((value, index) => display(table, value, index)),
      })),
    }

    function convert(ad: string) {
      return calendar === 'ad' ? ad : fromAd(ad).bs
    }
    function sales(
      predicate: (row: Report['sales'][number]) => boolean = () => true,
    ): Table {
      return {
        headings: [
          'Date',
          'Reference',
          'Customer',
          'Branch',
          'Pairs',
          'Revenue',
          'Estimated cost',
          'Status',
        ],
        money: [5, 6],
        rows: report.sales
          .filter(predicate)
          .map(({ row, posting, effective }) =>
            record(
              String(row.revision),
              [
                ...postingCell(posting),
                clients.get(row.customer_id)?.name ?? null,
                row.branch_id
                  ? (branches.get(row.branch_id)?.name ?? null)
                  : null,
                row.total_pairs,
                row.revenue_paisa,
                row.estimated_cost_paisa,
                dispatchStatus(row.revision, effective),
              ],
              String(row.revision),
            ),
          ),
      }
    }
    function dispatchLines(variant?: string): Table {
      const candidates =
        selection && !variant ? projection.report().sales : report.sales
      const eventId = candidates.find(
        ({ row }) => String(row.revision) === selection,
      )?.posting.eventId
      return {
        headings: [
          'Date',
          'Reference',
          'Customer',
          'Variant',
          'Pairs',
          'Price per pair',
          'Estimated line cost',
          'Status',
        ],
        money: [5, 6],
        rows: candidates
          .filter(
            ({ posting }) =>
              !selection || variant || posting.eventId === eventId,
          )
          .flatMap(({ row, posting, lines, effective }) =>
            lines
              .filter((line) => !variant || line.colour_id === variant)
              .map((line) =>
                record(`${row.revision}:${line.position}`, [
                  ...postingCell(posting),
                  clients.get(row.customer_id)?.name ?? null,
                  variantName(line.colour_id),
                  line.total_pairs,
                  line.selling_price_paisa,
                  line.estimated_cost_paisa * line.total_pairs,
                  dispatchStatus(row.revision, effective),
                ]),
              ),
          ),
      }
    }
    function correctionHistory(): Table {
      const p = postings(r)
      const rows: Row[] = []
      function add(
        kind: string,
        revision: bigint,
        originalRevision: bigint,
        original: Cell,
        revised: Cell,
        key = '',
      ) {
        const changed = p.source(revision)
        if (!inPeriod(changed.dates.ad, report.bounds)) return
        const prior = p.source(originalRevision)
        rows.push(
          record(`${revision}:${kind}:${key}`, [
            ...postingCell(changed),
            kind,
            prior.dates[calendar],
            original,
            revised,
            changed.reason,
            String(revision),
          ]),
        )
      }
      const dispatches = indexBy(r.dispatches, (row) => row.revision)
      const sale = (row: (typeof r.dispatches)[number] | undefined) =>
        row &&
        `${formatPairs(row.total_pairs)} pairs · ${formatMoney(row.revenue_paisa)} revenue · ${formatMoney(row.estimated_cost_paisa)} cost`
      for (const row of r.dispatch_edits) {
        add(
          'Dispatch',
          row.revision,
          row.superseded_revision,
          sale(dispatches.get(row.superseded_revision)) ?? null,
          sale(dispatches.get(row.revision)) ?? null,
        )
      }
      for (const row of r.customer_receipt_date_corrections) {
        add(
          'Receipt date',
          row.revision,
          row.receipt_revision,
          p.source(row.receipt_revision).dates[calendar],
          p.source(row.revision).dates[calendar],
        )
      }
      const refunds = indexBy(r.customer_refunds, (row) => row.revision)
      for (const row of r.customer_refund_corrections) {
        const original = refunds.get(row.refund_revision)
        add(
          'Refund',
          row.revision,
          row.refund_revision,
          original ? formatMoney(original.cash_paisa) : null,
          formatMoney(row.cash_paisa),
        )
      }
      const returnLines = new Map(
        r.customer_return_lines.map((row) => [
          `${row.revision}:${row.position}`,
          row,
        ]),
      )
      const returnChanges = r.customer_return_replay
        .filter((row) => row.kind === 'line')
        .sort((a, b) =>
          a.revision < b.revision ? -1 : a.revision > b.revision ? 1 : 0,
        )
      const returnValues = new Map<
        string,
        { credit: bigint; cost: bigint | null }
      >()
      const returnAmount = ({
        credit,
        cost,
      }: {
        credit: bigint
        cost: bigint | null
      }) =>
        `${formatMoney(credit)} credit · ${cost === null ? 'Unknown cost' : `${formatMoney(cost)} cost per pair`}`
      for (const row of returnChanges) {
        const key = `${row.return_revision}:${row.line_position}`
        const line = returnLines.get(key)
        if (!line) continue
        const prior = returnValues.get(key) ?? {
          credit: line.credit_paisa,
          cost: line.cost_per_pair_paisa,
        }
        const next = {
          credit: prior.credit + row.amount_paisa,
          cost: prior.cost === null ? null : prior.cost + row.cost_paisa,
        }
        add(
          'Return line',
          row.revision,
          row.return_revision,
          returnAmount(prior),
          returnAmount(next),
          key,
        )
        returnValues.set(key, next)
      }
      const openingPrior = new Map<
        string,
        (typeof r.opening_accounts)[number]
      >()
      const opening = [...r.opening_accounts].sort((a, b) =>
        a.revision < b.revision ? -1 : a.revision > b.revision ? 1 : 0,
      )
      const openingValue = (row: (typeof r.opening_accounts)[number]) =>
        row.party_kind === 'supplier'
          ? formatMoney(row.amount_paisa)
          : `${formatMoney(row.amount_paisa)} · ${row.historical_cost_paisa === null ? 'Unknown cost' : `${formatMoney(row.historical_cost_paisa)} cost`}`
      for (const row of opening) {
        const prior = openingPrior.get(row.party_id)
        if (prior && openingValue(prior) !== openingValue(row))
          add(
            `${label(row.party_kind)} opening`,
            row.revision,
            prior.revision,
            openingValue(prior),
            openingValue(row),
            row.party_id,
          )
        openingPrior.set(row.party_id, row)
      }
      const supplyPrior = new Map<
        string,
        (typeof r.supplier_material_writes)[number]
      >()
      const historical = new Set(
        r.historical_supplier_writes.map((row) => row.revision),
      )
      const materialLines = groupBy(
        r.material_transaction_lines,
        (row) => row.revision,
      )
      const supply = [...r.supplier_material_writes].sort((a, b) =>
        a.revision < b.revision ? -1 : a.revision > b.revision ? 1 : 0,
      )
      function supplierValue(row: (typeof supply)[number]) {
        return [
          row.amount_paisa === null ? '' : formatMoney(row.amount_paisa),
          ...(materialLines.get(row.revision) ?? []).map(
            (line) =>
              `${materials.get(line.material_id)?.name ?? line.material_id} ${formatQuantity(line.quantity_millionths)}`,
          ),
        ]
          .filter(Boolean)
          .join(' · ')
      }
      for (const row of supply) {
        const event = p.source(row.revision)
        const prior = supplyPrior.get(event.eventId)
        if (prior && historical.has(row.revision))
          add(
            label(row.kind),
            row.revision,
            prior.revision,
            supplierValue(prior),
            supplierValue(row),
          )
        supplyPrior.set(event.eventId, row)
      }
      return {
        headings: [
          'Effective date',
          'Reference',
          'Correction',
          'Previous date',
          'Previous values',
          'Corrected values',
          'Reason',
          'Audit revision',
        ],
        rows,
      }
    }
    function production(variant?: string): Table {
      return {
        headings: [
          'Date',
          'Reference',
          'Department',
          'Variant',
          'Article pairs',
          'Daily department pairs',
          'Coverage',
          'Settlement reference',
        ],
        rows: report.production.flatMap(({ row, posting, settlement, lines }) =>
          lines
            .filter((line) => !variant || line.colour_id === variant)
            .map((line) =>
              record(`${row.revision}:${line.position}`, [
                ...postingCell(posting),
                label(row.department),
                variantName(line.colour_id),
                line.pairs,
                row.total_pairs,
                settlement ? 'Settled' : 'Unpaid',
                settlement?.reference ?? null,
              ]),
            ),
        ),
      }
    }
    function materialMovements(rows: Report['materialMovements']): Table {
      return {
        headings: [
          'Date',
          'Reference',
          'Material',
          'Movement',
          'Status',
          'Movement quantity (units)',
          'On hand after',
        ],
        quantity: [5, 6],
        rows: rows.map((row, i) =>
          record(`${row.posting.revision}:${i}`, [
            ...postingCell(row.posting),
            materials.get(row.targetId)?.name ?? null,
            label(row.kind),
            row.effective ? 'Effective' : 'Superseded',
            row.observed
              ? row.after.material - row.before.material
              : row.quantity.material,
            row.after.material,
          ]),
        ),
      }
    }
  }
}

function display(table: Table, value: Cell, index: number) {
  if (value === null)
    return table.unknown?.includes(index) ? 'Unknown' : 'Unavailable'
  if (typeof value === 'string') return value
  if (table.money?.includes(index)) return formatMoney(value)
  if (table.quantity?.includes(index)) return formatQuantity(value)
  return formatPairs(value)
}
