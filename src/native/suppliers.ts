import { invoke } from '@tauri-apps/api/core'

import type { CalendarDates } from './database'
import type { Posting, Source, StockItem } from './opening-inventory'

export type QuantityLine = {
  materialId: string
  unitId: string
  quantity: string
}
export type SupplierTransaction =
  | {
      kind: 'purchase'
      supplierId: string
      pricing: { mode: 'individual' } | { mode: 'totalOnly'; total: string }
      lines: (QuantityLine & { unitPrice?: string | null })[]
      notes?: string | null
    }
  | {
      kind: 'payment'
      supplierId: string
      amount: string
      method: string
      notes?: string | null
      allocation?:
        | { mode: 'fifo' }
        | {
            mode: 'manual'
            allocations: { obligationId: string; amount: string }[]
          }
    }
  | {
      kind: 'advanceApplication'
      supplierId: string
      paymentId: string
      purchaseId: string
      amount: string
      notes?: string | null
    }
  | {
      kind: 'consumption'
      lines: QuantityLine[]
      notes?: string | null
    }

type Correction = { eventId: string; expectedRevision: string; reason: string }

export type SupplierMaterialDraft = {
  businessDate: string
  change:
    | { operation: 'post'; transaction: SupplierTransaction }
    | ({ operation: 'correct'; transaction: SupplierTransaction } & Correction)
    | ({ operation: 'void' } & Correction)
}

export type SupplierMaterialWrite = {
  requestId: string
  expectedDataRevision: string
  allowBackdate?: boolean
  confirmShortage?: boolean
  draft: SupplierMaterialDraft
}

export type SupplierBalance = {
  dataRevision: string
  supplierId: string
  outstanding: string
  advance: string
  actualCashPaid: string
  obligations: {
    source: Source
    opening: boolean
    amount: string
    outstanding: string
  }[]
  advances: { source: Source; cashPaid: string; remaining: string }[]
}

export type SupplierMaterialRecord = {
  source: Source
  dates: CalendarDates
  kind: SupplierTransaction['kind']
  action: 'post' | 'edit' | 'void'
  effective: boolean
  supplierId: string | null
  amount: string | null
  pricing: 'individual' | 'totalOnly' | null
  method: string | null
  notes: string | null
  allocationMode: 'fifo' | 'manual' | null
  shortageConfirmed: boolean
  historicalEvidence?: string
  lines: (QuantityLine & {
    unitPrice: string | null
    lineAmount: string | null
  })[]
  allocations: {
    paymentId: string
    paymentRevision: string
    obligationId: string
    obligationRevision: string
    opening: boolean
    amount: string
  }[]
}

export type MaterialStockLevel = {
  materialId: string
  unitId: string
  stockRevision: string
  quantity: string
  minimumStock: string
  belowMinimum: boolean
  negative: boolean
}

export type MaterialsOverview = {
  dataRevision: string
  supplierOutstanding: string
  supplierAdvances: string
  stock: MaterialStockLevel[]
}

export type SupplierMaterialPreview = {
  dataRevision: string
  dates: CalendarDates
  transaction: SupplierMaterialRecord
  stock: {
    balances: {
      item: Extract<StockItem, { kind: 'material' }>
      before: string
      after: string
      belowMinimum: boolean
    }[]
    shortages: {
      materialId: string
      required: string
      before: string
      after: string
    }[]
  }
  supplierBefore: SupplierBalance | null
  supplierAfter: SupplierBalance | null
}

export type SupplierMaterialQuery = {
  eventId?: string
  supplierId?: string
  kind?: SupplierTransaction['kind']
  fromDate?: string
  throughDate?: string
  includeHistory?: boolean
}

export const suppliers = {
  preview: (input: SupplierMaterialDraft) =>
    invoke<SupplierMaterialPreview>('preview_supplier_material', { input }),
  write: (input: SupplierMaterialWrite) =>
    invoke<Posting>('write_supplier_material', { input }),
  balance: (input: { supplierId: string; throughDate?: string }) =>
    invoke<SupplierBalance>('supplier_balance', { input }),
  history: (input: SupplierMaterialQuery) =>
    invoke<SupplierMaterialRecord[]>('supplier_material_history', { input }),
  stockLevels: () => invoke<MaterialStockLevel[]>('material_stock_levels'),
  overview: () => invoke<MaterialsOverview>('materials_overview'),
}
