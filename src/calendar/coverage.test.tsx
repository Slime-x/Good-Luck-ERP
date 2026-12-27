import { fireEvent, render, screen } from '@testing-library/react'
import { afterEach, expect, it, vi } from 'vitest'
import { database } from '../native/database'
import { CalendarCoverageNotice } from './coverage'

afterEach(() => vi.restoreAllMocks())

it('refreshes the installed coverage on focus and explains offline recovery', async () => {
  const coverage = {
    firstDate: { ad: '2006-04-14', bs: '2063-01-01' },
    lastDate: { ad: '2027-04-13', bs: '2083-12-30' },
    version: 'bs-2063-2083',
  }
  const read = vi
    .spyOn(database, 'calendarCoverage')
    .mockResolvedValueOnce({
      ...coverage,
      nepalDate: '2027-01-13',
      daysRemaining: 90,
      state: 'expiring',
    })
    .mockResolvedValueOnce({
      ...coverage,
      nepalDate: '2027-04-14',
      daysRemaining: -1,
      state: 'expired',
    })
  render(<CalendarCoverageNotice />)
  expect(await screen.findByRole('status')).toHaveTextContent(
    '90 days remaining in Nepal',
  )
  fireEvent.focus(window)
  const warning = await screen.findByRole('alert')
  expect(warning).toHaveTextContent('2083-12-30 BS (2027-04-13 AD)')
  expect(warning).toHaveTextContent('Create and verify a backup')
  expect(read).toHaveBeenCalledTimes(2)
})
