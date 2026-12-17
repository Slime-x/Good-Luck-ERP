import { RefundEditor, RefundHistory } from '../returns/refunds'
import { useState } from 'react'
import { Button } from '../components/ui/button'
import { useList } from '../master/data'
import { Heading, Load } from '../master/ui'
import { type TabId } from '../workspace/record-tabs'
import { PaymentEditor } from './editor'
import { PaymentHistory, PaymentLink } from './history'
import { type Posting } from '../native/opening-inventory'

export function PaymentWorkspace({ onOpen }: { onOpen: (tab: TabId) => void }) {
  const customers = useList('customer')
  const [editing, setEditing] = useState<'payment' | 'settlement' | 'refund'>()
  const [posted, setPosted] = useState<{
    receipt: Posting
    settlement: boolean
  }>()
  return (
    <div className="space-y-5">
      <Heading title="Payments">
        <Button
          variant="primary"
          disabled={!customers.data?.length}
          onClick={() => setEditing('payment')}
        >
          New payment
        </Button>
        <Button
          variant="outline"
          disabled={!customers.data?.length}
          onClick={() => setEditing('settlement')}
        >
          New settlement
        </Button>
        <Button
          variant="outline"
          disabled={!customers.data?.length}
          onClick={() => setEditing('refund')}
        >
          New cash refund
        </Button>
      </Heading>
      <Load queries={[customers]}>
        {() =>
          !customers.data?.length && (
            <Button variant="outline" onClick={() => onOpen('customers')}>
              Open Customers to add a customer
            </Button>
          )
        }
      </Load>
      {posted && (
        <p role="status" className="text-sm">
          {posted.settlement ? 'Settlement posted' : 'Payment posted'}{' '}
          <PaymentLink row={posted.receipt} onOpen={onOpen} />
        </p>
      )}
      <PaymentHistory onOpen={onOpen} />
      <RefundHistory onOpen={onOpen} />
      {editing === 'refund' && (
        <RefundEditor
          onDismiss={() => setEditing(undefined)}
          onPosted={(row) => onOpen(`refund:${row.eventId}`)}
        />
      )}
      {editing && editing !== 'refund' && customers.data && (
        <PaymentEditor
          customers={customers.data}
          settlement={editing === 'settlement'}
          onDismiss={() => setEditing(undefined)}
          onPosted={(receipt) =>
            setPosted({ receipt, settlement: editing === 'settlement' })
          }
        />
      )}
    </div>
  )
}
