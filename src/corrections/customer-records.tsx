import { useCallback, useState } from 'react'
import { Button } from '../components/ui/button'
import { useQuery } from '../master/data'
import { money, value } from '../master/editor'
import { Details, Field, Load, Text } from '../master/ui'
import type { ReceiptRecord } from '../native/accounting'
import { database } from '../native/database'
import { historical, reviewed } from '../native/historical'
import type { OpeningAccount, Posting } from '../native/opening-inventory'
import type { RefundRecord } from '../native/returns'
import { BusinessDate, exact, npr } from '../opening/posting'
import {
  CustomerImpact,
  SupplierImpact,
  customerConfirmation,
  nprChange,
} from './impact'
import {
  CustomerInstructionFields,
  EvidenceField,
  ReasonField,
  SupplierInstructionFields,
  advanceAmendments,
  manualReplacements,
  supplierReplacements,
} from './instructions'
import { CorrectionEditor } from './review'

export async function correctedDate(form: FormData) {
  return (
    await database.convertDate(
      value(form, 'calendar') === 'ad' ? 'ad' : 'bs',
      value(form, 'businessDate'),
    )
  ).ad
}

export function ReceiptDateAction({ record }: { record: ReceiptRecord }) {
  const [open, setOpen] = useState(false)
  const customer = record.accounting.customerId
  return (
    <>
      <Button variant="outline" onClick={() => setOpen(true)}>
        Correct receipt date
      </Button>
      {open && (
        <CorrectionEditor
          title="Correct receipt date"
          onDismiss={() => setOpen(false)}
          onPosted={() => {}}
          fields={
            <>
              <ReasonField />
              <BusinessDate
                initialDate={
                  (record.effectiveDates ?? record.accounting.dates).ad
                }
              />
              <CustomerInstructionFields customerId={customer} />
            </>
          }
          prepare={async (form) => {
            const draft = {
              receiptId: record.posting.eventId,
              expectedReceiptRevision:
                record.eventRevision ?? record.posting.revision,
              businessDate: await correctedDate(form),
              reason: value(form, 'reason'),
              manualReplacements: manualReplacements(form),
              advanceAmendments: advanceAmendments(form),
            }
            const preview = await historical.receiptDate.preview(draft)
            return {
              summary: (
                <>
                  <Details
                    entries={[
                      ['Receipt', preview.reference],
                      [
                        'Originally recorded date (AD)',
                        preview.originalBusinessDate,
                      ],
                      ['Current date (AD)', preview.previousBusinessDate],
                      ['Corrected date (AD)', preview.correctedBusinessDate],
                    ]}
                  />
                  <CustomerImpact
                    plan={preview.accounting}
                    customerId={customer}
                  />
                </>
              ),
              confirmations: customerConfirmation(preview.accounting),
              commit: (id) =>
                historical.receiptDate.commit({
                  ...reviewed(preview, id, draft),
                  confirmed: true,
                  manualReceipts: preview.accounting.affectedManualReceipts,
                  advanceDispatches:
                    preview.accounting.approvedAdvanceChanges.map(
                      (change) => change.dispatchId,
                    ),
                }),
            }
          }}
        />
      )}
    </>
  )
}

export function MistakenRefundAction({ record }: { record: RefundRecord }) {
  const [open, setOpen] = useState(false)
  const refundId = record.source.posting.eventId
  const sources = useQuery(
    useCallback(
      () => (open ? historical.refundSources(refundId) : Promise.resolve([])),
      [open, refundId],
    ),
  )
  if (BigInt(record.cashOut.replace('.', '')) <= 0n) return null
  return (
    <>
      <Button variant="outline" onClick={() => setOpen(true)}>
        Correct mistaken refund entry
      </Button>
      {open && (
        <CorrectionEditor
          title="Correct mistaken refund entry"
          onDismiss={() => setOpen(false)}
          onPosted={() => {}}
          fields={
            <>
              <ReasonField />
              <EvidenceField label="Proof of actual cash paid" />
              <Field label="Documented cash out (NPR)">
                <Text
                  name="amount"
                  required
                  inputMode="decimal"
                  pattern={money}
                  defaultValue={record.cashOut}
                />
              </Field>
              <p className="text-sm">
                Enter zero for a duplicate entry with no cash movement. For each
                original source, enter the amount that actually funded this
                refund.
              </p>
              <Load queries={[sources]}>
                {() =>
                  sources.data?.map((row) => (
                    <Field
                      key={row.receiptId}
                      label={`Funding from ${row.reference} (originally ${npr(row.original)})`}
                    >
                      <Text
                        name={`source-${row.receiptId}`}
                        required
                        pattern={money}
                        inputMode="decimal"
                        defaultValue={row.effective}
                      />
                    </Field>
                  ))
                }
              </Load>
              <CustomerInstructionFields
                customerId={record.customerId}
                advances={false}
              />
            </>
          }
          prepare={async (form) => {
            if (!sources.data)
              throw new Error(
                'Wait for the original funding references to load.',
              )
            const draft = {
              refundId,
              expectedRefundRevision: record.source.eventRevision,
              correctedCashOut: value(form, 'amount'),
              reason: value(form, 'reason'),
              evidence: value(form, 'evidence'),
              sources: sources.data.flatMap(({ receiptId }) => {
                const amount = value(form, `source-${receiptId}`)
                return exact(amount, 2, 'refund funding') > 0n
                  ? [{ receiptId, amount }]
                  : []
              }),
              manualReplacements: manualReplacements(form),
            }
            const preview = await historical.refund.preview(draft)
            return {
              summary: (
                <>
                  <Details
                    entries={[
                      ['Refund', preview.refundReference],
                      ['Business date (AD)', preview.businessDate],
                      [
                        'Originally recorded outflow',
                        npr(preview.originallyRecordedCashOut),
                      ],
                      [
                        'Effective outflow before and after',
                        nprChange(
                          preview.previouslyEffectiveCashOut,
                          preview.correctedCashOut,
                        ),
                      ],
                      [
                        'Account refunds after correction',
                        npr(preview.effectiveAccountCashOutAfter),
                      ],
                      ...draft.sources.map(
                        ({ receiptId, amount }) =>
                          [
                            sources.data?.find(
                              (row) => row.receiptId === receiptId,
                            )?.reference ?? receiptId,
                            npr(amount),
                          ] as const,
                      ),
                    ]}
                  />
                  <CustomerImpact
                    plan={preview.accounting}
                    customerId={record.customerId}
                  />
                </>
              ),
              confirmations: [
                'I verified this was an entry error and the corrected amount matches actual cash paid.',
                ...customerConfirmation(preview.accounting),
              ],
              commit: (id) =>
                historical.refund.commit({
                  ...reviewed(preview, id, draft),
                  confirmedEntryError: true,
                  manualReceipts: preview.accounting.affectedManualReceipts,
                }),
            }
          }}
        />
      )}
    </>
  )
}

export function OpeningCorrectionEditor({
  record,
  onDismiss,
  onPosted,
}: {
  record: OpeningAccount
  onDismiss: () => void
  onPosted: (posting: Posting) => void
}) {
  const customer = record.partyKind === 'customer'
  const cost = record.historicalCost
  return (
    <CorrectionEditor
      title="Correct opening balance"
      onDismiss={onDismiss}
      onPosted={onPosted}
      fields={
        <>
          <ReasonField />
          <Details
            entries={[
              ['Opening reference', record.source.posting.reference],
              ['Business date (AD)', record.source.businessDate],
            ]}
          />
          <Field
            label={customer ? 'Customer due (NPR)' : 'Supplier payable (NPR)'}
          >
            <Text
              name="amount"
              required
              pattern={money}
              inputMode="decimal"
              defaultValue={record.amount}
            />
          </Field>
          {customer &&
            (cost === null ? (
              <p>Historical cost remains unknown.</p>
            ) : (
              <details className="space-y-2">
                <summary className="cursor-pointer">
                  Correct documented historical cost
                </summary>
                <Field label="Corrected historical cost (NPR)">
                  <Text
                    name="cost"
                    inputMode="decimal"
                    pattern={money}
                    defaultValue={cost}
                  />
                </Field>
                <Field label="Historical cost correction reason">
                  <Text name="costReason" maxLength={500} />
                </Field>
                <EvidenceField
                  name="costEvidence"
                  label="Historical cost evidence"
                  required={false}
                />
              </details>
            ))}
          {customer ? (
            <CustomerInstructionFields customerId={record.partyId} />
          ) : (
            <SupplierInstructionFields supplierId={record.partyId} />
          )}
        </>
      }
      prepare={async (form) => {
        const common = {
          openingId: record.source.posting.eventId,
          expectedOpeningRevision: record.source.eventRevision,
          amount: value(form, 'amount'),
          reason: value(form, 'reason'),
        }
        const comparison = (current: string, corrected: string) => (
          <Details
            entries={[
              ['Opening reference', record.source.posting.reference],
              [
                'Opening amount before and after',
                nprChange(current, corrected),
              ],
            ]}
          />
        )
        if (customer) {
          const corrected = value(form, 'cost')
          const change =
            cost !== null &&
            exact(corrected, 2, 'historical cost') !==
              exact(cost, 2, 'historical cost')
          const draft = {
            ...common,
            customerId: record.partyId,
            manualReplacements: manualReplacements(form),
            advanceAmendments: advanceAmendments(form),
            costCorrection: change
              ? {
                  amount: corrected,
                  reason: value(form, 'costReason'),
                  evidence: value(form, 'costEvidence'),
                }
              : undefined,
          }
          const preview = await historical.customerOpening.preview(draft)
          return {
            summary: (
              <>
                {comparison(preview.amountBefore, preview.amountAfter)}
                <Details
                  entries={[
                    [
                      'Historical cost before and after',
                      preview.historicalCostBefore === null ||
                      preview.historicalCostAfter === null
                        ? 'Unknown'
                        : nprChange(
                            preview.historicalCostBefore,
                            preview.historicalCostAfter,
                          ),
                    ],
                  ]}
                />
                <CustomerImpact
                  plan={preview.accounting}
                  customerId={record.partyId}
                />
              </>
            ),
            confirmations: [
              ...(change
                ? ['Confirm the documented historical cost change.']
                : []),
              ...customerConfirmation(preview.accounting),
            ],
            commit: (id) =>
              historical.customerOpening.commit({
                ...reviewed(preview, id, draft),
                confirmed: true,
                confirmHistoricalCost: change,
                manualReceipts: preview.accounting.affectedManualReceipts,
                advanceDispatches:
                  preview.accounting.approvedAdvanceChanges.map(
                    (row) => row.dispatchId,
                  ),
              }),
          }
        }
        const draft = {
          ...common,
          supplierId: record.partyId,
          manualReplacements: supplierReplacements(form),
        }
        const preview = await historical.supplierOpening.preview(draft)
        return {
          summary: (
            <>
              {comparison(preview.amountBefore, preview.amountAfter)}
              <SupplierImpact plan={preview.accounting} />
            </>
          ),
          confirmations: preview.accounting.changedManualPayments.length
            ? ['Confirm the reviewed supplier payment allocations.']
            : [],
          commit: (id) =>
            historical.supplierOpening.commit({
              ...reviewed(preview, id, draft),
              confirmed: true,
              manualPayments: preview.accounting.changedManualPayments,
            }),
        }
      }}
    />
  )
}
