import { ReturnActions } from '../corrections/actions'
import { CorrectionHistory, useCorrectionHistory } from '../corrections/review'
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
import { returns } from '../native/returns'
import { npr } from '../opening/posting'
import type { TabId } from '../workspace/record-tabs'
import { ReturnEditor, useVariantName } from './editor'
import { ReturnReview } from './review'

export function useReturnRecord(id: string) {
  return useQuery(useCallback(() => returns.record(id), [id]))
}

export function ReturnWorkspace({ onOpen }: { onOpen: (tab: TabId) => void }) {
  const [editing, setEditing] = useState(false)
  return (
    <div className="space-y-5">
      <Heading title="Returns">
        <Button variant="primary" onClick={() => setEditing(true)}>
          New customer return
        </Button>
      </Heading>
      <ReturnHistory onOpen={onOpen} />
      {editing && (
        <ReturnEditor
          onDismiss={() => setEditing(false)}
          onPosted={(posting) => onOpen(`return:${posting.eventId}`)}
        />
      )}
    </div>
  )
}

export function ReturnHistory({
  onOpen,
  customerId,
}: {
  onOpen: (tab: TabId) => void
  customerId?: string
}) {
  const [search, setSearch] = useState('')
  const list = useQuery(
    useCallback(() => returns.history(customerId), [customerId]),
  )
  return (
    <Section title="Return history">
      <Field label="Search returns">
        <Text
          value={search}
          onChange={(event) => setSearch(event.target.value)}
          placeholder="Reference, customer, dispatch or date"
        />
      </Field>
      <Load queries={[list]}>
        {() => {
          const items = (list.data ?? []).filter((row) =>
            searchMatches(
              search,
              row.source.posting.reference,
              row.customerName,
              row.dispatchReference,
              row.dates.ad,
              row.dates.bs,
              row.voided ? 'Voided' : 'Posted',
            ),
          )
          return items.length ? (
            <Page key={search} rows={items}>
              {(page) => (
                <Table
                  columns={[
                    'Reference',
                    'Business date',
                    'Customer',
                    'Original dispatch',
                    'Credit at posting',
                    'Status',
                  ]}
                >
                  {page.map((row) => (
                    <tr key={row.source.posting.eventId}>
                      <td>
                        <Button
                          className="underline"
                          onClick={() =>
                            onOpen(`return:${row.source.posting.eventId}`)
                          }
                        >
                          {row.source.posting.reference}
                        </Button>
                      </td>
                      <td>
                        {row.dates.bs} BS · {row.dates.ad} AD
                      </td>
                      <td>{row.customerName}</td>
                      <td>{row.dispatchReference ?? 'Legacy return'}</td>
                      <td>{npr(row.credit)}</td>
                      <td>{row.voided ? 'Voided' : 'Posted'}</td>
                    </tr>
                  ))}
                </Table>
              )}
            </Page>
          ) : (
            <Message>No returns match this search.</Message>
          )
        }}
      </Load>
    </Section>
  )
}

export function ReturnDetail({
  id,
  onOpen,
}: {
  id: string
  onOpen: (tab: TabId) => void
}) {
  const query = useReturnRecord(id)
  const history = useCorrectionHistory(id)
  const { articles, colours, name } = useVariantName()
  return (
    <Load queries={[query, articles, colours]}>
      {() => {
        const record = query.data!
        return (
          <div className="space-y-5">
            <Heading title={record.source.posting.reference}>
              <Button variant="outline" onClick={() => onOpen('returns')}>
                Returns
              </Button>
              <ReturnActions record={record} />
            </Heading>
            <Details
              entries={[
                ['Status', record.voided ? 'Voided' : 'Posted'],
                [
                  'Customer',
                  <Button
                    className="underline"
                    onClick={() => onOpen(`customer:${record.customerId}`)}
                  >
                    {record.customerName}
                  </Button>,
                ],
                [
                  'Original dispatch',
                  record.dispatchId ? (
                    <Button
                      className="underline"
                      onClick={() => onOpen(`dispatch:${record.dispatchId}`)}
                    >
                      {record.dispatchReference}
                    </Button>
                  ) : (
                    'Legacy return'
                  ),
                ],
                [
                  'Business date',
                  `${record.dates.bs} BS · ${record.dates.ad} AD`,
                ],
                ['Posted at (UTC)', record.source.postedAtUtc],
                ['Legacy reason', record.legacyReason],
                ['Return note', record.notes],
              ]}
            />
            <CorrectionHistory query={history} />
            {(record.credit !== record.originalCredit ||
              record.effectiveSellableCostToReverse !==
                record.knownSellableCostToReverse ||
              record.effectiveDamagedCostToRetain !==
                record.knownDamagedCostToRetain) && (
              <Section title="Effective return amounts">
                <Details
                  entries={[
                    ['Return credit', npr(record.credit)],
                    [
                      'Sellable historical cost reversal',
                      npr(record.effectiveSellableCostToReverse),
                    ],
                    [
                      'Damaged historical cost retained',
                      npr(record.effectiveDamagedCostToRetain),
                    ],
                  ]}
                />
              </Section>
            )}
            <Section title="Return at posting">
              <ReturnReview
                review={{ ...record, credit: record.originalCredit }}
                name={name}
              />
            </Section>
          </div>
        )
      }}
    </Load>
  )
}
