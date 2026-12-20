import { MaterialsOverview } from '../suppliers/stock-levels'
import { FinancialOverview } from '../wages/financial'
import { WagesWorkspace } from '../wages/workspace'
import { ReturnWorkspace } from '../returns/workspace'
import { PaymentWorkspace } from '../payments/workspace'
import { DispatchWorkspace } from '../dispatch/workspace'
import { ProductionWorkspace } from '../production/ledger'
import { InventoryCatalogue } from '../inventory/catalogue'
import { OpeningAccounts } from '../opening/accounts'
import { ArrowRight, ChevronRight } from 'lucide-react'
import { Button } from '../components/ui/button'
import { EmptyState } from '../components/ui/empty-state'
import { modules, type ModuleId } from './modules'
import { type TabId } from './record-tabs'
import { Catalogue } from '../master/catalogue'
import { Materials } from '../master/materials'
import { Customers } from '../master/customers'
import { Locations } from '../master/locations'
import { Suppliers } from '../master/suppliers'

const quickModules = [
  'inventory',
  'production',
  'dispatches',
  'customers',
] as const

export function ModuleView({
  active,
  onOpenModule,
  onBrowse,
}: {
  active: ModuleId
  onOpenModule: (id: TabId) => void
  onBrowse: () => void
}) {
  const { label, description, icon } = modules[active]
  const isOverview = active === 'overview'

  const masterModules = {
    catalogue: <Catalogue onOpen={onOpenModule} />,
    materials: <Materials onOpen={onOpenModule} />,
    customers: <Customers onOpen={onOpenModule} />,
    locations: <Locations />,
    suppliers: <Suppliers onOpen={onOpenModule} />,
    data: <OpeningAccounts />,
    inventory: <InventoryCatalogue onOpen={onOpenModule} />,
    production: <ProductionWorkspace onOpen={onOpenModule} />,
    dispatches: <DispatchWorkspace onOpen={onOpenModule} />,
    returns: <ReturnWorkspace onOpen={onOpenModule} />,
    payments: <PaymentWorkspace onOpen={onOpenModule} />,
    wages: <WagesWorkspace onOpen={onOpenModule} />,
  }
  if (Object.hasOwn(masterModules, active)) {
    return (
      <div className="workspace-content mx-auto max-w-[1120px]">
        {masterModules[active as keyof typeof masterModules]}
      </div>
    )
  }

  return (
    <div className="workspace-content mx-auto max-w-[1120px]">
      <div className="mb-5 flex items-center gap-1.5 text-xs font-medium text-muted-foreground">
        <span>Workspace</span>
        <ChevronRight size={13} aria-hidden="true" />
        <span className="text-foreground">{label}</span>
      </div>
      <header className="mb-7">
        <h1 className="text-[2rem] leading-tight font-semibold tracking-[-0.045em]">
          {label}
        </h1>
        {!isOverview && (
          <p className="mt-1.5 text-sm leading-6 text-muted-foreground">
            {description}
          </p>
        )}
      </header>

      {isOverview ? (
        <>
          <FinancialOverview />
          <div className="mt-6">
            <MaterialsOverview onOpen={onOpenModule} />
          </div>
          <Button variant="outline" className="mt-4" onClick={onBrowse}>
            Browse modules
            <ArrowRight size={15} aria-hidden="true" />
          </Button>
          <section aria-labelledby="quick-modules" className="mt-8">
            <h2
              id="quick-modules"
              className="mb-3.5 text-base font-semibold tracking-tight"
            >
              Open a module
            </h2>
            <div className="quick-modules grid gap-3.5">
              {quickModules.map((id) => {
                const { label, description, icon: Icon } = modules[id]
                return (
                  <button
                    type="button"
                    key={id}
                    onClick={() => onOpenModule(id)}
                    className="quick-module group flex cursor-pointer flex-col items-start rounded-xl border border-border bg-card px-4 py-3.5 text-left transition-colors hover:border-primary/45 hover:bg-accent/30"
                  >
                    <span className="mb-3 flex w-full items-center justify-between">
                      <span className="grid size-8 place-items-center rounded-md bg-accent text-accent-foreground">
                        <Icon size={16} strokeWidth={1.75} aria-hidden="true" />
                      </span>
                      <ArrowRight
                        className="text-muted-foreground group-hover:text-accent-foreground"
                        size={15}
                        aria-hidden="true"
                      />
                    </span>
                    <span className="text-sm font-semibold">{label}</span>
                    <span className="mt-1 text-xs leading-5 text-muted-foreground">
                      {description}
                    </span>
                  </button>
                )
              })}
            </div>
          </section>
        </>
      ) : (
        <EmptyState icon={icon} title="Available in a future milestone">
          <Button variant="outline" onClick={() => onOpenModule('overview')}>
            Back to overview
          </Button>
        </EmptyState>
      )}
    </div>
  )
}
