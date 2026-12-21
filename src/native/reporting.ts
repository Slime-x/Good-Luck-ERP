import { invoke } from '@tauri-apps/api/core'

import type { ActivityRow, CustomerLedger, LedgerBalance } from './accounting'
import type { DispatchHistoryRow } from './dispatch'
import type { Department, ProductionHistory } from './production'
import type { SupplierMaterialRecord } from './suppliers'
import type { PaymentHistoryRow, SettlementSummary } from './wages'
import type { CalendarDates, FiscalPolicy } from './database'
import type { Region } from './master'
import type {
  FinishedBalance,
  InventoryState,
  Source,
  StockQuantity,
} from './opening-inventory'
import type { MaterialStockLevel } from './suppliers'
import type { FinancialSummary } from './wages'

export type ReportPeriod =
  | { mode: 'all' }
  | { mode: 'range'; fromDate?: string | null; throughDate?: string | null }
  | { mode: 'fiscalYear'; startYearBs: number; throughDate?: string | null }
  | { mode: 'fiscalToDate'; throughDate: string }

export type CustomerReportPeriod = ReportPeriod | { mode: 'toCurrent' }

export type ReportSnapshot<T> = {
  contractVersion: 1
  schemaVersion: number
  dataRevision: string
  period: {
    fromDate: string | null
    throughDate: string | null
    fiscalYear: { startYearBs: number; policy: FiscalPolicy } | null
  }
  fromDates: CalendarDates | null
  throughDates: CalendarDates | null
  data: T
}

export type AccountWindow = {
  current: LedgerBalance
  broughtForward: LedgerBalance
  periodMovement: LedgerBalance
  closing: LedgerBalance
}

type CustomerIdentity = {
  id: string
  name: string
  archived: boolean
  collectionLocation: { id: string; name: string; region: Region }
}

type SupplierIdentity = {
  id: string
  name: string
  archived: boolean
  locationId: string | null
  locationName: string | null
}

type FinishedVariant = {
  articleId: string
  articleNumber: string
  colourId: string
  colourName: string
  archived: boolean
}

type MaterialIdentity = { name: string; unitName: string }

type ProductionTotals = {
  totalPairs: string
  settledPairs: string
  unpaidPairs: string
  unpaidDays: number
}

type CustomerPeriodTotals = Required<CustomerLedger['period']> & {
  unknownReturnCostPairs: string
}

type CustomerReportActivity = Required<ActivityRow> & {
  sequence: string
  allocatedCash: string
  unknownCash: string
  unknownWaiver: string
  unknownReturnCostPairs: string
}

export type ReportSummary = {
  recentActivity: {
    eventId: string
    reference: string
    prefix: string
    action: string
    dates: CalendarDates
  }[]
  customerBalances: AccountWindow
  supplierBalances: AccountWindow
  customers: { customer: CustomerIdentity; balances: AccountWindow }[]
  suppliers: { supplier: SupplierIdentity; balances: AccountWindow }[]
  regions: { region: Region; balances: AccountWindow }[]
  customerActivity: CustomerPeriodTotals
  supplierPurchases: string
  actualSupplierPayments: string
  financial: FinancialSummary
  shoes: ProductionTotals
  uppers: ProductionTotals
  finishedStock: {
    variant: FinishedVariant
    balance: FinishedBalance & { packedPairs: string }
  }[]
  materialStock: { material: MaterialIdentity; level: MaterialStockLevel }[]
}

export type CustomerReport = {
  customer: CustomerIdentity
  balances: AccountWindow
  startEventId: string | null
  ledger: Omit<CustomerLedger, 'period' | 'rows'> & {
    period: CustomerPeriodTotals
    rows: CustomerReportActivity[]
  }
}

export type SupplierReport = {
  supplier: SupplierIdentity
  balances: AccountWindow
  purchases: string
  actualCashPaid: string
  allocated: string
  rows: {
    source: Source
    dates: CalendarDates
    kind: 'opening' | 'purchase' | 'payment' | 'advanceApplication'
    amount: string
    allocated: string
    balance: LedgerBalance
  }[]
}

export type InventoryReportTarget =
  | { kind: 'article'; articleId: string; colourId?: string | null }
  | { kind: 'material'; materialId: string }

export type InventoryWindow = {
  broughtForward: StockQuantity
  periodMovement: StockQuantity
  closing: Omit<InventoryState, 'history'> & {
    history: (InventoryState['history'][number] & { dates: CalendarDates })[]
  }
}

export type InventoryReport =
  | {
      kind: 'article'
      articleId: string
      articleNumber: string
      variants: { variant: FinishedVariant; window: InventoryWindow }[]
    }
  | { kind: 'material'; material: MaterialIdentity; window: InventoryWindow }

export type GlobalView =
  | 'sales'
  | 'customerActivity'
  | 'supplierTransactions'
  | 'shoes'
  | 'uppers'
  | 'wagePayments'
  | 'packingPayments'
  | 'wageSettlements'
export type GlobalLedger =
  | { kind: 'sales'; rows: DispatchHistoryRow[] }
  | {
      kind: 'customerActivity'
      rows: {
        customerName: string
        customerId: string
        entries: CustomerReportActivity[]
      }[]
    }
  | {
      kind: 'supplierTransactions'
      rows: (SupplierMaterialRecord & { supplierName: string | null })[]
    }
  | { kind: 'production'; rows: ProductionHistory }
  | { kind: 'wagePayments'; rows: PaymentHistoryRow[] }
  | {
      kind: 'wageSettlements'
      rows: (SettlementSummary & {
        department: Department
        productionRecords: number
        coveredPairs: string
      })[]
    }

export const reporting = {
  globalLedger: (input: { view: GlobalView; period: ReportPeriod }) =>
    invoke<ReportSnapshot<GlobalLedger>>('reporting_global_ledger', { input }),
  summary: (period: ReportPeriod) =>
    invoke<ReportSnapshot<ReportSummary>>('reporting_summary', { period }),
  customerLedger: (input: {
    customerId: string
    period: CustomerReportPeriod
  }) =>
    invoke<ReportSnapshot<CustomerReport>>('reporting_customer_ledger', {
      input,
    }),
  supplierLedger: (input: { supplierId: string; period: ReportPeriod }) =>
    invoke<ReportSnapshot<SupplierReport>>('reporting_supplier_ledger', {
      input,
    }),
  inventoryLedger: (input: {
    target: InventoryReportTarget
    period: ReportPeriod
  }) =>
    invoke<ReportSnapshot<InventoryReport>>('reporting_inventory_ledger', {
      input,
    }),
}
