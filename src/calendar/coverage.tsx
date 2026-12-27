import { useEffect, useState } from 'react'
import { database, type CalendarCoverage } from '../native/database'

export function CalendarCoverageNotice({
  className = '',
}: {
  className?: string
}) {
  const [coverage, setCoverage] = useState<CalendarCoverage>()
  useEffect(() => {
    let active = true
    let requested = 0
    function refresh() {
      const request = ++requested
      void database.calendarCoverage().then(
        (result) => {
          if (active && request === requested) setCoverage(result)
        },
        () => {
          // A failed status read leaves the last successful warning visible.
        },
      )
    }
    refresh()
    window.addEventListener('focus', refresh)
    const timer = window.setInterval(refresh, 60_000)
    return () => {
      active = false
      window.removeEventListener('focus', refresh)
      window.clearInterval(timer)
    }
  }, [])

  if (!coverage || coverage.state === 'current') return null
  const { lastDate, daysRemaining, state, version } = coverage
  return (
    <aside
      className={`rounded-md border border-accent-foreground/40 bg-accent px-3 py-2 text-sm text-accent-foreground ${className}`}
      role={state === 'expired' ? 'alert' : 'status'}
    >
      <p className="font-semibold">
        {state === 'expired'
          ? 'Calendar coverage expired'
          : 'Calendar coverage ending'}
      </p>
      <p>
        Last supported date is {lastDate.bs} BS ({lastDate.ad} AD).
        {state !== 'expired' &&
          (daysRemaining === 0
            ? ' Today is the last supported day in Nepal.'
            : ` ${daysRemaining} ${daysRemaining === 1 ? 'day' : 'days'} remaining in Nepal.`)}
      </p>
      <p>
        Create and verify a backup in Data &amp; backups before installing the
        next approved ERP and viewer build with extended coverage. Calendar{' '}
        {version}.
      </p>
    </aside>
  )
}
