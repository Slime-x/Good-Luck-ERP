import { useCallback, useState } from 'react'
import { Button } from '../components/ui/button'
import { useQuery } from '../master/data'
import {
  Field,
  Load,
  Message,
  Page,
  searchMatches,
  Section,
  Table,
  Text,
} from '../master/ui'
import { accounting, type ReceiptHistoryRow } from '../native/accounting'
import { npr } from '../opening/posting'
import { PeriodFilter, type DateRange } from '../production/period'
import { type TabId } from '../workspace/record-tabs'

export function PaymentLink({
  row,
  onOpen,
}: {
  row: Pick<ReceiptHistoryRow, 'eventId' | 'reference'>
  onOpen: (tab: TabId) => void
}) {
  return (
    <Button
      className="underline underline-offset-2"
      onClick={() => onOpen(`payment:${row.eventId}`)}
    >
      {row.reference}
    </Button>
  )
}

export function PaymentRows({
  rows,
  calendar,
  showCustomer = true,
  onOpen,
}: {
  rows: ReceiptHistoryRow[]
  calendar: 'bs' | 'ad'
  showCustomer?: boolean
  onOpen: (tab: TabId) => void
}) {
  return rows.length ? (
    <Page rows={rows}>
      {(page) => (
        <Table
          columns={[
            'Reference',
            `Date (${calendar.toUpperCase()})`,
            ...(showCustomer ? ['Customer'] : []),
            'Type',
            'Method',
            'Actual cash received',
            'Debt waived',
          ]}
        >
          {page.map((row) => (
            <tr key={row.eventId}>
              <td>
                <PaymentLink row={row} onOpen={onOpen} />
              </td>
              <td>{row.dates[calendar]}</td>
              {showCustomer && <td>{row.customerName}</td>}
              <td>
                {row.settlement ? 'Settlement' : 'Payment'}
                {row.financialStatus && (
                  <div className="text-xs">
                    {row.financialStatus === 'voided'
                      ? 'Voided'
                      : 'Amount corrected'}
                  </div>
                )}
              </td>
              <td>{row.method ?? '—'}</td>
              <td className="whitespace-nowrap tabular-nums">
                {npr(row.effectiveCash ?? row.cash)}
                {row.effectiveCash && row.effectiveCash !== row.cash && (
                  <div className="text-xs">Original {npr(row.cash)}</div>
                )}
              </td>
              <td className="whitespace-nowrap tabular-nums">
                {npr(row.waived)}
              </td>
            </tr>
          ))}
        </Table>
      )}
    </Page>
  ) : (
    <Message>No payments match the selected dates and search.</Message>
  )
}

export function PaymentHistory({ onOpen }: { onOpen: (tab: TabId) => void }) {
  const [search, setSearch] = useState('')
  const [calendar, setCalendar] = useState<'bs' | 'ad'>('bs')
  const [range, setRange] = useState<DateRange>({})
  const query = useQuery(useCallback(() => accounting.history(range), [range]))
  return (
    <Section title="Payment history">
      <Field label="Search payments">
        <Text
          value={search}
          onChange={(event) => setSearch(event.target.value)}
          placeholder="Reference, customer, method or date"
        />
      </Field>
      <PeriodFilter
        label="Payment period"
        calendar={calendar}
        onCalendar={setCalendar}
        onRange={setRange}
      />
      <Load queries={[query]}>
        {() => (
          <PaymentRows
            key={JSON.stringify([search, range])}
            rows={(query.data ?? []).filter((row) =>
              searchMatches(
                search,
                row.reference,
                row.customerName,
                row.method,
                row.settlement ? 'Settlement' : 'Payment',
                row.dates.ad,
                row.dates.bs,
              ),
            )}
            calendar={calendar}
            onOpen={onOpen}
          />
        )}
      </Load>
    </Section>
  )
}
