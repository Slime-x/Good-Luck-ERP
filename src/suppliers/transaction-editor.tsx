import { Button } from '../components/ui/button'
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
      fixedDate={!!record}
      onDate={onDate}
      onDismiss={onDismiss}
      onPosted={onPosted}
      fields={
        <>
          {fields}
          {record && (
            <Field label="Correction reason">
              <Text name="reason" required maxLength={500} />
            </Field>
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
