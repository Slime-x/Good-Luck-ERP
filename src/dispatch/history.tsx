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
  Select,
  Table,
  Text,
} from '../master/ui'
import {
  dispatch,
  type DispatchHistoryRow,
  type DispatchRange,
} from '../native/dispatch'
import { npr } from '../opening/posting'
import { PeriodFilter } from '../production/period'
import { type TabId } from '../workspace/record-tabs'

export function DispatchLink({
  eventId,
  reference,
  onOpen,
}: {
  eventId: string
  reference: string
  onOpen: (id: TabId) => void
}) {
  return (
    <Button
      className="underline underline-offset-2"
      onClick={() => onOpen(`dispatch:${eventId}`)}
    >
      {reference}
    </Button>
  )
}

type Sort = 'newest' | 'oldest' | 'customer' | 'revenue'

function compare(order: Sort, a: DispatchHistoryRow, b: DispatchHistoryRow) {
  if (order === 'customer') return a.customerName.localeCompare(b.customerName)
  if (order === 'revenue') return nprOrder(b.revenue, a.revenue)
  return 0
}

function nprOrder(a: string, b: string) {
  const left = BigInt(a.replace('.', ''))
  const right = BigInt(b.replace('.', ''))
  return left < right ? -1 : Number(left > right)
}

export function DispatchHistory({ onOpen }: { onOpen: (id: TabId) => void }) {
  const [calendar, setCalendar] = useState<'bs' | 'ad'>('bs')
  const [range, setRange] = useState<DispatchRange>({})
  const [search, setSearch] = useState('')
  const [order, setOrder] = useState<Sort>('newest')
  const query = useQuery(useCallback(() => dispatch.history(range), [range]))
  const matching = (query.data ?? []).filter((row) =>
    searchMatches(
      search,
      row.reference,
      row.customerName,
      row.branchName,
      row.dates.ad,
      row.dates.bs,
    ),
  )
  const rows =
    order === 'oldest'
      ? matching.reverse()
      : matching.sort((a, b) => compare(order, a, b))

  return (
    <Section title="Dispatch history">
      <div className="grid gap-3 sm:grid-cols-[minmax(0,1fr)_auto]">
        <Field label="Search dispatches">
          <Text
            value={search}
            onChange={(event) => setSearch(event.target.value)}
            placeholder="Reference, customer, branch or date"
          />
        </Field>
        <Field label="Sort dispatches">
          <Select
            value={order}
            onChange={(event) => setOrder(event.target.value as Sort)}
          >
            <option value="newest">Newest first</option>
            <option value="oldest">Oldest first</option>
            <option value="customer">Customer A–Z</option>
            <option value="revenue">Highest revenue</option>
          </Select>
        </Field>
      </div>
      <PeriodFilter
        label="Dispatch period"
        calendar={calendar}
        onCalendar={setCalendar}
        onRange={setRange}
      />
      <Load queries={[query]}>
        {() =>
          rows.length ? (
            <Page key={JSON.stringify([search, range, order])} rows={rows}>
              {(page) => (
                <Table
                  columns={[
                    'Reference',
                    `Date (${calendar.toUpperCase()})`,
                    'Customer',
                    'Delivery branch',
                    'Quantity',
                    'Revenue',
                    'Estimated cost',
                    'Estimated gross margin',
                    'Status',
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
                      <td className="whitespace-nowrap">
                        {row.dates[calendar]}
                      </td>
                      <td>{row.customerName}</td>
                      <td>{row.branchName ?? '—'}</td>
                      <td>
                        {row.pairs} pairs
                        <br />
                        <span className="text-xs text-muted-foreground">
                          {row.cartons} cartons + {row.loosePairs} loose
                        </span>
                      </td>
                      <td className="whitespace-nowrap tabular-nums">
                        {npr(row.revenue)}
                      </td>
                      <td className="whitespace-nowrap tabular-nums">
                        {npr(row.estimatedCost)}
                      </td>
                      <td className="whitespace-nowrap tabular-nums">
                        {npr(row.estimatedGrossMargin)}
                      </td>
                      <td>
                        {row.effective === false ? 'Cancelled' : 'Posted'}
                      </td>
                    </tr>
                  ))}
                </Table>
              )}
            </Page>
          ) : (
            <Message>
              No dispatches match the selected dates and search.
            </Message>
          )
        }
      </Load>
    </Section>
  )
}
