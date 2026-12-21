import { invoke } from '@tauri-apps/api/core'

import type { RealisedMargin } from './accounting'
import type { CalendarDates } from './database'
import type { Posting, Source } from './opening-inventory'
import type { Department } from './production'

export type WageDepartment = Department | 'packing'
export type WagePeriod = { fromDate?: string; throughDate?: string }
export type CoveredPeriod = Required<WagePeriod>
export type PaymentDetails = {
  amount: string
  paymentType: 'ordinary' | 'partial' | 'advance'
  notes?: string | null
  coveredPeriod?: CoveredPeriod | null
}

type Correction = { eventId: string; expectedRevision: string; reason: string }
export type CoverageSelection =
  | { mode: 'records'; eventIds: string[] }
  | { mode: 'period'; period: CoveredPeriod }

export type WageDraft = {
  businessDate: string
  change:
    | {
        operation: 'payment'
        department: WageDepartment
        payment: PaymentDetails
      }
    | ({ operation: 'correctPayment'; payment: PaymentDetails } & Correction)
    | ({ operation: 'reversePayment' } & Correction)
    | {
        operation: 'settle'
        department: Department
        selection: CoverageSelection
        paymentId?: string | null
      }
}

export type WageWrite = {
  requestId: string
  expectedDataRevision: string
  confirmed: boolean
  allowBackdate?: boolean
  draft: WageDraft
}

export type PaymentHistoryRow = PaymentVersion & { settlementCount: number }

export type PaymentVersion = {
  source: Source
  dates: CalendarDates
  department: WageDepartment
  payment: PaymentDetails
  reversed: boolean
}

export type SettlementSummary = { source: Source; dates: CalendarDates }

export type SettlementWarning = {
  settlement: SettlementSummary
  coveredPairs: string
  coveredProductionDate: CalendarDates
}

export type ProductionWageRow = {
  source: Source
  dates: CalendarDates
  pairs: string
  current: boolean
  settlement: SettlementSummary | null
}

type PaymentRecord = {
  current: PaymentVersion
  history: PaymentVersion[]
  settlements: SettlementSummary[]
}

type SettlementRecord = {
  settlement: SettlementSummary
  department: Department
  linkedPayment: PaymentVersion | null
  production: ProductionWageRow[]
}

export type WagePreview = {
  dataRevision: string
  dates: CalendarDates
  effect:
    | {
        kind: 'payment'
        department: WageDepartment
        previous: PaymentVersion | null
        replacement: PaymentDetails | null
      }
    | {
        kind: 'settlement'
        department: Department
        payment: PaymentVersion | null
        production: ProductionWageRow[]
        totalPairs: string
      }
}

type DepartmentSummary = {
  dataRevision: string
  totalPairs: string
  settledPairs: string
  unsettledPairs: string
  unsettledDays: number
  actualPayments: string
  production: ProductionWageRow[]
}

export type FinancialSummary = {
  payments: Record<WageDepartment, string>
  salesBasedEstimatedGrossMargin: string
  unknownReturnCostPairs: string
  realisedEstimatedGrossMargin: RealisedMargin
  realisedEstimatedGrossMarginLessPacking: RealisedMargin
}

export type PeriodQuery<T> = { department: T; period: WagePeriod }

export const wages = {
  preview: (input: WageDraft) => invoke<WagePreview>('preview_wage', { input }),
  write: (input: WageWrite) => invoke<Posting>('write_wage', { input }),
  paymentHistory: (input: PeriodQuery<WageDepartment>) =>
    invoke<PaymentHistoryRow[]>('wage_payment_history', { input }),
  paymentRecord: (input: string) =>
    invoke<PaymentRecord>('wage_payment_record', { input }),
  settlementHistory: (input: PeriodQuery<Department>) =>
    invoke<SettlementSummary[]>('wage_settlement_history', { input }),
  settlementRecord: (input: string) =>
    invoke<SettlementRecord>('wage_settlement_record', { input }),
  departmentSummary: (input: PeriodQuery<Department>) =>
    invoke<DepartmentSummary>('wage_department_summary', { input }),
  financialSummary: (input: WagePeriod) =>
    invoke<FinancialSummary>('wage_financial_summary', { input }),
}
