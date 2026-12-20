import { render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, expect, it, vi } from 'vitest'
import { master, type MasterRecord } from '../native/master'
import { database } from '../native/database'
import { suppliers, type SupplierMaterialRecord } from '../native/suppliers'
import { Purchases } from './purchases'

afterEach(() => vi.restoreAllMocks())

it('reviews both pricing modes, retains the draft and opens the posted reference', async () => {
  const base = { revision: '1', archived: false }
  const records = [
    {
      ...base,
      kind: 'supplier',
      id: 'supplier',
      name: 'Synthetic supplier',
      supplierType: 'business',
    },
    { ...base, kind: 'unit', id: 'roll', name: 'roll' },
    {
      ...base,
      kind: 'material',
      id: 'tape',
      name: 'Tape',
      unitId: 'roll',
      minimumStock: '5',
    },
    {
      ...base,
      kind: 'material',
      id: 'paper',
      name: 'Paper',
      unitId: 'roll',
      minimumStock: '0',
    },
  ] satisfies MasterRecord[]
  vi.spyOn(master, 'list').mockImplementation(async ({ kind }) =>
    records.filter((row) => row.kind === kind),
  )
  const dates = { ad: '2026-07-24', bs: '2083-04-08' }
  vi.spyOn(database, 'convertDate').mockResolvedValue(dates)
  const posting = {
    eventId: 'purchase',
    reference: 'MPUR-83/0001',
    revision: '7',
  }
  const source = {
    posting,
    eventRevision: '7',
    businessDate: dates.ad,
    postedAtUtc: '2026-07-24T00:00:00Z',
    reason: null,
  }
  const transaction: SupplierMaterialRecord = {
    source,
    dates,
    kind: 'purchase',
    action: 'post',
    effective: true,
    supplierId: 'supplier',
    amount: '9.00',
    pricing: 'totalOnly',
    method: null,
    notes: null,
    allocationMode: null,
    shortageConfirmed: false,
    allocations: [],
    lines: [
      {
        materialId: 'tape',
        unitId: 'roll',
        quantity: '1.005000',
        unitPrice: null,
        lineAmount: null,
      },
      {
        materialId: 'paper',
        unitId: 'roll',
        quantity: '2.000000',
        unitPrice: null,
        lineAmount: null,
      },
    ],
  }
  vi.spyOn(suppliers, 'history').mockResolvedValue([])
  const preview = vi.spyOn(suppliers, 'preview').mockResolvedValue({
    dataRevision: '6',
    dates,
    transaction,
    stock: { balances: [], shortages: [] },
    supplierBefore: null,
    supplierAfter: null,
  })
  const write = vi.spyOn(suppliers, 'write').mockResolvedValue(posting)
  const onOpen = vi.fn()
  render(<Purchases onOpen={onOpen} onCatalogue={vi.fn()} onStock={vi.fn()} />)
  const user = userEvent.setup()
  await user.click(screen.getByRole('button', { name: 'New purchase' }))
  const dialog = await screen.findByRole('dialog')
  const fields = within(dialog)
  await user.type(
    fields.getByRole('combobox', { name: 'Supplier' }),
    'synthetic{Enter}',
  )
  await user.type(
    fields.getByRole('combobox', { name: 'Material 1' }),
    'tape{Enter}',
  )
  await user.type(fields.getByRole('textbox', { name: /Quantity 1/ }), '1.005')
  await user.type(fields.getByRole('textbox', { name: /Unit price 1/ }), '1')
  await user.click(fields.getByRole('button', { name: 'Add material line' }))
  await user.type(
    fields.getByRole('combobox', { name: 'Material 2' }),
    'paper{Enter}',
  )
  await user.type(fields.getByRole('textbox', { name: /Quantity 2/ }), '2')
  await user.type(fields.getByRole('textbox', { name: /Unit price 2/ }), '2')
  expect(fields.getByText('Purchase total NPR 5.01')).toBeVisible()
  await user.click(fields.getByRole('button', { name: 'Cancel' }))
  await user.click(fields.getByRole('button', { name: 'Keep editing' }))
  await user.selectOptions(
    fields.getByRole('combobox', { name: 'Purchase pricing' }),
    'totalOnly',
  )
  await user.type(
    fields.getByRole('textbox', { name: 'Purchase total (NPR)' }),
    '9',
  )
  await user.click(fields.getByRole('button', { name: 'Review entry' }))
  expect(preview).toHaveBeenCalledWith({
    businessDate: dates.ad,
    change: {
      operation: 'post',
      transaction: {
        kind: 'purchase',
        supplierId: 'supplier',
        pricing: { mode: 'totalOnly', total: '9' },
        notes: null,
        lines: [
          {
            materialId: 'tape',
            unitId: 'roll',
            quantity: '1.005',
            unitPrice: null,
          },
          {
            materialId: 'paper',
            unitId: 'roll',
            quantity: '2',
            unitPrice: null,
          },
        ],
      },
    },
  })
  expect(await fields.findAllByText('Unknown')).toHaveLength(4)
  await user.click(fields.getByRole('checkbox', { name: /backdated/ }))
  await user.click(fields.getByRole('button', { name: 'Confirm and post' }))
  expect(write).toHaveBeenCalledOnce()
  expect(write.mock.calls[0]?.[0].expectedDataRevision).toBe('6')
  expect(onOpen).toHaveBeenCalledWith('purchase:purchase')
})
