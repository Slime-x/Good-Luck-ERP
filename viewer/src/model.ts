import {
  contract,
  legacyTableCount,
  supportedContracts,
} from './contract.generated'
import {
  ImportBudget,
  integer,
  isoDate,
  requireValue,
  utcTimestamp,
  uuid,
} from './validation'

export type Table = keyof typeof contract
export const tables = Object.keys(contract) as Table[]
export type SupportedSchema = keyof typeof supportedContracts
export const isSupportedSchema = (schema: number): schema is SupportedSchema =>
  Object.hasOwn(supportedContracts, schema)
export const tablesFor = (schema: SupportedSchema) =>
  schema === 12 ? tables.slice(0, legacyTableCount) : tables
type Column<T extends Table> = (typeof contract)[T]['columns'][number]
type Value = string | bigint | null
export type Row<T extends Table> = {
  readonly [C in Column<T> as C[0]]:
    | (C[1] extends 'INTEGER' ? bigint : string)
    | (C[2] extends true ? null : never)
}
export type Records = { readonly [T in Table]: readonly Row<T>[] }

export interface Metadata {
  readonly source: 'xlsx' | 'sqlite'
  readonly schemaVersion: number
  readonly exportFormatVersion: number | null
  readonly revision: bigint
  readonly databaseId: string | null
  readonly restoreGeneration: bigint | null
  readonly generatedAtUtc: string | null
  readonly warnings: readonly string[]
}

export interface SourceData {
  readonly metadata: Metadata
  readonly records: Records
  readonly photos: ReadonlyMap<string, Uint8Array>
}

export function rawRow(
  table: Table,
  values: readonly (string | null)[],
  number: number,
  budget: ImportBudget,
) {
  budget.row(number, values.length)
  const row: Record<string, Value> = {}
  const location = `${contract[table].sheet}, row ${number + 1}`
  requireValue(
    values.length === contract[table].columns.length,
    'invalid_schema',
    'Unexpected columns.',
    location,
  )
  for (const [position, [name, kind, nullable]] of contract[
    table
  ].columns.entries()) {
    const value = values[position] ?? null
    if (value === null || (value === '' && nullable)) {
      requireValue(
        nullable,
        'invalid_record',
        `Missing required field ${name}.`,
        location,
      )
      row[name] = null
    } else if (kind === 'INTEGER') {
      row[name] = integer(value, location)
    } else {
      budget.text(value, location)
      if (
        name === 'id' ||
        name.endsWith('_id') ||
        (table === 'customers' && name === 'pan')
      ) {
        const pattern = name === 'pan' ? /^\d{9}$/ : uuid
        requireValue(
          pattern.test(value),
          'invalid_record',
          `Invalid identifier in ${name}.`,
          location,
        )
      }
      if (name === 'business_date' || name === 'initial_business_date') {
        requireValue(
          isoDate(value),
          'invalid_record',
          `Invalid business date in ${name}.`,
          location,
        )
      }
      if (name.endsWith('_at_utc')) {
        requireValue(
          utcTimestamp(value),
          'invalid_record',
          `Invalid UTC timestamp in ${name}.`,
          location,
        )
      }
      row[name] = value
    }
  }
  return row
}

const keyOf = (row: Record<string, Value>, fields: readonly string[]) => {
  const values = fields.map((field) => row[field])
  return values.includes(null)
    ? null
    : JSON.stringify(values, (_, value) =>
        typeof value === 'bigint' ? value.toString() : value,
      )
}

export function validateLinks(
  data: Record<Table, Record<string, Value>[]>,
  revision: bigint,
): Records {
  const keys = new Map<string, Set<string>>()
  const audit = new Set(data.audit_log.map((row) => row.revision))
  requireValue(
    BigInt(audit.size) === revision,
    'invalid_record',
    'Audit history does not match the dataset revision.',
    'Audit',
  )
  for (const table of tables) {
    for (const row of data[table]) {
      for (const [field, value] of Object.entries(row)) {
        if (
          (field === 'revision' || field.endsWith('_revision')) &&
          typeof value === 'bigint'
        ) {
          requireValue(
            value > 0n && value <= revision && audit.has(value),
            'invalid_record',
            `Unknown revision in ${field}.`,
            contract[table].sheet,
          )
        }
      }
    }
    for (const [parent, fields] of contract[table].links) {
      const referenced = fields.map((pair) => pair[1])
      const indexKey = `${parent}.${referenced.join(',')}`
      let allowed = keys.get(indexKey)
      if (!allowed) {
        allowed = new Set(
          data[parent]
            .map((row) => keyOf(row, referenced))
            .filter((key) => key !== null),
        )
        keys.set(indexKey, allowed)
      }
      const locals = fields.map((pair) => pair[0])
      for (const row of data[table]) {
        const key = keyOf(row, locals)
        requireValue(
          key === null || allowed.has(key),
          'invalid_record',
          `Unrecognized record in ${locals.join(', ')}.`,
          contract[table].sheet,
        )
      }
    }
  }
  // Table schemas are the source of the static row types above and the decoder checks each column.
  return data as unknown as Records
}
