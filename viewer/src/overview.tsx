import { useEffect, useState } from 'react'
import { money, pairs, quantity, stockStatus } from './format'
import type { DatasetLoader } from './loader'
import type { AlertPage } from './protocol'
import type { ReportTotals } from './reporting'
import { DataTable, Metric, Pager, SearchBox } from './ui'
import { asIssue } from './validation'

export function Overview({ totals }: { totals: ReportTotals }) {
  return (
    <>
      <section aria-label="Account balances" className="metrics">
        <Metric
          label="Customer outstanding"
          note={`${money(totals.customers.current.advance)} in advances`}
        >
          {money(totals.customers.current.outstanding)}
        </Metric>
        <Metric
          label="Supplier payable"
          note={`${money(totals.suppliers.current.advance)} in advances`}
        >
          {money(totals.suppliers.current.outstanding)}
        </Metric>
        <Metric
          label="Dispatch revenue"
          note={`${money(totals.netSales)} after return credits`}
        >
          {money(totals.dispatchRevenue)}
        </Metric>
        <Metric label="Sales-based estimated margin">
          {money(totals.salesBasedMargin)}
        </Metric>
        <Metric label="Known realised estimate">
          {money(totals.knownRealised)}
        </Metric>
        <Metric
          label="Packing-adjusted known realised estimate"
          note={`${money(totals.packingCash)} in packing payments`}
        >
          {money(totals.packingAdjustedRealised)}
        </Metric>
      </section>
      <p className="muted">
        Unknown historical cost applies to {money(totals.unknownCash)} allocated
        cash, {money(totals.unknownWaiver)} waived and{' '}
        {pairs(totals.unknownReturnCostPairs)} returned{' '}
        {totals.unknownReturnCostPairs === 1n ? 'pair' : 'pairs'}.
      </p>
      <section aria-label="Production and inventory" className="metrics">
        <Metric
          label="Shoe production"
          note={`${pairs(totals.shoes.unpaidPairs)} unpaid pairs`}
        >
          {pairs(totals.shoes.totalPairs)} pairs
        </Metric>
        <Metric
          label="Upper production"
          note={`${pairs(totals.uppers.unpaidPairs)} unpaid pairs`}
        >
          {pairs(totals.uppers.totalPairs)} pairs
        </Metric>
        <Metric label="Negative finished stock">
          {totals.negativeFinished}{' '}
          {totals.negativeFinished === 1 ? 'variant' : 'variants'}
        </Metric>
        <Metric
          label="Material alerts"
          note={`${totals.negativeMaterials} with negative stock`}
        >
          {totals.lowMaterials} below minimum
        </Metric>
      </section>
    </>
  )
}

export function Alerts({ loader }: { loader: DatasetLoader }) {
  const [search, setSearch] = useState('')
  const [page, setPage] = useState(0)
  const [result, setResult] = useState<AlertPage>()
  const [error, setError] = useState('')
  useEffect(() => {
    let active = true
    loader.alerts(search, page).then(
      (value) => {
        if (active) {
          setResult(value)
          setError('')
        }
      },
      (error: unknown) => {
        if (active) setError(asIssue(error).message)
      },
    )
    return () => {
      active = false
    }
  }, [loader, search, page])
  return (
    <section>
      <div className="controls">
        <SearchBox
          label="Search stock alerts"
          value={search}
          change={(value) => {
            setSearch(value)
            setPage(0)
          }}
        />
      </div>
      {error ? (
        <p role="alert">{error}</p>
      ) : !result ? (
        <p role="status">Loading stock alerts…</p>
      ) : (
        <>
          <DataTable
            title="Stock alerts"
            headings={['Item', 'Inventory', 'On hand', 'Minimum', 'Alert']}
            rows={result.rows.map((row) => {
              const onHand =
                row.kind === 'Finished'
                  ? pairs(row.quantity)
                  : quantity(row.quantity)
              return {
                id: row.id,
                cells: [
                  row.name,
                  row.kind,
                  `${onHand} ${row.unit}`,
                  row.minimum === null ? 'Unavailable' : quantity(row.minimum),
                  stockStatus(
                    row.quantity < 0n,
                    row.minimum !== null && row.quantity < row.minimum,
                  ),
                ],
              }
            })}
          />
          <Pager count={result.count} page={page} change={setPage} />
        </>
      )}
    </section>
  )
}
