import { invoke } from '@tauri-apps/api/core'

export type PackingMode = 'boxed' | 'loose'
export type Region = 'east' | 'west' | 'others' | 'notGiven'
export type SupplierType = 'business' | 'individual' | 'miscellaneous'

// Monetary fields use decimal NPR strings. Minimum stock uses an exact decimal unit string.
export type MasterData =
  | { kind: 'unit'; name: string }
  | { kind: 'material'; name: string; unitId: string; minimumStock: string }
  | {
      kind: 'article'
      articleNumber: string
      sizeRange: string
      productionCost: string
      sellingPrice: string
      packingMode?: PackingMode | null
    }
  | {
      kind: 'colour'
      articleId: string
      name: string
      productionCost?: string | null
    }
  | { kind: 'location'; name: string; region?: Region }
  | {
      kind: 'customer'
      name: string
      pan: string
      collectionLocationId: string
    }
  | {
      kind: 'branch'
      customerId: string
      name: string
      locationId: string
      address?: string | null
    }
  | { kind: 'phone'; customerId: string; phone: string }
  | {
      kind: 'customerPrice'
      customerId: string
      articleId: string
      sellingPrice: string
    }
  | {
      kind: 'supplier'
      name: string
      supplierType: SupplierType
      pan?: string | null
      phone?: string | null
      contactDetails?: string | null
      locationId?: string | null
    }

export type MasterKind = MasterData['kind']

type RecordHeader = { id: string; revision: string; archived: boolean }

export type MasterRecord =
  | (RecordHeader &
      Extract<MasterData, { kind: 'article' }> & {
        packingMode: PackingMode
        packing: { pairsPerCarton: number; cartonMaterialId: string }
        photoId?: string
      })
  | (RecordHeader &
      Extract<MasterData, { kind: 'colour' }> & {
        productionCost: string | null
        photoId?: string
      })
  | (RecordHeader &
      Extract<MasterData, { kind: 'material' }> & { cartonMode?: PackingMode })
  | (RecordHeader &
      Extract<MasterData, { kind: 'location' }> & { region: Region })
  | (RecordHeader &
      Exclude<
        MasterData,
        { kind: 'article' | 'colour' | 'material' | 'location' }
      >)

type PhotoChange =
  { operation: 'remove' } | { operation: 'replace'; pngBase64: string }

type MasterChange =
  | { operation: 'create'; data: MasterData; photo?: PhotoChange }
  | {
      operation: 'update'
      id: string
      expectedRevision: string
      data: MasterData
      photo?: PhotoChange
    }
  | { operation: 'archive'; id: string; expectedRevision: string }

export type MasterWrite = { requestId: string; change: MasterChange }

export type MasterHistory = {
  action: 'create' | 'update' | 'archive'
  atUtc: string
  previous: MasterRecord | null
  record: MasterRecord
}

export const master = {
  list: (input: {
    kind: MasterKind
    includeArchived?: boolean
    parentId?: string
  }) => invoke<MasterRecord[]>('list_master', { input }),
  get: (id: string) => invoke<MasterRecord>('get_master', { id }),
  write: (input: MasterWrite) =>
    invoke<MasterRecord>('write_master', { input }),
  history: (id: string) => invoke<MasterHistory[]>('master_history', { id }),
  photo: (id: string) =>
    invoke<{ id: string; pngBase64: string }>('get_master_photo', { id }),
}
