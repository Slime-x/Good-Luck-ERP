import { lazy, Suspense, useCallback, useMemo, useState } from 'react'
import { Button } from '../components/ui/button'
import { useList, useQuery } from '../master/data'
import {
  Field,
  Heading,
  Load,
  Message,
  Select,
  Table,
  Text,
} from '../master/ui'
import {
  reporting,
  type AccountWindow,
  type GlobalView,
  type InventoryReportTarget,
  type ReportPeriod,
} from '../native/reporting'
import type { TabId } from '../workspace/record-tabs'
import { ReportPeriodFilter, type ReportCalendar } from './period'
import {
  closingTotals,
  collectionTable,
  customerBalances,
  inventoryTable,
  inventoryWindows,
  stockQuantity,
  ledgerTable,
  regions,
  type BalanceOrder,
  type ReportTable,
} from './tables'

import {
  customerStatement,
  internalReport,
  periodText,
  type Printable,
} from './print/model'
const PrintPreview = lazy(async () => ({
  default: (await import('./print/preview')).PrintPreview,
}))

type PrintOptions = {
  title: string
  period: string
  notes?: string[]
  statement?: Printable
}

const globalViews: Record<GlobalView, string> = {
  sales: 'Dispatches and sales',
  customerActivity: 'Customer cash, allocations and returns',
  supplierTransactions: 'Supplier and material transactions',
  shoes: 'Finished shoe production',
  uppers: 'Upper production',
  wagePayments: 'Department wage payments',
  packingPayments: 'Packing payments',
  wageSettlements: 'Wage settlement coverage',
}
const views = {
  customerBalances: 'Outstanding customers',
  customerAdvances: 'Customer advances',
  regional: 'Regional collections',
  supplierBalances: 'Supplier balances',
  customerLedger: 'Customer ledger',
  supplierLedger: 'Supplier ledger',
  inventoryLedger: 'Article and material movements',
  ...globalViews,
}
export type ReportSelection = {
  view: string
  period: ReportPeriod
  calendar: ReportCalendar
}
type View = keyof typeof views
type Context = {
  period: ReportPeriod
  calendar: ReportCalendar
  onOpen: (tab: TabId) => void
}

export function ReportsWorkspace({
  initial,
  onOpen,
}: {
  initial?: ReportSelection
  onOpen: Context['onOpen']
}) {
  const [view, setView] = useState<View>(
    initial && Object.hasOwn(views, initial.view)
      ? (initial.view as View)
      : 'customerBalances',
  )
  const [period, setPeriod] = useState<ReportPeriod>(
    initial?.period ?? { mode: 'all' },
  )
  const [calendar, setCalendar] = useState<ReportCalendar>(
    initial?.calendar ?? 'bs',
  )
  const context = { period, calendar, onOpen }
  return (
    <div className="space-y-4">
      <Heading title="Reports" />
      <Field label="Report">
        <Select
          value={view}
          onChange={(event) => setView(event.target.value as View)}
        >
          {Object.entries(views).map(([id, label]) => (
            <option key={id} value={id}>
              {label}
            </option>
          ))}
        </Select>
      </Field>
      <ReportPeriodFilter
        calendar={calendar}
        onCalendar={setCalendar}
        onPeriod={setPeriod}
      />
      {Object.hasOwn(globalViews, view) ? (
        <GlobalRows key={view} view={view as GlobalView} {...context} />
      ) : view === 'customerLedger' || view === 'supplierLedger' ? (
        <PartyLedger
          key={view}
          customer={view === 'customerLedger'}
          {...context}
        />
      ) : view === 'inventoryLedger' ? (
        <StockLedger {...context} />
      ) : (
        <Balances key={view} view={view} {...context} />
      )}
    </div>
  )
}

export function ReportRows({
  data,
  onOpen,
  print,
}: {
  data: ReportTable
  onOpen: Context['onOpen']
  print?: PrintOptions
}) {
  const [document, setDocument] = useState<Printable>()
  const [search, setSearch] = useState('')
  const [page, setPage] = useState(0)
  const [limit, setLimit] = useState(100)
  const indexed = useMemo(
    () =>
      data.rows.map((row) => ({
        row,
        text: row.cells.join(' ').toLocaleLowerCase(),
      })),
    [data.rows],
  )
  const term = search.trim().toLocaleLowerCase()
  const matches = term
    ? indexed
        .filter((entry) => entry.text.includes(term))
        .map((entry) => entry.row)
    : data.rows
  const totals = closingTotals(matches)
  const pages = Math.max(1, Math.ceil(matches.length / limit))
  const visiblePage = Math.min(page, pages - 1)
  return (
    <div className="space-y-3">
      <div className="flex flex-wrap items-end gap-3">
        <Field label="Search rows">
          <Text
            type="search"
            value={search}
            onChange={(event) => {
              setSearch(event.target.value)
              setPage(0)
            }}
          />
        </Field>
        <Field label="Rows per page">
          <Select
            value={limit}
            onChange={(event) => {
              setLimit(Number(event.target.value))
              setPage(0)
            }}
          >
            {[25, 50, 100].map((size) => (
              <option key={size}>{size}</option>
            ))}
          </Select>
        </Field>
      </div>
      {totals && <p className="text-sm">{totals}</p>}
      {print && (
        <div className="flex flex-wrap gap-2">
          {print.statement && (
            <Button
              variant="outline"
              onClick={() => setDocument(print.statement)}
            >
              Preview customer statement
            </Button>
          )}
          <Button
            variant="outline"
            onClick={() =>
              setDocument(
                internalReport(
                  print.title,
                  print.period,
                  { columns: data.columns, rows: matches },
                  [...(print.notes ?? []), ...(totals ? [totals] : [])],
                ),
              )
            }
          >
            Preview internal report
          </Button>
        </div>
      )}
      {document && (
        <Suspense fallback={<p role="status">Preparing preview…</p>}>
          <PrintPreview
            model={document}
            onDismiss={() => setDocument(undefined)}
          />
        </Suspense>
      )}
      {!matches.length ? (
        <Message>No rows match this report.</Message>
      ) : (
        <Table columns={data.columns}>
          {matches
            .slice(visiblePage * limit, (visiblePage + 1) * limit)
            .map((row) => (
              <tr key={row.key}>
                {row.cells.map((cell, i) => (
                  <td key={i}>
                    {row.target &&
                    i === (data.columns[1] === 'Reference' ? 1 : 0) ? (
                      <Button
                        variant="ghost"
                        onClick={() => {
                          if (row.target) onOpen(row.target)
                        }}
                      >
                        {cell}
                      </Button>
                    ) : (
                      cell
                    )}
                  </td>
                ))}
              </tr>
            ))}
        </Table>
      )}
      <div className="flex flex-wrap items-center gap-3 text-sm">
        <span role="status">
          {matches.length} rows · Page {visiblePage + 1} of {pages}
        </span>
        <Button
          variant="outline"
          disabled={visiblePage === 0}
          onClick={() => setPage(visiblePage - 1)}
        >
          Previous page
        </Button>
        <Button
          variant="outline"
          disabled={visiblePage === pages - 1}
          onClick={() => setPage(visiblePage + 1)}
        >
          Next page
        </Button>
      </div>
    </div>
  )
}

function GlobalRows({
  view,
  period,
  calendar,
  onOpen,
}: Context & { view: GlobalView }) {
  const query = useQuery(
    useCallback(() => reporting.globalLedger({ view, period }), [view, period]),
  )
  return (
    <Load queries={[query]}>
      {() => {
        if (!query.data) return null
        return (
          <>
            <WindowLabel snapshot={query.data} calendar={calendar} />
            <ReportRows
              data={ledgerTable(query.data.data, calendar)}
              print={{
                title: globalViews[view],
                period: periodText(query.data, calendar),
              }}
              onOpen={onOpen}
            />
          </>
        )
      }}
    </Load>
  )
}

function Balances({
  view,
  period,
  calendar,
  onOpen,
}: Context & { view: View }) {
  const query = useQuery(useCallback(() => reporting.summary(period), [period]))
  const [region, setRegion] = useState('')
  const [location, setLocation] = useState('')
  const [order, setOrder] = useState<BalanceOrder>('nameAsc')
  const [status, setStatus] = useState(
    view === 'customerAdvances' ? 'advance' : 'due',
  )
  return (
    <Load queries={[query]}>
      {() => {
        if (!query.data) return null
        const { customers, suppliers } = query.data.data
        if (view === 'supplierBalances')
          return (
            <>
              <WindowLabel snapshot={query.data} calendar={calendar} />
              <ReportRows
                onOpen={onOpen}
                print={{
                  title: 'Supplier balances',
                  period: periodText(query.data, calendar),
                  notes: ['Amounts in NPR'],
                }}
                data={{
                  columns: [
                    'Supplier',
                    'Location',
                    'Brought forward due',
                    'Movement in due',
                    'Closing due',
                    'Closing advance',
                  ],
                  rows: suppliers.map(({ supplier, balances }) => ({
                    key: supplier.id,
                    cells: [
                      supplier.name,
                      supplier.locationName ?? '',
                      balances.broughtForward.outstanding,
                      balances.periodMovement.outstanding,
                      balances.closing.outstanding,
                      balances.closing.advance,
                    ],
                    target: ('supplier:' + supplier.id) as TabId,
                    closing: balances.closing,
                  })),
                }}
              />
            </>
          )
        const locations = [
          ...new Map(
            customers.map(({ customer }) => [
              customer.collectionLocation.id,
              customer.collectionLocation.name,
            ]),
          ),
        ].sort((a, b) => a[1].localeCompare(b[1]))
        const selected = customerBalances(customers, {
          region,
          location,
          status,
          search: '',
          order,
        })
        return (
          <>
            <WindowLabel snapshot={query.data} calendar={calendar} />
            <div className="flex flex-wrap gap-3">
              <Field label="Collection region">
                <Select
                  value={region}
                  onChange={(event) => setRegion(event.target.value)}
                >
                  <option value="">All regions</option>
                  {Object.entries(regions).map(([id, label]) => (
                    <option key={id} value={id}>
                      {label}
                    </option>
                  ))}
                </Select>
              </Field>
              <Field label="Collection location">
                <Select
                  value={location}
                  onChange={(event) => setLocation(event.target.value)}
                >
                  <option value="">All locations</option>
                  {locations.map(([id, label]) => (
                    <option key={id} value={id}>
                      {label}
                    </option>
                  ))}
                </Select>
              </Field>
              <Field label="Balance status">
                <Select
                  value={status}
                  onChange={(event) => setStatus(event.target.value)}
                >
                  <option value="due">Outstanding due</option>
                  <option value="advance">Available advance</option>
                  <option value="zero">Zero balance</option>
                  <option value="all">All accounts</option>
                </Select>
              </Field>
              <Field label="Sort balances">
                <Select
                  value={order}
                  onChange={(event) =>
                    setOrder(event.target.value as BalanceOrder)
                  }
                >
                  <option value="nameAsc">Name A–Z</option>
                  <option value="nameDesc">Name Z–A</option>
                  <option value="dueAsc">Due low to high</option>
                  <option value="dueDesc">Due high to low</option>
                </Select>
              </Field>
            </div>
            <ReportRows
              onOpen={onOpen}
              data={collectionTable(selected, view === 'regional')}
              print={{
                title: views[view],
                period: periodText(query.data, calendar),
                notes: [
                  'Amounts in NPR',
                  region
                    ? 'Collection region: ' +
                      regions[region as keyof typeof regions]
                    : 'All collection regions',
                ],
              }}
            />
          </>
        )
      }}
    </Load>
  )
}

function PartyLedger({
  customer,
  period,
  calendar,
  onOpen,
}: Context & { customer: boolean }) {
  const customers = useList('customer')
  const suppliers = useList('supplier')
  const [id, setId] = useState('')
  const [toCurrent, setToCurrent] = useState(false)
  const query = useQuery(
    useCallback(async () => {
      if (!id) return { kind: 'empty' } as const
      if (customer)
        return {
          kind: 'customer',
          snapshot: await reporting.customerLedger({
            customerId: id,
            period: toCurrent ? { mode: 'toCurrent' } : period,
          }),
        } as const
      return {
        kind: 'supplier',
        snapshot: await reporting.supplierLedger({ supplierId: id, period }),
      } as const
    }, [id, customer, toCurrent, period]),
  )
  return (
    <>
      <Field label={customer ? 'Customer' : 'Supplier'}>
        <Select value={id} onChange={(event) => setId(event.target.value)}>
          <option value="">Select an account</option>
          {(customer ? customers : suppliers).data?.map((item) => (
            <option key={item.id} value={item.id}>
              {item.name}
            </option>
          ))}
        </Select>
      </Field>
      {customer && (
        <label className="flex items-center gap-2">
          <input
            type="checkbox"
            checked={toCurrent}
            onChange={(event) => setToCurrent(event.target.checked)}
          />{' '}
          To current
        </label>
      )}
      <Load queries={[query]}>
        {() => {
          if (!query.data || query.data.kind === 'empty') return null
          const { snapshot } = query.data
          const data =
            query.data.kind === 'customer'
              ? {
                  columns: [
                    'Date',
                    'Reference',
                    'Activity',
                    'Charge',
                    'Cash in',
                    'Refund',
                    'Return credit',
                    'Allocated cash',
                    'Waiver',
                    'Due',
                    'Advance',
                    'Known realised estimate',
                    'Unknown cost exposure',
                    'Audit reason',
                  ],
                  rows: query.data.snapshot.data.ledger.rows.map((x) => ({
                    key: x.eventId + (x.revision ?? ''),
                    cells: [
                      x.dates[calendar],
                      x.reference,
                      x.kind,
                      x.charged,
                      x.cashReceived,
                      x.cashRefunded,
                      x.returnCredit,
                      x.allocatedCash,
                      x.waived,
                      x.balance.outstanding,
                      x.balance.advance,
                      x.realisedMarginChange,
                      [
                        x.unknownCash !== '0.00'
                          ? 'NPR ' + x.unknownCash + ' allocated cash'
                          : '',
                        x.unknownWaiver !== '0.00'
                          ? 'NPR ' + x.unknownWaiver + ' waived'
                          : '',
                        x.unknownReturnCostPairs !== '0'
                          ? x.unknownReturnCostPairs + ' returned pairs'
                          : '',
                      ]
                        .filter(Boolean)
                        .join(' / '),
                      x.audit?.reason ?? '',
                    ],
                  })),
                }
              : {
                  columns: [
                    'Date',
                    'Reference',
                    'Activity',
                    'Amount',
                    'Allocated',
                    'Due',
                    'Advance',
                  ],
                  rows: query.data.snapshot.data.rows.map((x) => ({
                    key: x.source.posting.revision,
                    cells: [
                      x.dates[calendar],
                      x.source.posting.reference,
                      x.kind,
                      x.amount,
                      x.allocated,
                      x.balance.outstanding,
                      x.balance.advance,
                    ],
                  })),
                }
          return (
            <>
              <WindowLabel snapshot={snapshot} calendar={calendar} />
              <BalancesLabel balances={snapshot.data.balances} />
              <ReportRows
                data={data}
                onOpen={onOpen}
                print={{
                  title:
                    query.data.kind === 'customer'
                      ? 'Internal customer ledger'
                      : 'Supplier ledger',
                  period: periodText(snapshot, calendar),
                  notes: [
                    query.data.kind === 'customer'
                      ? query.data.snapshot.data.customer.name
                      : query.data.snapshot.data.supplier.name,
                    balanceText(snapshot.data.balances),
                  ],
                  statement:
                    query.data.kind === 'customer'
                      ? customerStatement(query.data.snapshot, calendar)
                      : undefined,
                }}
              />
            </>
          )
        }}
      </Load>
    </>
  )
}

function balanceText(balances: AccountWindow) {
  return (
    'Brought forward: NPR ' +
    balances.broughtForward.outstanding +
    ' due / NPR ' +
    balances.broughtForward.advance +
    ' advance. Closing: NPR ' +
    balances.closing.outstanding +
    ' due / NPR ' +
    balances.closing.advance +
    ' advance.'
  )
}

function BalancesLabel({ balances }: { balances: AccountWindow }) {
  return <p className="text-sm">{balanceText(balances)}</p>
}

function StockLedger({ period, calendar, onOpen }: Context) {
  const articles = useList('article')
  const materials = useList('material')
  const [kind, setKind] = useState<InventoryReportTarget['kind']>('article')
  const [id, setId] = useState('')
  const query = useQuery(
    useCallback(
      async () =>
        id
          ? reporting.inventoryLedger({
              period,
              target:
                kind === 'article'
                  ? { kind, articleId: id }
                  : { kind, materialId: id },
            })
          : null,
      [id, kind, period],
    ),
  )
  return (
    <>
      <div className="flex gap-3">
        <Field label="Stock type">
          <Select
            value={kind}
            onChange={(event) => {
              setKind(event.target.value as InventoryReportTarget['kind'])
              setId('')
            }}
          >
            <option value="article">Article</option>
            <option value="material">Material</option>
          </Select>
        </Field>
        <Field label="Stock item">
          <Select value={id} onChange={(event) => setId(event.target.value)}>
            <option value="">Select stock</option>
            {(kind === 'article' ? articles.data : materials.data)?.map(
              (item) => (
                <option key={item.id} value={item.id}>
                  {item.kind === 'article' ? item.articleNumber : item.name}
                </option>
              ),
            )}
          </Select>
        </Field>
      </div>
      <Load queries={[query]}>
        {() =>
          query.data && (
            <>
              <WindowLabel snapshot={query.data} calendar={calendar} />
              <ul className="space-y-1 text-sm">
                {inventoryWindows(query.data.data).map(({ name, window }) => (
                  <li key={name}>
                    <strong>{name}</strong> · Brought forward{' '}
                    {stockQuantity(window.broughtForward)} · Movement{' '}
                    {stockQuantity(window.periodMovement)} · Closing{' '}
                    {stockQuantity(window.closing.quantity)}
                  </li>
                ))}
              </ul>
              <ReportRows
                data={inventoryTable(query.data.data, calendar)}
                print={{
                  title:
                    query.data.data.kind === 'article'
                      ? 'Article movement ledger - ' +
                        query.data.data.articleNumber
                      : 'Material movement ledger - ' +
                        query.data.data.material.name,
                  period: periodText(query.data, calendar),
                  notes:
                    inventoryWindows(query.data.data).length <= 5
                      ? inventoryWindows(query.data.data).map(
                          ({ name, window }) =>
                            name +
                            ': Brought forward ' +
                            stockQuantity(window.broughtForward) +
                            ' / Closing ' +
                            stockQuantity(window.closing.quantity),
                        )
                      : [],
                }}
                onOpen={onOpen}
              />
            </>
          )
        }
      </Load>
    </>
  )
}

function WindowLabel({
  snapshot,
  calendar,
}: {
  snapshot: {
    fromDates: Record<ReportCalendar, string> | null
    throughDates: Record<ReportCalendar, string> | null
  }
  calendar: ReportCalendar
}) {
  return (
    <p className="text-sm text-muted-foreground">
      {snapshot.fromDates || snapshot.throughDates
        ? [
            snapshot.fromDates?.[calendar] ?? 'First activity',
            'to',
            snapshot.throughDates?.[calendar] ?? 'Latest activity',
            calendar.toUpperCase(),
          ].join(' ')
        : 'All dates'}
    </p>
  )
}
