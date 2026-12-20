import { isModuleId, type ModuleId } from './modules'

export const recordModules = {
  article: 'catalogue',
  stock: 'inventory',
  customer: 'customers',
  supplier: 'suppliers',
  purchase: 'materials',
  consumption: 'materials',
  materialStock: 'materials',
  supplierPayment: 'suppliers',
  advanceApplication: 'suppliers',
  dispatch: 'dispatches',
  payment: 'payments',
  return: 'returns',
  refund: 'payments',
  wagePayment: 'wages',
  wageSettlement: 'wages',
} as const
export type RecordKind = keyof typeof recordModules
export type RecordTab = `${RecordKind}:${string}`
export type TabId = ModuleId | RecordTab

export function recordTab(id: RecordTab) {
  const split = id.indexOf(':')
  const kind = id.slice(0, split) as RecordKind
  return { kind, recordId: id.slice(split + 1), module: recordModules[kind] }
}

export function isTabId(value: unknown): value is TabId {
  return (
    isModuleId(value) ||
    (typeof value === 'string' &&
      /^(article|stock|customer|supplier|purchase|consumption|materialStock|supplierPayment|advanceApplication|dispatch|payment|return|refund|wagePayment|wageSettlement):[a-f0-9]{8}-[a-f0-9]{4}-[a-f0-9]{4}-[a-f0-9]{4}-[a-f0-9]{12}$/.test(
        value,
      ))
  )
}
