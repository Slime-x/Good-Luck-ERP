import { restoreDraftCheck } from '../native/artifacts'
import { render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, expect, it, vi } from 'vitest'
import { database } from '../native/database'
import { PostingEditor } from './posting'

const entered = { ad: '2026-07-17', bs: '2083-04-01' }

function editor() {
  render(
    <PostingEditor
      title="Review synthetic opening"
      initialDate={entered.ad}
      fields={
        <input name="amount" defaultValue="20000.01" aria-label="Amount" />
      }
      prepare={() => ({
        change: {
          operation: 'open',
          lines: [
            { kind: 'supplier', supplierId: 'supplier', amount: '20000.01' },
          ],
        },
        summary: <p>Synthetic opening ready</p>,
      })}
      onDismiss={vi.fn()}
      onPosted={vi.fn()}
    />,
  )
}

afterEach(() => vi.restoreAllMocks())

it('guards an unposted review even when it was prepared entirely from defaults', async () => {
  vi.spyOn(database, 'convertDate').mockResolvedValue(entered)
  const user = userEvent.setup()
  editor()
  await screen.findByDisplayValue(entered.bs)
  await user.click(screen.getByRole('button', { name: 'Review entry' }))
  expect(await screen.findByText('Synthetic opening ready')).toBeVisible()
  const close = new Event('beforeunload', { cancelable: true })
  window.dispatchEvent(close)
  expect(close.defaultPrevented).toBe(true)
  expect(
    window.dispatchEvent(new Event(restoreDraftCheck, { cancelable: true })),
  ).toBe(false)
})

it('converts an edited business date when switching calendars and keeps it in review', async () => {
  const corrected = { ad: '2026-07-18', bs: '2083-04-02' }
  const convert = vi
    .spyOn(database, 'convertDate')
    .mockImplementation(async (_calendar, date) =>
      [corrected.ad, corrected.bs].includes(date) ? corrected : entered,
    )
  const user = userEvent.setup()
  editor()
  const field = await screen.findByDisplayValue(entered.bs)
  await user.clear(field)
  await user.type(field, corrected.bs)
  await user.selectOptions(
    screen.getByRole('combobox', { name: 'Calendar' }),
    'ad',
  )
  expect(await screen.findByDisplayValue(corrected.ad)).toBeVisible()
  expect(convert).toHaveBeenCalledWith('bs', corrected.bs)
  await user.click(screen.getByRole('button', { name: 'Review entry' }))
  expect(
    await screen.findByText(`${corrected.bs} BS · ${corrected.ad} AD`),
  ).toBeVisible()
})
