import { act, render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, expect, it, vi } from 'vitest'
import { artifacts } from '../native/artifacts'
import { database } from '../native/database'
import { BackupManagement } from './backups'

afterEach(() => vi.restoreAllMocks())

it('shows transfer verification, reports a failure, and makes retry available', async () => {
  const user = userEvent.setup()
  vi.spyOn(artifacts, 'recoveryWorkspace').mockReturnValue(
    new Promise(() => {}),
  )
  let fail!: (error: unknown) => void
  const snapshot = vi.spyOn(database, 'snapshot')
  snapshot
    .mockImplementationOnce(
      () =>
        new Promise((_, reject) => {
          fail = reject
        }),
    )
    .mockResolvedValueOnce({
      name: 'synthetic.sqlite3',
      dataRevision: '101',
      schemaVersion: 22,
    })

  render(<BackupManagement />)
  const create = screen.getByRole('button', {
    name: 'Create SQLite transfer snapshot',
  })
  await user.click(create)
  expect(screen.getByRole('status')).toHaveTextContent(
    'Creating and verifying the SQLite transfer snapshot',
  )
  expect(create).toBeDisabled()
  await user.click(create)
  expect(snapshot).toHaveBeenCalledTimes(1)

  await act(async () =>
    fail({
      code: 'storage',
      message: 'The database operation could not be completed.',
    }),
  )
  expect(screen.getByRole('alert')).toHaveTextContent(
    'The database operation could not be completed.',
  )
  expect(create).toBeEnabled()
  await user.click(create)
  expect(screen.queryByRole('alert')).not.toBeInTheDocument()
  expect(await screen.findByRole('status')).toHaveTextContent(
    'SQLite transfer snapshot saved · revision 101',
  )
})
