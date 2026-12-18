import { render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, expect, it, vi } from 'vitest'
import { database } from '../native/database'
import { wages } from '../native/wages'
import { FinancialOverview } from './financial'

afterEach(() => vi.restoreAllMocks())

it('renders the authoritative distinct margins and cash and requests the chosen period', async () => {
  vi.spyOn(database, 'convertDate').mockImplementation(
    async (_calendar, input) =>
      input === '2083-04-01'
        ? { bs: input, ad: '2026-07-17' }
        : { bs: input, ad: '2026-08-15' },
  )
  const realised = {
    known: '100.00',
    unknownCash: '7.00',
    unknownWaiver: '0.00',
  }
  const financial = vi.spyOn(wages, 'financialSummary').mockResolvedValue({
    payments: { shoe: '92.00', upper: '11.00', packing: '12.00' },
    salesBasedEstimatedGrossMargin: '140.00',
    unknownReturnCostPairs: '3',
    realisedEstimatedGrossMargin: realised,
    realisedEstimatedGrossMarginLessPacking: { ...realised, known: '88.00' },
  })
  render(<FinancialOverview />)
  expect(await screen.findByText('NPR 88.00')).toBeVisible()
  expect(screen.getByText('NPR 100.00')).toBeVisible()
  expect(screen.getByText('NPR 140.00')).toBeVisible()
  expect(
    screen.getByText(/Historical return cost is unknown for 3 returned pairs/),
  ).toBeVisible()
  expect(
    screen.getByText(/Historical cost is unknown for NPR 7.00/),
  ).toBeVisible()

  const user = userEvent.setup()
  await user.selectOptions(screen.getByLabelText('Financial period'), 'custom')
  await user.type(screen.getByLabelText('From date'), '2083-04-01')
  await user.type(screen.getByLabelText('Through date'), '2083-04-30')
  await user.click(screen.getByRole('button', { name: 'Apply dates' }))
  expect(financial).toHaveBeenLastCalledWith({
    fromDate: '2026-07-17',
    throughDate: '2026-08-15',
  })
})
