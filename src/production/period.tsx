import { useState, type FormEvent } from 'react'
import { Button } from '../components/ui/button'
import { errorMessage } from '../master/data'
import { FormError, value } from '../master/editor'
import { Field, Select, Text } from '../master/ui'
import { database, type CalendarDates } from '../native/database'
import { nepalDate } from '../opening/posting'

type Calendar = 'bs' | 'ad'
type Preset = 'all' | 'week' | 'month' | 'year' | 'custom'
export type DateRange = { fromDate?: string; throughDate?: string }

export function PeriodFilter({
  calendar,
  onCalendar,
  onRange,
  label = 'Production period',
  preserveRangeOnCalendarChange = false,
}: {
  calendar: Calendar
  onCalendar: (calendar: Calendar) => void
  onRange: (range: DateRange) => void
  label?: string
  preserveRangeOnCalendarChange?: boolean
}) {
  const [preset, setPreset] = useState<Preset>('all')
  const [range, setRange] = useState<{
    from: CalendarDates
    through: CalendarDates
  }>()
  const [entry, setEntry] = useState({ from: '', through: '' })
  const [error, setError] = useState('')
  const [busy, setBusy] = useState(false)

  async function apply(next: Preset, display: Calendar, dates = entry) {
    setError('')
    setBusy(true)
    try {
      if (next === 'all') {
        onRange({})
        setRange(undefined)
      } else {
        const through = await database.convertDate(
          next === 'custom' ? display : 'ad',
          next === 'custom' ? dates.through : nepalDate(),
        )
        let from: CalendarDates
        if (next === 'custom') {
          from = await database.convertDate(display, dates.from)
        } else if (next === 'week') {
          const day = new Date(through.ad + 'T00:00:00Z')
          day.setUTCDate(day.getUTCDate() - day.getUTCDay())
          const first = (await database.status()).firstDate.ad
          const sunday = day.toISOString().slice(0, 10)
          from = await database.convertDate(
            'ad',
            sunday < first ? first : sunday,
          )
        } else {
          const prefix =
            next === 'month'
              ? through[display].slice(0, 7)
              : through[display].slice(0, 4) + '-01'
          from = await database.convertDate(display, prefix + '-01')
        }
        if (from.ad > through.ad)
          throw new Error('The start date must be on or before the end date.')
        onRange({ fromDate: from.ad, throughDate: through.ad })
        setRange({ from, through })
      }
      setPreset(next)
      onCalendar(display)
    } catch (failure) {
      setError(errorMessage(failure))
    } finally {
      setBusy(false)
    }
  }

  function select(next: Preset) {
    if (next === 'custom') {
      setEntry({
        from: range?.from[calendar] ?? '',
        through: range?.through[calendar] ?? '',
      })
      setPreset(next)
      setError('')
    } else {
      void apply(next, calendar)
    }
  }

  async function changeCalendar(next: Calendar) {
    if (preset !== 'custom') {
      if (preserveRangeOnCalendarChange) onCalendar(next)
      else await apply(preset, next)
      return
    }
    setError('')
    setBusy(true)
    try {
      const convert = async (date: string) =>
        date.trim()
          ? (await database.convertDate(calendar, date.trim()))[next]
          : ''
      const [from, through] = await Promise.all([
        convert(entry.from),
        convert(entry.through),
      ])
      setEntry({
        from,
        through,
      })
      onCalendar(next)
    } catch (failure) {
      setError(errorMessage(failure))
    } finally {
      setBusy(false)
    }
  }

  function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    const form = new FormData(event.currentTarget)
    void apply('custom', calendar, {
      from: value(form, 'from'),
      through: value(form, 'through'),
    })
  }

  return (
    <form className="space-y-2" onSubmit={submit}>
      <fieldset disabled={busy} className="flex flex-wrap items-end gap-3">
        <Field label="Calendar">
          <Select
            value={calendar}
            onChange={(event) =>
              void changeCalendar(event.target.value as Calendar)
            }
          >
            <option value="bs">BS</option>
            <option value="ad">AD</option>
          </Select>
        </Field>
        <Field label={label}>
          <Select
            value={preset}
            onChange={(event) => select(event.target.value as Preset)}
          >
            <option value="all">All dates</option>
            <option value="week">This week</option>
            <option value="month">This month</option>
            <option value="year">This year</option>
            <option value="custom">Custom dates</option>
          </Select>
        </Field>
        {preset === 'custom' && (
          <>
            <Field label="From date">
              <Text
                name="from"
                placeholder="YYYY-MM-DD"
                required
                value={entry.from}
                onChange={(event) =>
                  setEntry({ ...entry, from: event.target.value })
                }
              />
            </Field>
            <Field label="Through date">
              <Text
                name="through"
                placeholder="YYYY-MM-DD"
                required
                value={entry.through}
                onChange={(event) =>
                  setEntry({ ...entry, through: event.target.value })
                }
              />
            </Field>
            <Button type="submit" variant="outline">
              Apply dates
            </Button>
          </>
        )}
      </fieldset>
      {range && (
        <p className="text-xs text-muted-foreground">
          {range.from[calendar]} to {range.through[calendar]}{' '}
          {calendar.toUpperCase()}
        </p>
      )}
      {error && <FormError message={error} />}
    </form>
  )
}
