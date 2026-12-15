import { useCallback, useState } from 'react'
import { Button } from '../components/ui/button'
import { type RecordOf, useQuery } from '../master/data'
import { money, optional, requestId, value } from '../master/editor'
import {
  Details,
  Field,
  Load,
  Message,
  Picker,
  Select,
  Table,
  Text,
} from '../master/ui'
import {
  accounting,
  type AllocationInput,
  type ReceiptDraft,
} from '../native/accounting'
import { database } from '../native/database'
import { type Posting } from '../native/opening-inventory'
import {
  type DateEntry,
  DatedPostingEditor,
  exact,
  npr,
} from '../opening/posting'
import { ReceiptReview } from './review'

export function PaymentEditor({
  customers,
  settlement = false,
  onDismiss,
  onPosted,
}: {
  customers: RecordOf<'customer'>[]
  settlement?: boolean
  onDismiss: () => void
  onPosted: (posting: Posting) => void
}) {
  const [customerId, setCustomer] = useState('')
  const [date, setDate] = useState<DateEntry>()
  const [manual, setManual] = useState(false)
  const [cash, setCash] = useState('')
  const [waivers, setWaivers] = useState<Record<string, string>>({})
  const allocating = settlement || manual
  const hasCash = !settlement || /[1-9]/.test(cash)
  const [amounts, setAmounts] = useState<Record<string, string>>({})
  const options = useQuery(
    useCallback(async () => {
      if (!customerId || !date || !/^\d{4}-\d{2}-\d{2}$/.test(date.date))
        return null
      const { ad } = await database.convertDate(date.calendar, date.date)
      return accounting.options(customerId, ad)
    }, [customerId, date]),
  )
  const eligible = new Set(
    options.data?.eligibleObligations.map((row) => row.eventId),
  )
  const outside =
    options.data && allocating
      ? [...new Set([...Object.keys(amounts), ...Object.keys(waivers)])].filter(
          (id) =>
            !eligible.has(id) &&
            [amounts[id], waivers[id]].some(
              (amount) =>
                amount?.trim() && !/^0+(?:[.]0{1,2})?$/.test(amount.trim()),
            ),
        )
      : []
  const outsideMessage =
    'Some entered allocations are no longer eligible on this date. Review the date or clear those allocations.'

  return (
    <DatedPostingEditor
      title={settlement ? 'New settlement' : 'New payment'}
      className="dispatch-dialog"
      onDate={setDate}
      onDismiss={onDismiss}
      onPosted={onPosted}
      fields={
        <>
          <Picker
            initialFocus
            label={settlement ? 'Settlement customer' : 'Payment customer'}
            name="customer"
            value={customerId}
            onSelect={(next) => {
              if (next !== customerId) {
                setAmounts({})
                setWaivers({})
              }
              setCustomer(next)
            }}
            required
            options={customers.map((row) => ({
              id: row.id,
              label: `${row.name} · ${row.pan}${row.archived ? ' (archived)' : ''}`,
            }))}
          />
          <div className="grid gap-3 sm:grid-cols-2">
            <Field label="Actual cash received (NPR)">
              <Text
                name="cash"
                required={!settlement}
                pattern={money}
                inputMode="decimal"
                value={cash}
                onChange={(event) => setCash(event.target.value)}
                placeholder={settlement ? '0 for waiver only' : undefined}
              />
            </Field>
            <Field label="Payment method">
              <Select
                name="method"
                required={hasCash}
                disabled={!hasCash}
                defaultValue=""
              >
                <option value="">Select method</option>
                <option>Cash</option>
                <option>Bank transfer</option>
                <option>Cheque</option>
                <option>Digital wallet</option>
                <option>Other</option>
              </Select>
            </Field>
            {!settlement && (
              <Field label="Allocation">
                <Select
                  value={manual ? 'manual' : 'fifo'}
                  onChange={(event) =>
                    setManual(event.target.value === 'manual')
                  }
                >
                  <option value="fifo">Automatic FIFO</option>
                  <option value="manual">Manual allocation</option>
                </Select>
              </Field>
            )}
            <Field label="Notes (optional)">
              <Text name="notes" maxLength={500} />
            </Field>
          </div>
          {customerId && (
            <Load queries={[options]}>
              {() =>
                options.data ? (
                  <>
                    <Details
                      entries={[
                        ['Current outstanding', npr(options.data.outstanding)],
                        [
                          'Available advance',
                          npr(options.data.availableAdvance),
                        ],
                      ]}
                    />
                    {outside.length > 0 && (
                      <div className="grid justify-items-start gap-2">
                        <p className="text-sm" role="alert">
                          {outsideMessage}
                        </p>
                        <Button
                          variant="outline"
                          onClick={() => {
                            setAmounts(
                              Object.fromEntries(
                                Object.entries(amounts).filter(([id]) =>
                                  eligible.has(id),
                                ),
                              ),
                            )
                            setWaivers(
                              Object.fromEntries(
                                Object.entries(waivers).filter(([id]) =>
                                  eligible.has(id),
                                ),
                              ),
                            )
                          }}
                        >
                          Clear ineligible allocations
                        </Button>
                      </div>
                    )}
                    {options.data.eligibleObligations.length ? (
                      <Table
                        columns={[
                          'Eligible obligation',
                          'Date (AD)',
                          'Outstanding',
                          ...(allocating ? ['Allocate cash (NPR)'] : []),
                          ...(settlement ? ['Waive (NPR)'] : []),
                        ]}
                      >
                        {options.data.eligibleObligations.map((row) => (
                          <tr key={row.eventId}>
                            <td>
                              {row.reference} ·{' '}
                              {row.kind === 'opening'
                                ? 'Opening due'
                                : 'Dispatch'}
                            </td>
                            <td>{row.businessDate}</td>
                            <td>{npr(row.outstanding)}</td>
                            {allocating && (
                              <td>
                                <Text
                                  aria-label={`Allocate cash to ${row.reference}`}
                                  inputMode="decimal"
                                  pattern={money}
                                  value={amounts[row.eventId] ?? ''}
                                  onChange={(event) =>
                                    setAmounts({
                                      ...amounts,
                                      [row.eventId]: event.target.value,
                                    })
                                  }
                                />
                              </td>
                            )}
                            {settlement && (
                              <td>
                                <Text
                                  aria-label={`Waive debt on ${row.reference}`}
                                  inputMode="decimal"
                                  pattern={money}
                                  value={waivers[row.eventId] ?? ''}
                                  onChange={(event) =>
                                    setWaivers({
                                      ...waivers,
                                      [row.eventId]: event.target.value,
                                    })
                                  }
                                />
                              </td>
                            )}
                          </tr>
                        ))}
                      </Table>
                    ) : (
                      <Message>
                        No unpaid obligations are eligible on this date.
                      </Message>
                    )}
                  </>
                ) : (
                  <Message>
                    Enter a business date to review eligible obligations.
                  </Message>
                )
              }
            </Load>
          )}
        </>
      }
      prepare={async (form, businessDate, allowBackdate) => {
        const customerId = value(form, 'customer')
        if (!customerId) throw new Error('Select a customer.')
        const cash = value(form, 'cash') || '0'
        const paid = exact(cash, 2, 'payment amount')
        if (!settlement && paid === 0n)
          throw new Error('Enter a positive payment amount.')
        const method = paid > 0n ? optional(form, 'method') : null
        if (paid > 0n && !method) throw new Error('Select a payment method.')
        let allocation: ReceiptDraft['allocation']
        if (allocating) {
          if (outside.length > 0) throw new Error(outsideMessage)
          if (!options.data)
            throw new Error('Wait for the eligible obligations to load.')
          const lines: AllocationInput[] = []
          for (const row of options.data.eligibleObligations) {
            const amount = amounts[row.eventId]?.trim() || '0'
            const allocated = exact(
              amount,
              2,
              `allocation for ${row.reference}`,
            )
            const waiver = settlement
              ? waivers[row.eventId]?.trim() || '0'
              : '0'
            const waived = exact(waiver, 2, `waiver for ${row.reference}`)
            if (allocated > 0n || waived > 0n)
              lines.push({
                obligationId: row.eventId,
                cash: amount,
                waiver,
              })
          }
          allocation = { mode: settlement ? 'settlement' : 'manual', lines }
        }
        const draft = {
          businessDate,
          customerId,
          cash,
          method,
          notes: optional(form, 'notes'),
          allocation,
        }
        const preview = await accounting.preview(draft)
        const id = requestId()
        const customer = customers.find((row) => row.id === customerId)
        return {
          summary: (
            <>
              <Details
                entries={[
                  ['Customer', customer?.name],
                  ['Payment method', method],
                ]}
              />
              <ReceiptReview preview={preview} settlement={settlement} />
            </>
          ),
          confirmation: settlement
            ? `I confirm waiving ${npr(preview.waived)} of outstanding debt.`
            : undefined,
          confirmationError:
            'Confirm the amount to waive before posting the settlement.',
          commit: (confirmed) =>
            accounting.write({
              requestId: id,
              expectedDataRevision: preview.dataRevision,
              allowBackdate,
              ...(settlement && { confirmWaiver: confirmed }),
              draft,
            }),
        }
      }}
    />
  )
}
