import { invoke } from '@tauri-apps/api/core'

import type { CalendarDates } from './database'
import type { DispatchLineSnapshot, DispatchRecord } from './dispatch'
import type { Posting, Source } from './opening-inventory'
import type { ProductionImpact } from './production'
import type {
  BoundedReview,
  CartonShortage,
  ManualReplacement,
  Origin,
} from './historical'

type Intake = {
  position: number
  packedCartons: string
  unpackedPairs: string
  damagedPairs: string
}

type ReturnEstimate = {
  requestedCredit: string
  sellableCostToReverse: string
  damagedCostToRetain: string
}

export type LinkedReturnDraft = {
  dispatchId: string
  customerId: string
  businessDate: string
  lines: (Intake & {
    priceOverride?: { creditPerPair: string; reason: string } | null
  })[]
}

export type LinkedReturnQuote = ReturnEstimate & {
  dataRevision: string
  dispatch: Source
  customerId: string
  dates: CalendarDates
  currentDispatchAccount: DispatchRecord['account']
  lines: (Intake &
    ReturnEstimate & {
      original: DispatchLineSnapshot
      totalPairs: string
      previouslyReturnedPairs: string
      remainingPairsAfter: string
      creditPerPair: string
      overrideReason: string | null
    })[]
}

export const quoteLinkedReturn = (input: LinkedReturnDraft) =>
  invoke<LinkedReturnQuote>('quote_linked_return', { input })

export type CustomerReturnDraft = {
  customerId: string
  businessDate: string
  notes?: string | null
  source:
    | ({ kind: 'linked' } & Pick<LinkedReturnDraft, 'dispatchId' | 'lines'>)
    | {
        kind: 'legacy'
        reason: string
        lines: (Omit<Intake, 'position'> & {
          articleId: string
          colourId: string
          credit: string
          historicalCostPerPair?: string | null
        })[]
      }
}

type Post<T> = {
  requestId: string
  expectedDataRevision: string
  confirmed: boolean
  allowBackdate?: boolean
  draft: T
}

export type CustomerReturnPreview = {
  dataRevision: string
  dates: CalendarDates
  customerId: string
  dispatchId: string | null
  lines: {
    dispatchPosition: number | null
    articleId: string
    colourId: string
    packedPairs: string
    unpackedPairs: string
    damagedPairs: string
    credit: string
    historicalCostPerPair: string | null
  }[]
  credit: string
  knownSellableCostToReverse: string
  knownDamagedCostToRetain: string
  pairsWithUnknownCost: string
  accounting: {
    debtReduction: string
    advanceCreated: string
    outstandingAfter: string
    advanceAfter: string
    knownRealisedMarginChange: string
    obligations: {
      eventId: string
      reference: string
      credit: string
      costReversal: string
      realisedMargin: string | null
    }[]
    cashReallocations: {
      receiptId: string
      receiptReference: string
      obligationId: string
      cash: string
    }[]
  }
  stockReconciliation: ProductionImpact
}

export type RefundDraft = {
  returnId: string
  customerId: string
  businessDate: string
  amount: string
  method: string
  notes?: string | null
}

export type RefundPreview = {
  dataRevision: string
  returnId: string
  returnReference: string
  customerId: string
  dates: CalendarDates
  availableRefundable: string
  cashOut: string
  refundableAfter: string
  outstanding: string
  advanceAfter: string
}

export type ReturnVoidDraft = {
  returnId: string
  reason: string
  manualReplacements?: ManualReplacement[]
}

export type ReturnVoidPreview = {
  dataRevision: string
  original: Source
  reason: string
  outstandingBefore: string
  outstandingAfter: string
  advanceBefore: string
  advanceAfter: string
  realisedMarginChange: string
  stock: ProductionImpact
  accounting?: BoundedReview
}

export type ReturnHistoryRow = {
  source: Source
  dates: CalendarDates
  customerId: string
  customerName: string
  dispatchId: string | null
  dispatchReference: string | null
  credit: string
  voided: boolean
}

export type ReturnRecord = ReturnHistoryRow &
  Pick<
    CustomerReturnPreview,
    | 'lines'
    | 'knownSellableCostToReverse'
    | 'knownDamagedCostToRetain'
    | 'pairsWithUnknownCost'
    | 'accounting'
  > & {
    notes: string | null
    legacyReason: string | null
    originalCredit: string
    effectiveSellableCostToReverse: string
    effectiveDamagedCostToRetain: string
  }

export type RefundOption = {
  returnId: string
  reference: string
  dates: CalendarDates
  available: string
}

export type RefundRecord = {
  source: Source
  dates: CalendarDates
  returnId: string
  returnReference: string
  customerId: string
  customerName: string
  cashOut: string
  originallyRecordedCashOut?: string
  method: string
  notes: string | null
}

export type ArticleReturnRow = {
  source: Source
  dates: CalendarDates
  colourId: string
  packedPairs: string
  unpackedPairs: string
  damagedPairs: string
  voided: boolean
}

export const returns = {
  article: (articleId: string) =>
    invoke<ArticleReturnRow[]>('article_returns', { articleId }),
  refundOptions: (customerId: string) =>
    invoke<RefundOption[]>('refundable_returns', { customerId }),
  refunds: (input: { eventId?: string; customerId?: string } = {}) =>
    invoke<RefundRecord[]>('customer_refund_history', input),

  history: (customerId?: string) =>
    invoke<ReturnHistoryRow[]>('customer_return_history', { customerId }),
  record: (eventId: string) =>
    invoke<ReturnRecord>('customer_return_record', { eventId }),
  returnedQuantities: (eventId: string) =>
    invoke<string[]>('return_dispatch_quantities', { eventId }),
  preview: (input: CustomerReturnDraft) =>
    invoke<CustomerReturnPreview>('preview_customer_return', { input }),
  write: (
    input: Post<CustomerReturnDraft> & { allowCartonShortage?: boolean },
  ) => invoke<Posting>('write_customer_return', { input }),
  previewRefund: (input: RefundDraft) =>
    invoke<RefundPreview>('preview_customer_refund', { input }),
  writeRefund: (input: Post<RefundDraft>) =>
    invoke<Posting>('write_customer_refund', { input }),
  previewVoid: (input: ReturnVoidDraft) =>
    invoke<ReturnVoidPreview>('preview_customer_return_void', { input }),
  writeVoid: (
    input: Post<ReturnVoidDraft> & {
      expectedReturnRevision: string
      allowCartonShortage?: boolean
      accountingReview?: {
        origin: Origin
        review: number[]
        manualReceipts: string[]
        cartonShortages: CartonShortage[]
      }
    },
  ) => invoke<Posting>('write_customer_return_void', { input }),
}
