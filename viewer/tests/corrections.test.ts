import { readFile, readdir } from 'node:fs/promises'
import { join } from 'node:path'
import { expect, test } from 'vitest'
import { importDataset } from '../src/import'
import { createReportReader } from '../src/report-query'

const directory = process.env.GLF_M14C_FIXTURE
if (
  process.env.GLF_VERIFY_FIXTURES === '1' &&
  (!directory || !process.env.GLF_M13_FIXTURE)
)
  throw new Error(
    'Set GLF_M13_FIXTURE and GLF_M14C_FIXTURE to freshly generated synthetic artifact directories.',
  )

const file = async (path: string) =>
  new Blob([new Uint8Array(await readFile(path))])

test.skipIf(!directory)(
  'schema 22 transfer and format 3 workbook agree on corrected records and reports',
  async () => {
    const backups = join(directory!, 'backups')
    const transfers = (await readdir(backups)).filter((name) =>
      /^erp-v0022-r111-.*\.sqlite3$/.test(name),
    )
    expect(transfers).toHaveLength(1)
    const [excel, sqlite] = await Promise.all([
      file(join(directory!, 'exports/good-luck-footwear.xlsx')).then(
        importDataset,
      ),
      file(join(backups, transfers[0]!)).then(importDataset),
    ])
    expect(excel.dataset.metadata).toMatchObject({
      schemaVersion: 22,
      exportFormatVersion: 3,
      revision: 111n,
      restoreGeneration: 1n,
    })
    expect(sqlite.dataset.metadata).toMatchObject({
      schemaVersion: 22,
      revision: 111n,
    })
    expect(excel.dataset.records).toEqual(sqlite.dataset.records)
    expect(excel.report()).toEqual(sqlite.report())

    for (const data of [excel, sqlite]) {
      const full = data.report()
      const r = data.dataset.records
      expect(full.sales.filter((row) => row.effective)).toHaveLength(50)
      const versions = (reference: string) =>
        full.sales.filter((row) => row.posting.reference === reference)
      const main = versions('D-83/0005')
      expect(
        main.map(({ row, effective }) => [
          row.total_pairs,
          row.estimated_cost_paisa,
          effective,
        ]),
      ).toEqual([
        [4n, 24000n, false],
        [5n, 30000n, true],
      ])
      expect(main[0]!.posting.eventId).toBe(main[1]!.posting.eventId)
      expect(
        versions('D-83/0002').map(
          ({ lines }) => lines[0]!.estimated_cost_paisa,
        ),
      ).toEqual([6000n, 6400n])
      expect(full.totals).toMatchObject({
        dispatchRevenue: 226700n,
        returnCredits: 31500n,
        returnedSellableEstimatedCost: 6400n,
        salesBasedMargin: 30700n,
        knownRealised: 31400n,
        packingAdjustedRealised: 23875n,
        unknownCash: 6000n,
        actualCash: 166000n,
        cashRefunds: 5000n,
        waived: 5000n,
        actualSupplierPayments: 95000n,
        supplierPurchases: 50000n,
        shoes: { totalPairs: 40n, unpaidPairs: 13n },
        uppers: { totalPairs: 40n, unpaidPairs: 18n },
      })
      const payment = full.customerRows.find(
        (row) =>
          row.kind === 'payment' && row.posting.reference === 'P-83/0005',
      )!
      expect([
        payment.posting.dates.ad,
        payment.cash,
        payment.allocated,
      ]).toEqual(['2026-07-23', 5000n, 5000n])
      const originalPayment = r.audit_log.find(
        (row) => row.revision === payment.posting.revision,
      )
      expect(originalPayment?.business_date).toBe('2026-07-22')
      const refund = full.customerRows.find((row) => row.kind === 'refund')!
      expect([refund.posting.reference, refund.cash]).toEqual([
        'REF-83/0001',
        -5000n,
      ])
      expect(r.customer_refunds[0]?.cash_paisa).toBe(6000n)
      expect(
        r.customer_refund_correction_sources.map((row) => [
          row.receipt_revision,
          row.cash_paisa,
        ]),
      ).toEqual([[34n, 5000n]])
      expect(r.dispatch_allocation_replay.length).toBeGreaterThan(0)
      expect(
        full.customerRows.find((row) => row.posting.revision === 102n)
          ?.advanceApplied,
      ).toBeGreaterThan(0n)

      const legacy = r.customers.find(
        (row) => row.name === 'PRIVATE-OTHER-M11E',
      )!
      const original = r.opening_accounts.find(
        (row) => row.party_id === legacy.id && row.revision === 19n,
      )!
      const revised = r.opening_accounts.find(
        (row) => row.party_id === legacy.id && row.revision === 104n,
      )!
      expect([
        original.amount_paisa,
        revised.amount_paisa,
        revised.historical_cost_paisa,
      ]).toEqual([9000n, 9500n, null])
      expect(data.customerLedger(legacy.id).closing.outstanding).toBe(6500n)

      const supplier = r.suppliers.find(
        (row) => row.name === 'Evidence Supplies',
      )!
      expect(data.supplierLedger(supplier.id).closing).toEqual({
        outstanding: 5000n,
        advance: 5000n,
      })
      expect(
        full.supplierTransactions.find(
          ({ posting }) => posting.reference === 'SPAY-83/0001',
        ),
      ).toMatchObject({
        posting: { dates: { ad: '2026-07-21' } },
        allocations: [{ opening_revision: 105n, amount_paisa: 25000n }],
      })
      expect(
        full.materials.find(({ material }) => material.name === 'Evidence Tape')
          ?.quantity,
      ).toBe(4875000n)
      expect(
        full.materials.find(({ material }) => material.name === 'Evidence Film')
          ?.quantity,
      ).toBe(-500002n)
      const white = full.finished.find(({ colour }) => colour.name === 'White')!
      expect(white.sellablePairs).toBe(14n)
      const adjusted = data
        .inventoryHistory(white.colour.id)
        .rows.filter((row) => row.originalQuantity)
      expect(adjusted.length).toBeGreaterThan(0)
      expect(
        adjusted.some(
          (row) => row.originalQuantity?.packed !== row.quantity.packed,
        ),
      ).toBe(true)
      expect(
        full.production
          .filter((row) => row.settlement)
          .map((row) => row.settlement!.reference),
      ).toEqual(['WSET-83/0001', 'WSET-83/0002'])
    }

    const readers = [excel, sqlite].map(createReportReader)
    const query = {
      view: 'correctionHistory',
      calendar: 'ad',
      period: { mode: 'all' },
      region: '',
      location: '',
      search: '',
      page: 0,
    } as const
    const history = readers[0]!(query)
    expect(history).toEqual(readers[1]!(query))
    expect(
      history.rows.some(
        ({ cells }) =>
          cells.includes('Receipt date') &&
          cells.includes('2026-07-22') &&
          cells.includes('2026-07-23'),
      ),
    ).toBe(true)
    expect(
      history.rows.some(
        ({ cells }) =>
          cells.includes('Refund') &&
          cells.includes('NPR 60.00') &&
          cells.includes('NPR 50.00'),
      ),
    ).toBe(true)
    expect(
      history.rows.some(
        ({ cells }) =>
          cells.includes('Return line') &&
          cells.includes('NPR 95.00 credit · NPR 64.00 cost per pair'),
      ),
    ).toBe(true)
  },
  30_000,
)
