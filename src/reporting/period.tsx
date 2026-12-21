import { useState } from 'react'
import { Button } from '../components/ui/button'
import { Field, Text } from '../master/ui'
import { PeriodFilter } from '../production/period'
import type { ReportPeriod } from '../native/reporting'
import { nepalDate } from '../opening/posting'

export type ReportCalendar = 'bs' | 'ad'

export function ReportPeriodFilter({
  calendar,
  onCalendar,
  onPeriod,
}: {
  calendar: ReportCalendar
  onCalendar: (calendar: ReportCalendar) => void
  onPeriod: (period: ReportPeriod) => void
}) {
  const [year, setYear] = useState('')
  const [error, setError] = useState('')
  const [rangeKey, setRangeKey] = useState(0)
  function fiscal() {
    if (!year) {
      onPeriod({ mode: 'fiscalToDate', throughDate: nepalDate() })
    } else if (/^\d{4}$/.test(year)) {
      onPeriod({ mode: 'fiscalYear', startYearBs: Number(year) })
    } else {
      setError('Enter a four-digit BS fiscal start year.')
      return
    }
    setError('')
    setRangeKey((key) => key + 1)
  }
  return (
    <div className="flex flex-wrap items-start gap-x-6 gap-y-3">
      <PeriodFilter
        key={rangeKey}
        calendar={calendar}
        onCalendar={onCalendar}
        label="Report period"
        preserveRangeOnCalendarChange
        onRange={(range) =>
          onPeriod(
            range.fromDate || range.throughDate
              ? { mode: 'range', ...range }
              : { mode: 'all' },
          )
        }
      />
      <form
        className="flex flex-wrap items-end gap-2"
        onSubmit={(event) => {
          event.preventDefault()
          fiscal()
        }}
      >
        <Field label="Fiscal start year (BS)">
          <Text
            value={year}
            placeholder="Current FY to date"
            onChange={(event) => setYear(event.target.value)}
            inputMode="numeric"
          />
        </Field>
        <Button variant="outline" type="submit">
          Apply fiscal year
        </Button>
        <Button
          type="button"
          variant="ghost"
          onClick={() => {
            setYear('')
            setError('')
            setRangeKey((key) => key + 1)
            onPeriod({ mode: 'all' })
          }}
        >
          Clear period
        </Button>
        {error && <span role="alert">{error}</span>}
      </form>
    </div>
  )
}
