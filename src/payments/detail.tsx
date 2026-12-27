import { ReceiptActions } from '../corrections/actions'
import { ReceiptDateAction } from '../corrections/customer-records'
import { CorrectionHistory, useCorrectionHistory } from '../corrections/review'
import { npr } from '../opening/posting'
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
  const history = useCorrectionHistory(id)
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
        const latest = history.data
          ?.filter((row) => row.effectiveCash !== null)
          .at(-1)
        const currentCash =
          latest?.effectiveCash ?? record.accounting.actualCash
        const voided = latest?.operation === 'receiptVoid'
        const currentDates = record.effectiveDates ?? record.accounting.dates
        return (
          <div className="space-y-5">
            <Heading title={record.posting.reference}>
              <Button variant="outline" onClick={() => onOpen('payments')}>
                Payments
              </Button>
              <ReceiptActions
                record={record}
                currentCash={currentCash}
                voided={voided}
              />
              {!voided && <ReceiptDateAction record={record} />}
            </Heading>
            <Details
              entries={[
                [
                  'Status',
                  voided
                    ? 'Voided'
                    : latest ||
                        (record.eventRevision !== undefined &&
                          record.eventRevision !== record.posting.revision)
                      ? 'Corrected'
                      : 'Posted',
                ],
                ['Effective actual receipt cash', npr(currentCash)],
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
                  `${currentDates.bs} BS · ${currentDates.ad} AD`,
                ],
                ...(currentDates.ad === record.accounting.dates.ad
                  ? []
                  : [
                      [
                        'Originally recorded date',
                        `${record.accounting.dates.bs} BS · ${record.accounting.dates.ad} AD`,
                      ] as const,
                    ]),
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
            <CorrectionHistory query={history} />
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
