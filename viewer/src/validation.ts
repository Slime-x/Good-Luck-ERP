export const limits = {
  fileBytes: 48 * 1024 * 1024,
  xmlBytes: 96 * 1024 * 1024,
  zipEntries: 84,
  rowsPerSheet: 125_000,
  totalRows: 250_000,
  totalCells: 2_500_000,
  retainedTextUnits: 24 * 1024 * 1024,
  cellUnits: 32_767,
  photoBytes: 8 * 1024 * 1024,
  importMs: 90_000,
} as const

export type IssueCode =
  | 'too_large'
  | 'unsupported_file'
  | 'unsupported_version'
  | 'corrupt_file'
  | 'invalid_schema'
  | 'invalid_record'
  | 'unsafe_workbook'
  | 'cancelled'
  | 'timed_out'
  | 'unavailable'

export interface ImportIssue {
  readonly code: IssueCode
  readonly message: string
  readonly location?: string
}

export class ImportError extends Error {
  readonly issue: ImportIssue

  constructor(code: IssueCode, message: string, location?: string) {
    super(message)
    this.issue = { code, message, location }
  }
}

export function requireValue(
  ok: unknown,
  code: IssueCode,
  message: string,
  location?: string,
): asserts ok {
  if (!ok) throw new ImportError(code, message, location)
}

export const i64Min = -(1n << 63n)
export const i64Max = (1n << 63n) - 1n
export const uuid = /^[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}$/

export function integer(value: string, location?: string): bigint {
  requireValue(
    /^(?:0|-?[1-9]\d{0,18})$/.test(value),
    'invalid_record',
    'Expected an exact signed SQLite integer. Export the file again from the ERP.',
    location,
  )
  const result = BigInt(value)
  requireValue(
    result >= i64Min && result <= i64Max,
    'invalid_record',
    'Integer exceeds SQLite range.',
    location,
  )
  return result
}

export function isoDate(value: string) {
  if (!/^\d{4}-\d{2}-\d{2}$/.test(value)) return false
  const millis = Date.parse(value)
  return (
    Number.isFinite(millis) &&
    new Date(millis).toISOString().slice(0, 10) === value
  )
}

export function utcTimestamp(value: string) {
  return (
    /^\d{4}-\d\d-\d\dT(?:[01]\d|2[0-3]):[0-5]\d:[0-5]\d(?:\.\d{1,9})?(?:Z|\+00:00)$/.test(
      value,
    ) && isoDate(value.slice(0, 10))
  )
}

export class ImportBudget {
  private rowCount = 0
  private cellCount = 0
  private textUnits = 0

  row(rowNumber: number, cells: number) {
    this.rowCount++
    this.cellCount += cells
    requireValue(
      rowNumber <= limits.rowsPerSheet &&
        this.rowCount <= limits.totalRows &&
        this.cellCount <= limits.totalCells,
      'too_large',
      'The import exceeds the viewer row limit. Use a smaller ERP dataset or the desktop ERP.',
    )
  }

  text(value: string, location?: string) {
    this.textUnits += value.length
    requireValue(
      this.textUnits <= limits.retainedTextUnits,
      'too_large',
      'The import exceeds the viewer text limit.',
      location,
    )
  }
}

export function asIssue(error: unknown): ImportIssue {
  return error instanceof ImportError
    ? error.issue
    : {
        code: 'corrupt_file',
        message:
          'This file could not be read. Create a fresh export in the desktop ERP.',
      }
}
