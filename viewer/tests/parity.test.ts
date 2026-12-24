import {
  createReportReader,
  type ReportQuery,
  type View,
} from '../src/report-query'
import { readFile, readdir } from 'node:fs/promises'
import { join } from 'node:path'
import {
  BlobReader,
  BlobWriter,
  TextReader,
  TextWriter,
  ZipReader,
  ZipWriter,
} from '@zip.js/zip.js'
import { expect, test } from 'vitest'
import golden from '../../scripts/fixtures/m11e-report-golden.json'
import { calendarDate, type Period } from '../src/calendar'
import { importDataset } from '../src/import'
import type { ReportTotals } from '../src/reporting'
import { limits } from '../src/validation'

const directory = process.env.GLF_M13_FIXTURE
const file = async (path: string) =>
  new Blob([new Uint8Array(await readFile(path))])
const workbook = () => file(join(directory!, 'exports/good-luck-footwear.xlsx'))
async function snapshot() {
  const backups = join(directory!, 'backups')
  const snapshots = (await readdir(backups)).filter((name) =>
    /^erp-v0012-r101-.*\.sqlite3$/.test(name),
  )
  expect(snapshots).toHaveLength(1)
  return file(join(backups, snapshots[0]!))
}

function fixed(value: bigint, digits = 2) {
  const text = (value < 0n ? -value : value)
    .toString()
    .padStart(digits + 1, '0')
  return `${value < 0n ? '-' : ''}${text.slice(0, -digits)}.${text.slice(-digits)}`
}

function financial(t: ReportTotals) {
  return [
    fixed(t.dispatchRevenue),
    fixed(t.returnCredits),
    fixed(t.returnedSellableEstimatedCost),
    fixed(t.netSales),
    fixed(t.actualCash),
    fixed(t.cashRefunds),
    fixed(t.netActualCash),
    fixed(t.waived),
    fixed(t.salesBasedMargin),
    String(t.unknownReturnCostPairs),
    fixed(t.knownRealised),
    fixed(t.unknownCash),
    fixed(t.packingCash),
    fixed(t.packingAdjustedRealised),
  ]
}

const bsRange = {
  mode: 'range',
  from: { calendar: 'bs', date: '2083-04-05' },
  through: { calendar: 'bs', date: '2083-04-08' },
} satisfies Period
const adRange = {
  mode: 'range',
  from: { calendar: 'ad', date: '2026-07-21' },
  through: { calendar: 'ad', date: '2026-07-24' },
} satisfies Period
const through = { calendar: 'ad', date: '2026-08-20' } as const

test.skipIf(!directory)(
  'reconciles both original M12 formats with the shared desktop golden results',
  async () => {
    const [xlsx, sqlite] = await Promise.all([
      workbook().then(importDataset),
      snapshot().then(importDataset),
    ])
    expect(xlsx.dataset.metadata).toMatchObject({
      source: 'xlsx',
      revision: 101n,
      schemaVersion: 12,
      exportFormatVersion: 2,
    })
    expect(xlsx.dataset.metadata.restoreGeneration).not.toBeNull()
    expect(xlsx.dataset.metadata.generatedAtUtc).toMatch(/Z$/)
    expect(sqlite.dataset.metadata).toMatchObject({
      source: 'sqlite',
      revision: 101n,
      schemaVersion: 12,
      restoreGeneration: null,
      generatedAtUtc: null,
    })
    expect(xlsx.dataset.photos.size).toBe(0)
    expect(sqlite.dataset.photos.size).toBe(1)
    expect(xlsx.dataset.records).toEqual(sqlite.dataset.records)
    expect(xlsx.report()).toEqual(sqlite.report())
    expect(xlsx.report(bsRange)).toEqual(sqlite.report(adRange))
    for (const data of [xlsx, sqlite]) {
      const full = data.report()
      const window = data.report(bsRange)
      const fiscal = data.report({ mode: 'fiscalYear', year: 2083, through })
      expect(fiscal).toEqual(data.report({ mode: 'fiscalToDate', through }))
      expect(fiscal.bounds.from).toBe('2026-07-21')
      expect(financial(full.totals)).toEqual(golden.lifetimeFinancial)
      expect(financial(window.totals)).toEqual(golden.boundedFinancial)
      expect([
        fixed(fiscal.totals.salesBasedMargin),
        fixed(fiscal.totals.packingAdjustedRealised),
      ]).toEqual(golden.fiscalFinancial)
      const { current, broughtForward, closing } = window.totals.customers
      expect(
        [current, broughtForward, closing].map((balance) => [
          fixed(balance.outstanding),
          fixed(balance.advance),
        ]),
      ).toEqual(golden.boundedCustomerBalances)
      expect(
        full.regions.map((row) => [row.region, fixed(row.current.outstanding)]),
      ).toEqual(golden.regions)
      expect([
        fixed(full.totals.actualSupplierPayments),
        fixed(full.totals.supplierPurchases),
        fixed(full.totals.suppliers.current.outstanding),
        fixed(full.totals.suppliers.current.advance),
      ]).toEqual(golden.supplier)

      const alpha = data.dataset.records.customers.find(
        (row) => row.name === 'Evidence Alpha',
      )!
      const beta = data.dataset.records.customers.find(
        (row) => row.name === 'Evidence Beta',
      )!
      const ledger = data.customerLedger(alpha.id, { mode: 'toCurrent' })
      const uncleared = data.customerLedger(beta.id, { mode: 'toCurrent' })
      expect([
        fixed(ledger.broughtForward.outstanding),
        ledger.rows.filter((row) => row.kind !== 'receiptCorrection').length,
        fixed(ledger.closing.outstanding),
      ]).toEqual(golden.toCurrent)
      expect(
        ledger.rows.filter((row) => row.kind === 'receiptCorrection'),
      ).toHaveLength(1)
      expect([
        uncleared.rows.length,
        fixed(uncleared.closing.outstanding),
      ]).toEqual(golden.neverCleared)
      expect(ledger.branches).toHaveLength(2)
      expect(alpha.pan).toBe('000000971')
      expect(
        data.dataset.records.opening_accounts.some(
          (row) =>
            row.historical_cost_paisa === null && row.party_kind === 'customer',
        ),
      ).toBe(true)
      expect(
        data.dataset.records.articles
          .filter((row) => row.article_number.endsWith('M12E literal'))
          .map((row) => row.article_number[0])
          .sort(),
      ).toEqual(['+', '-', '=', '@'])
      expect(
        data.dataset.records.articles.find((row) =>
          row.article_number.startsWith('='),
        )?.production_cost_paisa,
      ).toBe(9007199254740993n)

      const { shoes, uppers } = full.totals
      expect(
        [
          shoes.totalPairs,
          shoes.totalPairs - shoes.unpaidPairs,
          shoes.unpaidPairs,
          uppers.totalPairs,
          uppers.totalPairs - uppers.unpaidPairs,
          uppers.unpaidPairs,
        ].map(String),
      ).toEqual(golden.production)
      const ivory = full.finished.find((row) => row.colour.name === 'Ivory')!
      const black = full.finished.find((row) => row.colour.name === 'Black')!
      const white = full.finished.find((row) => row.colour.name === 'White')!
      expect(
        [
          ivory.balance.packed,
          ivory.balance.unpacked,
          ivory.balance.damaged,
          black.sellablePairs,
          white.sellablePairs,
        ].map(String),
      ).toEqual(golden.finishedStock)
      const datedStock = data.inventoryHistory(ivory.colour.id, adRange)
      expect(
        [
          datedStock.opening.unpacked,
          datedStock.closing.unpacked,
          datedStock.closing.damaged,
        ].map(String),
      ).toEqual(golden.datedStock)
      const tape = full.materials.find(
        (row) => row.material.name === 'Evidence Tape',
      )!
      const film = full.materials.find(
        (row) => row.material.name === 'Evidence Film',
      )!
      const boxed = full.materials.find(
        (row) => row.material.carton_mode === 'boxed',
      )!
      expect([
        fixed(tape.quantity, 6),
        tape.low,
        tape.negative,
        fixed(film.quantity, 6),
        film.negative,
        fixed(boxed.quantity, 6),
      ]).toEqual(golden.materialStock)
      expect(full.sales.filter((row) => row.effective)).toHaveLength(50)
      expect(full.totals.packingCash).toBe(7525n)
      expect(full.totals.negativeFinished).toBe(1)
    }
  },
  30_000,
)

test.skipIf(!directory)(
  'returns the same worker report pages for Excel and SQLite',
  async () => {
    const [xlsx, sqlite] = await Promise.all([
      workbook().then(importDataset),
      snapshot().then(importDataset),
    ])
    const readXlsx = createReportReader(xlsx),
      readSqlite = createReportReader(sqlite)
    const settings = {
      calendar: 'bs',
      period: bsRange,
      search: '',
      region: '',
      location: '',
      page: 0,
    } satisfies Omit<ReportQuery, 'view'>
    const views: View[] = [
      'customers',
      'finished',
      'sales',
      'customerActivity',
      'supplierActivity',
      'regions',
      'production',
      'wages',
      'packing',
      'suppliers',
      'materials',
      'materialMovements',
    ]
    for (const view of views)
      expect(readXlsx({ ...settings, view })).toEqual(
        readSqlite({ ...settings, view }),
      )
    const alerts = readSqlite({
      ...settings,
      view: 'materials',
      search: 'Evidence Film',
    })
    expect(alerts.rows[0]?.cells).toContain('Negative stock · Below minimum')
    const customer = readSqlite({
      ...settings,
      view: 'customers',
      region: 'east',
      search: 'ALPHA',
    })
    expect(customer.rows).toHaveLength(1)
    const alpha = customer.rows[0]!.id
    const ledger = readSqlite({
      ...settings,
      view: 'customerLedger',
      selection: alpha,
      period: { mode: 'toCurrent' },
    })
    expect(ledger.balances?.[0]?.value).toBe(
      'NPR 500.00 due · NPR 0.00 advance',
    )
    expect(ledger.rows[0]?.cells[0]).toBe('2083-04-06')
    expect(ledger.rows[0]?.cells[3]).toBe('Payment')
    const dispatch = readSqlite({
      ...settings,
      view: 'sales',
      page: 0,
      sort: { column: 5, descending: true },
    })
    expect(dispatch.rows[0]?.cells[5]).toBe('NPR 500.00')
    expect(
      readSqlite({ ...settings, view: 'sales', page: 1 }).rows,
    ).toHaveLength(0)
  },
  30_000,
)

async function rewriteWorkbook(
  change: (name: string, xml: string) => string | null,
) {
  const input = new ZipReader(new BlobReader(await workbook()), {
    useWebWorkers: false,
  })
  const output = new ZipWriter(new BlobWriter(), { useWebWorkers: false })
  try {
    for (const entry of await input.getEntries()) {
      if (entry.directory) continue
      const xml = change(entry.filename, await entry.getData(new TextWriter()))
      if (xml !== null) await output.add(entry.filename, new TextReader(xml))
    }
    return await output.close()
  } finally {
    await input.close()
  }
}

test.skipIf(!directory)(
  'rejects a missing worksheet, unsupported export version, formulas, and malformed raw fields',
  async () => {
    const variations = [
      [
        'invalid_schema',
        (name: string, xml: string) =>
          name === 'xl/worksheets/sheet8.xml' ? null : xml,
      ],
      [
        'unsupported_version',
        (name: string, xml: string) =>
          name === 'xl/sharedStrings.xml'
            ? xml.replace('<t>2</t>', '<t>99</t>')
            : xml,
      ],
      [
        'unsafe_workbook',
        (name: string, xml: string) =>
          name === 'xl/worksheets/sheet2.xml'
            ? xml.replace('<v>', '<f>1+1</f><v>')
            : xml,
      ],
      [
        'invalid_record',
        (name: string, xml: string) =>
          name === 'xl/worksheets/sheet9.xml'
            ? xml.replace(/<c r="A2"[^>]*>.*?<\/c>/, '')
            : xml,
      ],
    ] as const
    for (const [code, mutate] of variations) {
      await expect(
        importDataset(await rewriteWorkbook(mutate)),
      ).rejects.toMatchObject({ issue: { code } })
    }
  },
  30_000,
)

test.skipIf(!directory)(
  'rejects incompatible SQLite versions, wrong application identity, truncation and altered definitions',
  async () => {
    const bytes = new Uint8Array(await (await snapshot()).arrayBuffer())
    const version = bytes.slice()
    new DataView(version.buffer).setUint32(60, 99)
    await expect(importDataset(new Blob([version]))).rejects.toMatchObject({
      issue: { code: 'unsupported_version' },
    })
    const wrongApp = bytes.slice()
    new DataView(wrongApp.buffer).setUint32(68, 0)
    await expect(importDataset(new Blob([wrongApp]))).rejects.toMatchObject({
      issue: { code: 'unsupported_file' },
    })
    await expect(
      importDataset(new Blob([bytes.slice(0, -1)])),
    ).rejects.toMatchObject({ issue: { code: 'corrupt_file' } })
    const { DatabaseSync } = await import('node:sqlite')
    const { mkdtemp, writeFile, rm } = await import('node:fs/promises')
    const folder = await mkdtemp('/tmp/glf-viewer-schema-')
    try {
      const path = join(folder, 'snapshot.sqlite3')
      await writeFile(path, bytes)
      const db = new DatabaseSync(path)
      try {
        db.exec('CREATE TABLE unexpected(x)')
      } finally {
        db.close()
      }
      await expect(importDataset(await file(path))).rejects.toMatchObject({
        issue: { code: 'invalid_schema' },
      })
    } finally {
      await rm(folder, { recursive: true })
    }
  },
)

test('rejects file and decompressed size overages before import', async () => {
  const large = new Blob(
    Array.from({ length: 49 }, () => new Uint8Array(1024 * 1024)),
  )
  await expect(importDataset(large)).rejects.toMatchObject({
    issue: { code: 'too_large' },
  })
  const writer = new ZipWriter(new BlobWriter(), { useWebWorkers: false })
  const chunk = new Uint8Array(1024 * 1024)
  const expanded = new ReadableStream<Uint8Array>({
    start(controller) {
      for (let size = 0; size <= limits.xmlBytes; size += chunk.length)
        controller.enqueue(chunk)
      controller.close()
    },
  })
  await writer.add('xl/sharedStrings.xml', expanded)
  const archive = await writer.close()
  expect(archive.size).toBeLessThan(limits.fileBytes)
  await expect(importDataset(archive)).rejects.toMatchObject({
    issue: { code: 'too_large' },
  })
}, 15_000)

test('rejects unknown formats and invalid dates in the pinned desktop BS calendar', async () => {
  await expect(
    importDataset(new Blob(['not an ERP export'])),
  ).rejects.toMatchObject({ issue: { code: 'unsupported_file' } })
  expect(calendarDate({ calendar: 'bs', date: '2083-04-05' })).toEqual({
    ad: '2026-07-21',
    bs: '2083-04-05',
  })
  expect(() => calendarDate({ calendar: 'bs', date: '2083-04-33' })).toThrow()
})
