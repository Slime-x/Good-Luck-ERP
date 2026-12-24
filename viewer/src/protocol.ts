import type { ReportPage, ReportQuery } from './report-query'
import type { Period } from './calendar'
import type { Metadata } from './model'
import type { ReportTotals } from './reporting'
import type { ImportIssue } from './validation'

export interface LoadedDataset {
  readonly metadata: Metadata
  readonly totals: ReportTotals
}
export interface StockAlert {
  readonly id: string
  readonly kind: 'Finished' | 'Material'
  readonly name: string
  readonly quantity: bigint
  readonly unit: string
  readonly minimum: bigint | null
}

export interface AlertPage {
  readonly rows: readonly StockAlert[]
  readonly count: number
}

export type WorkerRequest =
  | {
      readonly kind: 'report'
      readonly id: number
      readonly query: ReportQuery
    }
  | { readonly kind: 'import'; readonly file: File }
  | {
      readonly kind: 'alerts'
      readonly id: number
      readonly search: string
      readonly page: number
    }
  | { readonly kind: 'summary'; readonly id: number; readonly period: Period }
export type WorkerReply =
  | {
      readonly kind: 'report'
      readonly id: number
      readonly result: ReportPage
    }
  | { readonly kind: 'alerts'; readonly id: number; readonly page: AlertPage }
  | { readonly kind: 'loaded'; readonly data: LoadedDataset }
  | {
      readonly kind: 'summary'
      readonly id: number
      readonly totals: ReportTotals
    }
  | {
      readonly kind: 'error'
      readonly issue: ImportIssue
      readonly id?: number
    }
