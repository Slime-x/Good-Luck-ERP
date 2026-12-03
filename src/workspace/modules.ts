import {
  ArchiveRestore,
  Boxes,
  ChartNoAxesCombined,
  Factory,
  HandCoins,
  LayoutDashboard,
  MapPin,
  Package,
  PackageOpen,
  RotateCcw,
  Settings2,
  Truck,
  UsersRound,
  Wallet,
  Warehouse,
  type LucideIcon,
} from 'lucide-react'

interface Module {
  label: string
  icon: LucideIcon
  description: string
}

export const modules = {
  overview: {
    label: 'Overview',
    icon: LayoutDashboard,
    description: 'Stock, collections and factory activity',
  },
  catalogue: {
    label: 'Catalogue',
    icon: Boxes,
    description: 'Footwear articles, colours, prices and packing',
  },
  inventory: {
    label: 'Inventory',
    icon: Package,
    description: 'Finished stock and stock movements',
  },
  production: {
    label: 'Production',
    icon: Factory,
    description: 'Daily output for shoes and uppers',
  },
  dispatches: {
    label: 'Dispatches',
    icon: Truck,
    description: 'Customer deliveries and sales history',
  },
  returns: {
    label: 'Returns',
    icon: RotateCcw,
    description: 'Customer returns and dispatch corrections',
  },
  customers: {
    label: 'Customers',
    icon: UsersRound,
    description: 'Customer details, branches and ledgers',
  },
  locations: {
    label: 'Locations',
    icon: MapPin,
    description: 'Reusable places and collection regions',
  },
  payments: {
    label: 'Payments',
    icon: HandCoins,
    description: 'Customer receipts, advances and settlements',
  },
  wages: {
    label: 'Wages',
    icon: Wallet,
    description: 'Department payments and production settlement',
  },
  suppliers: {
    label: 'Suppliers',
    icon: Warehouse,
    description: 'Supplier details, purchases and balances',
  },
  materials: {
    label: 'Materials',
    icon: PackageOpen,
    description: 'Material receipts, usage and stock levels',
  },
  reports: {
    label: 'Reports',
    icon: ChartNoAxesCombined,
    description: 'Factory reports and regional collection lists',
  },
  data: {
    label: 'Data & backups',
    icon: ArchiveRestore,
    description: 'Opening balances, exports, backups and recovery',
  },
  settings: {
    label: 'Settings',
    icon: Settings2,
    description: 'Fiscal year and business preferences',
  },
} satisfies Record<string, Module>

export type ModuleId = keyof typeof modules

export const moduleGroups: { label: string; items: ModuleId[] }[] = [
  { label: 'Workspace', items: ['overview', 'catalogue', 'inventory'] },
  {
    label: 'Operations',
    items: ['production', 'dispatches', 'returns', 'wages'],
  },
  {
    label: 'Business',
    items: ['customers', 'locations', 'payments', 'suppliers', 'materials'],
  },
  { label: 'Administration', items: ['reports', 'data', 'settings'] },
]

export function isModuleId(value: unknown): value is ModuleId {
  return typeof value === 'string' && Object.hasOwn(modules, value)
}
