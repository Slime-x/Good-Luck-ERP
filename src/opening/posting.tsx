import { useCallback, useEffect, useRef, useState, type ReactNode } from 'react'
import { CalendarCoverageNotice } from '../calendar/coverage'
import { errorMessage, useDataRefresh, useQuery } from '../master/data'
import { DraftDialog, FormError, requestId, value } from '../master/editor'
import { Field, Select, Text } from '../master/ui'
import { database } from '../native/database'
import {
  openingInventory,
  type OpeningInventoryWrite,
  type Posting,
} from '../native/opening-inventory'

export const whole = '[0-9]+'

export function exact(
  text: string,
  places: number,
  label: string,
  allowNegative = false,
) {
  const negative = allowNegative && text.startsWith('-')
  const magnitude = negative ? text.slice(1) : text
  if (
    !(
      places ? new RegExp(`^[0-9]+([.][0-9]{1,${places}})?$`) : /^[0-9]+$/
    ).test(magnitude)
  )
    throw new Error(`Enter a valid ${label}.`)
  const [units, fraction = ''] = magnitude.split('.')
  const scaled = BigInt(units + fraction.padEnd(places, '0'))
  if (scaled > (negative ? 9223372036854775808n : 9223372036854775807n))
    throw new Error(`The ${label} is too large.`)
  return negative ? -scaled : scaled
}

export function npr(text: string) {
  const negative = text.startsWith('-')
  const [units, fraction = ''] = (negative ? text.slice(1) : text).split('.')
  return `NPR ${negative ? '-' : ''}${BigInt(units!).toLocaleString('en-IN')}.${fraction.padEnd(2, '0')}`
}

export const nepalDate = () =>
  new Intl.DateTimeFormat('sv-SE', {
    timeZone: 'Asia/Kathmandu',
    year: 'numeric',
    month: '2-digit',
    day: '2-digit',
  }).format(new Date())

export type DateEntry = { calendar: 'bs' | 'ad'; date: string }

export function BusinessDate({
  initialDate,
  fixed,
  onDate,
}: {
  initialDate?: string
  fixed?: boolean
  onDate?: (entry: DateEntry) => void
}) {
  const [calendar, setCalendar] = useState<'bs' | 'ad'>('bs')
  const [typed, setTyped] = useState<string>()
  const [switching, setSwitching] = useState(false)
  const [error, setError] = useState('')
  const [base] = useState(() => initialDate ?? nepalDate())
  const { data } = useQuery(
    useCallback(() => database.convertDate('ad', base), [base]),
  )
  const date = typed ?? data?.[calendar] ?? (calendar === 'ad' ? base : '')
  useEffect(() => {
    onDate?.({ calendar, date })
  }, [calendar, date, onDate])
  async function switchCalendar(next: 'bs' | 'ad') {
    setError('')
    if (!typed) {
      setCalendar(next)
      return
    }
    setSwitching(true)
    try {
      const converted = await database.convertDate(calendar, typed)
      setTyped(converted[next])
      setCalendar(next)
    } catch (failure) {
      setError(errorMessage(failure))
    } finally {
      setSwitching(false)
    }
  }
  return (
    <div className="grid gap-3 sm:grid-cols-2">
      <CalendarCoverageNotice className="sm:col-span-2" />
      <Field label="Calendar">
        <Select
          value={calendar}
          disabled={switching}
          onChange={(event) =>
            void switchCalendar(event.target.value === 'ad' ? 'ad' : 'bs')
          }
        >
          <option value="bs">BS (Bikram Sambat)</option>
          <option value="ad">AD (Gregorian)</option>
        </Select>
      </Field>
      <input type="hidden" name="calendar" value={calendar} />
      <Field label="Business date">
        <Text
          name="businessDate"
          placeholder="YYYY-MM-DD"
          required
          readOnly={switching || fixed}
          pattern="[0-9]{4}-[0-9]{2}-[0-9]{2}"
          value={date}
          onChange={(event) => {
            setError('')
            setTyped(event.target.value)
          }}
        />
      </Field>
      {error && (
        <div className="sm:col-span-2">
          <FormError message={error} />
        </div>
      )}
    </div>
  )
}

export function PostingEditor({
  title,
  fields,
  initialDate,
  prepare,
  onDismiss,
  onPosted,
}: {
  title: string
  fields: ReactNode
  initialDate?: string
  prepare: (
    form: FormData,
    date: string,
  ) =>
    | { change: OpeningInventoryWrite['change']; summary: ReactNode }
    | Promise<{ change: OpeningInventoryWrite['change']; summary: ReactNode }>
  onDismiss: () => void
  onPosted: (posting: Posting) => void
}) {
  return (
    <DatedPostingEditor
      title={title}
      fields={fields}
      initialDate={initialDate}
      onDismiss={onDismiss}
      onPosted={onPosted}
      prepare={async (form, businessDate, allowBackdate) => {
        const { change, summary } = await prepare(form, businessDate)
        const request = {
          requestId: requestId(),
          businessDate,
          allowBackdate,
          change,
        }
        return { summary, commit: () => openingInventory.write(request) }
      }}
    />
  )
}

type PostingReview = {
  confirmations?: string[]
  summary: ReactNode
  confirmation?: string
  confirmationError?: string
  commit: (confirmed: boolean) => Promise<Posting>
}

export function DatedPostingEditor({
  title,
  className,
  fields,
  initialDate,
  fixedDate,
  onDate,
  prepare,
  onDismiss,
  onPosted,
}: {
  title: string
  className?: string
  fields: ReactNode
  initialDate?: string
  fixedDate?: boolean
  onDate?: (entry: DateEntry) => void
  prepare: (
    form: FormData,
    date: string,
    backdated: boolean,
  ) => Promise<PostingReview>
  onDismiss: () => void
  onPosted: (posting: Posting) => void
}) {
  const [review, setReview] = useState<
    PostingReview & {
      ad: string
      bs: string
      backdated: boolean
    }
  >()
  const [confirmed, setConfirmed] = useState(false)
  const [additional, setAdditional] = useState(false)
  const [checked, setChecked] = useState<string[]>([])
  const heading = useRef<HTMLHeadingElement>(null)
  const refresh = useDataRefresh()
  useEffect(() => {
    if (review) heading.current?.focus()
  }, [review])
  return (
    <DraftDialog
      title={title}
      className={className}
      fields={
        <>
          <BusinessDate
            initialDate={initialDate}
            fixed={fixedDate}
            onDate={onDate}
          />
          {fields}
        </>
      }
      review={
        review && (
          <div className="grid gap-3">
            <h3 ref={heading} tabIndex={-1} className="font-semibold">
              Review before posting
            </h3>
            <p className="text-sm">
              {review.bs} BS · {review.ad} AD
            </p>
            {review.summary}
            {review.backdated && (
              <label className="flex items-start gap-2 text-sm">
                <input
                  className="mt-0.5"
                  type="checkbox"
                  checked={confirmed}
                  onChange={(e) => setConfirmed(e.target.checked)}
                />
                I confirm this backdated entry.
              </label>
            )}
            {review.confirmation && (
              <label className="flex items-start gap-2 text-sm">
                <input
                  className="mt-0.5"
                  type="checkbox"
                  checked={additional}
                  onChange={(event) => setAdditional(event.target.checked)}
                />
                {review.confirmation}
              </label>
            )}
            {review.confirmations?.map((label) => (
              <label key={label} className="flex items-start gap-2 text-sm">
                <input
                  className="mt-0.5"
                  type="checkbox"
                  checked={checked.includes(label)}
                  onChange={(event) =>
                    setChecked(
                      event.target.checked
                        ? [...checked, label]
                        : checked.filter((item) => item !== label),
                    )
                  }
                />
                {label}
              </label>
            ))}
          </div>
        )
      }
      onEdit={() => {
        setReview(undefined)
        setConfirmed(false)
        setAdditional(false)
        setChecked([])
      }}
      onDismiss={onDismiss}
      submitLabel={review ? 'Confirm and post' : 'Review entry'}
      onSubmit={async (form) => {
        if (review) {
          if (review.backdated && !confirmed)
            throw new Error(
              'Confirm the backdated business date to post this entry.',
            )
          if (review.confirmation && !additional)
            throw new Error(
              review.confirmationError ??
                'Confirm the stock shortage to post this entry.',
            )
          if (review.confirmations?.some((label) => !checked.includes(label)))
            throw new Error('Confirm each reviewed effect before posting.')
          let posted: Posting
          try {
            posted = await review.commit(additional)
          } catch (error) {
            if (
              typeof error === 'object' &&
              error &&
              'code' in error &&
              error.code === 'staleRevision'
            ) {
              setReview(undefined)
              setConfirmed(false)
              setAdditional(false)
              setChecked([])
            }
            throw error
          }
          onDismiss()
          refresh()
          onPosted(posted)
          return
        }
        const { ad, bs } = await database.convertDate(
          value(form, 'calendar') === 'ad' ? 'ad' : 'bs',
          value(form, 'businessDate'),
        )
        const today = nepalDate()
        if (ad > today)
          throw new Error('The business date is in the future in Nepal.')
        const backdated = ad < today
        setReview({
          ...(await prepare(form, ad, backdated)),
          ad,
          bs,
          backdated,
        })
      }}
    />
  )
}
