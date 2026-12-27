import { useCallback, useState, type ReactNode } from 'react'
import { Button } from '../components/ui/button'
import { useQuery } from '../master/data'
import { money, requestId, value } from '../master/editor'
import { Field, Load, Select, Text } from '../master/ui'
import { accounting } from '../native/accounting'
import { dispatch } from '../native/dispatch'
import type {
  AdvanceAmendment,
  ManualReplacement,
  SupplierReplacement,
} from '../native/historical'
import { suppliers } from '../native/suppliers'
import { exact } from '../opening/posting'

export function ReasonField() {
  return (
    <Field label="Correction reason">
      <Text name="reason" required maxLength={500} data-initial-focus />
    </Field>
  )
}

export function EvidenceField({
  label = 'Evidence reference',
  name = 'evidence',
  required = true,
}: {
  label?: string
  name?: string
  required?: boolean
}) {
  return (
    <Field label={label}>
      <Text name={name} required={required} maxLength={500} />
    </Field>
  )
}

type Option = { id: string; reference: string }
function ReferenceField({
  options,
  label,
  name,
}: {
  options: Option[]
  label: string
  name: string
}) {
  return (
    <Field label={label}>
      <Select name={name} required defaultValue="">
        <option value="">Select a reference</option>
        {options.map(({ id, reference }) => (
          <option key={id} value={id}>
            {reference}
          </option>
        ))}
      </Select>
    </Field>
  )
}

export function InstructionRows({
  title,
  add,
  children,
}: {
  title: string
  add: string
  children: (id: string) => ReactNode
}) {
  const [rows, setRows] = useState<string[]>([])
  return (
    <details className="space-y-3 rounded-md border border-border p-3">
      <summary className="cursor-pointer font-medium">
        {title}
        {rows.length > 0 && ` (${rows.length})`}
      </summary>
      {rows.map((id) => (
        <div
          key={id}
          className="grid gap-2 rounded-md border border-border p-3 sm:grid-cols-2"
        >
          {children(id)}
          <Button
            type="button"
            onClick={() => setRows(rows.filter((row) => row !== id))}
          >
            Remove instruction
          </Button>
        </div>
      ))}
      <Button
        type="button"
        variant="outline"
        onClick={() => setRows([...rows, requestId()])}
      >
        {add}
      </Button>
    </details>
  )
}

function Amount({
  name,
  label,
  defaultValue = '0',
}: {
  name: string
  label: string
  defaultValue?: string
}) {
  return (
    <Field label={label}>
      <Text
        name={name}
        inputMode="decimal"
        required
        pattern={money}
        defaultValue={defaultValue}
      />
    </Field>
  )
}

export function CustomerInstructionFields({
  customerId,
  advances = true,
  additionalObligation,
}: {
  customerId: string
  advances?: boolean
  additionalObligation?: Option
}) {
  const receipts = useQuery(
    useCallback(() => accounting.history({ customerId }), [customerId]),
  )
  const account = useQuery(
    useCallback(() => accounting.customer(customerId), [customerId]),
  )
  const sales = useQuery(
    useCallback(
      async () =>
        advances ? (await dispatch.customer(customerId)).history : [],
      [advances, customerId],
    ),
  )
  return (
    <>
      <InstructionRows
        title="Manual allocation replacements"
        add="Add manual allocation"
      >
        {(id) => (
          <Load queries={[receipts, account]}>
            {() => (
              <>
                <ReferenceField
                  name={`manual-receipt-${id}`}
                  label="Receipt to reallocate"
                  options={(receipts.data ?? [])
                    .filter((row) => row.financialStatus !== 'voided')
                    .map((row) => ({
                      id: row.eventId,
                      reference: row.reference,
                    }))}
                />
                <ReferenceField
                  name={`manual-target-${id}`}
                  label="Replacement obligation"
                  options={[
                    ...(account.data?.obligations ?? []).map((row) => ({
                      id: row.eventId,
                      reference: row.reference,
                    })),
                    ...(additionalObligation ? [additionalObligation] : []),
                  ]}
                />
                <Amount
                  name={`manual-cash-${id}`}
                  label="Replacement cash (NPR)"
                />
                <Amount
                  name={`manual-waiver-${id}`}
                  label="Replacement waiver (NPR)"
                />
              </>
            )}
          </Load>
        )}
      </InstructionRows>
      {advances && (
        <InstructionRows
          title="Advance funding amendments"
          add="Add advance funding source"
        >
          {(id) => (
            <Load queries={[receipts, sales]}>
              {() => (
                <>
                  <ReferenceField
                    name={`advance-dispatch-${id}`}
                    label="Dispatch using advance"
                    options={(sales.data ?? [])
                      .filter((row) => row.effective !== false)
                      .map((row) => ({
                        id: row.eventId,
                        reference: row.reference,
                      }))}
                  />
                  <ReferenceField
                    name={`advance-receipt-${id}`}
                    label="Funding receipt"
                    options={(receipts.data ?? [])
                      .filter((row) => row.financialStatus !== 'voided')
                      .map((row) => ({
                        id: row.eventId,
                        reference: row.reference,
                      }))}
                  />
                  <Amount
                    name={`advance-amount-${id}`}
                    label="Advance from this receipt (NPR)"
                  />
                  <Field label="Advance amendment reason">
                    <Text
                      name={`advance-reason-${id}`}
                      required
                      maxLength={500}
                    />
                  </Field>
                </>
              )}
            </Load>
          )}
        </InstructionRows>
      )}
    </>
  )
}

export function SupplierInstructionFields({
  supplierId,
  selectedPayment,
}: {
  supplierId: string
  selectedPayment?: string
}) {
  const history = useQuery(
    useCallback(
      () => suppliers.history({ supplierId, kind: 'payment' }),
      [supplierId],
    ),
  )
  const account = useQuery(
    useCallback(() => suppliers.balance({ supplierId }), [supplierId]),
  )
  return (
    <InstructionRows
      title="Manual supplier allocation replacements"
      add="Add supplier allocation"
    >
      {(id) => (
        <Load queries={[history, account]}>
          {() => (
            <>
              <ReferenceField
                name={`supplier-payment-${id}`}
                label="Manual payment to reallocate"
                options={(history.data ?? [])
                  .filter(
                    (row) =>
                      row.effective &&
                      row.allocationMode === 'manual' &&
                      row.source.posting.eventId !== selectedPayment,
                  )
                  .map((row) => ({
                    id: row.source.posting.eventId,
                    reference: row.source.posting.reference,
                  }))}
              />
              <ReferenceField
                name={`supplier-target-${id}`}
                label="Replacement supplier obligation"
                options={(account.data?.obligations ?? []).map((row) => ({
                  id: row.source.posting.eventId,
                  reference: row.source.posting.reference,
                }))}
              />
              <Amount
                name={`supplier-amount-${id}`}
                label="Replacement supplier cash (NPR)"
              />
            </>
          )}
        </Load>
      )}
    </InstructionRows>
  )
}

function entries(form: FormData, prefix: string) {
  return [...form.keys()]
    .filter((key) => key.startsWith(prefix))
    .map((key) => key.slice(prefix.length))
}

function amount(form: FormData, name: string) {
  const amount = value(form, name)
  exact(amount, 2, 'NPR amount')
  return amount
}

export function manualReplacements(form: FormData): ManualReplacement[] {
  const grouped = new Map<string, ManualReplacement['allocations']>()
  for (const id of entries(form, 'manual-receipt-')) {
    const receipt = value(form, `manual-receipt-${id}`)
    const rows = grouped.get(receipt) ?? []
    rows.push({
      obligationId: value(form, `manual-target-${id}`),
      cash: amount(form, `manual-cash-${id}`),
      waiver: amount(form, `manual-waiver-${id}`),
    })
    grouped.set(receipt, rows)
  }
  return [...grouped].map(([receiptId, allocations]) => ({
    receiptId,
    allocations,
  }))
}

export function advanceAmendments(form: FormData): AdvanceAmendment[] {
  const grouped = new Map<string, AdvanceAmendment>()
  for (const id of entries(form, 'advance-dispatch-')) {
    const dispatchId = value(form, `advance-dispatch-${id}`)
    const reason = value(form, `advance-reason-${id}`)
    const amendment = grouped.get(dispatchId) ?? {
      dispatchId,
      reason,
      sources: [],
    }
    if (amendment.reason !== reason)
      throw new Error(
        'Use the same reason for all sources of one advance application.',
      )
    amendment.sources.push({
      receiptId: value(form, `advance-receipt-${id}`),
      amount: amount(form, `advance-amount-${id}`),
    })
    grouped.set(dispatchId, amendment)
  }
  return [...grouped.values()]
}

export function supplierReplacements(form: FormData): SupplierReplacement[] {
  const grouped = new Map<string, SupplierReplacement['allocations']>()
  for (const id of entries(form, 'supplier-payment-')) {
    const payment = value(form, `supplier-payment-${id}`)
    const rows = grouped.get(payment) ?? []
    rows.push({
      obligationId: value(form, `supplier-target-${id}`),
      amount: amount(form, `supplier-amount-${id}`),
    })
    grouped.set(payment, rows)
  }
  return [...grouped].map(([paymentId, allocations]) => ({
    paymentId,
    allocations,
  }))
}
