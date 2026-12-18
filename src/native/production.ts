import { invoke } from '@tauri-apps/api/core'

import type {
  Posting,
  Source,
  StockItem,
  StockQuantity,
} from './opening-inventory'

import type { SettlementSummary, SettlementWarning } from './wages'

export type Department = 'shoe' | 'upper'

export type ProductionLine = {
  articleId: string
  colourId: string
  pairs: string
}

type Correction = {
  eventId: string
  expectedRevision: string
  reason: string
}

type LineInput = { totalPairs?: string | null; lines: ProductionLine[] }

export type ProductionDraft = {
  department: Department
  businessDate: string
  change:
    | ({ operation: 'post' } & LineInput)
    | ({ operation: 'edit' } & Correction & LineInput)
    | ({ operation: 'void' } & Correction)
}

export type ProductionWrite = {
  requestId: string
  expectedDataRevision: string
  allowBackdate?: boolean
  allowCartonShortage?: boolean
  confirmSettledCorrection?: boolean
  draft: ProductionDraft
}

export type ProductionPreview = {
  dataRevision: string
  totalPairs: string
  stock: ProductionImpact | null
  settlementWarning?: SettlementWarning | null
}

export type StockMovementChange = {
  item: StockItem
  eventId: string
  reference: string
  businessDate: string
  before: StockQuantity
  after: StockQuantity
}

export type ProductionImpact = {
  movements: StockMovementChange[]
  balances: {
    item: StockItem
    before: StockQuantity
    after: StockQuantity
    belowMinimum: boolean
  }[]
  shortages: {
    materialId: string
    reference: string
    businessDate: string
    cartonsUsed: string
    resultingQuantity: string
  }[]
}

export type ProductionQuery = {
  department: Department
  fromDate?: string
  throughDate?: string
  articleId?: string
  colourId?: string
  eventId?: string
  includeHistory?: boolean
}

type RecordedLine = ProductionLine & {
  packing: { pairsPerCarton: number; cartonMaterialId: string }
}

export type ProductionRecord = {
  source: Source
  businessDateBs: string
  action: 'post' | 'edit' | 'void'
  effective: boolean
  totalPairs: string
  matchingPairs: string
  shortageConfirmed: boolean
  lines: RecordedLine[]
  settlement?: SettlementSummary | null
}

export type ProductionHistory = {
  totalPairs: string
  unsettledPairs?: string
  records: ProductionRecord[]
}

export const production = {
  preview: (input: ProductionDraft) =>
    invoke<ProductionPreview>('preview_production', { input }),
  write: (input: ProductionWrite) =>
    invoke<Posting>('write_production', { input }),
  history: (input: ProductionQuery) =>
    invoke<ProductionHistory>('production_history', { input }),
}
