import { useCallback, useEffect, useState } from 'react'
import { CalendarCoverageNotice } from '../calendar/coverage'
import { Button } from '../components/ui/button'
import { useQuery } from '../master/data'
import { Load, Message } from '../master/ui'
import { artifacts } from '../native/artifacts'
import { exportMessage, useArtifactStatus } from '../artifacts/exports'
import { backupSummary } from '../artifacts/backups'
import { reporting, type ReportPeriod } from '../native/reporting'
import type { TabId } from '../workspace/record-tabs'
import { ReportPeriodFilter, type ReportCalendar } from './period'
import { QuickActions } from './quick-actions'

const activityKinds: Partial<Record<string, TabId>> = {
  D: 'dispatches',
  P: 'payments',
  RET: 'returns',
  REF: 'payments',
  SHOE: 'production',
  UPPER: 'production',
  MPUR: 'materials',
  SPAY: 'suppliers',
  SADV: 'suppliers',
  MUSE: 'materials',
  WAGE: 'wages',
  WSET: 'wages',
  COUNT: 'inventory',
  OPEN: 'data',
  COR: 'payments',
}
const activityRecords = {
  D: 'dispatch',
  P: 'payment',
  RET: 'return',
  REF: 'refund',
  MPUR: 'purchase',
  SPAY: 'supplierPayment',
  SADV: 'advanceApplication',
  MUSE: 'consumption',
  WAGE: 'wagePayment',
  WSET: 'wageSettlement',
} as const

export function Dashboard({
  onOpen,
  onBrowse,
  onReport,
}: {
  onOpen: (tab: TabId) => void
  onBrowse: () => void
  onReport?: (
    view: string,
    period: ReportPeriod,
    calendar: ReportCalendar,
  ) => void
}) {
  const [period, setPeriod] = useState<ReportPeriod>({ mode: 'all' })
  const [calendar, setCalendar] = useState<ReportCalendar>('bs')
  const exportStatus = useArtifactStatus(artifacts.exportStatus)
  const backupStatus = useArtifactStatus(artifacts.backupStatus)
  const [restoreNotice] = useState(() => {
    try {
      return sessionStorage.getItem('glf.restore.notice')
    } catch {
      return null
    }
  })
  useEffect(() => {
    if (restoreNotice) sessionStorage.removeItem('glf.restore.notice')
  }, [restoreNotice])
  const summary = useQuery(
    useCallback(() => reporting.summary(period), [period]),
  )
  function link(view: string, tab: TabId, current = false) {
    if (onReport) onReport(view, current ? { mode: 'all' } : period, calendar)
    else onOpen(tab)
  }
  return (
    <div className="space-y-6">
      <CalendarCoverageNotice />
      {restoreNotice && (
        <p
          role="status"
          className="rounded-md border border-border bg-card px-4 py-3 text-sm"
        >
          {restoreNotice}
        </p>
      )}
      <QuickActions />
      <ReportPeriodFilter
        calendar={calendar}
        onCalendar={setCalendar}
        onPeriod={setPeriod}
      />
      <Load queries={[summary]}>
        {() => {
          if (!summary.data) return null
          const { data, fromDates, throughDates } = summary.data
          const financial = data.financial
          const estimates = financial.realisedEstimatedGrossMargin
          const negative = data.finishedStock.filter(
            ({ balance }) => BigInt(balance.sellablePairs) < 0n,
          )
          const alerts = data.materialStock.filter(
            ({ level }) => level.negative || level.belowMinimum,
          )
          const metrics = [
            [
              'Sales revenue',
              data.customerActivity.dispatchRevenue,
              'sales',
              'dispatches',
            ],
            [
              'Net sales after returns',
              data.customerActivity.netSales,
              'sales',
              'dispatches',
            ],
            [
              'Estimated sales-based gross margin',
              financial.salesBasedEstimatedGrossMargin,
              'sales',
              'dispatches',
            ],
            [
              'Known realised gross margin estimate',
              estimates.known,
              'customerActivity',
              'payments',
            ],
            [
              'Packing payments',
              financial.payments.packing,
              'packingPayments',
              'wages',
            ],
            [
              'Known realised estimate less packing',
              financial.realisedEstimatedGrossMarginLessPacking.known,
              'packingPayments',
              'wages',
            ],
          ] as const
          return (
            <>
              <section className="space-y-2" aria-labelledby="current-balances">
                <h2 className="font-semibold" id="current-balances">
                  Current balances
                </h2>
                <div className="grid gap-2 sm:grid-cols-2 lg:grid-cols-3">
                  <Metric
                    label="Customer outstanding"
                    value={data.customerBalances.current.outstanding}
                    onOpen={() => link('customerBalances', 'customers', true)}
                  />
                  <Metric
                    label="Customer advances"
                    value={data.customerBalances.current.advance}
                    onOpen={() => link('customerAdvances', 'customers', true)}
                  />
                  <Metric
                    label="Supplier outstanding"
                    value={data.supplierBalances.current.outstanding}
                    onOpen={() => link('supplierBalances', 'suppliers', true)}
                  />
                  <Metric
                    label="Supplier advances"
                    value={data.supplierBalances.current.advance}
                    onOpen={() => link('supplierBalances', 'suppliers', true)}
                  />
                </div>
              </section>
              <section className="space-y-2" aria-labelledby="period-activity">
                <div className="flex flex-wrap items-baseline gap-3">
                  <h2 className="font-semibold" id="period-activity">
                    Period activity
                  </h2>
                  <span className="text-sm text-muted-foreground">
                    {fromDates || throughDates
                      ? [
                          fromDates?.[calendar] ?? 'First activity',
                          'to',
                          throughDates?.[calendar] ?? 'Latest activity',
                          calendar.toUpperCase(),
                        ].join(' ')
                      : 'All dates'}
                  </span>
                </div>
                <div className="grid gap-2 sm:grid-cols-2 lg:grid-cols-3">
                  {metrics.map(([label, amount, view, tab]) => (
                    <Metric
                      key={label}
                      label={label}
                      value={amount}
                      onOpen={() => link(view, tab)}
                    />
                  ))}
                </div>
                {(estimates.unknownCash !== '0.00' ||
                  estimates.unknownWaiver !== '0.00' ||
                  financial.unknownReturnCostPairs !== '0') && (
                  <Message>
                    Unknown historical cost affects NPR {estimates.unknownCash}{' '}
                    allocated cash, NPR {estimates.unknownWaiver} waived and{' '}
                    {financial.unknownReturnCostPairs} returned pairs.
                  </Message>
                )}
                <div className="flex flex-wrap gap-2 text-sm">
                  <Button
                    variant="ghost"
                    onClick={() => link('wagePayments', 'wages')}
                  >
                    Shoe wage payments NPR {financial.payments.shoe}
                  </Button>
                  <Button
                    variant="ghost"
                    onClick={() => link('wagePayments', 'wages')}
                  >
                    Upper wage payments NPR {financial.payments.upper}
                  </Button>
                </div>
                <div className="grid gap-2 sm:grid-cols-2">
                  <Metric
                    label={
                      'Shoe production · ' +
                      data.shoes.unpaidPairs +
                      ' unpaid pairs'
                    }
                    value={data.shoes.totalPairs + ' pairs'}
                    onOpen={() => link('shoes', 'production')}
                  />
                  <Metric
                    label={
                      'Upper production · ' +
                      data.uppers.unpaidPairs +
                      ' unpaid pairs'
                    }
                    value={data.uppers.totalPairs + ' pairs'}
                    onOpen={() => link('uppers', 'production')}
                  />
                </div>
              </section>
              <div className="grid gap-6 lg:grid-cols-2">
                <section className="space-y-2" aria-labelledby="stock-alerts">
                  <h2 className="font-semibold" id="stock-alerts">
                    Current stock alerts
                  </h2>
                  {!negative.length && !alerts.length && (
                    <Message>No current stock alerts.</Message>
                  )}
                  <ul className="divide-y divide-border">
                    {negative.map(({ variant, balance }) => (
                      <li key={variant.colourId}>
                        <Button
                          variant="ghost"
                          onClick={() =>
                            onOpen(('stock:' + variant.articleId) as TabId)
                          }
                        >
                          {variant.articleNumber} · {variant.colourName} ·{' '}
                          {balance.sellablePairs} pairs
                        </Button>
                      </li>
                    ))}
                    {alerts.map(({ material, level }) => (
                      <li key={level.materialId}>
                        <Button
                          variant="ghost"
                          onClick={() =>
                            onOpen(
                              ('materialStock:' + level.materialId) as TabId,
                            )
                          }
                        >
                          {material.name} ·{' '}
                          {level.negative ? 'Negative stock' : 'Below minimum'}{' '}
                          · {level.quantity} {material.unitName}
                        </Button>
                      </li>
                    ))}
                  </ul>
                </section>
                <section className="space-y-2" aria-labelledby="recent">
                  <h2 className="font-semibold" id="recent">
                    Recent business activity
                  </h2>
                  {!data.recentActivity.length && (
                    <Message>No business activity yet.</Message>
                  )}
                  <ul className="divide-y divide-border">
                    {data.recentActivity.map((row) => {
                      const kind =
                        activityRecords[
                          row.prefix as keyof typeof activityRecords
                        ]
                      const target = kind
                        ? ((kind + ':' + row.eventId) as TabId)
                        : activityKinds[row.prefix]
                      return (
                        <li
                          key={row.eventId}
                          className="flex flex-wrap items-center justify-between gap-2 py-1 text-sm"
                        >
                          <span>
                            {row.dates[calendar]} · {row.action}
                          </span>
                          {target ? (
                            <Button
                              variant="ghost"
                              onClick={() => onOpen(target)}
                            >
                              {row.reference}
                            </Button>
                          ) : (
                            row.reference
                          )}
                        </li>
                      )
                    })}
                  </ul>
                </section>
              </div>
            </>
          )
        }}
      </Load>
      <section
        aria-label="Open a module"
        className="flex flex-wrap items-center gap-3 border-t border-border pt-4 text-sm"
      >
        <Button
          variant="outline"
          aria-label="Open inventory"
          onClick={() => onOpen('inventory')}
        >
          Inventory
        </Button>
        <Button variant="outline" onClick={() => onOpen('dispatches')}>
          Dispatches
        </Button>
        <Button variant="outline" onClick={onBrowse}>
          Browse modules
        </Button>
        <Button variant="outline" onClick={() => onOpen('data')}>
          Data &amp; backups
        </Button>
        <div
          className="basis-full space-y-1 break-all text-muted-foreground"
          aria-live="polite"
          aria-label="Export and backup status"
        >
          <p>
            {exportStatus.problem ||
              (exportStatus.data
                ? exportMessage(exportStatus.data)
                : 'Reading export status.')}
          </p>
          <p>
            {backupStatus.problem ||
              (backupStatus.data?.lastVerified
                ? `Local backup · ${backupSummary(backupStatus.data.lastVerified)}`
                : 'Waiting for a verified local backup.')}
          </p>
          {backupStatus.data?.failureCode && (
            <p>Local backup failed. Check available space.</p>
          )}
          {backupStatus.data?.lastExternal && (
            <p>
              External backup · {backupSummary(backupStatus.data.lastExternal)}
            </p>
          )}
          {backupStatus.data?.externalFailureCode && (
            <p>
              External backup failed. Reconnect the selected drive or check
              folder access.
            </p>
          )}
        </div>
      </section>
    </div>
  )
}
function Metric({
  label,
  value,
  onOpen,
}: {
  label: string
  value: string
  onOpen: () => void
}) {
  return (
    <button
      type="button"
      aria-label={
        label + ' ' + (value.endsWith('pairs') ? value : 'NPR ' + value)
      }
      onClick={onOpen}
      className="flex min-w-0 flex-col gap-1 rounded-lg border border-border bg-card px-3 py-2 text-left hover:bg-accent focus-visible:outline-2"
    >
      <span className="text-xs text-muted-foreground">{label}</span>
      <span className="break-all font-semibold tabular-nums">
        {value.endsWith('pairs') ? value : 'NPR ' + value}
      </span>
    </button>
  )
}
