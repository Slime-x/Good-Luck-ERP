import { useCallback } from 'react'
import { useList, useQuery } from '../master/data'
import { Details, Table } from '../master/ui'
import { accounting } from '../native/accounting'
import { dispatch, type DispatchStockImpact } from '../native/dispatch'
import type {
  CustomerReplay,
  DispatchShortage,
  MaterialShortage,
  ReviewedStock,
  SupplierReplay,
} from '../native/historical'
import { openingInventory } from '../native/opening-inventory'
import { suppliers } from '../native/suppliers'
import { npr } from '../opening/posting'
import { formatStockQuantity, StockReview } from '../returns/review'

export const nprChange = (before: string, after: string) =>
  `${npr(before)} → ${npr(after)}`

export function customerConfirmation(plan?: CustomerReplay) {
  return [
    ...(plan?.affectedManualReceipts.length
      ? ['Confirm these replacement manual receipt allocations and waivers.']
      : []),
    ...(plan?.approvedAdvanceChanges.length
      ? ['Confirm these named advance funding amendments.']
      : []),
  ]
}

export function CustomerImpact({
  plan,
  customerId,
}: {
  plan: CustomerReplay
  customerId: string
}) {
  const receipts = useQuery(
    useCallback(() => accounting.history({ customerId }), [customerId]),
  )
  const sales = useQuery(
    useCallback(() => dispatch.customer(customerId), [customerId]),
  )
  const receiptReference = (id: string) =>
    receipts.data?.find((row) => row.eventId === id)?.reference ?? id
  const dispatchReference = (id: string) =>
    sales.data?.history.find((row) => row.eventId === id)?.reference ?? id
  return (
    <>
      <Details
        entries={[
          [
            'Outstanding before and after',
            nprChange(plan.outstandingBefore, plan.outstandingAfter),
          ],
          [
            'Advance before and after',
            nprChange(plan.advanceBefore, plan.advanceAfter),
          ],
          ['Estimated realised margin change', npr(plan.estimatedMarginChange)],
        ]}
      />
      {(plan.affectedManualReceipts.length > 0 ||
        plan.approvedAdvanceChanges.length > 0) && (
        <div className="space-y-2 text-sm">
          {plan.affectedManualReceipts.length > 0 && (
            <p>
              Reviewed manual receipts ·{' '}
              {plan.affectedManualReceipts.map(receiptReference).join(', ')}
            </p>
          )}
          {plan.approvedAdvanceChanges.map(
            ({ dispatchId, reason, sources }) => (
              <p key={dispatchId}>
                Advance for {dispatchReference(dispatchId)} ·{' '}
                {sources
                  .map(
                    ({ receiptId, amount }) =>
                      `${receiptReference(receiptId)} ${npr(amount)}`,
                  )
                  .join(', ') || npr('0')}{' '}
                · {reason}
              </p>
            ),
          )}
        </div>
      )}
      {!!(plan.allocationChanges.length || plan.affectedReturns?.length) && (
        <details className="space-y-2">
          <summary className="cursor-pointer">
            Affected customer transactions
          </summary>
          {plan.allocationChanges.length > 0 && (
            <Table
              columns={[
                'Transaction',
                'Obligation',
                'Cash change',
                'Waiver change',
                'Realised estimate change',
              ]}
            >
              {plan.allocationChanges.map((row, index) => (
                <tr key={index}>
                  <td>{row.affectedReference}</td>
                  <td>{row.obligationReference}</td>
                  <td>{npr(row.cashChange)}</td>
                  <td>{npr(row.waiverChange)}</td>
                  <td>
                    {row.estimatedMarginChange === null
                      ? 'Unknown'
                      : npr(row.estimatedMarginChange)}
                  </td>
                </tr>
              ))}
            </Table>
          )}
          {!!plan.affectedReturns?.length && (
            <Table
              columns={[
                'Return',
                'Debt reduction',
                'Advance created',
                'Realised estimate change',
              ]}
            >
              {plan.affectedReturns.map((row) => (
                <tr key={row.eventId}>
                  <td>{row.reference}</td>
                  <td>{npr(row.accounting.debtReduction)}</td>
                  <td>{npr(row.accounting.advanceCreated)}</td>
                  <td>{npr(row.accounting.knownRealisedMarginChange)}</td>
                </tr>
              ))}
            </Table>
          )}
        </details>
      )}
    </>
  )
}

export function SupplierImpact({ plan }: { plan: SupplierReplay }) {
  const id = plan.after.supplierId
  const transactions = useQuery(
    useCallback(() => suppliers.history({ supplierId: id }), [id]),
  )
  const opening = useQuery(
    useCallback(() => openingInventory.accountHistory(id), [id]),
  )
  const reference = (id: string) =>
    transactions.data?.find((row) => row.source.posting.eventId === id)?.source
      .posting.reference ??
    opening.data?.find((row) => row.source.posting.eventId === id)?.source
      .posting.reference ??
    id
  const describe = (
    rows: SupplierReplay['allocationChanges'][number]['before'],
  ) =>
    rows
      .map(
        ({ paymentId, obligationId, amount }) =>
          `${reference(paymentId)} → ${reference(obligationId)} · ${npr(amount)}`,
      )
      .join('; ') || 'None'
  return (
    <>
      <Details
        entries={[
          [
            'Payable before and after',
            nprChange(plan.before.outstanding, plan.after.outstanding),
          ],
          [
            'Advance before and after',
            nprChange(plan.before.advance, plan.after.advance),
          ],
          [
            'Actual cash paid before and after',
            nprChange(plan.before.actualCashPaid, plan.after.actualCashPaid),
          ],
          ...(plan.changedManualPayments.length
            ? [
                [
                  'Reviewed manual payments',
                  plan.changedManualPayments.map(reference).join(', '),
                ] as const,
              ]
            : []),
        ]}
      />
      {!!plan.allocationChanges.length && (
        <details className="space-y-2">
          <summary className="cursor-pointer">
            Affected supplier allocations
          </summary>
          <Table columns={['Transaction', 'Before', 'After']}>
            {plan.allocationChanges.map(({ source, before, after }) => (
              <tr key={source.posting.eventId}>
                <td>{source.posting.reference}</td>
                <td>{describe(before)}</td>
                <td>{describe(after)}</td>
              </tr>
            ))}
          </Table>
        </details>
      )}
    </>
  )
}

export function dispatchShortages(stock: ReviewedStock): DispatchShortage[] {
  return (stock.dispatchDeductions ?? [])
    .filter((row) => row.requiresShortageConfirmation)
    .map(({ eventId, colourId }) => ({ eventId, colourId }))
}

export function MaterialWarnings({ items }: { items: MaterialShortage[] }) {
  const materials = useList('material')
  return items.map((row) => (
    <p
      key={`${row.eventId}:${row.materialId}`}
      role="status"
      className="text-sm"
    >
      {row.reference} ({row.businessDate} AD) uses {row.required} of{' '}
      {materials.data?.find((item) => item.id === row.materialId)?.name ??
        row.materialId}{' '}
      and leaves a balance of {row.resultingQuantity}.
    </p>
  ))
}

export function HistoricalStockImpact({
  stock,
  target,
}: {
  stock: ReviewedStock
  target?: DispatchStockImpact[]
}) {
  const colours = useList('colour')
  const label = (id: string) =>
    colours.data?.find((item) => item.id === id)?.name ?? id
  return (
    <>
      {target
        ?.filter((row) => row.requiresShortageConfirmation)
        .map((row) => (
          <p key={row.colourId} role="status" className="text-sm">
            {label(row.colourId)} adds {row.addedShortagePairs} short pairs and
            leaves {row.after.shortagePairs} short pairs.
          </p>
        ))}
      {stock.dispatchDeductions
        ?.filter((row) => row.requiresShortageConfirmation)
        .map((row) => (
          <p
            key={`${row.eventId}:${row.colourId}`}
            role="status"
            className="text-sm"
          >
            {row.reference} ({row.businessDate} AD) leaves{' '}
            {row.resultingShortagePairs} short pairs for {label(row.colourId)}.
          </p>
        ))}
      <MaterialWarnings items={stock.manualMaterialShortages ?? []} />
      {(stock.balances.length > 0 ||
        stock.movements.length > 0 ||
        stock.shortages.length > 0 ||
        !!stock.dispatchDeductions?.length) && (
        <details className="space-y-2" open={stock.shortages.length > 0}>
          <summary className="cursor-pointer">
            Inventory balances and movements
          </summary>
          <StockReview stock={stock} />
          {!!stock.dispatchDeductions?.length && (
            <Table
              columns={[
                'Affected dispatch',
                'Colour',
                'Deduction before',
                'Deduction after',
              ]}
            >
              {stock.dispatchDeductions.map((row) => (
                <tr key={`${row.eventId}:${row.colourId}`}>
                  <td>
                    {row.reference} · {row.businessDate}
                  </td>
                  <td>{label(row.colourId)}</td>
                  <td>{formatStockQuantity(row.before)}</td>
                  <td>{formatStockQuantity(row.after)}</td>
                </tr>
              ))}
            </Table>
          )}
        </details>
      )}
    </>
  )
}

export function stockConfirmations(
  stock: ReviewedStock,
  immediate: string[] = [],
) {
  return [
    ...(immediate.length || dispatchShortages(stock).length
      ? ['Confirm the listed finished-stock shortages.']
      : []),
    ...(stock.shortages.length
      ? ['Confirm the listed automatic carton shortages.']
      : []),
    ...(stock.manualMaterialShortages?.length
      ? ['Confirm the listed material consumption shortages.']
      : []),
  ]
}
