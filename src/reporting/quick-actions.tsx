import { useState } from 'react'
import { Button } from '../components/ui/button'
import { useList } from '../master/data'
import { DispatchEditor } from '../dispatch/editor'
import { PaymentEditor } from '../payments/editor'
import { ProductionEditor } from '../production/editor'
import { PurchaseEditor } from '../suppliers/purchases'
import { ConsumptionEditor } from '../suppliers/consumption'

export function QuickActions() {
  const [action, setAction] = useState<string>()
  const [notice, setNotice] = useState('')
  const customers = useList('customer', undefined, false)
  const articles = useList('article')
  const colours = useList('colour')
  const materials = useList('material')
  const choices = {
    articles: articles.data ?? [],
    colours: colours.data ?? [],
    materials: materials.data ?? [],
  }
  const close = () => setAction(undefined)
  const posted = (reference: string) => setNotice('Posted · ' + reference)
  const byReference = ({ reference }: { reference: string }) =>
    posted(reference)
  return (
    <>
      <div className="flex flex-wrap gap-2">
        <Button
          variant="outline"
          disabled={!colours.data?.length || !materials.data}
          onClick={() => setAction('production')}
        >
          Record shoe production
        </Button>
        <Button
          variant="outline"
          disabled={!customers.data?.length || !colours.data?.length}
          onClick={() => setAction('dispatch')}
        >
          New dispatch
        </Button>
        <Button
          variant="outline"
          disabled={!customers.data?.length}
          onClick={() => setAction('payment')}
        >
          New customer payment
        </Button>
        <Button variant="outline" onClick={() => setAction('purchase')}>
          New material purchase
        </Button>
        <Button variant="outline" onClick={() => setAction('consumption')}>
          Record material consumption
        </Button>
      </div>
      {notice && (
        <p role="status" className="text-sm">
          {notice}
        </p>
      )}
      {action === 'production' && (
        <ProductionEditor
          department="shoe"
          edit={{ operation: 'post' }}
          choices={choices}
          onDismiss={close}
          onPosted={posted}
        />
      )}
      {action === 'dispatch' && (
        <DispatchEditor
          {...choices}
          customers={customers.data ?? []}
          onDismiss={close}
          onPosted={byReference}
        />
      )}
      {action === 'payment' && (
        <PaymentEditor
          customers={customers.data ?? []}
          onDismiss={close}
          onPosted={byReference}
        />
      )}
      {action === 'purchase' && (
        <PurchaseEditor onDismiss={close} onPosted={byReference} />
      )}
      {action === 'consumption' && (
        <ConsumptionEditor onDismiss={close} onPosted={byReference} />
      )}
    </>
  )
}
