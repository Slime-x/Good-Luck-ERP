import { SupplierTransactionDetail } from '../suppliers/detail'
import { WagePaymentDetail, WageSettlementDetail } from '../wages/history'
import { RefundDetail } from '../returns/refunds'
import { ReturnDetail } from '../returns/workspace'
import { PaymentDetail } from '../payments/detail'
import { DispatchDetail } from '../dispatch/detail'
import { ArticleInventory } from '../inventory/article'
import { StockWorkspace } from '../opening/stock'
import { Button } from '../components/ui/button'
import { type RecordTab, recordTab, type TabId } from '../workspace/record-tabs'
import { ArticleDetail } from './catalogue'
import { useRecord } from './data'
import { CustomerDetail } from './customers'
import { SupplierDetail } from './suppliers'
import { Heading, Load, Message } from './ui'

export function RecordView({
  tab,
  onOpen,
}: {
  tab: RecordTab
  onOpen: (tab: TabId) => void
}) {
  const { kind, recordId } = recordTab(tab)
  if (
    kind === 'purchase' ||
    kind === 'supplierPayment' ||
    kind === 'advanceApplication' ||
    kind === 'consumption'
  )
    return (
      <div className="workspace-content mx-auto max-w-[1120px]">
        <SupplierTransactionDetail id={recordId} onOpen={onOpen} />
      </div>
    )
  if (kind === 'wagePayment' || kind === 'wageSettlement')
    return (
      <div className="workspace-content mx-auto max-w-[1120px]">
        {kind === 'wagePayment' ? (
          <WagePaymentDetail id={recordId} onOpen={onOpen} />
        ) : (
          <WageSettlementDetail id={recordId} onOpen={onOpen} />
        )}
      </div>
    )
  if (kind === 'refund')
    return (
      <div className="workspace-content mx-auto max-w-[1120px]">
        <RefundDetail id={recordId} onOpen={onOpen} />
      </div>
    )
  if (kind === 'return')
    return (
      <div className="workspace-content mx-auto max-w-[1120px]">
        <ReturnDetail id={recordId} onOpen={onOpen} />
      </div>
    )
  return kind === 'dispatch' || kind === 'payment' ? (
    <div className="workspace-content mx-auto max-w-[1120px]">
      {kind === 'dispatch' ? (
        <DispatchDetail id={recordId} onOpen={onOpen} />
      ) : (
        <PaymentDetail id={recordId} onOpen={onOpen} />
      )}
    </div>
  ) : (
    <MasterRecordView tab={tab} onOpen={onOpen} />
  )
}

function MasterRecordView({
  tab,
  onOpen,
}: {
  tab: RecordTab
  onOpen: (tab: TabId) => void
}) {
  const { kind, recordId, module } = recordTab(tab)
  const record = useRecord(recordId)
  return (
    <div className="workspace-content mx-auto max-w-[1120px]">
      <Load queries={[record]}>
        {() => {
          const data = record.data
          if (data?.kind === 'material' && kind === 'materialStock')
            return (
              <>
                <Heading title={`${data.name} stock`}>
                  <Button variant="outline" onClick={() => onOpen('materials')}>
                    Materials
                  </Button>
                </Heading>
                <StockWorkspace
                  kind="material"
                  material={data}
                  onOpen={onOpen}
                />
              </>
            )
          if (data?.kind === 'article' && kind === 'stock')
            return <ArticleInventory article={data} onOpen={onOpen} />
          if (data?.kind === 'article' && kind === 'article')
            return <ArticleDetail article={data} />
          if (data?.kind === 'customer' && kind === 'customer')
            return <CustomerDetail record={data} onOpen={onOpen} />
          if (data?.kind === 'supplier' && kind === 'supplier')
            return <SupplierDetail record={data} onOpen={onOpen} />
          return (
            <>
              <Heading title="Record unavailable">
                <Button variant="outline" onClick={() => onOpen(module)}>
                  Back to list
                </Button>
              </Heading>
              <Message>Open a record from its list.</Message>
            </>
          )
        }}
      </Load>
    </div>
  )
}
