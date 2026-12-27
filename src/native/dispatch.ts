import { invoke } from '@tauri-apps/api/core'

import type { CalendarDates } from './database'
import type { Posting, Source } from './opening-inventory'
import type { StockMovementChange } from './production'
import type {
  AdvanceAmendment,
  BoundedReview,
  CartonShortage,
  DispatchShortage,
  ManualReplacement,
  MaterialShortage,
  Origin,
  ReviewedStock,
} from './historical'

// Quantities are whole pairs or cartons. Monetary strings are exact decimal NPR.
export type DispatchDraft = {
  businessDate: string
  customerId: string
  branchId?: string | null
  advanceOverride?: string | null
  lines: DispatchLine[]
}

export type DispatchLine = {
  articleId: string
  colourId: string
  cartons: string
  loosePairs: string
  sellingPriceOverride?: string | null
  estimatedCostOverride?: string | null
}

export type DispatchWrite = {
  requestId: string
  expectedDataRevision: string
  allowBackdate?: boolean
  allowArchivedStock?: boolean
  allowStockShortage?: boolean
  draft: DispatchDraft
}

export type DispatchTotals = {
  pairs: string
  revenue: string
  estimatedCost: string
  estimatedGrossMargin: string
}

export type DispatchLineSnapshot = {
  articleId: string
  colourId: string
  cartons: string
  loosePairs: string
  packing: { pairsPerCarton: number; cartonMaterialId: string }
  sellingPricePerPair: string
  estimatedCostPerPair: string
  priceSource: 'override' | 'customer' | 'catalogue'
  costSource: 'override' | 'colour' | 'catalogue'
  archived: boolean
  totals: DispatchTotals
}

export type DispatchStockBalance = {
  packedCartons: string
  unpackedPairs: string
  damagedPairs: string
  shortagePairs: string
  sellablePairs: string
}

export type DispatchStockImpact = {
  colourId: string
  requestedCartons: string
  requestedLoosePairs: string
  requestedPairs: string
  addedShortagePairs: string
  before: DispatchStockBalance
  after: DispatchStockBalance
  requiresShortageConfirmation: boolean
  archived: boolean
}

type DispatchDetails = {
  dates: CalendarDates
  customerId: string
  branchId: string | null
  lines: DispatchLineSnapshot[]
  totals: DispatchTotals
  estimatedMarginAtPosting: string | null
}

export type DispatchPreview = DispatchDetails & {
  dataRevision: string
  stock: DispatchStockImpact[]
  account: DispatchAccount
  resultingOutstanding: string
  appliedAdvance: string
  remainingAdvance: string
  advanceApplications: AdvanceApplication[]
}

export type AdvanceApplication = {
  receiptId: string
  receiptReference: string
  receiptDate: string
  cash: string
  realisedMargin: string
}

export type DispatchRecord = DispatchDetails & {
  source: Source
  effective?: boolean
  archivedStockConfirmed: boolean
  shortageConfirmed: boolean
  account: {
    allocatedCash: string
    waived: string
    outstanding: string
    estimatedRealisedMargin: string
    advanceApplications: AdvanceApplication[]
    advanceApplicationsAtPosting?: AdvanceApplication[] | null
  }
}

export type DispatchVoidStockPreview = {
  dataRevision: string
  dispatch: Source
  removedMovements: StockMovementChange[]
  stock: ReviewedStock
}

export type DispatchCancellationDraft = {
  dispatchId: string
  operation: 'void' | 'reverse'
  reason: string
  recalculateDispatchStock?: boolean
  manualReplacements?: ManualReplacement[]
  advanceAmendments?: AdvanceAmendment[]
}

export type DispatchCancellationPreview = {
  stock: DispatchVoidStockPreview
  reason: string
  originalPairs: string
  salesReduction: string
  estimatedCostReduction: string
  outstandingBefore: string
  outstandingAfter: string
  realisedMarginChange: string
  accounting?: BoundedReview
}

export type DispatchCancellationWrite = {
  requestId: string
  expectedDataRevision: string
  expectedDispatchRevision: string
  confirmed: boolean
  allowCartonShortage?: boolean
  draft: DispatchCancellationDraft
  accountingReview?: {
    origin: Origin
    review: number[]
    manualReceipts: string[]
    confirmAdvanceAmendments?: string[]
    cartonShortages: CartonShortage[]
    historicalDispatchShortages?: DispatchShortage[]
    manualMaterialShortages?: MaterialShortage[]
  }
}

export const dispatch = {
  customer: (customerId: string) =>
    invoke<CustomerDispatchView>('customer_dispatches', { customerId }),
  article: (articleId: string) =>
    invoke<ArticleDispatch[]>('article_dispatches', { articleId }),
  history: (input: DispatchRange) =>
    invoke<DispatchHistoryRow[]>('dispatch_history', { input }),
  pricing: (customerId: string, colourId: string) =>
    invoke<
      Pick<
        DispatchLineSnapshot,
        | 'sellingPricePerPair'
        | 'estimatedCostPerPair'
        | 'priceSource'
        | 'costSource'
      >
    >('dispatch_pricing', { input: { customerId, colourId } }),
  preview: (input: DispatchDraft) =>
    invoke<DispatchPreview>('preview_dispatch', { input }),
  write: (input: DispatchWrite) => invoke<Posting>('write_dispatch', { input }),
  record: (eventId: string) =>
    invoke<DispatchRecord>('dispatch_record', { eventId }),
  previewVoidStock: (eventId: string) =>
    invoke<DispatchVoidStockPreview>('preview_dispatch_void_stock', {
      eventId,
    }),
  previewCancellation: (input: DispatchCancellationDraft) =>
    invoke<DispatchCancellationPreview>('preview_dispatch_cancellation', {
      input,
    }),
  writeCancellation: (input: DispatchCancellationWrite) =>
    invoke<Posting>('write_dispatch_cancellation', { input }),
}

export type DispatchRange = { fromDate?: string; throughDate?: string }

export type DispatchSale = {
  eventId: string
  reference: string
  dates: CalendarDates
  customerId: string
  customerName: string
  branchName: string | null
  articleNumbers?: string
  effective?: boolean
  cartons: string
  loosePairs: string
  pairs: string
  revenue: string
}

export type DispatchHistoryRow = DispatchSale & {
  estimatedCost: string
  estimatedGrossMargin: string
}

type DispatchAccount = {
  openingDue: string
  openingAdvance: string
  availableAdvance: string
  openingOutstanding: string
  dispatchOutstanding: string
  dispatchDue: string
  outstanding: string
}

export type CustomerDispatchView = {
  account: DispatchAccount
  history: DispatchSale[]
}

export type ArticleDispatch = {
  eventId: string
  reference: string
  dates: CalendarDates
  customerId: string
  customerName: string
  effective?: boolean
  colours: { colourId: string; pairs: string }[]
}
