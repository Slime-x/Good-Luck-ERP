import { Button } from '../components/ui/button'
import {
  HistoricalStockImpact,
  MaterialWarnings,
  SupplierImpact,
  nprChange,
} from '../corrections/impact'
import {
  EvidenceField,
  SupplierInstructionFields,
  supplierReplacements,
} from '../corrections/instructions'
import type { TabId } from '../workspace/record-tabs'
import type { ReactNode } from 'react'
import { optional, requestId, value } from '../master/editor'
import { Details, Field, Message, Table, Text } from '../master/ui'
import {
  suppliers,
  type SupplierMaterialDraft,
  type SupplierMaterialPreview,
  type SupplierMaterialRecord,
  type SupplierTransaction,
} from '../native/suppliers'
import type { Posting } from '../native/opening-inventory'
import {
  historical,
  reviewed,
  type SupplierReplacement,
} from '../native/historical'
import { DatedPostingEditor, npr, type DateEntry } from '../opening/posting'
import { labelOf, type Material, type Unit } from './material-lines'

export const transactionName = {
  purchase: 'Material purchase',
  payment: 'Supplier payment',
  advanceApplication: 'Advance application',
  consumption: 'Material consumption',
} satisfies Record<SupplierMaterialRecord['kind'], string>

export function TransactionLines({
  record,
  materials,
  units,
  onOpen,
}: {
  record: SupplierMaterialRecord
  materials: Material[]
  units: Unit[]
  onOpen?: (tab: TabId) => void
}) {
  if (!record.lines.length) return null
  const purchase = record.kind === 'purchase'
  return (
    <Table
      columns={
        purchase
          ? ['Material', 'Quantity', 'Unit price', 'Line amount']
          : ['Material', 'Stock adjustment']
      }
    >
      {record.lines.map((line) => (
        <tr key={line.materialId}>
          <td>
            {onOpen ? (
              <Button
                onClick={() => onOpen(`materialStock:${line.materialId}`)}
              >
                {labelOf(materials, line.materialId)}
              </Button>
            ) : (
              labelOf(materials, line.materialId)
            )}
          </td>
          <td>
            {line.quantity} {labelOf(units, line.unitId)}
          </td>
          {purchase && (
            <>
              <td>
                {line.unitPrice === null ? 'Unknown' : npr(line.unitPrice)}
              </td>
              <td>
                {line.lineAmount === null ? 'Unknown' : npr(line.lineAmount)}
              </td>
            </>
          )}
        </tr>
      ))}
    </Table>
  )
}

function PostingPreview({
  preview,
  materials,
  units,
  extra,
  party,
}: {
  preview: SupplierMaterialPreview
  materials: Material[]
  units: Unit[]
  extra?: (preview: SupplierMaterialPreview) => ReactNode
  party?: string
}) {
  const { transaction, supplierBefore, supplierAfter, stock } = preview
  return (
    <>
      <Details
        entries={[
          ['Transaction', transactionName[transaction.kind]],
          ...(party ? [['Supplier', party] as [string, string]] : []),
          [
            'Action',
            transaction.action === 'void'
              ? 'Void entry'
              : transaction.action === 'edit'
                ? 'Correct entry'
                : 'New entry',
          ],
          [
            'Amount',
            transaction.amount === null ? null : npr(transaction.amount),
          ],
          ['Reason', transaction.source.reason],
          ...(supplierAfter && supplierBefore
            ? ([
                [
                  'Outstanding before → after',
                  `${npr(supplierBefore.outstanding)} → ${npr(supplierAfter.outstanding)}`,
                ],
                [
                  'Advance before → after',
                  `${npr(supplierBefore.advance)} → ${npr(supplierAfter.advance)}`,
                ],
                [
                  'Actual cash paid before → after',
                  `${npr(supplierBefore.actualCashPaid)} → ${npr(supplierAfter.actualCashPaid)}`,
                ],
              ] as [string, string][])
            : []),
        ]}
      />
      <TransactionLines
        record={transaction}
        materials={materials}
        units={units}
      />
      {stock.balances.length > 0 && (
        <Table
          columns={[
            'Material',
            'Current stock',
            'Stock after posting',
            'Status',
          ]}
        >
          {stock.balances.map(({ item, before, after, belowMinimum }) => (
            <tr key={item.materialId}>
              <td>{labelOf(materials, item.materialId)}</td>
              <td>
                {before} {labelOf(units, item.unitId)}
              </td>
              <td>
                {after} {labelOf(units, item.unitId)}
              </td>
              <td>{belowMinimum ? 'Below minimum' : 'At or above minimum'}</td>
            </tr>
          ))}
        </Table>
      )}
      {stock.shortages.map((shortage) => (
        <Message key={shortage.materialId}>
          {labelOf(materials, shortage.materialId)} would have {shortage.after}{' '}
          on the business date after using {shortage.required}.
        </Message>
      ))}
      {extra?.(preview)}
    </>
  )
}

export function TransactionEditor({
  title,
  party,
  fields,
  read,
  record,
  materials = [],
  units = [],
  onDate,
  onDismiss,
  onPosted,
  extra,
}: {
  title: string
  party?: string
  fields?: ReactNode
  read?: (form: FormData) => SupplierTransaction
  record?: SupplierMaterialRecord
  materials?: Material[]
  units?: Unit[]
  onDate?: (entry: DateEntry) => void
  onDismiss: () => void
  onPosted: (posting: Posting) => void
  extra?: (preview: SupplierMaterialPreview) => ReactNode
}) {
  return (
    <DatedPostingEditor
      title={title}
      className="dispatch-dialog"
      initialDate={record?.dates.ad}
      fixedDate={!!record && !read}
      onDate={onDate}
      onDismiss={onDismiss}
      onPosted={onPosted}
      fields={
        <>
          {fields}
          {record && (
            <>
              <Field label="Correction reason">
                <Text name="reason" required maxLength={500} />
              </Field>
              <EvidenceField />
              {record.supplierId && (
                <SupplierInstructionFields
                  supplierId={record.supplierId}
                  selectedPayment={
                    record.kind === 'payment'
                      ? record.source.posting.eventId
                      : undefined
                  }
                />
              )}
            </>
          )}
        </>
      }
      prepare={async (form, businessDate, allowBackdate) => {
        const change: SupplierMaterialDraft['change'] = record
          ? {
              ...(read
                ? { operation: 'correct' as const, transaction: read(form) }
                : { operation: 'void' as const }),
              eventId: record.source.posting.eventId,
              expectedRevision: record.source.posting.revision,
              reason: value(form, 'reason'),
            }
          : { operation: 'post', transaction: read!(form) }
        const draft = { businessDate, change }
        if (record) {
          const replacements = supplierReplacements(form)
          if (
            change.operation === 'correct' &&
            change.transaction.kind === 'payment' &&
            change.transaction.allocation?.mode === 'manual'
          ) {
            const previous = new Map(
              record.allocations.map((row) => [row.obligationId, row.amount]),
            )
            const rows = change.transaction.allocation.allocations
            if (
              rows.length !== previous.size ||
              rows.some((row) => previous.get(row.obligationId) !== row.amount)
            ) {
              const supplied: SupplierReplacement = {
                paymentId: record.source.posting.eventId,
                allocations: rows,
              }
              replacements.push(supplied)
            }
          }
          const historicalDraft = {
            transaction: draft,
            evidence: value(form, 'evidence'),
            manualReplacements: replacements,
          }
          const result = await historical.supplier.preview(historicalDraft)
          const id = requestId()
          return {
            summary: (
              <>
                <Details
                  entries={[
                    ['Reference', record.source.posting.reference],
                    [
                      'Date before and after (AD)',
                      `${result.previousDate} → ${result.transaction.dates.ad}`,
                    ],
                    [
                      'Amount before and after',
                      record.amount === null
                        ? null
                        : nprChange(
                            record.amount,
                            result.transaction.amount ?? '0',
                          ),
                    ],
                  ]}
                />
                <details className="space-y-2">
                  <summary className="cursor-pointer">
                    Compare original and corrected lines
                  </summary>
                  <p>Before</p>
                  <TransactionLines
                    record={record}
                    materials={materials}
                    units={units}
                  />
                  <p>After</p>
                  <TransactionLines
                    record={result.transaction}
                    materials={materials}
                    units={units}
                  />
                </details>
                {result.accounting && (
                  <SupplierImpact plan={result.accounting} />
                )}
                {result.stock.balances.length > 0 && (
                  <Table
                    columns={['Material', 'Balance before', 'Balance after']}
                  >
                    {result.stock.balances.map(
                      ({ item, before, after }) =>
                        item.kind === 'material' && (
                          <tr key={item.materialId}>
                            <td>{labelOf(materials, item.materialId)}</td>
                            <td>{before}</td>
                            <td>{after}</td>
                          </tr>
                        ),
                    )}
                  </Table>
                )}
                <MaterialWarnings items={result.stock.manualShortages} />
                <HistoricalStockImpact stock={result.stock.production} />
              </>
            ),
            confirmations: [
              ...(result.requiresHistoricalPriceConfirmation
                ? ['Confirm the documented historical purchase pricing.']
                : []),
              ...(result.requiresCashEntryConfirmation
                ? [
                    'Confirm this was a cash entry error and the resulting amount matches actual cash paid.',
                  ]
                : []),
              ...(result.accounting?.changedManualPayments.length
                ? ['Confirm the reviewed manual supplier allocations.']
                : []),
              ...(result.stock.manualShortages.length
                ? ['Confirm the listed material consumption shortages.']
                : []),
              ...(result.stock.production.shortages.length
                ? ['Confirm the listed automatic carton shortages.']
                : []),
            ],
            commit: () =>
              historical.supplier.commit({
                ...reviewed(result, id, historicalDraft),
                confirmed: true,
                confirmHistoricalPrice:
                  result.requiresHistoricalPriceConfirmation,
                confirmCashEntryError: result.requiresCashEntryConfirmation,
                manualPayments: result.accounting?.changedManualPayments ?? [],
                manualShortages: result.stock.manualShortages,
                cartonShortages: result.stock.production.shortages,
              }),
          }
        }
        const preview = await suppliers.preview(draft)
        const id = requestId()
        return {
          summary: (
            <PostingPreview
              preview={preview}
              party={party}
              materials={materials}
              units={units}
              extra={extra}
            />
          ),
          confirmation: preview.stock.shortages.length
            ? 'I confirm posting with negative material stock.'
            : undefined,
          commit: (confirmShortage) =>
            suppliers.write({
              draft,
              requestId: id,
              expectedDataRevision: preview.dataRevision,
              allowBackdate,
              confirmShortage,
            }),
        }
      }}
    />
  )
}

export function NotesField({ initial }: { initial?: string | null }) {
  return (
    <Field label="Notes">
      <Text name="notes" maxLength={500} defaultValue={initial ?? ''} />
    </Field>
  )
}
export const readNotes = (form: FormData) => optional(form, 'notes')
