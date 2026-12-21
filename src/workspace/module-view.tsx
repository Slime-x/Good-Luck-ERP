import { ReportsWorkspace, type ReportSelection } from '../reporting/workspace'
import { Dashboard } from '../reporting/dashboard'
import { WagesWorkspace } from '../wages/workspace'
import { ReturnWorkspace } from '../returns/workspace'
import { PaymentWorkspace } from '../payments/workspace'
import { DispatchWorkspace } from '../dispatch/workspace'
import { ProductionWorkspace } from '../production/ledger'
import { InventoryCatalogue } from '../inventory/catalogue'
import { OpeningAccounts } from '../opening/accounts'
import { ChevronRight } from 'lucide-react'
import { Button } from '../components/ui/button'
import { EmptyState } from '../components/ui/empty-state'
import { modules, type ModuleId } from './modules'
import { type TabId } from './record-tabs'
import { Catalogue } from '../master/catalogue'
import { Materials } from '../master/materials'
import { Customers } from '../master/customers'
import { Locations } from '../master/locations'
import { Suppliers } from '../master/suppliers'

export function ModuleView({
  active,
  onOpenModule,
  onBrowse,
  reportSelection,
  onReport,
}: {
  active: ModuleId
  onOpenModule: (id: TabId) => void
  onBrowse: () => void
  reportSelection?: ReportSelection & { key: number }
  onReport: (
    view: string,
    period: ReportSelection['period'],
    calendar: ReportSelection['calendar'],
  ) => void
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
    reports: (
      <ReportsWorkspace
        key={reportSelection?.key}
        initial={reportSelection}
        onOpen={onOpenModule}
      />
    ),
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
        <Dashboard
          onBrowse={onBrowse}
          onOpen={onOpenModule}
          onReport={onReport}
        />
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
