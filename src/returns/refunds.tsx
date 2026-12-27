import { useCallback, useState } from 'react'
import { Button } from '../components/ui/button'
import { MistakenRefundAction } from '../corrections/customer-records'
import { CorrectionHistory, useCorrectionHistory } from '../corrections/review'
import { useList, useQuery } from '../master/data'
import { requestId, value } from '../master/editor'
import {
  Details,
  Field,
  Heading,
  Load,
  Message,
  Page,
  Picker,
  searchMatches,
  Section,
  Table,
  Text,
} from '../master/ui'
import type { Posting } from '../native/opening-inventory'
import { returns } from '../native/returns'
import { DatedPostingEditor, npr } from '../opening/posting'
import type { TabId } from '../workspace/record-tabs'

export function RefundEditor({
  onDismiss,
  onPosted,
}: {
  onDismiss: () => void
  onPosted: (posted: Posting) => void
}) {
  const customers = useList('customer')
  const [customerId, setCustomer] = useState('')
  const [returnId, setReturn] = useState('')
  const options = useQuery(
    useCallback(
      () =>
        customerId ? returns.refundOptions(customerId) : Promise.resolve([]),
      [customerId],
    ),
  )
  const selected = options.data?.find((row) => row.returnId === returnId)
  return (
    <DatedPostingEditor
      title="New cash refund"
      onDismiss={onDismiss}
      onPosted={onPosted}
      fields={
        <>
          <Load queries={[customers]}>
            {() => (
              <Picker
                label="Refund customer"
                name="customerId"
                value={customerId}
                required
                options={(customers.data ?? []).map((row) => ({
                  id: row.id,
                  label: row.name,
                }))}
                onSelect={(id) => {
                  setCustomer(id)
                  setReturn('')
                }}
              />
            )}
          </Load>
          <Load queries={[options]}>
            {() => (
              <Picker
                label="Refundable return advance"
                name="returnId"
                value={returnId}
                required
                disabled={!customerId}
                options={(options.data ?? []).map((row) => ({
                  id: row.returnId,
                  label: `${row.reference} · ${row.dates.bs} BS · ${npr(row.available)} available`,
                }))}
                onSelect={setReturn}
              />
            )}
          </Load>
          {selected && (
            <Details
              entries={[
                ['Available refundable balance', npr(selected.available)],
              ]}
            />
          )}
          {customerId && options.data?.length === 0 && (
            <Message>
              This customer has no unused cash-backed return advance.
            </Message>
          )}
          <Field label="Actual cash refund (NPR)">
            <Text name="amount" required inputMode="decimal" />
          </Field>
          <Field label="Refund method">
            <Text name="method" required maxLength={80} />
          </Field>
          <Field label="Refund note">
            <Text name="notes" maxLength={500} />
          </Field>
        </>
      }
      prepare={async (form, businessDate, allowBackdate) => {
        if (!selected) throw new Error('Choose an eligible return advance.')
        const draft = {
          customerId,
          returnId,
          businessDate,
          amount: value(form, 'amount'),
          method: value(form, 'method'),
          notes: value(form, 'notes'),
        }
        const review = await returns.previewRefund(draft)
        const id = requestId()
        return {
          summary: (
            <Details
              entries={[
                ['Source return', review.returnReference],
                [
                  'Available refundable balance',
                  npr(review.availableRefundable),
                ],
                ['Actual cash out', npr(review.cashOut)],
                ['Refundable after posting', npr(review.refundableAfter)],
                ['Customer outstanding after refund', npr(review.outstanding)],
                ['Customer advance after refund', npr(review.advanceAfter)],
                ['Refund method', draft.method],
              ]}
            />
          ),
          confirmation: 'I confirm this actual cash outflow.',
          confirmationError:
            'Confirm the actual cash outflow before posting the refund.',
          commit: () =>
            returns.writeRefund({
              requestId: id,
              expectedDataRevision: review.dataRevision,
              confirmed: true,
              allowBackdate,
              draft,
            }),
        }
      }}
    />
  )
}

export function RefundHistory({
  onOpen,
  customerId,
}: {
  onOpen: (tab: TabId) => void
  customerId?: string
}) {
  const [search, setSearch] = useState('')
  const history = useQuery(
    useCallback(() => returns.refunds({ customerId }), [customerId]),
  )
  return (
    <Section title="Refund history">
      <Field label="Search refunds">
        <Text
          placeholder="Reference, customer, return, method or date"
          value={search}
          onChange={(event) => setSearch(event.target.value)}
        />
      </Field>
      <Load queries={[history]}>
        {() => {
          const rows = (history.data ?? []).filter((row) =>
            searchMatches(
              search,
              row.source.posting.reference,
              row.returnReference,
              row.customerName,
              row.method,
              row.dates.bs,
              row.dates.ad,
            ),
          )
          return rows.length ? (
            <Page key={search} rows={rows}>
              {(page) => (
                <Table
                  columns={[
                    'Refund reference',
                    'Date',
                    'Customer',
                    'Source return',
                    'Actual cash out',
                    'Method',
                  ]}
                >
                  {page.map((row) => (
                    <tr key={row.source.posting.eventId}>
                      <td>
                        <Button
                          className="underline"
                          onClick={() =>
                            onOpen(`refund:${row.source.posting.eventId}`)
                          }
                        >
                          {row.source.posting.reference}
                        </Button>
                      </td>
                      <td>
                        {row.dates.bs} BS · {row.dates.ad} AD
                      </td>
                      <td>{row.customerName}</td>
                      <td>{row.returnReference}</td>
                      <td>{npr(row.cashOut)}</td>
                      <td>{row.method}</td>
                    </tr>
                  ))}
                </Table>
              )}
            </Page>
          ) : (
            <Message>No refunds match this search.</Message>
          )
        }}
      </Load>
    </Section>
  )
}

export function useRefundRecord(eventId: string) {
  return useQuery(
    useCallback(async () => {
      const [row] = await returns.refunds({ eventId })
      if (!row) throw new Error('This refund is unavailable.')
      return row
    }, [eventId]),
  )
}

export function RefundDetail({
  id,
  onOpen,
}: {
  id: string
  onOpen: (tab: TabId) => void
}) {
  const query = useRefundRecord(id)
  const history = useCorrectionHistory(id)
  return (
    <Load queries={[query]}>
      {() => {
        const row = query.data!
        return (
          <div className="space-y-4">
            <Heading title={row.source.posting.reference}>
              <Button variant="outline" onClick={() => onOpen('payments')}>
                Payments
              </Button>
              <MistakenRefundAction record={row} />
            </Heading>
            <Details
              entries={[
                [
                  'Status',
                  row.cashOut === '0.00'
                    ? 'Voided mistaken entry'
                    : row.source.eventRevision === row.source.posting.revision
                      ? 'Posted refund'
                      : 'Corrected refund',
                ],
                ['Business date', `${row.dates.bs} BS · ${row.dates.ad} AD`],
                [
                  'Customer',
                  <Button
                    className="underline"
                    onClick={() => onOpen(`customer:${row.customerId}`)}
                  >
                    {row.customerName}
                  </Button>,
                ],
                [
                  'Source return',
                  <Button
                    className="underline"
                    onClick={() => onOpen(`return:${row.returnId}`)}
                  >
                    {row.returnReference}
                  </Button>,
                ],
                ['Actual cash out', npr(row.cashOut)],
                [
                  'Originally recorded cash out',
                  npr(row.originallyRecordedCashOut ?? row.cashOut),
                ],
                ['Method', row.method],
                ['Notes', row.notes],
                ['Recorded at (UTC)', row.source.postedAtUtc],
              ]}
            />
            <CorrectionHistory query={history} />
          </div>
        )
      }}
    </Load>
  )
}
