import { useCallback, useState } from 'react'
import { Button } from '../components/ui/button'
import { useQuery } from '../master/data'
import { requestId, value } from '../master/editor'
import { Details, Field, Load, Select, Table, Text } from '../master/ui'
import {
  accounting,
  type AllocationInput,
  type ReceiptRecord,
} from '../native/accounting'
import {
  dispatch,
  type DispatchCancellationDraft,
  type DispatchRecord,
} from '../native/dispatch'
import { returns, type ReturnRecord } from '../native/returns'
import { npr } from '../opening/posting'
import { StockReview } from '../returns/review'
import { CorrectionEditor } from './review'
import {
  CustomerInstructionFields,
  advanceAmendments,
  manualReplacements,
} from './instructions'
import {
  CustomerImpact,
  HistoricalStockImpact,
  customerConfirmation,
  dispatchShortages,
  stockConfirmations,
} from './impact'

const reasonField = (
  <Field label="Correction reason">
    <Text name="reason" required maxLength={500} data-initial-focus />
  </Field>
)

export function DispatchActions({ record }: { record: DispatchRecord }) {
  const [operation, setOperation] =
    useState<DispatchCancellationDraft['operation']>()
  const [notice, setNotice] = useState('')
  return (
    <>
      {notice && <p role="status">{notice}</p>}
      {record.effective !== false && (
        <>
          <Button variant="outline" onClick={() => setOperation('void')}>
            Void dispatch
          </Button>
          <Button variant="outline" onClick={() => setOperation('reverse')}>
            Reverse dispatch
          </Button>
        </>
      )}
      {operation && (
        <CorrectionEditor
          title={operation === 'void' ? 'Void dispatch' : 'Reverse dispatch'}
          fields={
            <>
              {reasonField}
              <CustomerInstructionFields customerId={record.customerId} />
            </>
          }
          onDismiss={() => setOperation(undefined)}
          onPosted={(row) =>
            setNotice(`Correction recorded · ${row.reference}`)
          }
          prepare={async (form) => {
            const draft = {
              dispatchId: record.source.posting.eventId,
              operation,
              reason: value(form, 'reason'),
              recalculateDispatchStock: true,
              manualReplacements: manualReplacements(form),
              advanceAmendments: advanceAmendments(form),
            }
            const review = await dispatch.previewCancellation(draft)
            return {
              summary: (
                <>
                  <Details
                    entries={[
                      ['Original dispatch', record.source.posting.reference],
                      [
                        'Effective business date',
                        `${record.dates.bs} BS · ${record.dates.ad} AD`,
                      ],
                      ['Pairs before and after', `${review.originalPairs} → 0`],
                      [
                        'Sales before and after',
                        `${npr(review.salesReduction)} → ${npr('0')}`,
                      ],
                      [
                        'Estimated cost before and after',
                        `${npr(review.estimatedCostReduction)} → ${npr('0')}`,
                      ],
                      [
                        'Outstanding before and after',
                        `${npr(review.outstandingBefore)} → ${npr(review.outstandingAfter)}`,
                      ],
                      [
                        'Known realised margin change',
                        npr(review.realisedMarginChange),
                      ],
                    ]}
                  />
                  {review.accounting && (
                    <CustomerImpact
                      plan={review.accounting.plan}
                      customerId={record.customerId}
                    />
                  )}
                  <HistoricalStockImpact
                    stock={{
                      ...review.stock.stock,
                      movements: [
                        ...review.stock.removedMovements,
                        ...review.stock.stock.movements,
                      ],
                    }}
                  />
                </>
              ),
              confirmations: [
                ...stockConfirmations(review.stock.stock),
                ...customerConfirmation(review.accounting?.plan),
              ],
              commit: (id) =>
                dispatch.writeCancellation({
                  requestId: id,
                  expectedDataRevision: review.stock.dataRevision,
                  expectedDispatchRevision:
                    review.stock.dispatch.posting.revision,
                  confirmed: true,
                  allowCartonShortage: review.stock.stock.shortages.length > 0,
                  draft,
                  accountingReview: review.accounting
                    ? {
                        origin: review.accounting.origin,
                        review: review.accounting.review,
                        manualReceipts:
                          review.accounting.plan.affectedManualReceipts,
                        confirmAdvanceAmendments:
                          review.accounting.plan.approvedAdvanceChanges.map(
                            (row) => row.dispatchId,
                          ),
                        cartonShortages: review.stock.stock.shortages,
                        historicalDispatchShortages: dispatchShortages(
                          review.stock.stock,
                        ),
                        manualMaterialShortages:
                          review.stock.stock.manualMaterialShortages ?? [],
                      }
                    : undefined,
                }),
            }
          }}
        />
      )}
    </>
  )
}

export function ReturnActions({ record }: { record: ReturnRecord }) {
  const [open, setOpen] = useState(false)
  return (
    <>
      {!record.voided && (
        <Button variant="outline" onClick={() => setOpen(true)}>
          Void return
        </Button>
      )}
      {open && (
        <CorrectionEditor
          title="Void return"
          fields={
            <>
              {reasonField}
              <CustomerInstructionFields
                customerId={record.customerId}
                advances={false}
              />
            </>
          }
          onDismiss={() => setOpen(false)}
          onPosted={() => {}}
          prepare={async (form) => {
            const draft = {
              returnId: record.source.posting.eventId,
              reason: value(form, 'reason'),
              manualReplacements: manualReplacements(form),
            }
            const review = await returns.previewVoid(draft)
            return {
              summary: (
                <>
                  <Details
                    entries={[
                      ['Original return', record.source.posting.reference],
                      [
                        'Credit before and after',
                        `${npr(record.credit)} → ${npr('0')}`,
                      ],
                      [
                        'Outstanding before and after',
                        `${npr(review.outstandingBefore)} → ${npr(review.outstandingAfter)}`,
                      ],
                      [
                        'Advance before and after',
                        `${npr(review.advanceBefore)} → ${npr(review.advanceAfter)}`,
                      ],
                      [
                        'Known realised margin change',
                        npr(review.realisedMarginChange),
                      ],
                      ['Actual cash movement', npr('0')],
                    ]}
                  />
                  <Table
                    columns={[
                      'Returned stock removed',
                      'Packed pairs',
                      'Unpacked pairs',
                      'Damaged pairs',
                    ]}
                  >
                    {record.lines.map((line, i) => (
                      <tr key={i}>
                        <td>{i + 1}</td>
                        <td>{line.packedPairs}</td>
                        <td>{line.unpackedPairs}</td>
                        <td>{line.damagedPairs}</td>
                      </tr>
                    ))}
                  </Table>
                  <StockReview stock={review.stock} />
                  {review.accounting && (
                    <CustomerImpact
                      plan={review.accounting.plan}
                      customerId={record.customerId}
                    />
                  )}
                </>
              ),
              confirmation: review.stock.shortages.length
                ? 'Confirm the new carton shortage.'
                : undefined,
              confirmations: customerConfirmation(review.accounting?.plan),
              commit: (id, allowCartonShortage) =>
                returns.writeVoid({
                  requestId: id,
                  expectedDataRevision: review.dataRevision,
                  expectedReturnRevision: review.original.posting.revision,
                  confirmed: true,
                  allowCartonShortage,
                  draft,
                  accountingReview: review.accounting
                    ? {
                        origin: review.accounting.origin,
                        review: review.accounting.review,
                        manualReceipts:
                          review.accounting.plan.affectedManualReceipts,
                        cartonShortages: review.stock.shortages,
                      }
                    : undefined,
                }),
            }
          }}
        />
      )}
    </>
  )
}

function ManualReplacements({
  customerId,
  rows,
  onAdd,
  onRemove,
}: {
  customerId: string
  rows: string[]
  onAdd: () => void
  onRemove: (row: string) => void
}) {
  const receipts = useQuery(
    useCallback(() => accounting.history({ customerId }), [customerId]),
  )
  const ledger = useQuery(
    useCallback(() => accounting.customer(customerId), [customerId]),
  )
  return (
    <div className="grid gap-2">
      <Load queries={[receipts, ledger]}>
        {() =>
          rows.map((row) => (
            <div
              key={row}
              className="grid gap-2 rounded-md border border-border p-3 sm:grid-cols-2"
            >
              <Field label="Receipt to reallocate">
                <Select name={`receipt-${row}`} required defaultValue="">
                  <option value="">Select receipt</option>
                  {receipts.data?.map((receipt) => (
                    <option key={receipt.eventId} value={receipt.eventId}>
                      {receipt.reference} · {receipt.dates.ad}
                    </option>
                  ))}
                </Select>
              </Field>
              <Field label="Replacement obligation">
                <Select name={`obligation-${row}`} required defaultValue="">
                  <option value="">Select obligation</option>
                  {ledger.data?.obligations.map((obligation) => (
                    <option key={obligation.eventId} value={obligation.eventId}>
                      {obligation.reference} · {obligation.businessDate}
                    </option>
                  ))}
                </Select>
              </Field>
              <Field label="Replacement cash (NPR)">
                <Text
                  name={`cash-${row}`}
                  inputMode="decimal"
                  defaultValue="0"
                  required
                />
              </Field>
              <Field label="Replacement waiver (NPR)">
                <Text
                  name={`waiver-${row}`}
                  inputMode="decimal"
                  defaultValue="0"
                  required
                />
              </Field>
              <Button type="button" onClick={() => onRemove(row)}>
                Remove replacement
              </Button>
            </div>
          ))
        }
      </Load>
      <Button type="button" variant="outline" onClick={onAdd}>
        Add manual allocation replacement
      </Button>
    </div>
  )
}

export function ReceiptActions({
  record,
  currentCash,
  voided,
}: {
  record: ReceiptRecord
  currentCash: string
  voided: boolean
}) {
  const [action, setAction] = useState<'metadata' | 'cash' | 'void'>()
  const [rows, setRows] = useState<string[]>([])
  function close() {
    setAction(undefined)
    setRows([])
  }
  return (
    <>
      {!voided && (
        <>
          <Button variant="outline" onClick={() => setAction('metadata')}>
            Correct method or notes
          </Button>
          <Button variant="outline" onClick={() => setAction('cash')}>
            Correct receipt amount
          </Button>
          <Button variant="outline" onClick={() => setAction('void')}>
            Void receipt
          </Button>
        </>
      )}
      {action && (
        <CorrectionEditor
          title={
            {
              metadata: 'Correct method or notes',
              cash: 'Correct receipt amount',
              void: 'Void receipt',
            }[action]
          }
          fields={
            <>
              {reasonField}
              {action === 'metadata' ? (
                <>
                  {record.accounting.actualCash !== '0.00' && (
                    <Field label="Corrected method">
                      <Text
                        name="method"
                        required
                        maxLength={80}
                        defaultValue={record.method ?? ''}
                      />
                    </Field>
                  )}
                  <Field label="Corrected notes">
                    <Text
                      name="notes"
                      maxLength={500}
                      defaultValue={record.notes ?? ''}
                    />
                  </Field>
                </>
              ) : (
                <>
                  {action === 'cash' && (
                    <Field label="Corrected actual cash (NPR)">
                      <Text
                        name="amount"
                        required
                        defaultValue={currentCash}
                        inputMode="decimal"
                      />
                    </Field>
                  )}
                  <ManualReplacements
                    customerId={record.accounting.customerId}
                    rows={rows}
                    onAdd={() => setRows([...rows, requestId()])}
                    onRemove={(id) => setRows(rows.filter((row) => row !== id))}
                  />
                </>
              )}
            </>
          }
          onDismiss={close}
          onPosted={() => {}}
          prepare={async (form) => {
            const reason = value(form, 'reason')
            if (action === 'metadata') {
              const draft = {
                eventId: record.posting.eventId,
                reason,
                metadata: {
                  method: value(form, 'method') || null,
                  notes: value(form, 'notes') || null,
                },
              }
              const review = await accounting.previewReceiptMetadata(draft)
              return {
                summary: (
                  <Details
                    entries={[
                      ['Original receipt', review.receipt.reference],
                      ['Original method', review.before.method],
                      ['Corrected method', review.after.method],
                      ['Original notes', review.before.notes],
                      ['Corrected notes', review.after.notes],
                      ['Recorded receipt cash', npr(review.actualCash)],
                    ]}
                  />
                ),
                commit: (id) =>
                  accounting.writeReceiptMetadata({
                    requestId: id,
                    expectedDataRevision: review.dataRevision,
                    expectedReceiptRevision: review.receipt.revision,
                    confirmed: true,
                    draft,
                  }),
              }
            }
            const replacements = new Map<string, AllocationInput[]>()
            for (const row of rows) {
              const receiptId = value(form, `receipt-${row}`)
              const allocations = replacements.get(receiptId) ?? []
              allocations.push({
                obligationId: value(form, `obligation-${row}`),
                cash: value(form, `cash-${row}`),
                waiver: value(form, `waiver-${row}`),
              })
              replacements.set(receiptId, allocations)
            }
            const draft = {
              receiptId: record.posting.eventId,
              reason,
              correctedCash: action === 'void' ? '0' : value(form, 'amount'),
              voidReceipt: action === 'void',
              manualReplacements: Array.from(
                replacements,
                ([receiptId, allocations]) => ({ receiptId, allocations }),
              ),
            }
            const review = await accounting.previewCashCorrection(draft)
            return {
              summary: (
                <>
                  <Details
                    entries={[
                      ['Original receipt', review.receiptReference],
                      ['Effective date (AD)', review.businessDate],
                      [
                        'Recorded cash before and after',
                        `${npr(review.originalCash)} → ${npr(review.correctedCash)}`,
                      ],
                      [
                        'Outstanding before and after',
                        `${npr(review.outstandingBefore)} → ${npr(review.outstandingAfter)}`,
                      ],
                      [
                        'Advance before and after',
                        `${npr(review.advanceBefore)} → ${npr(review.advanceAfter)}`,
                      ],
                      [
                        'Known realised margin change',
                        npr(review.estimatedMarginChange),
                      ],
                    ]}
                  />
                  {!!review.allocationChanges.length && (
                    <Table
                      columns={[
                        'Affected posting',
                        'Obligation',
                        'Cash change',
                        'Waiver change',
                        'Estimated margin change',
                      ]}
                    >
                      {review.allocationChanges.map((row, i) => (
                        <tr key={i}>
                          <td>
                            {row.affectedReference}
                            {review.affectedManualReceipts.includes(
                              row.affectedEventId,
                            ) && ' · manual'}
                          </td>
                          <td>{row.obligationReference}</td>
                          <td>{npr(row.cashChange)}</td>
                          <td>{npr(row.waiverChange)}</td>
                          <td>
                            {row.estimatedMarginChange === null
                              ? 'Unknown'
                              : npr(row.estimatedMarginChange)}
                          </td>
                        </tr>
                      ))}
                    </Table>
                  )}
                </>
              ),
              confirmation: review.affectedManualReceipts.length
                ? 'I approve the listed changes to manual allocations.'
                : undefined,
              commit: (id, confirmManualChanges) =>
                accounting.writeCashCorrection({
                  requestId: id,
                  expectedDataRevision: review.dataRevision,
                  confirmed: true,
                  confirmManualChanges,
                  draft,
                }),
            }
          }}
        />
      )}
    </>
  )
}
