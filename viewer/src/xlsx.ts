import { BlobReader, ZipReader, type FileEntry } from '@zip.js/zip.js'
import { SaxesParser, type SaxesTagNS } from 'saxes'
import { contract, supportedContracts } from './contract.generated'
import {
  rawRow,
  tables,
  tablesFor,
  isSupportedSchema,
  validateLinks,
  type SourceData,
  type Table,
} from './model'
import { validateWorkbookRows } from './sqlite'
import {
  ImportBudget,
  ImportError,
  integer,
  limits,
  requireValue,
  utcTimestamp,
  uuid,
} from './validation'

const xmlNS = 'http://schemas.openxmlformats.org/spreadsheetml/2006/main'
const packageNS = 'http://schemas.openxmlformats.org/package/2006/relationships'
const relationshipNS =
  'http://schemas.openxmlformats.org/officeDocument/2006/relationships'
const sheetPart = /^xl\/worksheets\/sheet[1-9]\d{0,2}\.xml$/
const staticParts = new Set([
  '[Content_Types].xml',
  '_rels/.rels',
  'docProps/app.xml',
  'docProps/core.xml',
  'xl/_rels/workbook.xml.rels',
  'xl/theme/theme1.xml',
  'xl/styles.xml',
  'xl/workbook.xml',
  'xl/sharedStrings.xml',
])
const reports = [
  'Overview',
  'Customer Balances',
  'Regional Balances',
  'Supplier Balances',
  'Finished Stock',
  'Material Stock',
  'Sales History',
  'Customer Ledger',
  'Supplier Ledger',
  'Shoe Production',
  'Upper Production',
  'Department Payments',
]
const overflowMarker = '[See Long Text sheet]'

function attr(tag: SaxesTagNS, name: string) {
  return tag.attributes[name]?.value ?? ''
}

class Workbook {
  private readonly entries = new Map<string, FileEntry>()
  private bytesRead = 0
  private rowBudget = new ImportBudget()

  async index(zip: ZipReader<Blob>) {
    let declared = 0
    for await (const item of zip.getEntriesGenerator()) {
      const path = item.filename
      requireValue(
        this.entries.size < limits.zipEntries,
        'too_large',
        'Workbook contains too many ZIP members.',
      )
      requireValue(
        !item.directory &&
          !item.encrypted &&
          (sheetPart.test(path) || staticParts.has(path)) &&
          !this.entries.has(path),
        'unsafe_workbook',
        'Unexpected, encrypted or duplicate workbook part. Select the original ERP export.',
      )
      declared += item.uncompressedSize
      requireValue(
        Number.isSafeInteger(declared) && declared <= limits.xmlBytes,
        'too_large',
        'Workbook expands beyond 96 MiB.',
      )
      this.entries.set(path, item)
    }
    requireValue(
      [...staticParts].every((path) => this.entries.has(path)),
      'invalid_schema',
      'Workbook is missing required ZIP parts.',
    )
  }

  async parse(
    path: string,
    rootName: string,
    ns: string,
    open: (tag: SaxesTagNS, parents: readonly string[]) => void,
    close?: (tag: SaxesTagNS) => void,
    onText?: (text: string) => void,
  ) {
    const entry = this.entries.get(path)
    requireValue(
      entry,
      'invalid_schema',
      'Workbook is missing a required part.',
      path,
    )
    const sax = new SaxesParser({ xmlns: true })
    const parents: string[] = []
    const badXml = () => {
      throw new ImportError(
        'corrupt_file',
        'Invalid worksheet XML. Export the workbook again.',
        path,
      )
    }
    sax.on('error', badXml)
    sax.on('doctype', () => {
      throw new ImportError(
        'unsafe_workbook',
        'Workbook XML cannot declare a document type.',
        path,
      )
    })
    sax.on('opentag', (tag) => {
      requireValue(
        parents.length < 24,
        'too_large',
        'Workbook XML is nested too deeply.',
        path,
      )
      if (parents.length === 0 && (tag.local !== rootName || tag.uri !== ns))
        badXml()
      open(tag, parents)
      parents.push(tag.local)
    })
    sax.on('closetag', (tag) => {
      parents.pop()
      close?.(tag)
    })
    sax.on('text', (value) => onText?.(value))
    const decoder = new TextDecoder('utf-8', { fatal: true })
    let entryBytes = 0
    await entry.getData(
      new WritableStream<Uint8Array>({
        write: (chunk) => {
          entryBytes += chunk.byteLength
          this.bytesRead += chunk.byteLength
          requireValue(
            this.bytesRead <= limits.xmlBytes &&
              entryBytes <= entry.uncompressedSize,
            'too_large',
            'Workbook crossed its decompressed size limit.',
            path,
          )
          sax.write(decoder.decode(chunk, { stream: true }))
        },
      }),
    )
    requireValue(
      entryBytes === entry.uncompressedSize,
      'corrupt_file',
      'Workbook ZIP length mismatch.',
      path,
    )
    sax.write(decoder.decode()).close()
  }

  async sheets() {
    const paths = new Map<string, string>()
    await this.parse(
      'xl/_rels/workbook.xml.rels',
      'Relationships',
      packageNS,
      (tag) => {
        if (tag.local !== 'Relationship') return
        requireValue(
          !attr(tag, 'TargetMode'),
          'unsafe_workbook',
          'External workbook references are unsupported.',
        )
        const type = attr(tag, 'Type')
        if (type !== `${relationshipNS}/worksheet`) return
        const path = `xl/${attr(tag, 'Target')}`
        const id = attr(tag, 'Id')
        requireValue(
          sheetPart.test(path) && /^rId\d{1,3}$/.test(id) && !paths.has(id),
          'invalid_schema',
          'Invalid worksheet relationship.',
        )
        paths.set(id, path)
      },
    )
    const sheets = new Map<string, string>()
    const seen = new Set<string>()
    await this.parse('xl/workbook.xml', 'workbook', xmlNS, (tag, parents) => {
      if (tag.local !== 'sheet') return
      const name = attr(tag, 'name')
      const relation = tag.attributes['r:id']
      const path =
        relation?.uri === relationshipNS ? paths.get(relation.value) : undefined
      requireValue(
        parents.join('/') === 'workbook/sheets' &&
          tag.uri === xmlNS &&
          path &&
          !sheets.has(name) &&
          !seen.has(path),
        'invalid_schema',
        'Invalid or repeated worksheet.',
      )
      requireValue(
        sheets.size < limits.zipEntries,
        'invalid_schema',
        'Too many worksheets in this Excel export.',
      )
      sheets.set(name, path)
      seen.add(path)
    })
    requireValue(
      paths.size === sheets.size &&
        [...this.entries.keys()].filter((path) => sheetPart.test(path))
          .length === sheets.size,
      'invalid_schema',
      'Worksheet relationships do not match the workbook contents.',
    )
    return sheets
  }

  async strings() {
    const strings: string[] = []
    let value = ''
    let capturing = false
    const memory = new ImportBudget()
    await this.parse(
      'xl/sharedStrings.xml',
      'sst',
      xmlNS,
      (tag, parents) => {
        if (tag.local === 'si') value = ''
        if (tag.local === 't') {
          requireValue(
            tag.uri === xmlNS && parents.join('/') === 'sst/si',
            'invalid_schema',
            'Unexpected shared workbook string.',
          )
          capturing = true
        }
      },
      (tag) => {
        if (tag.local === 't') capturing = false
        if (tag.local === 'si') {
          requireValue(
            strings.length < 500_000,
            'too_large',
            'Workbook contains too many shared strings.',
          )
          memory.text(value)
          // OOXML escapes XML-incompatible characters and any literal escape prefix.
          strings.push(
            value.replace(/_x([0-9a-fA-F]{4})_/g, (_, hex: string) =>
              String.fromCharCode(Number.parseInt(hex, 16)),
            ),
          )
        }
      },
      (text) => {
        if (!capturing) return
        value += text
        requireValue(
          value.length <= limits.cellUnits * 7,
          'too_large',
          'Workbook contains an oversized cell.',
        )
      },
    )
    return strings
  }

  async rows(
    path: string,
    name: string,
    strings: readonly string[],
    consume: (cells: (string | null)[], row: number) => void,
  ) {
    let row = 0
    let width = 0
    let cells: (string | null)[] = []
    let column = -1
    let value: string | null = null
    let valueSeen = false
    let capture = false
    await this.parse(
      path,
      'worksheet',
      xmlNS,
      (tag, parents) => {
        requireValue(
          tag.local !== 'f',
          'unsafe_workbook',
          'The ERP viewer accepts original formula-free exports.',
          name,
        )
        if (tag.local === 'row') {
          row++
          requireValue(
            tag.uri === xmlNS &&
              parents.join('/') === 'worksheet/sheetData' &&
              attr(tag, 'r') === String(row),
            'invalid_schema',
            'Unexpected worksheet row number.',
            name,
          )
          cells = []
          column = -1
        } else if (tag.local === 'c') {
          const ref = /^([A-Z]{1,2})([1-9]\d{0,6})$/.exec(attr(tag, 'r'))
          requireValue(
            ref &&
              ref[2] === String(row) &&
              tag.uri === xmlNS &&
              attr(tag, 't') === 's' &&
              parents.join('/') === 'worksheet/sheetData/row',
            'invalid_record',
            'Expected a text cell from the M12 exporter.',
            name,
          )
          let next = 0
          for (const c of ref[1]!) next = next * 26 + c.charCodeAt(0) - 64
          next--
          requireValue(
            next > column && next < 40 && (row === 1 || next < width),
            'invalid_schema',
            'Duplicate or out-of-range cell.',
            name,
          )
          column = next
          value = null
          valueSeen = false
        } else if (tag.local === 'v') {
          requireValue(
            !valueSeen && parents.join('/') === 'worksheet/sheetData/row/c',
            'invalid_record',
            'Unexpected cell value.',
            name,
          )
          capture = true
          valueSeen = true
          value = ''
        }
      },
      (tag) => {
        if (tag.local === 'v') capture = false
        if (tag.local === 'c') {
          requireValue(
            value !== null && /^(?:0|[1-9]\d{0,5})$/.test(value),
            'invalid_record',
            'Invalid shared string reference.',
            name,
          )
          const text = strings[Number(value)]
          requireValue(
            text !== undefined && text.length <= limits.cellUnits,
            'invalid_record',
            'Missing or oversized cell text.',
            name,
          )
          cells[column] = text
        }
        if (tag.local === 'row') {
          if (row === 1) width = cells.length
          this.rowBudget.row(row, width)
          consume(
            Array.from({ length: width }, (_, index) => cells[index] ?? null),
            row,
          )
        }
      },
      (text) => {
        if (capture) {
          value += text
          requireValue(
            value!.length <= 6,
            'invalid_record',
            'Invalid shared string index.',
            name,
          )
        }
      },
    )
    requireValue(
      row > 0 && width > 0,
      'invalid_schema',
      'Worksheet has no header.',
      name,
    )
  }
}

function header(
  cells: (string | null)[],
  expected: readonly string[],
  name: string,
) {
  requireValue(
    cells.length === expected.length &&
      cells.every((value, i) => value === expected[i]),
    'invalid_schema',
    'Worksheet columns do not match the exporter contract.',
    name,
  )
}

export async function readWorkbook(file: Blob): Promise<SourceData> {
  const zip = new ZipReader(new BlobReader(file), {
    useWebWorkers: false,
    checkCrc32: true,
    checkLocalDirectory: true,
  })
  try {
    const book = new Workbook()
    await book.index(zip)
    const sheets = await book.sheets()
    const strings = await book.strings()
    const rows = (
      name: string,
      consume: (cells: (string | null)[], row: number) => void,
    ) => {
      const path = sheets.get(name)
      requireValue(
        path,
        'invalid_schema',
        'A required ERP worksheet is missing.',
        name,
      )
      return book.rows(path, name, strings, consume)
    }
    const keys = new Map<string, string>()
    await rows('Metadata', (cells, row) => {
      if (row === 1) return header(cells, ['Key', 'Value'], 'Metadata')
      const [key, value] = cells
      requireValue(
        key && value && keys.size < 6 && !keys.has(key),
        'invalid_schema',
        'Invalid workbook metadata.',
        'Metadata',
      )
      keys.set(key, value)
    })
    const schemaVersion = Number(keys.get('schemaVersion'))
    requireValue(
      isSupportedSchema(schemaVersion) &&
        keys.get('schemaVersion') === String(schemaVersion) &&
        keys.get('exportFormatVersion') ===
          String(supportedContracts[schemaVersion].workbookVersion),
      'unsupported_version',
      'This viewer opens ERP workbook format 2 (schema 12) and format 3 (schema 22). Export a fresh workbook from a supported ERP version.',
    )
    const workbookVersion = supportedContracts[schemaVersion].workbookVersion
    const active = tablesFor(schemaVersion)
    requireValue(
      sheets.size === active.length + reports.length + 2,
      'invalid_schema',
      'The worksheets do not match this version of the ERP workbook.',
    )
    const databaseId = keys.get('databaseId')
    const generatedAtUtc = keys.get('generatedAtUtc')
    requireValue(
      databaseId &&
        uuid.test(databaseId) &&
        generatedAtUtc &&
        utcTimestamp(generatedAtUtc),
      'invalid_record',
      'Invalid export origin or timestamp.',
      'Metadata',
    )
    const revision = integer(keys.get('dataRevision') ?? '', 'Metadata')
    const restoreGeneration = integer(
      keys.get('restoreGeneration') ?? '',
      'Metadata',
    )
    requireValue(
      revision >= 0n &&
        restoreGeneration >= 0n &&
        restoreGeneration <= 4_294_967_295n,
      'invalid_record',
      'Invalid revision or restore generation.',
      'Metadata',
    )

    const longBudget = new ImportBudget()
    const raw = new Map<Table, (string | null)[][]>()
    const tableBySheet = new Map<string, Table>(
      active.map((name) => [contract[name].sheet, name]),
    )
    for (const table of active) {
      const name = contract[table].sheet
      const data: (string | null)[][] = []
      await rows(name, (cells, row) => {
        if (row === 1)
          header(
            cells,
            contract[table].columns.map(([column]) => column),
            name,
          )
        else data.push(cells)
      })
      raw.set(table, data)
    }

    let pending:
      | {
          table: Table
          row: number
          column: number
          parts: string[]
          length: number
        }
      | undefined
    const finish = () => {
      if (!pending) return
      const { table, row, column, parts, length } = pending
      requireValue(
        length > limits.cellUnits,
        'invalid_record',
        'Long Text entry is missing one or more parts.',
        'Long Text',
      )
      raw.get(table)![row]![column] = parts.join('')
    }
    await rows('Long Text', (cells, row) => {
      if (row === 1)
        return header(
          cells,
          ['Sheet', 'Excel row', 'Column', 'Part', 'Text'],
          'Long Text',
        )
      const [sheet, excelRow, field, part, text] = cells
      const table = tableBySheet.get(sheet ?? '')
      requireValue(
        table &&
          excelRow &&
          /^\d{1,6}$/.test(excelRow) &&
          part &&
          /^\d{1,4}$/.test(part) &&
          text,
        'invalid_record',
        'Invalid long text reference.',
        'Long Text',
      )
      const targetRow = Number(excelRow) - 2
      const column = contract[table].columns.findIndex(
        ([name, kind]) => name === field && kind === 'TEXT',
      )
      const n = Number(part)
      if (n === 1) {
        finish()
        requireValue(
          column >= 0 &&
            raw.get(table)?.[targetRow]?.[column] === overflowMarker,
          'invalid_record',
          'Long Text entry has no matching source cell.',
          'Long Text',
        )
        pending = { table, row: targetRow, column, parts: [], length: 0 }
      }
      requireValue(
        pending &&
          pending.table === table &&
          pending.row === targetRow &&
          pending.column === column &&
          n === pending.parts.length + 1,
        'invalid_record',
        'Long Text parts must be contiguous and ordered.',
        'Long Text',
      )
      longBudget.text(text, 'Long Text')
      pending.parts.push(text)
      pending.length += text.length
      requireValue(
        pending.length <= limits.retainedTextUnits,
        'too_large',
        'Long Text field exceeds the import budget.',
        'Long Text',
      )
    })
    finish()
    for (const name of reports) {
      await rows(name, (cells, row) => {
        if (row === 1)
          requireValue(
            cells.every(Boolean),
            'invalid_schema',
            'Report sheet is missing a column header.',
            name,
          )
      })
    }
    const budget = new ImportBudget()
    const data = Object.fromEntries(
      tables.map((table) => {
        const values = raw.get(table) ?? []
        raw.delete(table)
        return [
          table,
          values.map((row, index) => rawRow(table, row, index + 1, budget)),
        ]
      }),
    ) as Parameters<typeof validateLinks>[0]
    const records = validateLinks(data, revision)
    await validateWorkbookRows(records)
    return {
      metadata: {
        source: 'xlsx',
        schemaVersion,
        exportFormatVersion: workbookVersion,
        revision,
        databaseId,
        restoreGeneration,
        generatedAtUtc,
        warnings: [
          `Excel format ${workbookVersion} does not embed product photographs.`,
        ],
      },
      records,
      photos: new Map(),
    }
  } finally {
    await zip.close()
  }
}
