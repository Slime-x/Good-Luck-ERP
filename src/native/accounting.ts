import { invoke } from '@tauri-apps/api/core'

import type { CalendarDates } from './database'
import type { Posting } from './opening-inventory'

export type AllocationInput = {
  obligationId: string
  cash: string
  waiver: string
}

export type ReceiptDraft = {
  customerId: string
  businessDate: string
  cash: string
  method?: string | null
  notes?: string | null
  allocation?:
    | { mode: 'fifo' }
    | { mode: 'manual' | 'settlement'; lines: AllocationInput[] }
}

export type ReceiptWrite = {
  requestId: string
  expectedDataRevision: string
  allowBackdate?: boolean
  confirmWaiver?: boolean
  draft: ReceiptDraft
}

export type AccountObligation = {
  eventId: string
  reference: string
  businessDate: string
  kind: 'opening' | 'dispatch'
  face: string
  estimatedCost: string | null
  allocatedCash: string
  waived: string
  outstanding: string
}

export type RealisedMargin = {
  known: string
  unknownCash: string
  unknownWaiver: string
}

export type ReceiptPreview = {
  dataRevision: string
  dates: CalendarDates
  customerId: string
  actualCash: string
  outstandingBefore: string
  outstandingAfter: string
  allocatedCash: string
  waived: string
  newAdvance: string
  availableAdvanceAfter: string
  realisedMargin: RealisedMargin
  waiverMarginEffect: string
  eligibleObligations: AccountObligation[]
  allocations: {
    obligationId: string
    reference: string
    cash: string
    waiver: string
    outstandingAfter: string
    realisedMargin: string | null
  }[]
}

export type ReceiptRecord = {
  posting: Posting
  eventRevision?: string
  effectiveDates?: CalendarDates
  postedAtUtc: string
  method: string | null
  notes: string | null
  allocationMode: 'fifo' | 'manual' | 'settlement'
  accounting: ReceiptPreview
}

export type ReceiptMetadata = { method: string | null; notes: string | null }

export type ReceiptMetadataDraft = {
  eventId: string
  reason: string
  metadata: ReceiptMetadata
}

export type ReceiptMetadataWrite = {
  requestId: string
  expectedDataRevision: string
  expectedReceiptRevision: string
  confirmed: boolean
  draft: ReceiptMetadataDraft
}

type ReceiptMetadataChange = {
  reason: string
  before: ReceiptMetadata
  after: ReceiptMetadata
}

export type ReceiptMetadataPreview = ReceiptMetadataChange & {
  dataRevision: string
  receipt: Posting
  dates: CalendarDates
  actualCash: string
}

export type ReceiptMetadataCorrection = ReceiptMetadataChange & {
  revision: string
  recordedAtUtc: string
}

export type ReceiptCashCorrectionDraft = {
  receiptId: string
  reason: string
  correctedCash: string
  voidReceipt?: boolean
  manualReplacements?: { receiptId: string; allocations: AllocationInput[] }[]
}

export type ReceiptCashCorrectionWrite = {
  requestId: string
  expectedDataRevision: string
  confirmed: boolean
  confirmManualChanges?: boolean
  draft: ReceiptCashCorrectionDraft
}

export type ReceiptCashCorrectionPreview = {
  dataRevision: string
  receiptId: string
  receiptReference: string
  businessDate: string
  originalCash: string
  correctedCash: string
  outstandingBefore: string
  outstandingAfter: string
  advanceBefore: string
  advanceAfter: string
  estimatedMarginChange: string
  affectedManualReceipts: string[]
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

export type CustomerAccount = {
  openingDue: string
  openingOutstanding: string
  dispatchOutstanding: string
  outstanding: string
  availableAdvance: string
  actualCash: string
  allocatedCash: string
  waived: string
  actualRefunds?: string
  netActualCash?: string
  returnCredits?: string
  netSales?: string
  returnedSellableEstimatedCost?: string
  retainedDamagedEstimatedCost?: string
  unknownReturnCostPairs?: string
  netEstimatedGrossMargin?: string
  dispatchRevenue: string
  dispatchEstimatedCost: string
  dispatchEstimatedGrossMargin: string
  realisedMargin: RealisedMargin
  obligations: AccountObligation[]
}

export const accounting = {
  preview: (input: ReceiptDraft) =>
    invoke<ReceiptPreview>('preview_customer_receipt', { input }),
  write: (input: ReceiptWrite) =>
    invoke<Posting>('write_customer_receipt', { input }),
  receipt: (eventId: string) =>
    invoke<ReceiptRecord>('customer_receipt', { eventId }),
  previewReceiptMetadata: (input: ReceiptMetadataDraft) =>
    invoke<ReceiptMetadataPreview>('preview_receipt_metadata_correction', {
      input,
    }),
  writeReceiptMetadata: (input: ReceiptMetadataWrite) =>
    invoke<Posting>('write_receipt_metadata_correction', { input }),
  receiptMetadataHistory: (eventId: string) =>
    invoke<ReceiptMetadataCorrection[]>('receipt_metadata_history', {
      eventId,
    }),
  previewCashCorrection: (input: ReceiptCashCorrectionDraft) =>
    invoke<ReceiptCashCorrectionPreview>('preview_receipt_cash_correction', {
      input,
    }),
  writeCashCorrection: (input: ReceiptCashCorrectionWrite) =>
    invoke<Posting>('write_receipt_cash_correction', { input }),
  options: (customerId: string, businessDate: string) =>
    invoke<ReceiptOptions>('customer_receipt_options', {
      customerId,
      businessDate,
    }),
  history: (input: {
    customerId?: string
    fromDate?: string
    throughDate?: string
  }) => invoke<ReceiptHistoryRow[]>('customer_receipt_history', { input }),
  ledger: (input: {
    customerId: string
    fromDate?: string
    throughDate?: string
  }) => invoke<CustomerLedger>('customer_ledger', { input }),
  customer: (customerId: string) =>
    invoke<CustomerAccount>('customer_account', { customerId }),
}

export type ReceiptHistoryRow = {
  eventId: string
  reference: string
  dates: CalendarDates
  customerId: string
  customerName: string
  cash: string
  effectiveCash?: string
  financialStatus?: 'voided' | 'corrected' | null
  waived: string
  method: string | null
  settlement: boolean
}

export type ReceiptOptions = {
  outstanding: string
  availableAdvance: string
  eligibleObligations: AccountObligation[]
}

export type LedgerBalance = { outstanding: string; advance: string }

export type ActivityRow = {
  eventId: string
  reference: string
  dates: CalendarDates
  revision?: string
  kind:
    | 'opening'
    | 'dispatch'
    | 'payment'
    | 'settlement'
    | 'return'
    | 'refund'
    | 'dispatchCorrection'
    | 'receiptCorrection'
    | 'returnVoid'
  original?: {
    eventId: string
    reference: string
    kind: 'dispatch' | 'payment' | 'return'
  } | null
  returnCredit?: string
  cashRefunded?: string
  realisedMarginChange?: string
  audit?: {
    action: 'edit' | 'reverse' | 'void'
    reason: string
    recordedAtUtc: string
    effectiveCash: string | null
  } | null
  charged: string
  cashReceived: string
  waived: string
  advanceCreated: string
  advanceApplied: string
  balance: LedgerBalance
}

export type CustomerLedger = {
  lifetime: CustomerAccount
  broughtForward: LedgerBalance
  closingBalance: LedgerBalance
  period: {
    openingDue: string
    dispatchRevenue: string
    actualCash: string
    waived: string
    estimatedGrossMargin: string
    dispatchEstimatedGrossMargin?: string
    returnedSellableEstimatedCost?: string
    cashRefunds?: string
    netActualCash?: string
    returnCredits?: string
    netSales?: string
    knownRealisedMargin: string
    unknownCash: string
    unknownWaiver: string
  }
  rows: ActivityRow[]
}
