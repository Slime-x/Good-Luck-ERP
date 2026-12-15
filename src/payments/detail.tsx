import { useCallback } from 'react'
import { Button } from '../components/ui/button'
import { useQuery } from '../master/data'
import { Details, Heading, Load, Section } from '../master/ui'
import { accounting } from '../native/accounting'
import { master } from '../native/master'
import { type TabId } from '../workspace/record-tabs'
import { ReceiptReview } from './review'

export function usePaymentRecord(id: string) {
  return useQuery(useCallback(() => accounting.receipt(id), [id]))
}

export function PaymentDetail({
  id,
  onOpen,
}: {
  id: string
  onOpen: (tab: TabId) => void
}) {
  const query = usePaymentRecord(id)
  const customerId = query.data?.accounting.customerId
  const customer = useQuery(
    useCallback(
      () => (customerId ? master.get(customerId) : Promise.resolve(null)),
      [customerId],
    ),
  )
  return (
    <Load queries={[query, customer]}>
      {() => {
        const record = query.data!
        return (
          <div className="space-y-5">
            <Heading title={record.posting.reference}>
              <Button variant="outline" onClick={() => onOpen('payments')}>
                Payments
              </Button>
            </Heading>
            <Details
              entries={[
                [
                  'Customer',
                  customer.data?.kind === 'customer' ? (
                    <Button
                      className="underline"
                      onClick={() =>
                        onOpen(`customer:${record.accounting.customerId}`)
                      }
                    >
                      {customer.data.name}
                    </Button>
                  ) : (
                    record.accounting.customerId
                  ),
                ],
                [
                  'Business date',
                  `${record.accounting.dates.bs} BS · ${record.accounting.dates.ad} AD`,
                ],
                ['Method', record.method],
                [
                  'Allocation',
                  record.allocationMode === 'fifo'
                    ? 'Automatic FIFO'
                    : 'Manual',
                ],
                ['Notes', record.notes],
                ['Posted at (UTC)', record.postedAtUtc],
              ]}
            />
            <Section
              title={
                record.allocationMode === 'settlement'
                  ? 'Settlement at posting'
                  : 'Receipt at posting'
              }
            >
              <ReceiptReview
                preview={record.accounting}
                settlement={record.allocationMode === 'settlement'}
              />
            </Section>
          </div>
        )
      }}
    </Load>
  )
}
