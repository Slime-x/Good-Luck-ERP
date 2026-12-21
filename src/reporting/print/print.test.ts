import { describe, expect, it } from 'vitest'
import type { CustomerReport, ReportSnapshot } from '../../native/reporting'
import { customerStatement, internalReport, printContent } from './model'
import { layoutReport } from './layout'

const measure = (text: string, size: number) => text.length * size * 0.52

describe('A4 report documents', () => {
  it('copies statement fields without internal costs, notes, audit or other customers', () => {
    const balances = { outstanding: '30.00', advance: '0.00' }
    const snapshot = {
      fromDates: null,
      throughDates: null,
      data: {
        customer: {
          name: 'Synthetic customer',
          collectionLocation: { name: 'East' },
          pan: 'PAN-SENTINEL',
        },
        ledger: {
          rows: [
            {
              kind: 'payment',
              dates: { bs: '2083-04-02', ad: '2026-07-18' },
              reference: 'P-83/0001',
              charged: '0.00',
              cashReceived: '10.00',
              returnCredit: '0.00',
              cashRefunded: '0.00',
              waived: '0.00',
              balance: balances,
              realisedMarginChange: 'MARGIN-SENTINEL',
              audit: { reason: 'AUDIT-SENTINEL' },
            },
            {
              kind: 'receiptCorrection',
              audit: { reason: 'CORRECTION-SENTINEL' },
            },
          ],
          lifetime: { estimatedCost: 'COST-SENTINEL', notes: 'NOTE-SENTINEL' },
        },
        balances: { broughtForward: balances, closing: balances },
        otherCustomer: 'OTHER-CUSTOMER-SENTINEL',
      },
    } as unknown as ReportSnapshot<CustomerReport>
    const model = customerStatement(snapshot, 'bs')
    const document = JSON.stringify(model)
    expect(document).not.toContain('SENTINEL')
    expect(model.lines).toHaveLength(1)
    expect(model.lines[0]?.date).toBe('2083-04-02')
    expect(printContent(model).rows[0]).toContain('10.00')
  })

  it('repeats headings and page numbers and fits all rows inside A4', async () => {
    const model = internalReport(
      'Synthetic material ledger',
      'All dates (AD)',
      {
        columns: ['Reference', 'Quantity'],
        rows: Array.from({ length: 61 }, (_, index) => ({
          key: String(index),
          cells: ['ROW' + String(index + 1).padStart(3, '0'), '123.000001'],
        })),
      },
    )
    for (const orientation of ['portrait', 'landscape'] as const) {
      const layout = await layoutReport(model, orientation, measure)
      expect(layout.pages.length).toBeGreaterThan(1)
      const marks = layout.pages
        .flatMap((page) => page.text)
        .filter((op) => /^ROW\d+$/.test(op.text))
      expect(marks).toHaveLength(61)
      expect(new Set(marks.map((mark) => mark.text)).size).toBe(61)
      layout.pages.forEach((page, index) => {
        expect(
          page.text.some((op) => op.text === 'Good Luck Footwear Udhyog'),
        ).toBe(true)
        expect(page.text.some((op) => op.text === 'Reference')).toBe(true)
        expect(
          page.text.some(
            (op) =>
              op.text === 'Page ' + (index + 1) + ' of ' + layout.pages.length,
          ),
        ).toBe(true)
        expect(
          page.text.every(
            (op) =>
              op.y > 0 &&
              op.y < layout.height &&
              op.x + measure(op.text, op.size) < layout.width,
          ),
        ).toBe(true)
      })
      expect(
        layout.pages[0]?.text.filter((op) => /^ROW/.test(op.text)).length,
      ).toBeGreaterThanOrEqual(20)
    }
  })
})

it('yields while laying out a large report and retains every row', async () => {
  let yielded = 0
  const document = internalReport('Synthetic activity', 'All dates (BS)', {
    columns: ['Reference'],
    rows: Array.from({ length: 260 }, (_, n) => ({
      key: String(n),
      cells: ['ITEM-' + n],
    })),
  })
  const layout = await layoutReport(document, 'portrait', measure, async () => {
    yielded++
  })
  expect(yielded).toBe(3)
  expect(
    layout.pages
      .flatMap((page) => page.text)
      .filter((cell) => cell.text.startsWith('ITEM-')),
  ).toHaveLength(260)
})
