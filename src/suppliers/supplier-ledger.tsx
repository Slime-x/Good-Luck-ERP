import { useCallback, useState } from 'react'
import { Button } from '../components/ui/button'
import { useQuery } from '../master/data'
import { Details, Load, Message, Page, Section, Table } from '../master/ui'
import { database } from '../native/database'
import { openingInventory } from '../native/opening-inventory'
import { suppliers } from '../native/suppliers'
import { npr } from '../opening/posting'
import { PeriodFilter, type DateRange } from '../production/period'
import type { TabId } from '../workspace/record-tabs'
import { FinanceEditor } from './finance-editor'
import { transactionTab } from './history'
import { transactionName } from './transaction-editor'

export function useSupplierLedger(id?: string) {
  return useQuery(
    useCallback(async () => {
      if (!id)
        return {
          transactions: [],
          openings: [],
          references: new Map<string, string>(),
        }
      const [transactions, openings] = await Promise.all([
        suppliers.history({ supplierId: id, includeHistory: true }),
        openingInventory.accountHistory(id),
      ])
      const references = new Map(
        [...transactions, ...openings].map((row) => [
          row.source.posting.eventId,
          row.source.posting.reference,
        ]),
      )
      return { transactions, openings, references }
    }, [id]),
  )
}

const kinds = [
  ['ledger', 'Supplier ledger'],
  ['purchase', 'Purchase history'],
  ['payment', 'Payment history'],
  ['advanceApplication', 'Advance applications'],
] as const
type View = (typeof kinds)[number][0]

export function SupplierLedger({
  id,
  onOpen,
  onBuy,
}: {
  id: string
  onOpen: (tab: TabId) => void
  onBuy?: () => void
}) {
  const [calendar, setCalendar] = useState<'bs' | 'ad'>('bs')
  const [range, setRange] = useState<DateRange>({})
  const [view, setView] = useState<View>('ledger')
  const [editing, setEditing] = useState<'payment' | 'advanceApplication'>()
  const ledger = useSupplierLedger(id)
  const openingDate = ledger.data?.openings.find((row) => row.effective)?.source
    .businessDate
  const openingDates = useQuery(
    useCallback(
      () =>
        openingDate
          ? database.convertDate('ad', openingDate)
          : Promise.resolve(null),
      [openingDate],
    ),
  )
  const balance = useQuery(
    useCallback(
      () =>
        suppliers.balance({ supplierId: id, throughDate: range.throughDate }),
      [id, range.throughDate],
    ),
  )
  return (
    <Section
      title="Supplier account"
      action={
        <div className="flex flex-wrap gap-2">
          {onBuy && (
            <Button variant="outline" onClick={onBuy}>
              New purchase
            </Button>
          )}
          <Button
            variant="outline"
            onClick={() => setEditing('advanceApplication')}
          >
            Apply advance
          </Button>
          <Button variant="primary" onClick={() => setEditing('payment')}>
            Record payment
          </Button>
        </div>
      }
    >
      <PeriodFilter
        label="Supplier period"
        calendar={calendar}
        onCalendar={setCalendar}
        onRange={setRange}
      />
      <Load queries={[ledger, balance, openingDates]}>
        {() => {
          const account = balance.data!
          const { transactions, openings, references } = ledger.data!
          const original = new Map(
            [...transactions, ...openings].map((row) => [
              row.source.posting.eventId,
              BigInt(row.source.posting.revision),
            ]),
          )
          const rows = [
            ...transactions
              .filter(
                (row) =>
                  (row.effective || row.action === 'void') &&
                  (view === 'ledger' || row.kind === view),
              )
              .map((row) => ({
                source: row.source,
                date: row.dates[calendar],
                kind: transactionName[row.kind],
                amount: row.amount,
                status:
                  row.action === 'void'
                    ? 'Voided'
                    : row.action === 'edit'
                      ? 'Corrected'
                      : 'Posted',
                tab: transactionTab(row),
              })),
            ...(view === 'ledger'
              ? openings
                  .filter((row) => row.effective)
                  .map((row) => ({
                    source: row.source,
                    date:
                      openingDates.data?.[calendar] ??
                      row.source.businessDate + ' AD',
                    kind: 'Opening due',
                    amount: row.amount,
                    status: 'Opening',
                    tab: null,
                  }))
              : []),
          ]
            .filter(
              (row) =>
                (!range.fromDate ||
                  row.source.businessDate >= range.fromDate) &&
                (!range.throughDate ||
                  row.source.businessDate <= range.throughDate),
            )
            .sort(
              (a, b) =>
                b.source.businessDate.localeCompare(a.source.businessDate) ||
                (original.get(b.source.posting.eventId)! >
                original.get(a.source.posting.eventId)!
                  ? 1
                  : original.get(b.source.posting.eventId)! <
                      original.get(a.source.posting.eventId)!
                    ? -1
                    : 0),
            )
          return (
            <>
              {range.throughDate && (
                <p className="text-sm">
                  Account balances through {range.throughDate} AD
                </p>
              )}
              <Details
                entries={[
                  ['Outstanding payable', npr(account.outstanding)],
                  ['Available advance', npr(account.advance)],
                  ['Actual cash paid to date', npr(account.actualCashPaid)],
                ]}
              />
              <div
                className="flex flex-wrap gap-2"
                aria-label="Supplier history views"
              >
                {kinds.map(([key, label]) => (
                  <Button
                    key={key}
                    aria-pressed={view === key}
                    variant={view === key ? 'outline' : 'ghost'}
                    onClick={() => setView(key)}
                  >
                    {label}
                  </Button>
                ))}
              </div>
              {rows.length ? (
                <Page key={JSON.stringify([view, range])} rows={rows}>
                  {(page) => (
                    <Table
                      columns={[
                        `Date (${calendar.toUpperCase()})`,
                        'Reference',
                        'Transaction',
                        'Amount',
                        'Status',
                      ]}
                    >
                      {page.map(
                        ({ source, date, kind, amount, status, tab }) => (
                          <tr key={source.posting.revision}>
                            <td>{date}</td>
                            <td>
                              {tab ? (
                                <Button onClick={() => onOpen(tab)}>
                                  {source.posting.reference}
                                </Button>
                              ) : (
                                source.posting.reference
                              )}
                            </td>
                            <td>{kind}</td>
                            <td>{amount === null ? '—' : npr(amount)}</td>
                            <td>{status}</td>
                          </tr>
                        ),
                      )}
                    </Table>
                  )}
                </Page>
              ) : (
                <Message>
                  No supplier activity in the selected history and dates.
                </Message>
              )}
              {editing && (
                <FinanceEditor
                  supplierId={id}
                  kind={editing}
                  references={references}
                  onDismiss={() => setEditing(undefined)}
                  onPosted={({ eventId }) =>
                    onOpen(
                      editing === 'payment'
                        ? `supplierPayment:${eventId}`
                        : `advanceApplication:${eventId}`,
                    )
                  }
                />
              )}
            </>
          )
        }}
      </Load>
    </Section>
  )
}
