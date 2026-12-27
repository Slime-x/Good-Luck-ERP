import { invoke } from '@tauri-apps/api/core'
import type { AllocationInput } from './accounting'
import type { CalendarDates } from './database'
import type {
  DispatchDraft,
  DispatchLine,
  DispatchLineSnapshot,
  DispatchRecord,
  DispatchStockImpact,
  DispatchTotals,
} from './dispatch'
import type {
  Posting,
  Source,
  StockItem,
  StockQuantity,
} from './opening-inventory'
import type { ProductionImpact } from './production'
import type {
  SupplierBalance,
  SupplierMaterialDraft,
  SupplierMaterialRecord,
} from './suppliers'

export type ManualReplacement = {
  receiptId: string
  allocations: AllocationInput[]
}
export type AdvanceSource = { receiptId: string; amount: string }
export type AdvanceAmendment = {
  dispatchId: string
  reason: string
  sources: AdvanceSource[]
}
export type CustomerInstructions = {
  manualReplacements?: ManualReplacement[]
  advanceAmendments?: AdvanceAmendment[]
}
export type SupplierReplacement = {
  paymentId: string
  allocations: { obligationId: string; amount: string }[]
}
export type Origin = { databaseId: string; restoreGeneration: number }
type PreviewToken = { origin: Origin; dataRevision: string; review: number[] }
type WriteToken<Draft> = {
  origin: Origin
  expectedDataRevision: string
  review: number[]
  requestId: string
  draft: Draft
}

export function reviewed<Draft>(
  preview: PreviewToken,
  requestId: string,
  draft: Draft,
) {
  return {
    origin: preview.origin,
    expectedDataRevision: preview.dataRevision,
    review: preview.review,
    requestId,
    draft,
  }
}

export type CustomerReplay = {
  outstandingBefore: string
  outstandingAfter: string
  advanceBefore: string
  advanceAfter: string
  estimatedMarginChange: string
  affectedManualReceipts: string[]
  approvedAdvanceChanges: AdvanceAmendment[]
  affectedReturns?: {
    eventId: string
    reference: string
    accounting: {
      debtReduction: string
      advanceCreated: string
      knownRealisedMarginChange: string
    }
  }[]
  allocationChanges: {
    affectedEventId: string
    affectedReference: string
    receiptId: string | null
    obligationId: string
    obligationReference: string
    cashChange: string
    waiverChange: string
    estimatedMarginChange: string | null
  }[]
}

export type SupplierReplay = {
  before: SupplierBalance
  after: SupplierBalance
  changedManualPayments: string[]
  allocationChanges: {
    source: Source
    before: SupplierMaterialRecord['allocations']
    after: SupplierMaterialRecord['allocations']
  }[]
}

export type CartonShortage = ProductionImpact['shortages'][number]
export type DispatchShortage = { eventId: string; colourId: string }
export type MaterialShortage = {
  eventId: string
  materialId: string
  reference: string
  businessDate: string
  required: string
  resultingQuantity: string
}
export type ReviewedStock = ProductionImpact & {
  dispatchDeductions?: (DispatchShortage & {
    reference: string
    businessDate: string
    before: StockQuantity
    after: StockQuantity
    resultingShortagePairs: string
    requiresShortageConfirmation: boolean
  })[]
  manualMaterialShortages?: MaterialShortage[]
}

export type BoundedReview = {
  origin: Origin
  review: number[]
  plan: CustomerReplay
}
export type FinanceConfirmation = {
  confirmed: boolean
  manualReceipts: string[]
  advanceDispatches: string[]
}
type DispatchConfirmation = {
  stockShortages: string[]
  cartonShortages: CartonShortage[]
  historicalDispatchShortages?: DispatchShortage[]
  manualMaterialShortages?: MaterialShortage[]
  manualReceipts: string[]
}

type DispatchEdit = CustomerInstructions & {
  dispatchId: string
  expectedDispatchRevision: string
  businessDate: string
  branchId: string | null
  reason: string
  recalculateDispatchStock: boolean
  lines: { priorPosition: number | null; line: DispatchLine }[]
  returnCredits?: {
    returnId: string
    position: number
    creditPerPair: string
    reason: string
    evidence: string
  }[]
}
type HistoricalDispatch = CustomerInstructions & {
  dispatchId: string
  dispatch: DispatchDraft
  evidence: string
}
type DispatchChanges = {
  dates: CalendarDates
  lines: DispatchLineSnapshot[]
  totals: DispatchTotals
  stock: ReviewedStock
  dispatchStock: DispatchStockImpact[]
  stockShortages: string[]
  requiresArchiveConfirmation: boolean
}

type ReceiptDate = CustomerInstructions & {
  receiptId: string
  expectedReceiptRevision: string
  businessDate: string
  reason: string
}
type RefundCorrection = Pick<CustomerInstructions, 'manualReplacements'> & {
  refundId: string
  expectedRefundRevision: string
  correctedCashOut: string
  reason: string
  evidence: string
  sources: AdvanceSource[]
}
type Opening = {
  openingId: string
  expectedOpeningRevision: string
  amount: string
  reason: string
}
type CustomerOpening = Opening &
  CustomerInstructions & {
    customerId: string
    costCorrection?: { amount: string; reason: string; evidence: string }
  }
type SupplierOpening = Opening & {
  supplierId: string
  manualReplacements?: SupplierReplacement[]
}
type OpeningPreview = {
  reference: string
  businessDate: string
  amountBefore: string
  amountAfter: string
}
type SupplierHistorical = {
  transaction: SupplierMaterialDraft
  evidence: string
  manualReplacements?: SupplierReplacement[]
}

function commands<Draft, Preview, Confirmation>(read: string, write: string) {
  return {
    preview: (input: Draft) => invoke<PreviewToken & Preview>(read, { input }),
    commit: (input: WriteToken<Draft> & Confirmation) =>
      invoke<Posting>(write, { input }),
  }
}

export const historical = {
  dispatchVersions: (eventId: string) =>
    invoke<DispatchRecord[]>('dispatch_versions', { eventId }),
  refundSources: (eventId: string) =>
    invoke<
      {
        receiptId: string
        reference: string
        original: string
        effective: string
      }[]
    >('refund_correction_sources', { eventId }),
  dispatchEdit: commands<
    DispatchEdit,
    DispatchChanges & {
      previous: DispatchRecord
      outstandingBefore: string
      outstandingAfter: string
      accounting?: CustomerReplay
      requiresCostConfirmation: boolean
    },
    DispatchConfirmation & {
      confirmEstimatedCost: boolean
      confirmArchivedStock: boolean
      confirmAdvanceAmendments?: string[]
      confirmReturnCredits?: boolean
    }
  >('preview_dispatch_edit', 'write_dispatch_edit'),
  historicalDispatch: commands<
    HistoricalDispatch,
    DispatchChanges & {
      reference: string
      accounting: CustomerReplay
    },
    DispatchConfirmation & {
      confirmed: boolean
      allowArchivedStock: boolean
      advanceDispatches: string[]
    }
  >('preview_historical_dispatch', 'write_historical_dispatch'),
  receiptDate: commands<
    ReceiptDate,
    {
      reference: string
      originalBusinessDate: string
      previousBusinessDate: string
      correctedBusinessDate: string
      accounting: CustomerReplay
    },
    FinanceConfirmation
  >('preview_receipt_date_correction', 'write_receipt_date_correction'),
  refund: commands<
    RefundCorrection,
    {
      refundReference: string
      businessDate: string
      originallyRecordedCashOut: string
      previouslyEffectiveCashOut: string
      correctedCashOut: string
      effectiveAccountCashOutAfter: string
      accounting: CustomerReplay
    },
    { confirmedEntryError: boolean; manualReceipts: string[] }
  >('preview_refund_correction', 'write_refund_correction'),
  customerOpening: commands<
    CustomerOpening,
    OpeningPreview & {
      historicalCostBefore: string | null
      historicalCostAfter: string | null
      accounting: CustomerReplay
    },
    FinanceConfirmation & { confirmHistoricalCost: boolean }
  >('preview_customer_opening_correction', 'write_customer_opening_correction'),
  supplierOpening: commands<
    SupplierOpening,
    OpeningPreview & { accounting: SupplierReplay },
    {
      confirmed: boolean
      manualPayments: string[]
    }
  >('preview_supplier_opening_correction', 'write_supplier_opening_correction'),
  supplier: commands<
    SupplierHistorical,
    {
      previousDate: string
      transaction: SupplierMaterialRecord
      accounting: SupplierReplay | null
      requiresHistoricalPriceConfirmation: boolean
      requiresCashEntryConfirmation: boolean
      stock: {
        production: ReviewedStock
        balances: {
          item: StockItem
          before: string
          after: string
          belowMinimum: boolean
        }[]
        manualShortages: MaterialShortage[]
      }
    },
    {
      confirmed: boolean
      confirmHistoricalPrice: boolean
      confirmCashEntryError: boolean
      manualPayments: string[]
      manualShortages: MaterialShortage[]
      cartonShortages: CartonShortage[]
    }
  >(
    'preview_historical_supplier_correction',
    'write_historical_supplier_correction',
  ),
}
