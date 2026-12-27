import { invoke } from '@tauri-apps/api/core'

export type CalendarDates = { ad: string; bs: string }

export type CalendarCoverage = {
  version: string
  firstDate: CalendarDates
  lastDate: CalendarDates
  nepalDate: string
  daysRemaining: number
  state: 'current' | 'expiring' | 'expired'
}

export type DatabaseStatus = {
  schemaVersion: number
  dataRevision: string
  sqliteVersion: string
  firstDate: CalendarDates
  lastDate: CalendarDates
}

export type FiscalPolicy = {
  version: string
  startMonth: number
  startDay: number
}

export type FiscalPolicyChange = {
  requestId: string
  expectedVersion: string
  startMonth: number
  startDay: number
}

export type DatabaseSnapshot = {
  name: string
  schemaVersion: number
  dataRevision: string
}

export const database = {
  status: () => invoke<DatabaseStatus>('database_status'),
  calendarCoverage: () => invoke<CalendarCoverage>('calendar_coverage'),
  convertDate: (calendar: 'ad' | 'bs', date: string) =>
    invoke<CalendarDates>('convert_date', { input: { calendar, date } }),
  fiscalPolicy: () => invoke<FiscalPolicy>('get_fiscal_policy'),
  changeFiscalPolicy: (input: FiscalPolicyChange) =>
    invoke<{ dataRevision: string; policyVersion: string }>(
      'set_fiscal_policy',
      { input },
    ),
  snapshot: () => invoke<DatabaseSnapshot>('create_database_snapshot'),
}

export function storageErrorMessage(error: unknown): string {
  if (
    typeof error === 'object' &&
    error !== null &&
    'code' in error &&
    typeof error.code === 'string' &&
    'message' in error &&
    typeof error.message === 'string'
  ) {
    return error.message
  }
  return 'The desktop app could not connect to its local database.'
}
