import { useSupplierTransaction } from '../suppliers/history'
import { useSettlement, useWagePayment } from '../wages/history'
import { useRefundRecord } from '../returns/refunds'
import { useReturnRecord } from '../returns/workspace'
import { usePaymentRecord } from '../payments/detail'
import { useDispatchRecord } from '../dispatch/detail'
import { X } from 'lucide-react'
import { type KeyboardEvent, useLayoutEffect, useRef } from 'react'
import { Button } from '../components/ui/button'
import { cn } from '../components/ui/cn'
import { modules, isModuleId } from './modules'
import { recordTab, type TabId, type RecordTab } from './record-tabs'
import { recordLabel, useRecord } from '../master/data'
import { type Workspace } from './preferences'

export function TabStrip({
  workspace: { tabs, active },
  onSelect,
  onClose,
}: {
  workspace: Workspace
  onSelect: (id: TabId) => void
  onClose: (id: TabId) => void
}) {
  const list = useRef<HTMLDivElement>(null)

  useLayoutEffect(() => {
    const strip = list.current
    if (!strip) return
    const revealTab = () => {
      strip
        .querySelector<HTMLElement>('[aria-selected="true"]')
        ?.parentElement?.scrollIntoView({ block: 'nearest', inline: 'nearest' })
    }
    revealTab()
    const resize = new ResizeObserver(revealTab)
    resize.observe(strip)
    return () => resize.disconnect()
  }, [active])

  function onTabKeyDown(event: KeyboardEvent<HTMLButtonElement>, id: TabId) {
    if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return
    const index = tabs.indexOf(id)
    let next: TabId | undefined

    switch (event.key) {
      case 'ArrowLeft':
        next = tabs[(index - 1 + tabs.length) % tabs.length]
        break
      case 'ArrowRight':
        next = tabs[(index + 1) % tabs.length]
        break
      case 'Home':
        next = tabs[0]
        break
      case 'End':
        next = tabs.at(-1)
        break
      case 'Delete':
        event.preventDefault()
        onClose(id)
        return
      default:
        return
    }

    event.preventDefault()
    if (next) onSelect(next)
  }

  return (
    <div
      ref={list}
      role="tablist"
      aria-label="Open modules"
      className="tab-list flex min-w-0 grow"
    >
      {tabs.map((id) => {
        const module = isModuleId(id)
        const { label, icon: Icon } =
          modules[module ? id : recordTab(id).module]
        const title = module ? (
          label
        ) : [
            'purchase',
            'supplierPayment',
            'advanceApplication',
            'consumption',
          ].includes(recordTab(id).kind) ? (
          <SupplierTransactionTabLabel id={recordTab(id).recordId} />
        ) : recordTab(id).kind === 'dispatch' ? (
          <DispatchTabLabel id={recordTab(id).recordId} />
        ) : recordTab(id).kind === 'payment' ? (
          <PaymentTabLabel id={recordTab(id).recordId} />
        ) : recordTab(id).kind === 'refund' ? (
          <RefundTabLabel id={recordTab(id).recordId} />
        ) : recordTab(id).kind === 'wagePayment' ? (
          <WagePaymentTabLabel id={recordTab(id).recordId} />
        ) : recordTab(id).kind === 'wageSettlement' ? (
          <WageSettlementTabLabel id={recordTab(id).recordId} />
        ) : recordTab(id).kind === 'return' ? (
          <ReturnTabLabel id={recordTab(id).recordId} />
        ) : (
          <RecordTabLabel id={id} />
        )
        const selected = id === active
        return (
          <div
            role="presentation"
            className={cn(
              'workspace-tab flex shrink-0 items-center',
              selected && 'is-active',
            )}
            key={id}
          >
            <button
              id={`tab-${id}`}
              type="button"
              role="tab"
              aria-selected={selected}
              aria-controls={`panel-${id}`}
              tabIndex={selected ? 0 : -1}
              className={cn(
                'tab-target inline-flex h-full cursor-pointer items-center gap-2 px-3 text-xs font-medium whitespace-nowrap',
                id !== 'overview' && 'pr-1',
              )}
              onClick={() => onSelect(id)}
              onKeyDown={(event) => onTabKeyDown(event, id)}
            >
              <Icon size={14} strokeWidth={1.8} aria-hidden="true" />
              {title}
            </button>
            {id !== 'overview' && (
              <Button
                size="icon"
                className="mr-1.5 size-6"
                aria-label={module ? `Close ${label} tab` : undefined}
                aria-labelledby={
                  module ? undefined : `close-label-${id} tab-${id}`
                }
                title={module ? `Close ${label} tab` : 'Close record tab'}
                tabIndex={-1}
                onClick={() => onClose(id)}
              >
                <X size={13} aria-hidden="true" />
                {!module && (
                  <span className="sr-only" id={`close-label-${id}`}>
                    Close tab
                  </span>
                )}
              </Button>
            )}
          </div>
        )
      })}
    </div>
  )
}

function RecordTabLabel({ id }: { id: RecordTab }) {
  const { kind, recordId } = recordTab(id)
  const record = useRecord(recordId)
  if (kind === 'materialStock' && record.data?.kind === 'material')
    return <span className="max-w-36 truncate">{record.data.name} stock</span>
  if (kind === 'stock' && record.data?.kind === 'article')
    return (
      <span className="max-w-36 truncate">
        {recordLabel(record.data)} stock
      </span>
    )
  return (
    <span className="max-w-36 truncate">
      {record.data?.kind === kind
        ? recordLabel(record.data)
        : kind.charAt(0).toUpperCase() + kind.slice(1)}
    </span>
  )
}

function DispatchTabLabel({ id }: { id: string }) {
  const record = useDispatchRecord(id)
  return (
    <span className="max-w-36 truncate">
      {record.data?.source.posting.reference ?? 'Dispatch'}
    </span>
  )
}

function PaymentTabLabel({ id }: { id: string }) {
  const record = usePaymentRecord(id)
  return (
    <span className="max-w-36 truncate">
      {record.data?.posting.reference ?? 'Payment'}
    </span>
  )
}

function ReturnTabLabel({ id }: { id: string }) {
  const record = useReturnRecord(id)
  return (
    <span className="max-w-36 truncate">
      {record.data?.source.posting.reference ?? 'Return'}
    </span>
  )
}

function RefundTabLabel({ id }: { id: string }) {
  const record = useRefundRecord(id)
  return (
    <span className="max-w-36 truncate">
      {record.data?.source.posting.reference ?? 'Refund'}
    </span>
  )
}

function WagePaymentTabLabel({ id }: { id: string }) {
  const record = useWagePayment(id)
  return (
    <span className="max-w-36 truncate">
      {record.data?.current.source.posting.reference ?? 'Wage payment'}
    </span>
  )
}

function WageSettlementTabLabel({ id }: { id: string }) {
  const record = useSettlement(id)
  return (
    <span className="max-w-36 truncate">
      {record.data?.settlement.source.posting.reference ??
        'Production settlement'}
    </span>
  )
}

function SupplierTransactionTabLabel({ id }: { id: string }) {
  const record = useSupplierTransaction(id)
  return (
    <span className="max-w-36 truncate">
      {record.data?.[0]?.source.posting.reference ??
        'Supplier or material transaction'}
    </span>
  )
}
