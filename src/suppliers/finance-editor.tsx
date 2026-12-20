import { useCallback, useState } from 'react'
import { Button } from '../components/ui/button'
import { useQuery } from '../master/data'
import { money, value } from '../master/editor'
import { Field, Load, Message, Picker, Select, Table, Text } from '../master/ui'
import { database } from '../native/database'
import type { Posting } from '../native/opening-inventory'
import {
  suppliers,
  type SupplierMaterialRecord,
  type SupplierTransaction,
} from '../native/suppliers'
import { exact, npr, type DateEntry } from '../opening/posting'
import { AllocationTable } from './allocations'
import { NotesField, readNotes, TransactionEditor } from './transaction-editor'

export function FinanceEditor({
  supplierId,
  kind,
  record,
  references,
  onDismiss,
  onPosted,
}: {
  supplierId: string
  kind: 'payment' | 'advanceApplication'
  record?: SupplierMaterialRecord
  references: Map<string, string>
  onDismiss: () => void
  onPosted: (posting: Posting) => void
}) {
  const application = kind === 'advanceApplication'
  const [manual, setManual] = useState(record?.allocationMode === 'manual')
  const [amounts, setAmounts] = useState(() =>
    Object.fromEntries(
      record?.allocations.map((row) => [row.obligationId, row.amount]) ?? [],
    ),
  )
  const [date, setDate] = useState<DateEntry>()
  const [paymentId, setPayment] = useState(
    record?.allocations[0]?.paymentId ?? '',
  )
  const [purchaseId, setPurchase] = useState(
    record?.allocations[0]?.obligationId ?? '',
  )
  const showOptions = application || manual
  const options = useQuery(
    useCallback(async () => {
      if (!showOptions || !date || !/^\d{4}-\d{2}-\d{2}$/.test(date.date))
        return null
      const throughDate = (await database.convertDate(date.calendar, date.date))
        .ad
      return suppliers.balance({ supplierId, throughDate })
    }, [showOptions, date, supplierId]),
  )
  const eligible =
    options.data?.obligations.filter(
      (row) =>
        exact(row.outstanding, 2, 'due') > 0n ||
        record?.allocations.some(
          (existing) => existing.obligationId === row.source.posting.eventId,
        ),
    ) ?? []
  const eligibleIds = new Set(eligible.map((row) => row.source.posting.eventId))
  const unavailable = Object.entries(amounts).filter(
    ([id, amount]) =>
      amount && !/^0+(?:\.0+)?$/.test(amount) && !eligibleIds.has(id),
  )
  const paymentChoices =
    options.data?.advances.map((row) => ({
      id: row.source.posting.eventId,
      label: `${row.source.posting.reference} · ${npr(row.remaining)} remaining`,
    })) ?? []
  const priorApplication = application ? record?.allocations[0] : undefined
  if (
    priorApplication &&
    !paymentChoices.some((row) => row.id === priorApplication.paymentId)
  ) {
    paymentChoices.push({
      id: priorApplication.paymentId,
      label: `${references.get(priorApplication.paymentId) ?? priorApplication.paymentId} · Original payment`,
    })
  }
  const purchaseChoices = eligible
    .filter((row) => !row.opening)
    .map((row) => ({
      id: row.source.posting.eventId,
      label: `${row.source.posting.reference} · ${npr(row.outstanding)} outstanding`,
    }))
  return (
    <TransactionEditor
      title={
        application
          ? record
            ? 'Correct advance application'
            : 'Apply supplier advance'
          : record
            ? 'Correct supplier payment'
            : 'Record supplier payment'
      }
      record={record}
      onDate={setDate}
      onPosted={onPosted}
      onDismiss={onDismiss}
      fields={
        <>
          <Field
            label={
              application ? 'Amount to apply (NPR)' : 'Actual cash paid (NPR)'
            }
          >
            <Text
              name="amount"
              data-initial-focus
              inputMode="decimal"
              pattern={money}
              required
              maxLength={23}
              defaultValue={record?.amount ?? ''}
            />
          </Field>
          {!application && (
            <>
              <Field label="Payment method">
                <Text
                  name="method"
                  required
                  maxLength={80}
                  defaultValue={record?.method ?? ''}
                />
              </Field>
              <Field label="Allocation method">
                <Select
                  value={manual ? 'manual' : 'fifo'}
                  onChange={(event) =>
                    setManual(event.target.value === 'manual')
                  }
                >
                  <option value="fifo">FIFO (oldest eligible due first)</option>
                  <option value="manual">Manual allocation</option>
                </Select>
              </Field>
            </>
          )}
          {showOptions && (
            <Load queries={[options]}>
              {() =>
                !options.data ? (
                  <Message>
                    Enter the business date to load eligible balances.
                  </Message>
                ) : application ? (
                  <>
                    <Picker
                      label="Advance payment"
                      name="paymentId"
                      options={paymentChoices}
                      value={paymentId}
                      onSelect={setPayment}
                      required
                    />
                    <Picker
                      label="Purchase to settle"
                      name="purchaseId"
                      options={purchaseChoices}
                      value={purchaseId}
                      onSelect={setPurchase}
                      required
                    />
                    {(!paymentChoices.length || !purchaseChoices.length) && (
                      <Message>
                        An eligible payment advance and outstanding purchase are
                        required.
                      </Message>
                    )}
                  </>
                ) : eligible.length ? (
                  <Table
                    columns={[
                      'Obligation',
                      'Date (AD)',
                      'Current due',
                      'Apply cash (NPR)',
                    ]}
                  >
                    {eligible.map((row) => {
                      const { eventId, reference } = row.source.posting
                      return (
                        <tr key={eventId}>
                          <td>
                            {reference}
                            {row.opening ? ' · Opening due' : ''}
                          </td>
                          <td>{row.source.businessDate}</td>
                          <td>{npr(row.outstanding)}</td>
                          <td>
                            <Text
                              aria-label={`Allocate to ${reference}`}
                              name={`allocate-${eventId}`}
                              inputMode="decimal"
                              pattern={money}
                              maxLength={23}
                              value={amounts[eventId] ?? ''}
                              onChange={(event) =>
                                setAmounts((current) => ({
                                  ...current,
                                  [eventId]: event.target.value,
                                }))
                              }
                            />
                          </td>
                        </tr>
                      )
                    })}
                  </Table>
                ) : (
                  <Message>
                    No outstanding obligations are eligible on this date.
                  </Message>
                )
              }
            </Load>
          )}
          {manual && options.data && unavailable.length > 0 && (
            <div className="space-y-2">
              <Message>
                Allocations for{' '}
                {unavailable.map(([id]) => references.get(id) ?? id).join(', ')}{' '}
                are unavailable on this date.
              </Message>
              <Button
                variant="outline"
                onClick={() =>
                  setAmounts((current) =>
                    Object.fromEntries(
                      Object.entries(current).filter(([id]) =>
                        eligibleIds.has(id),
                      ),
                    ),
                  )
                }
              >
                Clear unavailable allocations
              </Button>
            </div>
          )}
          <NotesField initial={record?.notes} />
        </>
      }
      read={(form) => {
        const amount = value(form, 'amount')
        if (exact(amount, 2, 'amount') <= 0n)
          throw new Error('Enter an amount greater than zero.')
        const notes = readNotes(form)
        if (application) {
          if (
            !paymentChoices.some((row) => row.id === paymentId) ||
            !purchaseChoices.some((row) => row.id === purchaseId)
          )
            throw new Error('Select an eligible advance payment and purchase.')
          return { kind, supplierId, paymentId, purchaseId, amount, notes }
        }
        if (manual && !options.data)
          throw new Error('Wait for the eligible supplier obligations to load.')
        if (manual && unavailable.length)
          throw new Error(
            'Clear allocations that are unavailable on this date, or change the business date.',
          )
        const allocation: Extract<
          SupplierTransaction,
          { kind: 'payment' }
        >['allocation'] = manual
          ? {
              mode: 'manual',
              allocations: eligible.flatMap((row) => {
                const obligationId = row.source.posting.eventId
                const amount = value(form, `allocate-${obligationId}`)
                return amount && exact(amount, 2, 'allocation') > 0n
                  ? [{ obligationId, amount }]
                  : []
              }),
            }
          : { mode: 'fifo' }
        return {
          kind,
          supplierId,
          amount,
          method: value(form, 'method'),
          notes,
          allocation,
        }
      }}
      extra={(preview) => (
        <AllocationTable record={preview.transaction} references={references} />
      )}
    />
  )
}
