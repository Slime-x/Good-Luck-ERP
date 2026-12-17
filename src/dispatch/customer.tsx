import { ReturnHistory } from '../returns/workspace'
import { RefundHistory } from '../returns/refunds'
import { useCallback, useState } from 'react'
import { Button } from '../components/ui/button'
import { Dialog } from '../components/ui/dialog'
import { useQuery } from '../master/data'
import { Details, Load, Message, Page, Section, Table } from '../master/ui'
import {
  accounting,
  type ActivityRow,
  type CustomerLedger,
} from '../native/accounting'
import { dispatch } from '../native/dispatch'
import { openingInventory } from '../native/opening-inventory'
import { npr } from '../opening/posting'
import { PaymentLink, PaymentRows } from '../payments/history'
import { MarginValue } from '../payments/review'
import { PeriodFilter, type DateRange } from '../production/period'
import { type TabId } from '../workspace/record-tabs'
import { DispatchLink } from './history'

type Calendar = 'bs' | 'ad'
type OpenTab = (id: TabId) => void
type View = 'Ledger' | 'Dispatches' | 'Payments' | 'Returns' | 'Refunds'

const amount = (value: string) => (value === '0.00' ? '—' : npr(value))
const labels = {
  opening: 'Opening due',
  dispatch: 'Dispatch',
  payment: 'Payment',
  settlement: 'Settlement',
  return: 'Return credit',
  refund: 'Cash refund',
  dispatchCorrection: 'Dispatch correction',
  receiptCorrection: 'Receipt correction',
  returnVoid: 'Return void',
}

export function CustomerDispatches({
  customerId,
  onOpen,
}: {
  customerId: string
  onOpen: OpenTab
}) {
  const [calendar, setCalendar] = useState<Calendar>('bs')
  const [range, setRange] = useState<DateRange>({})
  const [view, setView] = useState<View>('Ledger')
  const [opening, setOpening] = useState<ActivityRow>()
  const query = useQuery(
    useCallback(
      () => accounting.ledger({ customerId, ...range }),
      [customerId, range],
    ),
  )
  return (
    <Section title="Customer account">
      <PeriodFilter
        label="Account period"
        calendar={calendar}
        onCalendar={setCalendar}
        onRange={setRange}
      />
      <Load queries={[query]}>
        {() => (
          <AccountTotals
            ledger={query.data!}
            filtered={Boolean(range.fromDate || range.throughDate)}
          />
        )}
      </Load>
      <div
        role="group"
        aria-label="Account history view"
        className="flex flex-wrap gap-2"
      >
        {(
          ['Ledger', 'Dispatches', 'Payments', 'Returns', 'Refunds'] as const
        ).map((name) => (
          <Button
            key={name}
            variant={view === name ? 'primary' : 'outline'}
            aria-pressed={view === name}
            onClick={() => setView(name)}
          >
            {name === 'Ledger'
              ? 'Combined ledger'
              : `Customer ${name.toLowerCase()}`}
          </Button>
        ))}
      </div>
      {view === 'Ledger' && (
        <Section title="Combined account ledger">
          <Load queries={[query]}>
            {() => (
              <Activity
                rows={query.data!.rows}
                calendar={calendar}
                onOpen={onOpen}
                onOpening={setOpening}
                key={JSON.stringify(range)}
              />
            )}
          </Load>
        </Section>
      )}
      {view === 'Dispatches' && (
        <CustomerSales
          customerId={customerId}
          range={range}
          calendar={calendar}
          onOpen={onOpen}
        />
      )}
      {view === 'Payments' && (
        <CustomerPayments
          customerId={customerId}
          range={range}
          calendar={calendar}
          onOpen={onOpen}
        />
      )}
      {view === 'Returns' && (
        <ReturnHistory customerId={customerId} onOpen={onOpen} />
      )}
      {view === 'Refunds' && (
        <RefundHistory customerId={customerId} onOpen={onOpen} />
      )}
      {opening && (
        <OpeningDetail
          customerId={customerId}
          activity={opening}
          onDismiss={() => setOpening(undefined)}
        />
      )}
    </Section>
  )
}

function AccountTotals({
  ledger,
  filtered,
}: {
  ledger: CustomerLedger
  filtered: boolean
}) {
  const { lifetime, period, broughtForward, closingBalance } = ledger
  return (
    <>
      <Section title="Lifetime account totals">
        <Details
          className="lg:grid-cols-4"
          entries={[
            ['Current outstanding', npr(lifetime.outstanding)],
            ['Available advance', npr(lifetime.availableAdvance)],
            ['Opening customer balance', npr(lifetime.openingDue)],
            ['Total dispatch value', npr(lifetime.dispatchRevenue)],
            [
              'Estimated production cost at dispatch',
              npr(lifetime.dispatchEstimatedCost),
            ],
            ['Actual cash received', npr(lifetime.actualCash)],
            ['Actual cash refunded', npr(lifetime.actualRefunds ?? '0')],
            [
              'Net cash retained',
              npr(lifetime.netActualCash ?? lifetime.actualCash),
            ],
            ['Return credits', npr(lifetime.returnCredits ?? '0')],
            ['Net sales', npr(lifetime.netSales ?? lifetime.dispatchRevenue)],
            [
              'Estimated cost reversed',
              npr(lifetime.returnedSellableEstimatedCost ?? '0'),
            ],
            [
              'Known damaged-stock cost retained',
              npr(lifetime.retainedDamagedEstimatedCost ?? '0'),
            ],
            [
              'Returned pairs with unknown cost',
              lifetime.unknownReturnCostPairs ?? '0',
            ],
            [
              'Known net estimated gross margin',
              npr(
                lifetime.netEstimatedGrossMargin ??
                  lifetime.dispatchEstimatedGrossMargin,
              ),
            ],
            ['Debt waived', npr(lifetime.waived)],
            [
              'Estimated gross margin at dispatch',
              npr(lifetime.dispatchEstimatedGrossMargin),
            ],
            [
              'Estimated realised gross margin',
              <MarginValue margin={lifetime.realisedMargin} />,
            ],
          ]}
        />
      </Section>
      {filtered && (
        <Section title="Selected period totals">
          <Details
            className="lg:grid-cols-4"
            entries={[
              ['Brought-forward outstanding', npr(broughtForward.outstanding)],
              ['Brought-forward advance', npr(broughtForward.advance)],
              ['Closing outstanding', npr(closingBalance.outstanding)],
              ['Closing advance', npr(closingBalance.advance)],
              [
                'Opening customer balance posted in period',
                npr(period.openingDue),
              ],
              ['Dispatch value in period', npr(period.dispatchRevenue)],
              ['Actual cash received in period', npr(period.actualCash)],
              [
                'Actual cash refunded in period',
                npr(period.cashRefunds ?? '0'),
              ],
              [
                'Net cash retained in period',
                npr(period.netActualCash ?? period.actualCash),
              ],
              ['Return credits in period', npr(period.returnCredits ?? '0')],
              [
                'Net sales in period',
                npr(period.netSales ?? period.dispatchRevenue),
              ],
              [
                'Estimated cost reversed in period',
                npr(period.returnedSellableEstimatedCost ?? '0'),
              ],
              [
                'Known net estimated gross margin in period',
                npr(period.estimatedGrossMargin),
              ],
              ['Debt waived in period', npr(period.waived)],
              [
                'Estimated gross margin at dispatch in period',
                npr(
                  period.dispatchEstimatedGrossMargin ??
                    period.estimatedGrossMargin,
                ),
              ],
              [
                'Estimated realised gross margin in period',
                <MarginValue
                  margin={{
                    known: period.knownRealisedMargin,
                    unknownCash: period.unknownCash,
                    unknownWaiver: period.unknownWaiver,
                  }}
                />,
              ],
            ]}
          />
        </Section>
      )}
    </>
  )
}

function Activity({
  rows,
  calendar,
  onOpen,
  onOpening,
}: {
  rows: ActivityRow[]
  calendar: Calendar
  onOpen: OpenTab
  onOpening: (row: ActivityRow) => void
}) {
  return rows.length ? (
    <Page rows={rows}>
      {(page) => (
        <Table
          columns={[
            `Date (${calendar.toUpperCase()})`,
            'Reference',
            'Type and advance activity',
            'Charged',
            'Cash received',
            'Cash refunded',
            'Return credit',
            'Waived',
            'Estimated realised margin change',
            'Outstanding',
            'Advance',
          ]}
        >
          {page.map((row) => (
            <tr key={row.revision ?? row.eventId}>
              <td className="whitespace-nowrap">{row.dates[calendar]}</td>
              <td>
                {row.kind === 'opening' ? (
                  <Button
                    className="underline underline-offset-2"
                    onClick={() => onOpening(row)}
                  >
                    {row.reference}
                  </Button>
                ) : row.kind === 'dispatch' ? (
                  <DispatchLink
                    eventId={row.eventId}
                    reference={row.reference}
                    onOpen={onOpen}
                  />
                ) : row.kind === 'payment' || row.kind === 'settlement' ? (
                  <PaymentLink row={row} onOpen={onOpen} />
                ) : row.kind === 'return' || row.kind === 'refund' ? (
                  <Button
                    className="underline"
                    onClick={() =>
                      onOpen(
                        `${row.kind === 'return' ? 'return' : 'refund'}:${row.eventId}`,
                      )
                    }
                  >
                    {row.reference}
                  </Button>
                ) : (
                  row.reference
                )}
                {row.original && (
                  <div>
                    <Button
                      className="underline text-xs"
                      onClick={() => {
                        if (row.original)
                          onOpen(`${row.original.kind}:${row.original.eventId}`)
                      }}
                    >
                      {row.original.reference}
                    </Button>
                  </div>
                )}
              </td>
              <td>
                {row.kind === 'dispatchCorrection' &&
                row.audit?.action === 'reverse'
                  ? 'Dispatch reversal'
                  : labels[row.kind]}
                {row.audit && (
                  <div className="text-xs text-muted-foreground">
                    <div>{row.audit.reason}</div>
                    {row.audit.effectiveCash != null && (
                      <div>
                        Effective receipt {npr(row.audit.effectiveCash)}
                      </div>
                    )}
                    <div className="whitespace-nowrap">
                      Recorded {row.audit.recordedAtUtc} UTC
                    </div>
                  </div>
                )}
                {row.advanceCreated !== '0.00' && (
                  <div className="text-xs">
                    {row.kind === 'return'
                      ? 'Advance from return'
                      : 'Advance received'}{' '}
                    {npr(row.advanceCreated)}
                  </div>
                )}
                {row.advanceApplied !== '0.00' && (
                  <div className="text-xs">
                    Advance applied {npr(row.advanceApplied)}
                  </div>
                )}
              </td>
              <td className="whitespace-nowrap tabular-nums">
                {amount(row.charged)}
              </td>
              <td className="whitespace-nowrap tabular-nums">
                {amount(row.cashReceived)}
              </td>
              <td className="whitespace-nowrap tabular-nums">
                {amount(row.cashRefunded ?? '0.00')}
              </td>
              <td className="whitespace-nowrap tabular-nums">
                {amount(row.returnCredit ?? '0.00')}
              </td>
              <td className="whitespace-nowrap tabular-nums">
                {amount(row.waived)}
              </td>
              <td className="whitespace-nowrap tabular-nums">
                {amount(row.realisedMarginChange ?? '0.00')}
              </td>
              <td className="whitespace-nowrap tabular-nums">
                {npr(row.balance.outstanding)}
              </td>
              <td className="whitespace-nowrap tabular-nums">
                {npr(row.balance.advance)}
              </td>
            </tr>
          ))}
        </Table>
      )}
    </Page>
  ) : (
    <Message>No account activity in the selected period.</Message>
  )
}

function CustomerSales({
  customerId,
  range,
  calendar,
  onOpen,
}: {
  customerId: string
  range: DateRange
  calendar: Calendar
  onOpen: OpenTab
}) {
  const query = useQuery(
    useCallback(() => dispatch.customer(customerId), [customerId]),
  )
  const rows = (query.data?.history ?? []).filter(
    ({ dates: { ad } }) =>
      (!range.fromDate || ad >= range.fromDate) &&
      (!range.throughDate || ad <= range.throughDate),
  )
  return (
    <Section title="Customer dispatch history">
      <Load queries={[query]}>
        {() =>
          rows.length ? (
            <Page rows={rows} key={JSON.stringify(range)}>
              {(page) => (
                <Table
                  columns={[
                    'Reference',
                    `Date (${calendar.toUpperCase()})`,
                    'Delivery branch',
                    'Pairs',
                    'Dispatch value',
                  ]}
                >
                  {page.map((row) => (
                    <tr key={row.eventId}>
                      <td>
                        <DispatchLink
                          eventId={row.eventId}
                          reference={row.reference}
                          onOpen={onOpen}
                        />
                      </td>
                      <td>{row.dates[calendar]}</td>
                      <td>{row.branchName ?? '—'}</td>
                      <td>
                        {row.pairs}
                        {row.effective === false && ' · Cancelled'}
                      </td>
                      <td>{npr(row.revenue)}</td>
                    </tr>
                  ))}
                </Table>
              )}
            </Page>
          ) : (
            <Message>No dispatches in the selected period.</Message>
          )
        }
      </Load>
    </Section>
  )
}

function CustomerPayments({
  customerId,
  range,
  calendar,
  onOpen,
}: {
  customerId: string
  range: DateRange
  calendar: Calendar
  onOpen: OpenTab
}) {
  const query = useQuery(
    useCallback(
      () => accounting.history({ customerId, ...range }),
      [customerId, range],
    ),
  )
  return (
    <Section title="Customer payment history">
      <Load queries={[query]}>
        {() => (
          <PaymentRows
            rows={query.data!}
            calendar={calendar}
            onOpen={onOpen}
            showCustomer={false}
            key={JSON.stringify(range)}
          />
        )}
      </Load>
    </Section>
  )
}

function OpeningDetail({
  customerId,
  activity,
  onDismiss,
}: {
  customerId: string
  activity: ActivityRow
  onDismiss: () => void
}) {
  const query = useQuery(
    useCallback(
      () => openingInventory.accountHistory(customerId),
      [customerId],
    ),
  )
  return (
    <Dialog title={activity.reference} onDismiss={onDismiss}>
      <div className="grid gap-3 p-5">
        <Load queries={[query]}>
          {() =>
            query.data
              ?.filter((row) => row.source.posting.eventId === activity.eventId)
              .map((row) => (
                <Details
                  key={row.source.posting.revision}
                  entries={[
                    ['Business date (AD)', row.source.businessDate],
                    ['Status', row.effective ? 'Current' : 'Superseded'],
                    ['Opening receivable', npr(row.amount)],
                    [
                      'Historical cost',
                      row.historicalCost === null
                        ? 'Unknown'
                        : npr(row.historicalCost),
                    ],
                    ['Posted at (UTC)', row.source.postedAtUtc],
                    ['Reason', row.source.reason],
                  ]}
                />
              ))
          }
        </Load>
      </div>
    </Dialog>
  )
}
