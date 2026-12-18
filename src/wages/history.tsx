import type { Department } from '../native/production'
import { useCallback, useState } from 'react'
import { Button } from '../components/ui/button'
import { useQuery } from '../master/data'
import {
  Details,
  Field,
  Heading,
  Load,
  Message,
  Page,
  searchMatches,
  Section,
  Table,
  Text,
} from '../master/ui'
import {
  wages,
  type CoveredPeriod,
  type PeriodQuery,
  type WageDepartment,
} from '../native/wages'
import { npr } from '../opening/posting'
import { type TabId } from '../workspace/record-tabs'
import { departmentNames, paymentTypes, WagePaymentCorrection } from './editor'

export function useWagePayment(id: string) {
  return useQuery(useCallback(() => wages.paymentRecord(id), [id]))
}

export function useSettlement(id: string) {
  return useQuery(useCallback(() => wages.settlementRecord(id), [id]))
}

export function PaymentHistory({
  department,
  period,
  calendar,
  onOpen,
}: PeriodQuery<WageDepartment> & {
  calendar: 'ad' | 'bs'
  onOpen: (tab: TabId) => void
}) {
  const [search, setSearch] = useState('')
  const query = useQuery(
    useCallback(
      () => wages.paymentHistory({ department, period }),
      [department, period],
    ),
  )
  const rows = (query.data ?? []).filter(({ source, payment, dates }) =>
    searchMatches(
      search,
      source.posting.reference,
      payment.notes,
      dates.ad,
      dates.bs,
      paymentTypes[payment.paymentType],
    ),
  )
  return (
    <Section title="Department payment history">
      <Field label="Search wage payments">
        <Text
          type="search"
          value={search}
          onChange={(event) => setSearch(event.target.value)}
        />
      </Field>
      <Load queries={[query]}>
        {() =>
          rows.length ? (
            <Page key={search} rows={rows}>
              {(page) => (
                <Table
                  columns={[
                    'Reference',
                    `Payment date (${calendar.toUpperCase()})`,
                    'Department',
                    'Actual amount',
                    'Type',
                    'Notes',
                    department === 'packing'
                      ? 'Covered period (AD)'
                      : 'Coverage',
                    'Status',
                  ]}
                >
                  {page.map(
                    ({ source, dates, payment, reversed, settlementCount }) => (
                      <tr key={source.posting.eventId}>
                        <td>
                          <Button
                            className="h-auto px-0 text-foreground underline underline-offset-4"
                            onClick={() =>
                              onOpen(`wagePayment:${source.posting.eventId}`)
                            }
                          >
                            {source.posting.reference}
                          </Button>
                        </td>
                        <td>{dates[calendar]}</td>
                        <td>{departmentNames[department]}</td>
                        <td>{npr(payment.amount)}</td>
                        <td>{paymentTypes[payment.paymentType]}</td>
                        <td>{payment.notes || '—'}</td>
                        <td>
                          {department === 'packing'
                            ? coveredDates(payment.coveredPeriod)
                            : settlementCount
                              ? `${settlementCount} linked`
                              : '—'}
                        </td>
                        <td>
                          {reversed
                            ? 'Reversed'
                            : source.reason
                              ? 'Corrected'
                              : 'Posted'}
                        </td>
                      </tr>
                    ),
                  )}
                </Table>
              )}
            </Page>
          ) : (
            <Message>No wage payments match this view.</Message>
          )
        }
      </Load>
    </Section>
  )
}

function coveredDates(period?: CoveredPeriod | null) {
  return period ? `${period.fromDate} to ${period.throughDate}` : '—'
}

export function WagePaymentDetail({
  id,
  onOpen,
}: {
  id: string
  onOpen: (tab: TabId) => void
}) {
  const query = useWagePayment(id)
  const [correction, setCorrection] = useState<'edit' | 'reverse'>()
  return (
    <Load queries={[query]}>
      {() => {
        const { current, history, settlements } = query.data!
        return (
          <div className="space-y-5">
            <Heading title={current.source.posting.reference}>
              {!current.reversed && (
                <div className="flex flex-wrap gap-2">
                  <Button
                    variant="outline"
                    onClick={() => setCorrection('edit')}
                  >
                    Correct wage payment
                  </Button>
                  <Button
                    variant="outline"
                    onClick={() => setCorrection('reverse')}
                  >
                    Reverse erroneous payment
                  </Button>
                </div>
              )}
            </Heading>
            <Details
              entries={[
                ['Department', departmentNames[current.department]],
                [
                  'Payment date',
                  `${current.dates.bs} BS · ${current.dates.ad} AD`,
                ],
                ['Actual cash outflow', npr(current.payment.amount)],
                ['Payment type', paymentTypes[current.payment.paymentType]],
                ['Notes', current.payment.notes || '—'],
                ...(current.department === 'packing'
                  ? [
                      [
                        'Covered period (AD)',
                        coveredDates(current.payment.coveredPeriod),
                      ] as [string, string],
                    ]
                  : []),
                [
                  'Status',
                  current.reversed
                    ? 'Reversed'
                    : history.length
                      ? 'Corrected'
                      : 'Posted',
                ],
              ]}
            />
            {settlements.length > 0 && (
              <Section title="Linked production settlements">
                {settlements.map(({ source, dates }) => (
                  <div key={source.posting.eventId}>
                    <Button
                      className="h-auto px-0 text-foreground underline underline-offset-4"
                      onClick={() =>
                        onOpen(`wageSettlement:${source.posting.eventId}`)
                      }
                    >
                      {source.posting.reference}
                    </Button>
                    <span className="text-sm">{dates.bs} BS</span>
                  </div>
                ))}
              </Section>
            )}
            {history.length > 0 && (
              <Section title="Payment audit">
                <Table
                  columns={[
                    'Revision',
                    'Payment date (BS / AD)',
                    'Recorded at (UTC)',
                    'Cash',
                    'Type',
                    'Notes',
                    ...(current.department === 'packing'
                      ? ['Covered period (AD)']
                      : []),
                    'Reason',
                  ]}
                >
                  {[...history, current].map(({ source, dates, payment }) => (
                    <tr key={source.posting.revision}>
                      <td>{source.posting.revision}</td>
                      <td>
                        {dates.bs} / {dates.ad}
                      </td>
                      <td>{source.postedAtUtc}</td>
                      <td>{npr(payment.amount)}</td>
                      <td>{paymentTypes[payment.paymentType]}</td>
                      <td>{payment.notes || '—'}</td>
                      {current.department === 'packing' && (
                        <td>{coveredDates(payment.coveredPeriod)}</td>
                      )}
                      <td>{source.reason ?? 'Original entry'}</td>
                    </tr>
                  ))}
                </Table>
              </Section>
            )}
            {correction && (
              <WagePaymentCorrection
                current={current}
                reversal={correction === 'reverse'}
                onDismiss={() => setCorrection(undefined)}
                onPosted={() => setCorrection(undefined)}
              />
            )}
          </div>
        )
      }}
    </Load>
  )
}

export function WageSettlementDetail({
  id,
  onOpen,
}: {
  id: string
  onOpen: (tab: TabId) => void
}) {
  const query = useSettlement(id)
  return (
    <Load queries={[query]}>
      {() => {
        const { settlement, department, linkedPayment, production } =
          query.data!
        return (
          <div className="space-y-5">
            <Heading title={settlement.source.posting.reference} />
            <Details
              entries={[
                ['Department', departmentNames[department]],
                [
                  'Settlement date',
                  `${settlement.dates.bs} BS · ${settlement.dates.ad} AD`,
                ],
                [
                  'Related payment',
                  linkedPayment && (
                    <Button
                      className="h-auto px-0 text-foreground underline underline-offset-4"
                      onClick={() =>
                        onOpen(
                          `wagePayment:${linkedPayment.source.posting.eventId}`,
                        )
                      }
                    >
                      {linkedPayment.source.posting.reference}
                    </Button>
                  ),
                ],
              ]}
            />
            <Section title="Confirmed production coverage">
              <Table
                columns={[
                  'Production',
                  'Date (BS / AD)',
                  'Covered pairs',
                  'Status',
                ]}
              >
                {production.map(({ source, dates, pairs, current }) => (
                  <tr key={source.posting.revision}>
                    <td>{source.posting.reference}</td>
                    <td>
                      {dates.bs} / {dates.ad}
                    </td>
                    <td>{pairs}</td>
                    <td>{current ? 'Paid' : 'Historical coverage'}</td>
                  </tr>
                ))}
              </Table>
            </Section>
          </div>
        )
      }}
    </Load>
  )
}

export function SettlementHistory({
  department,
  period,
  calendar,
  onOpen,
}: PeriodQuery<Department> & {
  calendar: 'bs' | 'ad'
  onOpen: (tab: TabId) => void
}) {
  const query = useQuery(
    useCallback(
      () => wages.settlementHistory({ department, period }),
      [department, period],
    ),
  )
  return (
    <Section title="Settlement history">
      <Load queries={[query]}>
        {() =>
          query.data!.length ? (
            <Page rows={query.data!}>
              {(rows) => (
                <Table
                  columns={[
                    'Reference',
                    `Settlement event date (${calendar.toUpperCase()})`,
                  ]}
                >
                  {rows.map(({ source, dates }) => (
                    <tr key={source.posting.eventId}>
                      <td>
                        <Button
                          className="h-auto px-0 text-foreground underline underline-offset-4"
                          onClick={() =>
                            onOpen(`wageSettlement:${source.posting.eventId}`)
                          }
                        >
                          {source.posting.reference}
                        </Button>
                      </td>
                      <td>{dates[calendar]}</td>
                    </tr>
                  ))}
                </Table>
              )}
            </Page>
          ) : (
            <Message>No settlement events in this period.</Message>
          )
        }
      </Load>
    </Section>
  )
}
