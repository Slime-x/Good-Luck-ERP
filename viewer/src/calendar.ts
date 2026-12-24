import { calendarYears } from './contract.generated'
import type { Records } from './model'
import { isoDate, requireValue } from './validation'

const dayMs = 86_400_000
const pad = (n: number) => String(n).padStart(2, '0')
const bsString = (year: number, month: number, day: number) =>
  `${year}-${pad(month)}-${pad(day)}`
const adString = (date: number) => new Date(date).toISOString().slice(0, 10)
const years = calendarYears.map(([bs, [y, m, d], days]) => ({
  bs,
  anchor: Date.UTC(y, m - 1, d),
  days,
  length: (days as readonly number[]).reduce(
    (sum, daysInMonth) => sum + daysInMonth,
    0,
  ),
}))

export interface CalendarDate {
  readonly ad: string
  readonly bs: string
}

export function fromAd(ad: string): CalendarDate {
  requireValue(isoDate(ad), 'invalid_record', 'Enter a valid Gregorian date.')
  const millis = Date.parse(ad)
  const year = years.find(
    ({ anchor, length }) =>
      millis >= anchor && millis < anchor + length * dayMs,
  )
  requireValue(
    year,
    'invalid_record',
    'This date is outside the BS calendar range supported by the desktop ERP.',
  )
  let day = (millis - year.anchor) / dayMs
  let month = 0
  for (const length of year.days) {
    if (day < length) break
    day -= length
    month++
  }
  return { ad, bs: bsString(year.bs, month + 1, day + 1) }
}

export interface DateInput {
  readonly calendar: 'ad' | 'bs'
  readonly date: string
}

export function calendarDate(input: DateInput): CalendarDate {
  if (input.calendar === 'ad') return fromAd(input.date)
  requireValue(
    input.calendar === 'bs' && /^\d{4}-\d{2}-\d{2}$/.test(input.date),
    'invalid_record',
    'Enter a valid BS date.',
  )
  const [y, m, d] = input.date.split('-').map(Number)
  const year = years.find((entry) => entry.bs === y)
  const month = m ?? 0,
    day = d ?? 0
  requireValue(
    year &&
      month >= 1 &&
      month <= 12 &&
      day >= 1 &&
      day <= year.days[month - 1]!,
    'invalid_record',
    'This BS date does not exist in the calendar range supported by the desktop ERP.',
  )
  const previous = (year.days as readonly number[])
    .slice(0, month - 1)
    .reduce((sum, length) => sum + length, 0)
  return {
    ad: adString(year.anchor + (previous + day - 1) * dayMs),
    bs: input.date,
  }
}

export type Period =
  | { readonly mode: 'all' }
  | {
      readonly mode: 'range'
      readonly from?: DateInput
      readonly through?: DateInput
    }
  | {
      readonly mode: 'fiscalYear'
      readonly year: number
      readonly through?: DateInput
    }
  | { readonly mode: 'fiscalToDate'; readonly through: DateInput }

export interface Bounds {
  readonly from?: string
  readonly through?: string
  readonly fiscalYear?: {
    readonly year: number
    readonly policy: Records['fiscal_policies'][number]
  }
}

export function resolvePeriod(
  policies: Records['fiscal_policies'],
  period: Period,
): Bounds {
  if (period.mode === 'all') return {}
  if (period.mode === 'range') {
    const from = period.from && calendarDate(period.from).ad
    const through = period.through && calendarDate(period.through).ad
    requireValue(
      !from || !through || from <= through,
      'invalid_record',
      'The start date is after the end date.',
    )
    return { from, through }
  }
  const policy = policies.reduce<
    Records['fiscal_policies'][number] | undefined
  >(
    (newest, row) => (!newest || row.version > newest.version ? row : newest),
    undefined,
  )
  requireValue(
    policy,
    'invalid_record',
    'The dataset is missing its fiscal policy.',
    'Fiscal Policies',
  )
  const { start_month: month, start_day: day } = policy
  const through = period.through && calendarDate(period.through)
  const throughYear =
    through &&
    Number(through.bs.slice(0, 4)) -
      Number(through.bs.slice(5) < `${pad(Number(month))}-${pad(Number(day))}`)
  const year = period.mode === 'fiscalYear' ? period.year : throughYear!
  const boundary = (y: number) =>
    calendarDate({
      calendar: 'bs',
      date: bsString(y, Number(month), Number(day)),
    }).ad
  const from = boundary(year)
  requireValue(
    !through || year === throughYear,
    'invalid_record',
    'The end date is outside the selected fiscal year.',
  )
  return {
    from,
    through: through?.ad ?? adString(Date.parse(boundary(year + 1)) - dayMs),
    fiscalYear: { year, policy },
  }
}

export function inPeriod(ad: string, bounds: Bounds) {
  return (
    (!bounds.from || ad >= bounds.from) &&
    (!bounds.through || ad <= bounds.through)
  )
}
