import { useState } from 'react'
import { render, screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { expect, it, vi } from 'vitest'
import { database } from '../native/database'
import { PeriodFilter } from './period'

it('converts the current Nepal week, BS month and BS year to inclusive AD ranges', async () => {
  vi.setSystemTime(new Date('2026-07-23T08:00:00Z'))
  try {
    const today = { ad: '2026-07-23', bs: '2083-04-07' }
    const firstDate = { ad: '2006-04-14', bs: '2063-01-01' }
    vi.spyOn(database, 'status').mockResolvedValue({
      firstDate,
      lastDate: today,
      schemaVersion: 5,
      dataRevision: '1',
      sqliteVersion: 'fixture',
    })
    const dates = [
      today,
      { ad: '2026-07-19', bs: '2083-04-03' },
      { ad: '2026-07-17', bs: '2083-04-01' },
      { ad: '2026-04-14', bs: '2083-01-01' },
    ]
    vi.spyOn(database, 'convertDate').mockImplementation(
      async (calendar, date) => {
        const result = dates.find((item) => item[calendar] === date)
        if (!result) throw new Error('Unexpected fixture date')
        return result
      },
    )
    const range = vi.fn()
    const user = userEvent.setup()
    render(<PeriodFilter calendar="bs" onCalendar={() => {}} onRange={range} />)
    const period = screen.getByLabelText('Production period')
    for (const [preset, fromDate] of [
      ['week', '2026-07-19'],
      ['month', '2026-07-17'],
      ['year', '2026-04-14'],
    ] as const) {
      await user.selectOptions(period, preset)
      await waitFor(() =>
        expect(range).toHaveBeenLastCalledWith({
          fromDate,
          throughDate: today.ad,
        }),
      )
    }
  } finally {
    vi.useRealTimers()
    vi.restoreAllMocks()
  }
})

it('keeps a pending custom range when switching calendars', async () => {
  const dates = [
    { ad: '2026-07-17', bs: '2083-04-01' },
    { ad: '2026-07-18', bs: '2083-04-02' },
    { ad: '2026-07-20', bs: '2083-04-04' },
  ]
  const convert = vi
    .spyOn(database, 'convertDate')
    .mockImplementation(async (calendar, date) => {
      const result = dates.find((item) => item[calendar] === date)
      if (!result) throw new Error('Enter a supported date.')
      return result
    })
  const applied = vi.fn()
  function Filters() {
    const [calendar, setCalendar] = useState<'bs' | 'ad'>('bs')
    return (
      <PeriodFilter
        calendar={calendar}
        onCalendar={setCalendar}
        onRange={applied}
      />
    )
  }
  try {
    const user = userEvent.setup()
    render(<Filters />)
    await user.selectOptions(
      screen.getByLabelText('Production period'),
      'custom',
    )
    const from = screen.getByLabelText('From date')
    const through = screen.getByLabelText('Through date')
    const calendar = screen.getByLabelText('Calendar')
    await user.type(from, '2083-04-01')
    await user.type(through, '2083-04-02')
    await user.click(screen.getByRole('button', { name: 'Apply dates' }))
    await waitFor(() => expect(applied).toHaveBeenCalledTimes(1))
    await user.clear(through)
    await user.type(through, '2083-04-04')
    await user.selectOptions(calendar, 'ad')
    await waitFor(() => {
      expect(from).toHaveValue('2026-07-17')
      expect(through).toHaveValue('2026-07-20')
    })
    expect(applied).toHaveBeenCalledTimes(1)
    await user.click(screen.getByRole('button', { name: 'Apply dates' }))
    await waitFor(() =>
      expect(applied).toHaveBeenLastCalledWith({
        fromDate: '2026-07-17',
        throughDate: '2026-07-20',
      }),
    )
    await user.clear(through)
    await user.type(through, 'invalid')
    await user.selectOptions(calendar, 'bs')
    expect(await screen.findByRole('alert')).toHaveTextContent(
      'Enter a supported date.',
    )
    expect(calendar).toHaveValue('ad')
    expect(through).toHaveValue('invalid')
  } finally {
    convert.mockRestore()
  }
})
