import { useEffect, useState } from 'react'
import { ArrowLeft } from 'lucide-react'
import { calendarDate, fromAd, type Period } from './calendar'
import type { DatasetLoader } from './loader'
import { Overview } from './overview'
import type { LoadedDataset } from './protocol'
import type { Calendar, ReportPage, View } from './report-query'
import { DataTable, Metric, Pager, SearchBox } from './ui'
import { asIssue } from './validation'

type FilterPeriod = Period | { mode: 'toCurrent' }
const all: Period = { mode: 'all' }

export function PeriodControls({
  calendar,
  change,
  toCurrent,
}: {
  calendar: Calendar
  change: (period: FilterPeriod) => void
  toCurrent?: boolean
}) {
  const [mode, setMode] = useState<FilterPeriod['mode']>('all')
  const [dates, setDates] = useState({ from: '', through: '', year: '' })
  const [entryCalendar, setEntryCalendar] = useState(calendar)
  const [error, setError] = useState('')
  function apply() {
    try {
      const date = (value: string) =>
        value ? { calendar: entryCalendar, date: value } : undefined
      const from = date(dates.from),
        through = date(dates.through)
      if (mode === 'range' && from) calendarDate(from)
      if (through) calendarDate(through)
      if (mode === 'fiscalYear') {
        if (!/^\d{4}$/.test(dates.year))
          throw new Error('Enter the fiscal start year in BS.')
        change({ mode, year: Number(dates.year), through })
      } else if (mode === 'fiscalToDate') {
        if (!through) throw new Error('Enter the fiscal report end date.')
        change({ mode, through })
      } else if (mode === 'range') change({ mode, from, through })
      else change({ mode })
      setError('')
    } catch (error) {
      setError(
        error instanceof Error ? error.message : 'Check the report dates.',
      )
    }
  }
  return (
    <form
      className="controls period-controls"
      onSubmit={(event) => {
        event.preventDefault()
        apply()
      }}
    >
      <label>
        Period
        <select
          aria-label="Period"
          value={mode}
          onChange={(event) => {
            const next = event.target.value as FilterPeriod['mode']
            setMode(next)
            if (next === 'all' || next === 'toCurrent') {
              change({ mode: next })
              setError('')
            }
          }}
        >
          <option value="all">All dates</option>
          <option value="range">Date range</option>
          <option value="fiscalYear">Fiscal year</option>
          <option value="fiscalToDate">Fiscal to date</option>
          {toCurrent && <option value="toCurrent">To current</option>}
        </select>
      </label>
      {mode !== 'all' && mode !== 'toCurrent' && (
        <>
          <label>
            Date input
            <select
              aria-label="Date input calendar"
              value={entryCalendar}
              onChange={(event) => {
                const next = event.target.value as Calendar
                try {
                  const convert = (value: string) =>
                    value
                      ? calendarDate({ calendar: entryCalendar, date: value })[
                          next
                        ]
                      : ''
                  setDates({
                    ...dates,
                    from: convert(dates.from),
                    through: convert(dates.through),
                  })
                  setEntryCalendar(next)
                  setError('')
                } catch {
                  setError('Correct the date before switching its calendar.')
                }
              }}
            >
              <option value="bs">BS</option>
              <option value="ad">AD</option>
            </select>
          </label>
          {mode === 'range' && (
            <label>
              From
              <input
                placeholder="YYYY-MM-DD"
                maxLength={10}
                value={dates.from}
                onChange={(event) =>
                  setDates({ ...dates, from: event.target.value })
                }
              />
            </label>
          )}
          {mode === 'fiscalYear' && (
            <label>
              Fiscal start year (BS)
              <input
                inputMode="numeric"
                placeholder="2083"
                maxLength={4}
                value={dates.year}
                onChange={(event) =>
                  setDates({ ...dates, year: event.target.value })
                }
              />
            </label>
          )}
          <label>
            Through
            <input
              placeholder="YYYY-MM-DD"
              maxLength={10}
              value={dates.through}
              onChange={(event) =>
                setDates({ ...dates, through: event.target.value })
              }
            />
          </label>
          <button type="submit">Apply period</button>
        </>
      )}
      {error && (
        <p role="alert" className="notice">
          {error}
        </p>
      )}
    </form>
  )
}

export function OverviewReport({
  initial,
  loader,
  calendar,
}: {
  initial: LoadedDataset['totals']
  loader: DatasetLoader
  calendar: Calendar
}) {
  const [period, setPeriod] = useState<FilterPeriod>(all)
  const [state, setState] = useState({
    totals: initial,
    error: '',
    loading: false,
  })
  useEffect(() => {
    if (period.mode === 'toCurrent' || period.mode === 'all') return
    let active = true
    void loader.summary(period).then(
      (totals) => {
        if (active) setState({ totals, error: '', loading: false })
      },
      (error: unknown) => {
        if (active)
          setState({
            totals: initial,
            error: asIssue(error).message,
            loading: false,
          })
      },
    )
    return () => {
      active = false
    }
  }, [initial, loader, period])
  return (
    <>
      <PeriodControls
        calendar={calendar}
        change={(next) => {
          setState({ totals: initial, error: '', loading: next.mode !== 'all' })
          setPeriod(next)
        }}
      />
      {state.error ? (
        <p className="notice" role="alert">
          {state.error}
        </p>
      ) : state.loading ? (
        <p role="status">Reading overview…</p>
      ) : (
        <>
          <p className="muted">
            {period.mode === 'all'
              ? 'All dates.'
              : 'Activity in the selected period.'}{' '}
            Balances and stock are current to the loaded export.
          </p>
          <Overview totals={state.totals} />
        </>
      )}
    </>
  )
}

const groups = {
  customers: [['customers', 'Customers']],
  catalogue: [
    ['catalogue', 'Articles'],
    ['finished', 'Finished stock'],
  ],
  production: [
    ['production', 'Production'],
    ['wages', 'Department payments'],
    ['packing', 'Packing payments'],
  ],
  suppliers: [
    ['suppliers', 'Suppliers'],
    ['materials', 'Material stock'],
  ],
  reports: [
    ['sales', 'Sales and dispatches'],
    ['correctionHistory', 'Correction history'],
    ['customerActivity', 'Customer ledger'],
    ['supplierActivity', 'Supplier ledger'],
    ['regions', 'Regional balances'],
    ['production', 'Production'],
    ['materialMovements', 'Material movements'],
    ['wages', 'Department payments'],
  ],
} as const satisfies Record<string, readonly (readonly [View, string])[]>

export type ReportModule = keyof typeof groups
const details: Partial<Record<View, readonly (readonly [View, string])[]>> = {
  customers: [
    ['customerLedger', 'Account ledger'],
    ['customerDispatches', 'Dispatch history'],
    ['branches', 'Branches'],
  ],
  catalogue: [['stockHistory', 'Article details']],
  finished: [
    ['stockHistory', 'Stock movements'],
    ['variantDispatches', 'Dispatch history'],
    ['variantProduction', 'Production history'],
  ],
  suppliers: [
    ['supplierLedger', 'Supplier ledger'],
    ['supplierPurchases', 'Purchases'],
  ],
  materials: [['materialHistory', 'Material movements']],
  sales: [['dispatchLines', 'Dispatch lines']],
}

function Photo({ photo }: { photo: Blob }) {
  const [url, setUrl] = useState('')
  useEffect(() => {
    const source = URL.createObjectURL(photo)
    setUrl(source)
    return () => URL.revokeObjectURL(source)
  }, [photo])
  return (
    url && (
      <img
        className="product-photo"
        src={url}
        alt="Article photograph from the loaded export"
      />
    )
  )
}

function ViewTabs({
  tabs,
  view,
  change,
}: {
  tabs: readonly (readonly [View, string])[]
  view: View
  change: (view: View) => void
}) {
  if (tabs.length <= 1) return null
  return (
    <div role="group" aria-label="Report views" className="view-tabs">
      {tabs.map(([id, name]) => (
        <button
          type="button"
          key={id}
          aria-pressed={view === id}
          onClick={() => change(id)}
        >
          {name}
        </button>
      ))}
    </div>
  )
}

export function ReportModuleView({
  module,
  loader,
  calendar,
}: {
  module: ReportModule
  loader: DatasetLoader
  calendar: Calendar
}) {
  const tabs = groups[module]
  const [view, setView] = useState<View>(tabs[0]![0])
  const [detail, setDetail] = useState<{ id: string; view: View }>()
  const [dispatch, setDispatch] = useState<string>()
  const detailTabs = details[view] ?? []
  const currentView = dispatch ? 'dispatchLines' : (detail?.view ?? view)
  const activeId = dispatch ?? detail?.id

  return (
    <>
      {dispatch ? (
        <button type="button" onClick={() => setDispatch(undefined)}>
          <ArrowLeft size={15} /> Back to dispatch history
        </button>
      ) : detail ? (
        <button type="button" onClick={() => setDetail(undefined)}>
          <ArrowLeft size={15} /> Back to list
        </button>
      ) : (
        <ViewTabs tabs={tabs} view={view} change={setView} />
      )}
      {detail && !dispatch && (
        <ViewTabs
          tabs={detailTabs}
          view={detail.view}
          change={(next) => setDetail({ id: detail.id, view: next })}
        />
      )}
      <ReportTable
        key={`${currentView}:${activeId ?? ''}`}
        loader={loader}
        calendar={calendar}
        view={currentView}
        selection={activeId}
        open={
          currentView === 'customerDispatches'
            ? setDispatch
            : !detail && detailTabs.length
              ? (id) => setDetail({ id, view: detailTabs[0]![0] })
              : undefined
        }
      />
    </>
  )
}

function ReportTable({
  loader,
  calendar,
  view,
  selection,
  open,
}: {
  loader: DatasetLoader
  calendar: Calendar
  view: View
  selection?: string
  open?: (id: string) => void
}) {
  const [search, setSearch] = useState('')
  const [region, setRegion] = useState('')
  const [location, setLocation] = useState('')
  const [period, setPeriod] = useState<FilterPeriod>(all)
  const [page, setPage] = useState(0)
  const [sort, setSort] = useState<{ column: number; descending: boolean }>()
  const [result, setResult] = useState<ReportPage>()
  const [error, setError] = useState('')
  useEffect(() => {
    let active = true
    const timer = setTimeout(() => {
      loader
        .report({
          view,
          selection,
          calendar,
          period,
          search,
          page,
          sort,
          region,
          location,
        })
        .then(
          (reply) => {
            if (active) {
              setResult(reply)
              setError('')
            }
          },
          (error: unknown) => {
            if (active) {
              setResult(undefined)
              setError(asIssue(error).message)
            }
          },
        )
    }, 80)
    return () => {
      active = false
      clearTimeout(timer)
    }
  }, [
    loader,
    view,
    selection,
    calendar,
    period,
    search,
    page,
    sort,
    region,
    location,
  ])
  const snapshotOnly = [
    'customers',
    'suppliers',
    'catalogue',
    'finished',
    'materials',
    'branches',
    'dispatchLines',
  ].includes(view)
  const format = (ad: string | undefined) =>
    ad ? fromAd(ad)[calendar] : 'Open'
  return (
    <section className="report">
      {result?.details && (
        <section className="panel report-detail">
          <div>
            <h2>{result.details.title}</h2>
            <dl>
              {result.details.fields.map(([term, value]) => (
                <div key={term}>
                  <dt>{term}</dt>
                  <dd>{value}</dd>
                </div>
              ))}
            </dl>
          </div>
          {result.details.photo ? (
            <Photo photo={result.details.photo} />
          ) : (
            view === 'stockHistory' && (
              <p className="muted">Photograph unavailable in this export.</p>
            )
          )}
        </section>
      )}
      {!snapshotOnly && (
        <PeriodControls
          calendar={calendar}
          toCurrent={view === 'customerLedger'}
          change={(next) => {
            setPeriod(next)
            setPage(0)
          }}
        />
      )}
      {result?.balances && (
        <div className="metrics">
          {result.balances.map(({ label, value }) => (
            <Metric key={label} label={label}>
              {value}
            </Metric>
          ))}
        </div>
      )}
      {period.mode === 'toCurrent' && (
        <p className="muted">
          Starts at the most recent transition from positive debt to zero due.
          Accounts that have never cleared show their full history.
        </p>
      )}
      {result?.bounds && (result.bounds.from || result.bounds.through) && (
        <p className="muted">
          Business dates ({calendar.toUpperCase()}) ·{' '}
          {format(result.bounds.from)} – {format(result.bounds.through)}
        </p>
      )}
      <div className="controls">
        <SearchBox
          label="Search records"
          value={search}
          change={(next) => {
            setSearch(next)
            setPage(0)
          }}
        />
        {view === 'customers' && (
          <>
            <label>
              Region
              <select
                aria-label="Region"
                value={region}
                onChange={(event) => {
                  setRegion(event.target.value)
                  setLocation('')
                  setPage(0)
                }}
              >
                <option value="">All regions</option>
                <option value="east">East</option>
                <option value="west">West</option>
                <option value="others">Others</option>
                <option value="notGiven">NG</option>
              </select>
            </label>
            <label>
              Location
              <select
                aria-label="Location"
                value={location}
                onChange={(event) => {
                  setLocation(event.target.value)
                  setPage(0)
                }}
              >
                <option value="">All locations</option>
                {result?.locations?.map((option) => (
                  <option key={option.value} value={option.value}>
                    {option.label}
                  </option>
                ))}
              </select>
            </label>
          </>
        )}
      </div>
      {error ? (
        <p className="notice" role="alert">
          {error}
        </p>
      ) : !result ? (
        <p role="status">Reading report…</p>
      ) : (
        <>
          <DataTable
            title="Report results"
            headings={result.headings}
            sort={sort}
            changeSort={(column) => {
              setSort({
                column,
                descending: sort?.column === column ? !sort.descending : false,
              })
              setPage(0)
            }}
            rows={result.rows.map((row) => ({
              id: row.id,
              cells: row.cells.map((cell, i) =>
                i === 0 && row.open && open ? (
                  <button
                    className="record-link"
                    type="button"
                    onClick={() => open(row.open!)}
                  >
                    {cell}
                    {currentDispatch(view) && ` · ${row.cells[1]}`}
                  </button>
                ) : (
                  cell
                ),
              ),
            }))}
          />
          <Pager count={result.count} page={page} change={setPage} />
        </>
      )}
    </section>
  )
}

const currentDispatch = (view: View) =>
  view === 'sales' || view === 'customerDispatches'
