import { render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { expect, it, vi } from 'vitest'
import { Dashboard } from './dashboard'
import { reporting } from '../native/reporting'

it('keeps current balances when the fiscal year changes', async () => {
  const total = { current: { outstanding: '123.45', advance: '6.78' } }
  const margin = { known: '12.34', unknownCash: '0.00', unknownWaiver: '0.00' }
  const summary = vi.spyOn(reporting, 'summary').mockImplementation(
    async (period) =>
      ({
        data: {
          customerBalances: total,
          supplierBalances: total,
          customerActivity: {
            dispatchRevenue: period.mode === 'fiscalYear' ? '23.45' : '67.89',
            netSales: '23.45',
          },
          financial: {
            payments: { packing: '2.00', shoe: '0.00', upper: '0.00' },
            salesBasedEstimatedGrossMargin: '12.00',
            realisedEstimatedGrossMargin: margin,
            realisedEstimatedGrossMarginLessPacking: margin,
            unknownReturnCostPairs: '0',
          },
          shoes: { totalPairs: '50', unpaidPairs: '30' },
          uppers: { totalPairs: '80', unpaidPairs: '12' },
          finishedStock: [],
          materialStock: [],
          recentActivity: [],
        },
      }) as unknown as Awaited<ReturnType<typeof reporting.summary>>,
  )
  const user = userEvent.setup()
  const open = vi.fn()
  render(<Dashboard onOpen={open} onBrowse={vi.fn()} />)
  const current = await screen.findByRole('region', {
    name: 'Current balances',
  })
  expect(
    within(current).getByRole('button', { name: /Customer outstanding/ }),
  ).toHaveTextContent('123.45')
  await user.type(screen.getByLabelText('Fiscal start year (BS)'), '2082')
  await user.click(screen.getByRole('button', { name: 'Apply fiscal year' }))
  expect(
    await screen.findByRole('button', { name: /^Sales revenue/ }),
  ).toHaveTextContent('23.45')
  expect(summary).toHaveBeenLastCalledWith({
    mode: 'fiscalYear',
    startYearBs: 2082,
  })
  await user.click(screen.getByRole('button', { name: /Customer outstanding/ }))
  expect(open).toHaveBeenCalledWith('customers')
  summary.mockRestore()
})
