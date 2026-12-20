import { render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, expect, it, vi } from 'vitest'
import { master, type MasterRecord } from '../native/master'
import { database } from '../native/database'
import { suppliers, type SupplierMaterialRecord } from '../native/suppliers'
import { ConsumptionEditor } from './consumption'

afterEach(() => vi.restoreAllMocks())

it('requires separate confirmation of the reviewed shortage before posting consumption', async () => {
  const base = { revision: '2', archived: false }
  const unit = { ...base, id: 'roll', kind: 'unit', name: 'roll' } as const
  const material = {
    ...base,
    id: 'tape',
    kind: 'material',
    name: 'Tape',
    unitId: 'roll',
    minimumStock: '2',
  } as const
  const records: MasterRecord[] = [unit, material]
  vi.spyOn(master, 'list').mockImplementation(async ({ kind }) =>
    records.filter((row) => row.kind === kind),
  )
  const dates = { ad: '2026-07-25', bs: '2083-04-09' }
  const posting = { eventId: 'use', reference: 'MUSE-83/0001', revision: '6' }
  vi.spyOn(database, 'convertDate').mockResolvedValue(dates)
  const transaction: SupplierMaterialRecord = {
    source: {
      posting,
      eventRevision: '6',
      businessDate: dates.ad,
      postedAtUtc: '2026-07-25T00:00:00Z',
      reason: null,
    },
    dates,
    kind: 'consumption',
    action: 'post',
    effective: true,
    supplierId: null,
    amount: null,
    method: null,
    notes: null,
    pricing: null,
    allocationMode: null,
    shortageConfirmed: false,
    allocations: [],
    lines: [
      {
        materialId: 'tape',
        unitId: 'roll',
        quantity: '-2.000001',
        unitPrice: null,
        lineAmount: null,
      },
    ],
  }
  vi.spyOn(suppliers, 'preview').mockResolvedValue({
    dataRevision: '5',
    dates,
    transaction,
    supplierBefore: null,
    supplierAfter: null,
    stock: {
      balances: [
        {
          item: {
            kind: 'material',
            materialId: 'tape',
            unitId: 'roll',
            minimumStock: '2',
          },
          before: '2.000000',
          after: '-0.000001',
          belowMinimum: true,
        },
      ],
      shortages: [
        {
          materialId: 'tape',
          required: '2.000001',
          before: '2.000000',
          after: '-0.000001',
        },
      ],
    },
  })
  const write = vi.spyOn(suppliers, 'write').mockResolvedValue(posting)
  const posted = vi.fn()
  render(
    <ConsumptionEditor
      material={material}
      onDismiss={vi.fn()}
      onPosted={posted}
    />,
  )
  const user = userEvent.setup()
  const fields = within(await screen.findByRole('dialog'))
  await user.type(
    fields.getByRole('textbox', { name: 'Quantity 1 (roll)' }),
    '2.000001',
  )
  await user.click(fields.getByRole('button', { name: 'Review entry' }))
  expect(await fields.findByText('Below minimum')).toBeVisible()
  await user.click(fields.getByRole('checkbox', { name: /backdated/ }))
  await user.click(fields.getByRole('button', { name: 'Confirm and post' }))
  expect(write).not.toHaveBeenCalled()
  await user.click(
    fields.getByRole('checkbox', { name: /negative material stock/ }),
  )
  await user.click(fields.getByRole('button', { name: 'Confirm and post' }))
  expect(write.mock.calls[0]?.[0]).toMatchObject({
    confirmShortage: true,
    expectedDataRevision: '5',
  })
  expect(posted).toHaveBeenCalledWith(posting)
})
