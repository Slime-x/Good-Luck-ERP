import { type ReactNode } from 'react'
import { requestId, value } from '../master/editor'
import { Details, Field, Select, Table, Text } from '../master/ui'
import { database } from '../native/database'
import { type Posting } from '../native/opening-inventory'
import {
  wages,
  type PaymentDetails,
  type PaymentVersion,
  type WageDepartment,
  type WageDraft,
  type WagePreview,
} from '../native/wages'
import { DatedPostingEditor, exact, npr } from '../opening/posting'

export const departmentNames = {
  shoe: 'Shoes',
  upper: 'Uppers',
  packing: 'Packing',
}

export const paymentTypes = {
  ordinary: 'Ordinary payment',
  partial: 'Partial payment',
  advance: 'Advance',
}

export function WageEditor({
  title,
  fields,
  initialDate,
  fixedDate,
  change,
  onDismiss,
  onPosted,
}: {
  title: string
  fields: ReactNode
  initialDate?: string
  fixedDate?: boolean
  change: (
    form: FormData,
    date: string,
  ) => WageDraft['change'] | Promise<WageDraft['change']>
  onDismiss: () => void
  onPosted: (posting: Posting) => void
}) {
  return (
    <DatedPostingEditor
      title={title}
      fields={fields}
      initialDate={initialDate}
      fixedDate={fixedDate}
      onDismiss={onDismiss}
      onPosted={onPosted}
      prepare={async (form, businessDate, allowBackdate) => {
        const draft = { businessDate, change: await change(form, businessDate) }
        const preview = await wages.preview(draft)
        const id = requestId()
        const settlement = preview.effect.kind === 'settlement'
        return {
          summary: (
            <>
              <WageReview preview={preview} />
              {'reason' in draft.change && (
                <p className="text-sm">
                  Reason for correction · {draft.change.reason}
                </p>
              )}
            </>
          ),
          confirmation: settlement
            ? 'I confirm settlement of these production records.'
            : undefined,
          confirmationError:
            'Confirm coverage for the reviewed production records.',
          commit: () =>
            wages.write({
              requestId: id,
              expectedDataRevision: preview.dataRevision,
              allowBackdate,
              confirmed: true,
              draft,
            }),
        }
      }}
    />
  )
}

function WageReview({ preview: { effect } }: { preview: WagePreview }) {
  if (effect.kind === 'settlement') {
    return (
      <>
        <p className="font-medium">
          {effect.totalPairs} pairs to settle · {effect.production.length}{' '}
          production {effect.production.length === 1 ? 'day' : 'days'}
        </p>
        <p className="text-sm">This action records production coverage only.</p>
        {effect.payment && (
          <p className="text-sm">
            Related payment {effect.payment.source.posting.reference}
          </p>
        )}
        <Table columns={['Production', 'Date (BS / AD)', 'Pairs']}>
          {effect.production.map(({ source, dates, pairs }) => (
            <tr key={source.posting.eventId}>
              <td>{source.posting.reference}</td>
              <td>
                {dates.bs} / {dates.ad}
              </td>
              <td>{pairs}</td>
            </tr>
          ))}
        </Table>
      </>
    )
  }
  const payment = effect.replacement
  return (
    <>
      <Details
        entries={[
          ['Department', departmentNames[effect.department]],
          ...(effect.previous
            ? [
                ['Previous cash', npr(effect.previous.payment.amount)] as [
                  string,
                  string,
                ],
              ]
            : []),
          [
            'Actual cash outflow',
            payment ? npr(payment.amount) : 'Erroneous entry reversed',
          ],
          ['Payment type', payment && paymentTypes[payment.paymentType]],
          ['Notes', payment?.notes],
        ]}
      />
      {payment?.coveredPeriod && (
        <p className="text-sm">
          Covered period (AD) {payment.coveredPeriod.fromDate} to{' '}
          {payment.coveredPeriod.throughDate}
        </p>
      )}
      {effect.department !== 'packing' && (
        <p className="text-sm">Production coverage is recorded separately.</p>
      )}
    </>
  )
}

function PaymentFields({
  department,
  payment,
}: {
  department: WageDepartment
  payment?: PaymentDetails
}) {
  return (
    <>
      <div className="grid gap-3 sm:grid-cols-2">
        <Field label="Actual amount paid (NPR)">
          <Text
            name="amount"
            inputMode="decimal"
            required
            defaultValue={payment?.amount}
          />
        </Field>
        <Field label="Payment type">
          <Select name="paymentType" defaultValue={payment?.paymentType}>
            {Object.entries(paymentTypes).map(([key, label]) => (
              <option key={key} value={key}>
                {label}
              </option>
            ))}
          </Select>
        </Field>
      </div>
      {department === 'packing' && (
        <fieldset className="grid gap-3 rounded-md border border-border p-3 sm:grid-cols-3">
          <legend className="px-1 text-sm font-medium">
            Covered period (optional)
          </legend>
          <Field label="Covered period calendar">
            <Select
              name="coveredCalendar"
              defaultValue={payment?.coveredPeriod ? 'ad' : 'bs'}
            >
              <option value="bs">BS</option>
              <option value="ad">AD</option>
            </Select>
          </Field>
          <Field label="Covered from">
            <Text
              name="coveredFrom"
              placeholder="YYYY-MM-DD"
              defaultValue={payment?.coveredPeriod?.fromDate}
            />
          </Field>
          <Field label="Covered through">
            <Text
              name="coveredThrough"
              placeholder="YYYY-MM-DD"
              defaultValue={payment?.coveredPeriod?.throughDate}
            />
          </Field>
        </fieldset>
      )}
      <Field label="Notes">
        <Text
          name="notes"
          maxLength={500}
          defaultValue={payment?.notes ?? ''}
        />
      </Field>
    </>
  )
}

async function readPayment(form: FormData): Promise<PaymentDetails> {
  const amount = value(form, 'amount')
  if (exact(amount, 2, 'payment amount') <= 0n)
    throw new Error('Enter a positive actual payment amount.')
  const type = value(form, 'paymentType')
  const from = value(form, 'coveredFrom')
  const through = value(form, 'coveredThrough')
  let coveredPeriod: PaymentDetails['coveredPeriod']
  if (from || through) {
    if (!from || !through)
      throw new Error('Enter both dates for the covered period.')
    const calendar = value(form, 'coveredCalendar') === 'ad' ? 'ad' : 'bs'
    const [start, end] = await Promise.all([
      database.convertDate(calendar, from),
      database.convertDate(calendar, through),
    ])
    if (start.ad > end.ad)
      throw new Error('The covered period must end on or after its start date.')
    coveredPeriod = { fromDate: start.ad, throughDate: end.ad }
  }
  return {
    amount,
    paymentType: type === 'partial' || type === 'advance' ? type : 'ordinary',
    notes: value(form, 'notes'),
    ...(coveredPeriod && { coveredPeriod }),
  }
}

export function PaymentEditor({
  department,
  onDismiss,
  onPosted,
}: {
  department: WageDepartment
  onDismiss: () => void
  onPosted: (posting: Posting) => void
}) {
  return (
    <WageEditor
      title={`Record payment · ${departmentNames[department]}`}
      fields={<PaymentFields department={department} />}
      change={async (form) => ({
        operation: 'payment',
        department,
        payment: await readPayment(form),
      })}
      onDismiss={onDismiss}
      onPosted={onPosted}
    />
  )
}

export function WagePaymentCorrection({
  current,
  reversal,
  onDismiss,
  onPosted,
}: {
  current: PaymentVersion
  reversal: boolean
  onDismiss: () => void
  onPosted: (posting: Posting) => void
}) {
  return (
    <WageEditor
      title={
        reversal ? 'Reverse erroneous wage payment' : 'Correct wage payment'
      }
      initialDate={current.dates.ad}
      fixedDate={reversal}
      fields={
        <>
          <p className="text-sm">
            {current.source.posting.reference} ·{' '}
            {departmentNames[current.department]}
          </p>
          {!reversal && (
            <PaymentFields
              department={current.department}
              payment={current.payment}
            />
          )}
          <Field label="Correction reason">
            <Text name="reason" required maxLength={500} />
          </Field>
        </>
      }
      change={async (form) => {
        const reason = value(form, 'reason')
        if (!reason) throw new Error('Enter a correction reason.')
        const target = {
          eventId: current.source.posting.eventId,
          expectedRevision: current.source.posting.revision,
          reason,
        }
        return reversal
          ? { operation: 'reversePayment', ...target }
          : {
              operation: 'correctPayment',
              ...target,
              payment: await readPayment(form),
            }
      }}
      onDismiss={onDismiss}
      onPosted={onPosted}
    />
  )
}
