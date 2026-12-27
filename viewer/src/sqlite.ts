import init, {
  type Database,
  type Sqlite3Static,
} from '@sqlite.org/sqlite-wasm'
import { contract, supportedContracts } from './contract.generated'
import {
  rawRow,
  tables,
  tablesFor,
  isSupportedSchema,
  validateLinks,
  type Records,
  type SourceData,
} from './model'
import {
  ImportBudget,
  ImportError,
  integer,
  limits,
  requireValue,
  uuid,
} from './validation'

const applicationId = 0x474c4645
const magic = new TextEncoder().encode('SQLite format 3\0')
let module: Promise<Sqlite3Static> | undefined

function memoryEngine() {
  // This bootstrap setting belongs to the pinned upstream module. Check that
  // no persistent browser VFS is registered before passing it imported bytes.
  const scope = globalThis as typeof globalThis & { sqlite3ApiConfig?: object }
  scope.sqlite3ApiConfig = {
    disable: {
      vfs: {
        kvvfs: true,
        opfs: true,
        'opfs-vfs': true,
        'opfs-sahpool': true,
        'opfs-wl': true,
      },
    },
  }
  return init()
    .then((engine) => {
      for (const name of ['opfs', 'opfs-sahpool', 'opfs-wl']) {
        if (engine.capi.sqlite3_vfs_find(name))
          throw new Error('Unexpected persistent VFS')
      }
      return engine
    })
    .finally(() => {
      delete scope.sqlite3ApiConfig
    })
}

async function openDatabase() {
  let runtime: Sqlite3Static
  try {
    runtime = await (module ??= memoryEngine())
  } catch {
    throw new ImportError(
      'unavailable',
      'The local SQLite engine could not start. Reload the viewer over HTTPS or localhost.',
    )
  }
  const { capi } = runtime
  const db = new runtime.oo1.DB(':memory:', 'c')
  try {
    for (const setting of [
      capi.SQLITE_DBCONFIG_ENABLE_LOAD_EXTENSION,
      capi.SQLITE_DBCONFIG_TRUSTED_SCHEMA,
      capi.SQLITE_DBCONFIG_ENABLE_TRIGGER,
      capi.SQLITE_DBCONFIG_ENABLE_VIEW,
      capi.SQLITE_DBCONFIG_ENABLE_ATTACH_CREATE,
      capi.SQLITE_DBCONFIG_ENABLE_ATTACH_WRITE,
    ] as const) {
      db.checkRc(capi.sqlite3_db_config(db.pointer!, setting, 0))
    }
    db.checkRc(
      capi.sqlite3_db_config(db.pointer!, capi.SQLITE_DBCONFIG_DEFENSIVE, 1),
    )
    capi.sqlite3_limit(db.pointer!, capi.SQLITE_LIMIT_ATTACHED, 0)
    capi.sqlite3_limit(
      db.pointer!,
      capi.SQLITE_LIMIT_LENGTH,
      limits.retainedTextUnits,
    )
    db.exec('PRAGMA temp_store = MEMORY')
    return { db, runtime }
  } catch {
    db.close()
    throw new ImportError(
      'unavailable',
      'The SQLite engine could not enable import protections.',
    )
  }
}

function fixedQueries(db: Database, runtime: Sqlite3Static) {
  const capi = runtime.capi
  const pragmas = new Set([
    'application_id',
    'user_version',
    'quick_check',
    'foreign_key_check',
  ])
  db.exec('PRAGMA query_only = ON')
  db.checkRc(
    capi.sqlite3_set_authorizer(
      db.pointer!,
      (_unused, action, first) => {
        if (
          action === capi.SQLITE_READ ||
          action === capi.SQLITE_SELECT ||
          action === capi.SQLITE_FUNCTION
        ) {
          return capi.SQLITE_OK
        }
        return action === capi.SQLITE_PRAGMA &&
          typeof first === 'string' &&
          pragmas.has(first)
          ? capi.SQLITE_OK
          : capi.SQLITE_DENY
      },
      0,
    ),
  )
}

function validateHeader(bytes: Uint8Array) {
  requireValue(
    bytes.length >= 512 && magic.every((byte, index) => bytes[index] === byte),
    'corrupt_file',
    'Select a complete standalone SQLite snapshot from the ERP.',
  )
  const header = new DataView(bytes.buffer, bytes.byteOffset, 100)
  const pageSize = header.getUint16(16) === 1 ? 65_536 : header.getUint16(16)
  requireValue(
    bytes[18] === 1 && bytes[19] === 1,
    'unsupported_file',
    'This database uses WAL mode. Choose a SQLite transfer snapshot created in Data & backups.',
  )
  requireValue(
    pageSize >= 512 &&
      pageSize <= 65_536 &&
      (pageSize & (pageSize - 1)) === 0 &&
      header.getUint32(28) * pageSize === bytes.length,
    'corrupt_file',
    'SQLite page count does not match the file size.',
  )
}

export async function readSnapshot(file: Blob): Promise<SourceData> {
  const bytes = new Uint8Array(await file.arrayBuffer())
  validateHeader(bytes)
  const { db, runtime } = await openDatabase()
  const { capi, wasm } = runtime
  try {
    const address = capi.sqlite3_malloc(bytes.length)
    requireValue(
      address !== 0,
      'too_large',
      'There is insufficient memory for this transfer snapshot.',
    )
    wasm.heap8u().set(bytes, Number(address))
    // SQLite owns the allocated buffer on success and on deserialize failure.
    db.checkRc(
      capi.sqlite3_deserialize(
        db.pointer!,
        'main',
        address,
        bytes.length,
        bytes.length,
        capi.SQLITE_DESERIALIZE_FREEONCLOSE | capi.SQLITE_DESERIALIZE_READONLY,
      ),
    )
    fixedQueries(db, runtime)
    requireValue(
      Number(db.selectValue('PRAGMA application_id')) === applicationId,
      'unsupported_file',
      'This SQLite file was created by another application.',
    )
    const schemaVersion = Number(db.selectValue('PRAGMA user_version'))
    requireValue(
      isSupportedSchema(schemaVersion),
      'unsupported_version',
      'This viewer opens ERP SQLite transfer snapshots using schema 12 or 22. Create a fresh snapshot from a supported ERP version.',
    )
    const { catalogDigest, catalogEntries } = supportedContracts[schemaVersion]
    const definition = db.selectArrays(
      `SELECT type, name, tbl_name, sql FROM sqlite_schema ORDER BY type, name LIMIT ${catalogEntries + 1}`,
    )
    const digest = await crypto.subtle.digest(
      'SHA-256',
      new TextEncoder().encode(JSON.stringify(definition)),
    )
    const hex = Array.from(new Uint8Array(digest), (byte) =>
      byte.toString(16).padStart(2, '0'),
    ).join('')
    requireValue(
      definition.length === catalogEntries && hex === catalogDigest,
      'invalid_schema',
      `The SQLite structure differs from ERP schema ${schemaVersion}. Export a new transfer snapshot.`,
    )
    const checks = db.selectValues('PRAGMA quick_check(1)')
    requireValue(
      checks.length === 1 && checks[0] === 'ok',
      'corrupt_file',
      'SQLite integrity check failed. Export a new transfer snapshot.',
    )
    // LIMIT bounds returned diagnostics even for heavily damaged foreign keys.
    requireValue(
      db.selectValue('SELECT 1 FROM pragma_foreign_key_check LIMIT 1') ===
        undefined,
      'invalid_record',
      'The snapshot contains invalid record references. Export a new transfer snapshot.',
    )
    const state = db.selectArrays(
      'SELECT CAST(revision AS TEXT) FROM data_state WHERE singleton = 1 LIMIT 2',
    )
    const revision = integer(String(state[0]?.[0] ?? ''), 'data_state')
    requireValue(
      state.length === 1 && revision >= 0n,
      'invalid_record',
      'Invalid dataset revision.',
      'data_state',
    )

    const budget = new ImportBudget()
    const active = new Set(tablesFor(schemaVersion))
    const data = Object.fromEntries(
      tables.map((table) => {
        if (!active.has(table)) return [table, []]
        const fields = contract[table].columns.map(([name, type]) => {
          const field =
            name === 'posted_at_utc' && table === 'audit_log'
              ? 'w.posted_at_utc'
              : `t."${name}"`
          // CAST avoids both JS number coercion and dependency-specific integer return modes.
          return type === 'INTEGER' ? `CAST(${field} AS TEXT)` : field
        })
        const from =
          table === 'audit_log'
            ? 'audit_log AS t JOIN write_requests AS w USING (revision)'
            : `"${table}" AS t`
        const count = Number(db.selectValue(`SELECT count(*) FROM ${from}`))
        requireValue(
          count <= limits.rowsPerSheet,
          'too_large',
          'The snapshot exceeds the viewer row limit.',
          table,
        )
        const rows: ReturnType<typeof rawRow>[] = []
        db.exec({
          sql: `SELECT ${fields.join(',')} FROM ${from} ORDER BY t.rowid`,
          rowMode: 'array',
          callback: (row) => {
            requireValue(
              row.every((cell) => cell === null || typeof cell === 'string'),
              'invalid_record',
              'Unexpected SQLite value type.',
              table,
            )
            rows.push(
              rawRow(table, row as (string | null)[], rows.length + 1, budget),
            )
          },
        })
        return [table, rows]
      }),
    ) as Parameters<typeof validateLinks>[0]
    const records = validateLinks(data, revision)
    const quota = Number(
      db.selectValue('SELECT coalesce(sum(length(png)), 0) FROM master_photos'),
    )
    requireValue(
      quota <= limits.photoBytes,
      'too_large',
      'The snapshot exceeds the 8 MiB viewer photograph budget.',
    )
    const photos = new Map<string, Uint8Array>()
    for (const [id, png] of db.selectArrays(
      'SELECT id, png FROM master_photos',
    )) {
      requireValue(
        typeof id === 'string' &&
          uuid.test(id) &&
          png instanceof Uint8Array &&
          png.length >= 33 &&
          [137, 80, 78, 71, 13, 10, 26, 10].every((byte, i) => png[i] === byte),
        'invalid_record',
        'The snapshot contains an invalid embedded PNG.',
        'master_photos',
      )
      const header = new DataView(png.buffer, png.byteOffset, png.length)
      const width = header.getUint32(16),
        height = header.getUint32(20)
      requireValue(
        width > 0 && height > 0 && width <= 4096 && height <= 4096,
        'invalid_record',
        'Embedded PNG dimensions are out of range.',
        'master_photos',
      )
      photos.set(id, png)
    }
    return {
      metadata: {
        source: 'sqlite',
        schemaVersion,
        exportFormatVersion: null,
        revision,
        databaseId: null,
        restoreGeneration: null,
        generatedAtUtc: null,
        warnings: [
          'SQLite transfer snapshots do not record the export time or restore generation.',
        ],
      },
      records,
      photos,
    }
  } finally {
    db.close()
  }
}

export async function validateWorkbookRows(records: Records) {
  // A fresh private database checks strict types, CHECK constraints, keys and generated fields
  // using desktop DDL baked into the application. Only parameter values come from the workbook.
  const { db } = await openDatabase()
  try {
    db.exec('PRAGMA foreign_keys = OFF; PRAGMA max_page_count = 16384; BEGIN')
    for (const table of tables) {
      const { columns, create, uniqueIndexes, sheet } = contract[table]
      db.exec(create)
      if (table === 'audit_log')
        db.exec('ALTER TABLE audit_log ADD COLUMN posted_at_utc TEXT NOT NULL')
      for (const index of uniqueIndexes) db.exec(index)
      const stored = columns
        .filter((column) => !column[3])
        .map((column) => column[0])
      const generated = columns
        .filter((column) => column[3])
        .map((column) => column[0])
      const returning =
        generated.length === 0
          ? ''
          : ` RETURNING ${generated.map((name) => `CAST("${name}" AS TEXT)`).join(',')}`
      const stmt = db.prepare(
        `INSERT INTO "${table}" (${stored.map((name) => `"${name}"`).join(',')}) VALUES (${stored.map(() => '?').join(',')})${returning}`,
      )
      try {
        for (const [i, value] of records[table].entries()) {
          const row = value as Record<string, string | bigint | null>
          try {
            stmt.bind(stored.map((name) => row[name] ?? null))
            stmt.step()
            for (const [idx, name] of generated.entries()) {
              if (String(row[name]) !== stmt.getString(idx))
                throw new Error('Invalid generated field')
            }
            stmt.reset(true)
          } catch {
            throw new ImportError(
              'invalid_record',
              'Record violates the ERP table schema. Export a fresh workbook.',
              `${sheet}, row ${i + 2}`,
            )
          }
        }
      } finally {
        stmt.finalize()
      }
    }
    db.exec('ROLLBACK')
  } finally {
    db.close()
  }
}
