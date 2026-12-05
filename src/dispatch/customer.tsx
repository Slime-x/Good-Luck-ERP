import { useCallback } from 'react'
import { useQuery } from '../master/data'
import { Details, Load, Message, Page, Section, Table } from '../master/ui'
import { dispatch } from '../native/dispatch'
import { npr } from '../opening/posting'
import { type TabId } from '../workspace/record-tabs'
import { DispatchLink } from './history'

export function CustomerDispatches({
  customerId,
  onOpen,
}: {
  customerId: string
  onOpen: (id: TabId) => void
}) {
  const query = useQuery(
    useCallback(() => dispatch.customer(customerId), [customerId]),
  )
  return (
    <Section title="Customer account">
      <Load queries={[query]}>
        {() => {
          const { account, history } = query.data!
          return (
            <>
              <Details
                entries={[
                  ['Opening receivable', npr(account.openingDue)],
                  ['Dispatch obligations', npr(account.dispatchDue)],
                  ['Current outstanding', npr(account.outstanding)],
                  ...(BigInt(account.openingAdvance.replace('.', '')) > 0n
                    ? [
                        ['Opening advance', npr(account.openingAdvance)] as [
                          string,
                          string,
                        ],
                      ]
                    : []),
                ]}
              />
              <p className="text-xs text-muted-foreground">
                One account for all delivery branches. Receipts and advance
                allocation are scheduled for M07.
              </p>
              <Section title="Customer dispatch history">
                {history.length ? (
                  <Page rows={history}>
                    {(page) => (
                      <Table
                        columns={[
                          'Reference',
                          'Business date (BS)',
                          'Delivery branch',
                          'Pairs',
                          'Dispatch obligation',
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
                            <td>{row.dates.bs}</td>
                            <td>{row.branchName ?? '—'}</td>
                            <td>{row.pairs}</td>
                            <td>{npr(row.revenue)}</td>
                          </tr>
                        ))}
                      </Table>
                    )}
                  </Page>
                ) : (
                  <Message>No dispatches for this customer.</Message>
                )}
              </Section>
            </>
          )
        }}
      </Load>
    </Section>
  )
}
