import { invoke } from '@tauri-apps/api/core'

export type InventoryTarget =
  | { kind: 'finished'; colourId: string }
  | { kind: 'material'; materialId: string }

export type StockCount =
  | {
      kind: 'finished'
      articleId: string
      colourId: string
      packedCartons: string
      unpackedPairs: string
      damagedPairs: string
    }
  | { kind: 'material'; materialId: string; unitId: string; quantity: string }

// Money is in exact decimal NPR. Material quantities allow up to six fractional places.
export type OpeningLine =
  | {
      kind: 'customer'
      customerId: string
      amount: string
      historicalCost?: string | null
    }
  | { kind: 'supplier'; supplierId: string; amount: string }
  | {
      kind: 'stock'
      count: StockCount
      historicalCostPerPair?: string | null
    }

export type OpeningInventoryWrite = {
  requestId: string
  businessDate: string
  allowBackdate?: boolean
  change:
    | { operation: 'open'; lines: OpeningLine[] }
    | {
        operation: 'correctOpening'
        eventId: string
        expectedRevision: string
        reason: string
        line: OpeningLine
      }
    | {
        operation: 'count'
        expectedStockRevision: string
        reason: string
        count: StockCount
      }
}

export type Posting = { eventId: string; reference: string; revision: string }

export type Source = {
  posting: Posting
  eventRevision: string
  businessDate: string
  postedAtUtc: string
  reason: string | null
}

export type OpeningAccount = {
  partyId: string
  partyKind: 'customer' | 'supplier'
  balanceKind: 'due' | 'advance'
  amount: string
  historicalCost: string | null
  collectionLocationId: string | null
  effective: boolean
  source: Source
}

export type StockQuantity =
  | {
      kind: 'finished'
      packedPairs: string
      unpackedPairs: string
      damagedPairs: string
      shortagePairs?: string
    }
  | { kind: 'material'; quantity: string }

export type StockItem =
  | {
      kind: 'finished'
      articleId: string
      colourId: string
      packing: { pairsPerCarton: number; cartonMaterialId: string }
    }
  | {
      kind: 'material'
      materialId: string
      unitId: string
      minimumStock: string
    }

export type FinishedBalance = {
  colourId: string
  packedCartons: string
  unpackedPairs: string
  sellablePairs: string
  damagedPairs: string
  shortagePairs?: string
}

export type InventoryState = {
  item: StockItem
  stockRevision: string
  quantity: StockQuantity
  sellablePairs: string | null
  packedCartons: string | null
  history: {
    kind:
      | 'opening'
      | 'openingCorrection'
      | 'materialPurchase'
      | 'manualConsumption'
      | 'count'
      | 'production'
      | 'dispatch'
      | 'return'
    counted: StockQuantity | null
    postedDelta: StockQuantity
    effectiveDelta: StockQuantity | null
    reconciliationRevision?: string | null
    historicalCostPerPair: string | null
    source: Source
  }[]
}

export const openingInventory = {
  write: (input: OpeningInventoryWrite) =>
    invoke<Posting>('write_opening_inventory', { input }),
  accountHistory: (id: string) =>
    invoke<OpeningAccount[]>('opening_account_history', { id }),
  stock: (input: { target: InventoryTarget; throughDate?: string }) =>
    invoke<InventoryState>('inventory_stock', { input }),
  finishedBalances: (colourIds: string[]) =>
    invoke<FinishedBalance[]>('finished_stock_balances', { colourIds }),
}
