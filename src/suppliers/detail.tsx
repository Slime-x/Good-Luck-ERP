import { ConsumptionEditor } from './consumption'
import { useState } from 'react'
import { AllocationTable } from './allocations'
import { FinanceEditor } from './finance-editor'
import { PurchaseEditor } from './purchases'
import { useSupplierLedger } from './supplier-ledger'
import { Button } from '../components/ui/button'
import { useList } from '../master/data'
import { Details, Heading, Load, Message, Section } from '../master/ui'
import { npr } from '../opening/posting'
import type { TabId } from '../workspace/record-tabs'
import { useSupplierTransaction } from './history'
import {
  TransactionEditor,
  TransactionLines,
  transactionName,
} from './transaction-editor'

export function SupplierTransactionDetail({
  id,
  onOpen,
}: {
  id: string
  onOpen: (tab: TabId) => void
}) {
  const query = useSupplierTransaction(id, true)
  const effective = useSupplierTransaction(id)
  const materials = useList('material')
  const units = useList('unit')
  const ledger = useSupplierLedger(query.data?.[0]?.supplierId ?? undefined)
  const [editing, setEditing] = useState<'correct' | 'void'>()
  const suppliers = useList('supplier')
  return (
    <Load queries={[query, effective, materials, units, suppliers, ledger]}>
      {() => {
        const [latest, ...history] = query.data!
        const record = effective.data?.[0] ?? latest
        if (!record) return <Message>Transaction unavailable.</Message>
        const supplier = suppliers.data!.find(
          (row) => row.id === record.supplierId,
        )
        const references = ledger.data!.references
        const close = () => setEditing(undefined)
        const details = (row: typeof record) => (
          <>
            <Details
              entries={[
                ['Business date', `${row.dates.bs} BS · ${row.dates.ad} AD`],
                [
                  'Status',
                  row.action === 'void'
                    ? 'Voided'
                    : row.effective
                      ? 'Effective'
                      : 'Superseded',
                ],
                [
                  row.kind === 'consumption'
                    ? 'Amount'
                    : row.kind === 'payment'
                      ? 'Actual cash paid'
                      : row.kind === 'advanceApplication'
                        ? 'Advance applied'
                        : 'Purchase amount',
                  row.amount === null ? null : npr(row.amount),
                ],
                ...(row.kind === 'consumption'
                  ? ([
                      [
                        'Shortage confirmation',
                        row.shortageConfirmed ? 'Confirmed' : 'None recorded',
                      ],
                    ] as [string, string][])
                  : []),
                ['Payment method', row.method],
                [
                  'Allocation method',
                  row.allocationMode === 'fifo'
                    ? 'FIFO'
                    : row.allocationMode === 'manual'
                      ? 'Manual'
                      : null,
                ],
                [
                  'Pricing',
                  row.pricing === 'totalOnly'
                    ? 'Total only'
                    : row.pricing === 'individual'
                      ? 'Individual unit prices'
                      : null,
                ],
                ['Notes', row.notes],
                ['Reason', row.source.reason],
                ['Evidence reference', row.historicalEvidence],
                ['Posted at (UTC)', row.source.postedAtUtc],
              ]}
            />
            <TransactionLines
              record={row}
              materials={materials.data!}
              units={units.data!}
              onOpen={onOpen}
            />
            <AllocationTable
              record={row}
              references={references}
              onOpen={onOpen}
            />
          </>
        )
        return (
          <div className="space-y-4">
            <Heading
              title={`${transactionName[record.kind]} · ${record.source.posting.reference}`}
            >
              <div className="flex flex-wrap gap-2">
                {record.kind === 'consumption' && (
                  <Button variant="outline" onClick={() => onOpen('materials')}>
                    Materials
                  </Button>
                )}
                {supplier && (
                  <Button
                    variant="outline"
                    onClick={() => onOpen(`supplier:${supplier.id}`)}
                  >
                    {supplier.name}
                  </Button>
                )}
                {record.effective && (
                  <>
                    <Button
                      variant="outline"
                      onClick={() => setEditing('correct')}
                    >
                      Correct transaction
                    </Button>
                    <Button
                      variant="outline"
                      onClick={() => setEditing('void')}
                    >
                      Void transaction
                    </Button>
                  </>
                )}
              </div>
            </Heading>
            {details(record)}
            {editing === 'correct' &&
              (record.kind === 'purchase' ? (
                <PurchaseEditor
                  record={record}
                  onDismiss={close}
                  onPosted={close}
                />
              ) : record.kind === 'consumption' ? (
                <ConsumptionEditor
                  record={record}
                  onDismiss={close}
                  onPosted={close}
                />
              ) : (
                (record.kind === 'payment' ||
                  record.kind === 'advanceApplication') &&
                record.supplierId && (
                  <FinanceEditor
                    kind={record.kind}
                    supplierId={record.supplierId}
                    record={record}
                    references={references}
                    onDismiss={close}
                    onPosted={close}
                  />
                )
              ))}
            {editing === 'void' && (
              <TransactionEditor
                title={`Void ${transactionName[record.kind].toLowerCase()}`}
                record={record}
                materials={materials.data!}
                units={units.data!}
                onDismiss={close}
                onPosted={close}
              />
            )}
            {(history.length > 0 ||
              JSON.stringify(latest?.allocations) !==
                JSON.stringify(record.allocations)) &&
              latest && (
                <Section title="Transaction audit">
                  {[latest, ...history].map((row) => (
                    <details
                      key={row.source.posting.revision}
                      className="space-y-3"
                    >
                      <summary className="cursor-pointer">
                        Revision {row.source.posting.revision} · {row.action}
                      </summary>
                      {details(row)}
                    </details>
                  ))}
                </Section>
              )}
          </div>
        )
      }}
    </Load>
  )
}
