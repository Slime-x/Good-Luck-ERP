import {
  ArticleDispatchHistory,
  dispatchedByColour,
  useArticleDispatches,
} from '../dispatch/article'
import { type TabId } from '../workspace/record-tabs'
import { useCallback, useState } from 'react'
import { Button } from '../components/ui/button'
import { useList, useQuery, type RecordOf } from '../master/data'
import { Heading, Load, Message, Page, Section, Table } from '../master/ui'
import { production } from '../native/production'
import { returns } from '../native/returns'
import { StockWorkspace } from '../opening/stock'
import { PeriodFilter, type DateRange } from '../production/period'
import { packingLabel, useFinishedBalances } from './catalogue'

export function ArticleInventory({
  article,
  onOpen,
}: {
  article: RecordOf<'article'>
  onOpen: (id: TabId) => void
}) {
  const dispatches = useArticleDispatches(article.id)
  const sold = dispatchedByColour(dispatches.data ?? [])
  const colours = useList('colour', article.id)
  const stock = useFinishedBalances(colours.data ?? [])
  const intake = useQuery(
    useCallback(() => returns.article(article.id), [article.id]),
  )
  const returnRows = intake.data ?? []
  const returned = new Map<string, bigint>()
  for (const row of returnRows) {
    if (row.voided) continue
    const pairs =
      BigInt(row.packedPairs) +
      BigInt(row.unpackedPairs) +
      BigInt(row.damagedPairs)
    returned.set(row.colourId, (returned.get(row.colourId) ?? 0n) + pairs)
  }
  const [calendar, setCalendar] = useState<'bs' | 'ad'>('bs')
  const [range, setRange] = useState<DateRange>({})
  const report = useQuery(
    useCallback(
      () => production.history({ department: 'shoe', articleId: article.id }),
      [article.id],
    ),
  )
  const names = new Map(
    colours.data?.map((colour) => [
      colour.id,
      colour.archived ? `${colour.name} (archived)` : colour.name,
    ]),
  )
  const totals = new Map<string, bigint>()
  const records = report.data?.records ?? []
  for (const record of records) {
    for (const line of record.lines) {
      if (line.articleId === article.id) {
        totals.set(
          line.colourId,
          (totals.get(line.colourId) ?? 0n) + BigInt(line.pairs),
        )
      }
    }
  }
  const filtered = records.filter(
    ({ source }) =>
      (!range.fromDate || source.businessDate >= range.fromDate) &&
      (!range.throughDate || source.businessDate <= range.throughDate),
  )
  const periodPairs = filtered.reduce(
    (sum, row) => sum + BigInt(row.matchingPairs),
    0n,
  )

  return (
    <div className="space-y-5">
      <Heading title={`Article ${article.articleNumber} stock`} />
      <p className="text-sm text-muted-foreground">{packingLabel(article)}</p>
      <Section title="Physical stock by colour">
        <Load queries={[colours, stock]}>
          {() =>
            stock.data?.length ? (
              <Table
                columns={[
                  'Colour',
                  'Packed sellable cartons',
                  'Unpacked sellable pairs',
                  'Total sellable pairs',
                  'Damaged pairs',
                  'Shortage pairs',
                  'Dispatched (pairs)',
                  'Returned (pairs)',
                  'Recorded production (pairs)',
                ]}
              >
                {stock.data.map((row) => (
                  <tr key={row.colourId}>
                    <td>{names.get(row.colourId)}</td>
                    <td>{row.packedCartons} cartons</td>
                    <td>{row.unpackedPairs}</td>
                    <td>{row.sellablePairs}</td>
                    <td>{row.damagedPairs}</td>
                    <td>{row.shortagePairs ?? '0'}</td>
                    <td>
                      {dispatches.data
                        ? (sold.get(row.colourId) ?? 0n).toString()
                        : '—'}
                    </td>
                    <td>
                      {intake.data
                        ? (returned.get(row.colourId) ?? 0n).toString()
                        : '—'}
                    </td>
                    <td>
                      {report.data
                        ? (totals.get(row.colourId) ?? 0n).toString()
                        : '—'}
                    </td>
                  </tr>
                ))}
              </Table>
            ) : (
              <Message>No colours are registered for this article.</Message>
            )
          }
        </Load>
      </Section>
      <StockWorkspace article={article} kind="finished" onOpen={onOpen} />
      <Section title="Return intake history">
        <Load queries={[intake, colours]}>
          {() =>
            returnRows.length ? (
              <Page rows={returnRows}>
                {(page) => (
                  <Table
                    columns={[
                      'Date (BS)',
                      'Reference',
                      'Colour',
                      'Sellable packed cartons',
                      'Sellable unpacked pairs',
                      'Damaged pairs',
                      'Status',
                    ]}
                  >
                    {page.map((row) => (
                      <tr
                        key={`${row.source.posting.revision}-${row.colourId}`}
                      >
                        <td>{row.dates.bs}</td>
                        <td>
                          <Button
                            className="underline underline-offset-2"
                            onClick={() =>
                              onOpen(`return:${row.source.posting.eventId}`)
                            }
                          >
                            {row.source.posting.reference}
                          </Button>
                        </td>
                        <td>{names.get(row.colourId) ?? 'Colour'}</td>
                        <td>
                          {(
                            BigInt(row.packedPairs) /
                            BigInt(article.packing.pairsPerCarton)
                          ).toString()}
                        </td>
                        <td>{row.unpackedPairs}</td>
                        <td>{row.damagedPairs}</td>
                        <td>{row.voided ? 'Voided' : 'Posted'}</td>
                      </tr>
                    ))}
                  </Table>
                )}
              </Page>
            ) : (
              <Message>No returned stock recorded for this article.</Message>
            )
          }
        </Load>
      </Section>
      <Section title="Shoe production history">
        <PeriodFilter
          calendar={calendar}
          onCalendar={setCalendar}
          onRange={setRange}
        />
        <Load queries={[report, colours]}>
          {() => (
            <>
              <p className="text-sm tabular-nums">
                All recorded production · {report.data?.totalPairs ?? '0'} pairs
              </p>
              <p className="text-sm tabular-nums">
                Period total · {periodPairs.toString()} pairs
              </p>
              {filtered.length ? (
                <Page key={JSON.stringify(range)} rows={filtered}>
                  {(page) => (
                    <Table
                      columns={[
                        `Date (${calendar.toUpperCase()})`,
                        'Reference',
                        'Colour and pairs',
                        'Article pairs',
                      ]}
                    >
                      {page.map((record) => (
                        <tr key={record.source.posting.eventId}>
                          <td>
                            {calendar === 'bs'
                              ? record.businessDateBs
                              : record.source.businessDate}
                          </td>
                          <td>{record.source.posting.reference}</td>
                          <td>
                            {record.lines
                              .filter((line) => line.articleId === article.id)
                              .map((line, index) => (
                                <div key={index}>
                                  {names.get(line.colourId) ?? 'Colour'} ·{' '}
                                  {line.pairs} pairs
                                </div>
                              ))}
                          </td>
                          <td>{record.matchingPairs}</td>
                        </tr>
                      ))}
                    </Table>
                  )}
                </Page>
              ) : (
                <Message>No shoe production recorded for this period.</Message>
              )}
            </>
          )}
        </Load>
      </Section>
      <ArticleDispatchHistory
        query={dispatches}
        names={names}
        onOpen={onOpen}
      />
    </div>
  )
}
