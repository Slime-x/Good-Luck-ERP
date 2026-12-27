import { DispatchActions } from '../corrections/actions'
import {
  DispatchEditAction,
  DispatchOriginalVersions,
} from '../corrections/dispatch-edit'
import { CorrectionHistory, useCorrectionHistory } from '../corrections/review'
import { PaymentLink } from '../payments/history'
import { useCallback } from 'react'
import { Button } from '../components/ui/button'
import { useList, useQuery } from '../master/data'
import { Details, Heading, Load, Section, Table } from '../master/ui'
import { dispatch, type AdvanceApplication } from '../native/dispatch'
import { npr } from '../opening/posting'
import { type TabId } from '../workspace/record-tabs'
import { sourceLabel } from './editor'

export function useDispatchRecord(id: string) {
  return useQuery(useCallback(() => dispatch.record(id), [id]))
}

function DispatchAdvanceTable({
  applications,
  onOpen,
}: {
  applications: AdvanceApplication[]
  onOpen: (tab: TabId) => void
}) {
  return applications.length ? (
    <Table
      columns={[
        'Original receipt',
        'Receipt date (AD)',
        'Advance applied',
        'Estimated realised gross margin',
      ]}
    >
      {applications.map((application) => (
        <tr key={application.receiptId}>
          <td>
            <PaymentLink
              row={{
                eventId: application.receiptId,
                reference: application.receiptReference,
              }}
              onOpen={onOpen}
            />
          </td>
          <td>{application.receiptDate}</td>
          <td>{npr(application.cash)}</td>
          <td>{npr(application.realisedMargin)}</td>
        </tr>
      ))}
    </Table>
  ) : (
    <p className="text-sm text-muted-foreground">No advance applied.</p>
  )
}

export function DispatchDetail({
  id,
  onOpen,
}: {
  id: string
  onOpen: (tab: TabId) => void
}) {
  const query = useDispatchRecord(id)
  const history = useCorrectionHistory(id)
  const customers = useList('customer')
  const branches = useList('branch', query.data?.customerId)
  const articles = useList('article')
  const colours = useList('colour')
  return (
    <Load queries={[query, customers, branches, articles, colours]}>
      {() => {
        const record = query.data!
        const customer = customers.data?.find(
          (row) => row.id === record.customerId,
        )
        const branch = branches.data?.find((row) => row.id === record.branchId)
        return (
          <div className="space-y-5">
            <Heading title={record.source.posting.reference}>
              <Button variant="outline" onClick={() => onOpen('dispatches')}>
                Dispatches
              </Button>
              <DispatchActions record={record} />
              <DispatchEditAction record={record} />
            </Heading>
            <Details
              entries={[
                ['Status', record.effective === false ? 'Cancelled' : 'Posted'],
                [
                  'Business date',
                  `${record.dates.bs} BS · ${record.dates.ad} AD`,
                ],
                [
                  'Customer',
                  <Button
                    className="underline"
                    onClick={() => onOpen(`customer:${record.customerId}`)}
                  >
                    {customer?.name ?? record.customerId}
                  </Button>,
                ],
                ['Delivery branch', branch?.name ?? '—'],
                ['Total dispatched', `${record.totals.pairs} pairs`],
                ['Dispatch revenue', npr(record.totals.revenue)],
                ['Posted at (UTC)', record.source.postedAtUtc],
                ...(record.archivedStockConfirmed || record.shortageConfirmed
                  ? [
                      [
                        'Stock confirmations',
                        [
                          record.archivedStockConfirmed &&
                            'Archived sell-through',
                          record.shortageConfirmed && 'Finished-stock shortage',
                        ]
                          .filter(Boolean)
                          .join(' · '),
                      ] as [string, string],
                    ]
                  : []),
              ]}
            />
            <CorrectionHistory query={history} />
            <DispatchOriginalVersions record={record} />
            <Section title="Posted line snapshots">
              <Table
                columns={[
                  'Article',
                  'Colour',
                  'Cartons',
                  'Loose pairs',
                  'Total pairs',
                  'Price per pair',
                  'Revenue',
                ]}
              >
                {record.lines.map((line, index) => (
                  <tr key={index}>
                    <td>
                      {articles.data?.find((row) => row.id === line.articleId)
                        ?.articleNumber ?? line.articleId}
                    </td>
                    <td>
                      {colours.data?.find((row) => row.id === line.colourId)
                        ?.name ?? line.colourId}
                      {line.archived && ' (archived at posting)'}
                    </td>
                    <td>
                      {line.cartons} × {line.packing.pairsPerCarton}
                    </td>
                    <td>{line.loosePairs}</td>
                    <td>{line.totals.pairs}</td>
                    <td>
                      {npr(line.sellingPricePerPair)}
                      <br />
                      {sourceLabel[line.priceSource]}
                    </td>
                    <td>{npr(line.totals.revenue)}</td>
                  </tr>
                ))}
              </Table>
            </Section>
            {record.totals.revenue !== '0.00' && (
              <Section title="Receivable">
                <Details
                  entries={[
                    ['Cash allocated', npr(record.account.allocatedCash)],
                    ['Debt waived', npr(record.account.waived)],
                    [
                      'Estimated realised gross margin',
                      npr(record.account.estimatedRealisedMargin),
                    ],
                    ['Current outstanding', npr(record.account.outstanding)],
                  ]}
                />
                {record.account.advanceApplicationsAtPosting ? (
                  <>
                    <Section title="Effective advance applied on dispatch date">
                      <DispatchAdvanceTable
                        applications={record.account.advanceApplications}
                        onOpen={onOpen}
                      />
                    </Section>
                    <Section title="Advance application at posting">
                      <DispatchAdvanceTable
                        applications={
                          record.account.advanceApplicationsAtPosting
                        }
                        onOpen={onOpen}
                      />
                    </Section>
                  </>
                ) : (
                  record.account.advanceApplications.length > 0 && (
                    <DispatchAdvanceTable
                      applications={record.account.advanceApplications}
                      onOpen={onOpen}
                    />
                  )
                )}
              </Section>
            )}
            <Section title="Internal cost and margin">
              <Details
                entries={[
                  [
                    'Estimated production cost',
                    npr(record.totals.estimatedCost),
                  ],
                  [
                    'Estimated gross margin',
                    npr(record.totals.estimatedGrossMargin),
                  ],
                  ...(record.estimatedMarginAtPosting !== null
                    ? [
                        [
                          'Estimated margin recognised at posting',
                          npr(record.estimatedMarginAtPosting),
                        ] as [string, string],
                      ]
                    : []),
                ]}
              />
              <Table
                columns={[
                  'Line',
                  'Estimated cost per pair',
                  'Estimated cost',
                  'Estimated gross margin',
                ]}
              >
                {record.lines.map((line, index) => (
                  <tr key={index}>
                    <td>{index + 1}</td>
                    <td>
                      {npr(line.estimatedCostPerPair)}
                      <br />
                      {sourceLabel[line.costSource]}
                    </td>
                    <td>{npr(line.totals.estimatedCost)}</td>
                    <td>{npr(line.totals.estimatedGrossMargin)}</td>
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
