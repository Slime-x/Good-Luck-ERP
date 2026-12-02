import { clearMocks, mockIPC } from '@tauri-apps/api/mocks'
import { afterEach, expect, it, vi } from 'vitest'
import { database, storageErrorMessage } from './database'

afterEach(clearMocks)

it('uses the named typed commands and preserves revision strings across IPC', async () => {
  const handler = vi.fn((command: string) =>
    command === 'database_status'
      ? { schemaVersion: 2, dataRevision: '9223372036854775807' }
      : undefined,
  )
  mockIPC(handler)

  await expect(database.status()).resolves.toMatchObject({
    schemaVersion: 2,
    dataRevision: '9223372036854775807',
  })
  await database.convertDate('bs', '2083-04-01')
  await database.fiscalPolicy()
  const input = {
    requestId: 'de40b9a9-2750-4c80-b85b-3b149fd7f1c2',
    expectedVersion: '1',
    startMonth: 5,
    startDay: 1,
  }
  await database.changeFiscalPolicy(input)
  await database.snapshot()

  expect(handler.mock.calls).toEqual([
    ['database_status', {}],
    ['convert_date', { input: { calendar: 'bs', date: '2083-04-01' } }],
    ['get_fiscal_policy', {}],
    ['set_fiscal_policy', { input }],
    ['create_database_snapshot', {}],
  ])
})

it('shows a structured storage error and handles native transport failures', () => {
  expect(
    storageErrorMessage({
      code: 'alreadyOpen',
      message: 'Close the other ERP instance.',
    }),
  ).toBe('Close the other ERP instance.')
  expect(storageErrorMessage(new Error('raw transport failure'))).toBe(
    'The desktop app could not connect to its local database.',
  )
})
