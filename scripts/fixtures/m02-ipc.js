import { checkMasterIpc } from './m03a-ipc.js'
import { checkOpeningInventoryIpc } from './m04a-ipc.js'
import { checkProductionIpc } from './m05a-ipc.js'

const invoke = (command, args) =>
  window.__TAURI_INTERNALS__.invoke(command, args)
const result = document.querySelector('#result')
const check = (condition, message) => {
  if (!condition) throw new Error(message)
}
async function rejects(command, args, code) {
  try {
    await invoke(command, args)
  } catch (error) {
    if (code) check(error?.code === code, `Expected ${code} from ${command}`)
    return error
  }
  throw new Error(`Unexpected success from ${command}`)
}

try {
  const status = await invoke('database_status')
  check(
    status.schemaVersion === 12 &&
      status.dataRevision === '0' &&
      status.firstDate.bs === '2063-01-01' &&
      status.firstDate.ad === '2006-04-14' &&
      status.lastDate.bs === '2083-12-30',
    'Unexpected initial database status',
  )
  const date = await invoke('convert_date', {
    input: { calendar: 'bs', date: '2083-04-01' },
  })
  check(date.ad === '2026-07-17', 'Incorrect fiscal boundary')
  const leapDate = await invoke('convert_date', {
    input: { calendar: 'ad', date: '2008-02-29' },
  })
  check(leapDate.bs === '2064-11-17', 'Incorrect historical leap-day mapping')
  const rangeError = await rejects(
    'convert_date',
    { input: { calendar: 'bs', date: '2100-01-01' } },
    'dateOutOfRange',
  )
  for (const detail of [
    '2063-01-01',
    '2083-12-30',
    '2006-04-14',
    '2027-04-13',
    'ERP release',
  ]) {
    check(
      rangeError.message.includes(detail),
      'Missing actionable range detail',
    )
  }
  await rejects(
    'convert_date',
    { input: { calendar: 'bs', date: '2083-08-30' } },
    'invalidInput',
  )
  await rejects('convert_date', {
    input: { calendar: 'bs', date: '2083-04-01', extra: true },
  })

  const initial = await invoke('get_fiscal_policy')
  check(
    initial.version === '1' &&
      initial.startMonth === 4 &&
      initial.startDay === 1,
    'Unexpected default fiscal policy',
  )
  const input = {
    requestId: 'a0c0f496-e409-464b-9350-bc9f2e7bc658',
    expectedVersion: '1',
    startMonth: 5,
    startDay: 1,
  }
  const write = await invoke('set_fiscal_policy', { input })
  check(
    write.dataRevision === '1' && write.policyVersion === '2',
    'Unexpected committed fiscal policy',
  )
  const retry = await invoke('set_fiscal_policy', { input })
  check(retry.dataRevision === write.dataRevision, 'Duplicate write on retry')
  await rejects(
    'set_fiscal_policy',
    { input: { ...input, startMonth: 6 } },
    'requestConflict',
  )
  const snapshot = await invoke('create_database_snapshot')
  check(
    snapshot.dataRevision === '1' &&
      /^erp-v0012-r1-[a-f0-9-]{36}\.sqlite3$/.test(snapshot.name),
    'Unexpected snapshot metadata',
  )
  await rejects('restore_snapshot', { name: snapshot.name })
  await rejects('execute_sql', { sql: 'SELECT 1' })
  await checkMasterIpc(invoke, check, rejects)
  await checkOpeningInventoryIpc(invoke, check, rejects)
  await checkProductionIpc(invoke, check, rejects)
  result.textContent = 'Database IPC checks passed'
} catch (error) {
  result.textContent = `Database IPC check failed: ${error?.message ?? error}`
}
