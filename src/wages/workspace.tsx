import { useCallback, useState } from 'react'
import { Button } from '../components/ui/button'
import { useQuery } from '../master/data'
import { value } from '../master/editor'
import {
  Details,
  Field,
  Heading,
  Load,
  Message,
  Page,
  Section,
  Select,
  Table,
} from '../master/ui'
import { type Department } from '../native/production'
import {
  wages,
  type CoverageSelection,
  type WageDepartment,
  type WagePeriod,
} from '../native/wages'
import { npr } from '../opening/posting'
import { useFinancialSummary } from './financial'
import { PeriodFilter } from '../production/period'
import type { TabId } from '../workspace/record-tabs'
import { departmentNames, PaymentEditor, WageEditor } from './editor'
import { PaymentHistory, SettlementHistory } from './history'

type Calendar = 'bs' | 'ad'
type SettlementDraft = { selection: CoverageSelection; paymentId?: string }

function useDepartmentWages(department: Department, period: WagePeriod) {
  return useQuery(
    useCallback(
      () => wages.departmentSummary({ department, period }),
      [department, period],
    ),
  )
}

export function WagesWorkspace({ onOpen }: { onOpen: (tab: TabId) => void }) {
  const [department, setDepartment] = useState<WageDepartment>('shoe')
  return (
    <>
      <Heading title="Wages" />
      <div
        role="group"
        aria-label="Wage department"
        className="mb-5 flex flex-wrap gap-2"
      >
        {(['shoe', 'upper', 'packing'] as const).map((item) => (
          <Button
            key={item}
            aria-pressed={item === department}
            variant={item === department ? 'primary' : 'outline'}
            onClick={() => setDepartment(item)}
          >
            {departmentNames[item]}
          </Button>
        ))}
      </div>
      {department === 'packing' ? (
        <PackingWages onOpen={onOpen} />
      ) : (
        <ProductionWages
          key={department}
          department={department}
          onOpen={onOpen}
        />
      )}
    </>
  )
}

function ProductionWages({
  department,
  onOpen,
}: {
  department: Department
  onOpen: (tab: TabId) => void
}) {
  const [calendar, setCalendar] = useState<Calendar>('bs')
  const [period, setPeriod] = useState<WagePeriod>({})
  const [status, setStatus] = useState('all')
  const [selected, setSelected] = useState<string[]>([])
  const [paymentEditor, setPaymentEditor] = useState(false)
  const [settlement, setSettlement] = useState<SettlementDraft>()
  const [lastPayment, setLastPayment] = useState<{
    eventId: string
    reference: string
  }>()
  const [notice, setNotice] = useState('')
  const query = useDepartmentWages(department, period)
  const rows = query.data?.production ?? []
  const matching = rows.filter(
    (row) =>
      status === 'all' ||
      (status === 'paid' ? row.settlement : !row.settlement),
  )
  const unpaid = matching
    .filter((row) => !row.settlement)
    .map((row) => row.source.posting.eventId)
  const checked = unpaid.filter((id) => selected.includes(id))
  const selection: CoverageSelection = { mode: 'records', eventIds: checked }

  function changePeriod(next: WagePeriod) {
    setPeriod(next)
    setSelected([])
  }
  return (
    <div className="space-y-5">
      <Section
        title={`${departmentNames[department]} wages`}
        action={
          <Button variant="primary" onClick={() => setPaymentEditor(true)}>
            Record wage payment
          </Button>
        }
      >
        <PeriodFilter
          calendar={calendar}
          onCalendar={setCalendar}
          onRange={changePeriod}
          label="Wage period"
        />
        {notice && (
          <p role="status" className="text-sm">
            {notice}
          </p>
        )}
        {lastPayment && (
          <div className="flex flex-wrap gap-2">
            <Button
              variant="outline"
              onClick={() => onOpen(`wagePayment:${lastPayment.eventId}`)}
            >
              Open {lastPayment.reference}
            </Button>
            {checked.length > 0 && (
              <Button
                variant="outline"
                onClick={() =>
                  setSettlement({ selection, paymentId: lastPayment.eventId })
                }
              >
                Review selected coverage for {lastPayment.reference}
              </Button>
            )}
          </div>
        )}
        <Load queries={[query]}>
          {() => {
            const summary = query.data!
            return (
              <Details
                entries={[
                  ['Total production pairs', summary.totalPairs],
                  ['Settled pairs', summary.settledPairs],
                  ['Unsettled pairs', summary.unsettledPairs],
                  ['Unsettled production days', summary.unsettledDays],
                  ['Actual wage payments', npr(summary.actualPayments)],
                ]}
                className="lg:grid-cols-5"
              />
            )
          }}
        </Load>
      </Section>
      <Section title="Production coverage">
        <div className="flex flex-wrap items-end gap-3">
          <Field label="Production status">
            <Select
              value={status}
              onChange={(event) => setStatus(event.target.value)}
            >
              <option value="all">All production</option>
              <option value="paid">Paid</option>
              <option value="unpaid">Unpaid</option>
            </Select>
          </Field>
          <Button
            variant="outline"
            disabled={!unpaid.length}
            onClick={() =>
              setSelected(checked.length === unpaid.length ? [] : unpaid)
            }
          >
            {unpaid.length > 0 && checked.length === unpaid.length
              ? 'Clear selection'
              : 'Select all unpaid'}
          </Button>
          <Button
            variant="primary"
            disabled={!checked.length}
            onClick={() => setSettlement({ selection })}
          >
            Review settlement{checked.length ? ` (${checked.length})` : ''}
          </Button>
          {period.fromDate &&
          period.throughDate &&
          query.data?.unsettledDays ? (
            <Button
              variant="outline"
              onClick={() =>
                setSettlement({
                  selection: {
                    mode: 'period',
                    period: {
                      fromDate: period.fromDate!,
                      throughDate: period.throughDate!,
                    },
                  },
                })
              }
            >
              Review settlement for period
            </Button>
          ) : null}
        </div>
        <Load queries={[query]}>
          {() =>
            matching.length ? (
              <Page key={JSON.stringify([period, status])} rows={matching}>
                {(page) => (
                  <Table
                    columns={[
                      'Select',
                      `Production date (${calendar.toUpperCase()})`,
                      'Reference',
                      'Pairs',
                      'Status',
                      'Settlement',
                    ]}
                  >
                    {page.map(
                      ({ source, dates, pairs, settlement: coverage }) => {
                        const { eventId, reference } = source.posting
                        return (
                          <tr key={eventId}>
                            <td>
                              {!coverage && (
                                <input
                                  type="checkbox"
                                  aria-label={`Select production ${reference}`}
                                  checked={selected.includes(eventId)}
                                  onChange={(event) =>
                                    setSelected(
                                      event.target.checked
                                        ? [...selected, eventId]
                                        : selected.filter(
                                            (id) => id !== eventId,
                                          ),
                                    )
                                  }
                                />
                              )}
                            </td>
                            <td>{dates[calendar]}</td>
                            <td>{reference}</td>
                            <td>{pairs}</td>
                            <td>{coverage ? 'Paid' : 'Unpaid'}</td>
                            <td>
                              {coverage && (
                                <Button
                                  className="h-auto px-0 text-foreground underline underline-offset-4"
                                  onClick={() =>
                                    onOpen(
                                      `wageSettlement:${coverage.source.posting.eventId}`,
                                    )
                                  }
                                >
                                  {coverage.source.posting.reference}
                                </Button>
                              )}
                            </td>
                          </tr>
                        )
                      },
                    )}
                  </Table>
                )}
              </Page>
            ) : (
              <Message>No production matches this view.</Message>
            )
          }
        </Load>
      </Section>
      <SettlementHistory
        department={department}
        period={period}
        calendar={calendar}
        onOpen={onOpen}
      />
      <PaymentHistory
        department={department}
        period={period}
        calendar={calendar}
        onOpen={onOpen}
      />
      {paymentEditor && (
        <PaymentEditor
          department={department}
          onDismiss={() => setPaymentEditor(false)}
          onPosted={(posting) => {
            setLastPayment(posting)
            setNotice(`Wage payment recorded · ${posting.reference}`)
          }}
        />
      )}
      {settlement && (
        <SettlementEditor
          department={department}
          draft={settlement}
          onDismiss={() => setSettlement(undefined)}
          onPosted={(reference) => {
            setSelected([])
            setNotice(`Production settled · ${reference}`)
          }}
        />
      )}
    </div>
  )
}

function SettlementEditor({
  department,
  draft,
  onDismiss,
  onPosted,
}: {
  department: Department
  draft: SettlementDraft
  onDismiss: () => void
  onPosted: (reference: string) => void
}) {
  const payments = useQuery(
    useCallback(
      () => wages.paymentHistory({ department, period: {} }),
      [department],
    ),
  )
  return (
    <WageEditor
      title={`Settle production · ${departmentNames[department]}`}
      fields={
        <Load queries={[payments]}>
          {() => (
            <Field label="Related wage payment (optional)">
              <Select name="paymentId" defaultValue={draft.paymentId ?? ''}>
                <option value="">No payment link</option>
                {payments
                  .data!.filter((row) => !row.reversed)
                  .map(({ source, dates, payment }) => (
                    <option
                      key={source.posting.eventId}
                      value={source.posting.eventId}
                    >
                      {source.posting.reference} · {dates.bs} BS ·{' '}
                      {npr(payment.amount)}
                    </option>
                  ))}
              </Select>
            </Field>
          )}
        </Load>
      }
      change={(form) => {
        if (!payments.data)
          throw new Error('Load the payment options before reviewing.')
        return {
          operation: 'settle',
          department,
          selection: draft.selection,
          paymentId: value(form, 'paymentId') || null,
        }
      }}
      onDismiss={onDismiss}
      onPosted={({ reference }) => onPosted(reference)}
    />
  )
}

function PackingWages({ onOpen }: { onOpen: (tab: TabId) => void }) {
  const [calendar, setCalendar] = useState<Calendar>('bs')
  const [period, setPeriod] = useState<WagePeriod>({})
  const [editing, setEditing] = useState(false)
  const [posted, setPosted] = useState<{ eventId: string; reference: string }>()
  const summary = useFinancialSummary(period)
  return (
    <div className="space-y-5">
      <Section
        title="Packing wages"
        action={
          <Button variant="primary" onClick={() => setEditing(true)}>
            Record packing payment
          </Button>
        }
      >
        <PeriodFilter
          calendar={calendar}
          onCalendar={setCalendar}
          onRange={setPeriod}
          label="Packing payment period"
        />
        <Load queries={[summary]}>
          {() => (
            <Details
              entries={[
                [
                  'Actual packing payments',
                  npr(summary.data!.payments.packing),
                ],
              ]}
            />
          )}
        </Load>
        {posted && (
          <Button
            variant="outline"
            onClick={() => onOpen(`wagePayment:${posted.eventId}`)}
          >
            Open {posted.reference}
          </Button>
        )}
      </Section>
      <PaymentHistory
        department="packing"
        period={period}
        calendar={calendar}
        onOpen={onOpen}
      />
      {editing && (
        <PaymentEditor
          department="packing"
          onDismiss={() => setEditing(false)}
          onPosted={setPosted}
        />
      )}
    </div>
  )
}
