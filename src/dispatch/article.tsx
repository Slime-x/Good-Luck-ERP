import { useCallback, useState } from 'react'
import { Button } from '../components/ui/button'
import { useQuery } from '../master/data'
import { Load, Message, Page, Section, Table } from '../master/ui'
import { dispatch, type ArticleDispatch } from '../native/dispatch'
import { PeriodFilter, type DateRange } from '../production/period'
import { type TabId } from '../workspace/record-tabs'
import { DispatchLink } from './history'

export function useArticleDispatches(id: string) {
  return useQuery(useCallback(() => dispatch.article(id), [id]))
}

export function dispatchedByColour(records: ArticleDispatch[]) {
  const totals = new Map<string, bigint>()
  for (const { colours } of records.filter((row) => row.effective !== false))
    for (const { colourId, pairs } of colours)
      totals.set(colourId, (totals.get(colourId) ?? 0n) + BigInt(pairs))
  return totals
}

function totalPairs(colourTotals: Map<string, bigint>) {
  return [...colourTotals.values()]
    .reduce((sum, pairs) => sum + pairs, 0n)
    .toString()
}

export function ArticleDispatchHistory({
  query,
  names,
  onOpen,
}: {
  query: ReturnType<typeof useArticleDispatches>
  names: Map<string, string>
  onOpen: (id: TabId) => void
}) {
  const [calendar, setCalendar] = useState<'bs' | 'ad'>('bs')
  const [range, setRange] = useState<DateRange>({})
  const records = (query.data ?? []).filter(
    ({ dates }) =>
      (!range.fromDate || dates.ad >= range.fromDate) &&
      (!range.throughDate || dates.ad <= range.throughDate),
  )
  return (
    <Section title="Dispatch history">
      <PeriodFilter
        label="Dispatch period"
        calendar={calendar}
        onCalendar={setCalendar}
        onRange={setRange}
      />
      <Load queries={[query]}>
        {() => (
          <>
            <p className="text-sm tabular-nums">
              All dispatched ·{' '}
              {totalPairs(dispatchedByColour(query.data ?? []))} pairs
            </p>
            <p className="text-sm tabular-nums">
              Dispatch period total · {totalPairs(dispatchedByColour(records))}{' '}
              pairs
            </p>
            {records.length ? (
              <Page key={JSON.stringify(range)} rows={records}>
                {(page) => (
                  <Table
                    columns={[
                      `Date (${calendar.toUpperCase()})`,
                      'Reference',
                      'Customer',
                      'Colour and pairs',
                      'Article pairs',
                    ]}
                  >
                    {page.map((row) => (
                      <tr key={row.eventId}>
                        <td>{row.dates[calendar]}</td>
                        <td>
                          <DispatchLink
                            eventId={row.eventId}
                            reference={row.reference}
                            onOpen={onOpen}
                          />
                          {row.effective === false && (
                            <span className="text-xs">Cancelled</span>
                          )}
                        </td>
                        <td>
                          <Button
                            className="underline"
                            onClick={() => onOpen(`customer:${row.customerId}`)}
                          >
                            {row.customerName}
                          </Button>
                        </td>
                        <td>
                          {row.colours.map((line) => (
                            <div key={line.colourId}>
                              {names.get(line.colourId) ?? 'Colour'} ·{' '}
                              {line.pairs} pairs
                            </div>
                          ))}
                        </td>
                        <td>
                          {row.colours
                            .reduce((sum, line) => sum + BigInt(line.pairs), 0n)
                            .toString()}
                        </td>
                      </tr>
                    ))}
                  </Table>
                )}
              </Page>
            ) : (
              <Message>
                No dispatches for this article in the selected period.
              </Message>
            )}
          </>
        )}
      </Load>
    </Section>
  )
}
