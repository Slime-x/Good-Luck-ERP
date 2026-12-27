import { Details, Table } from '../master/ui'
import { useList } from '../master/data'
import type {
  CustomerReturnPreview,
  LinkedReturnQuote,
} from '../native/returns'
import { npr } from '../opening/posting'
import type { ProductionImpact } from '../native/production'
import type { StockItem, StockQuantity } from '../native/opening-inventory'

export function formatStockQuantity(value: StockQuantity, capacity?: number) {
  if (value.kind === 'material') return value.quantity
  const packed = capacity
    ? BigInt(value.packedPairs) / BigInt(capacity)
    : value.packedPairs
  return `${packed} ${capacity ? 'cartons' : 'packed pairs'} · ${value.unpackedPairs} unpacked · ${value.damagedPairs} damaged · ${value.shortagePairs ?? '0'} short`
}

export function StockReview({ stock }: { stock: ProductionImpact }) {
  const materials = useList('material')
  const colours = useList('colour')
  const articles = useList('article')
  const label = (item: StockItem) => {
    if (item.kind === 'material')
      return (
        materials.data?.find((row) => row.id === item.materialId)?.name ??
        'Carton material'
      )
    const article = articles.data?.find(
      (row) => row.id === item.articleId,
    )?.articleNumber
    const colour = colours.data?.find((row) => row.id === item.colourId)?.name
    return [article, colour].filter(Boolean).join(' · ') || 'Finished stock'
  }
  return (
    <>
      {stock.balances.length > 0 && (
        <Table columns={['Stock balance', 'Before', 'After']}>
          {stock.balances.map(({ item, before, after }) => {
            const capacity =
              item.kind === 'finished' ? item.packing.pairsPerCarton : undefined
            return (
              <tr
                key={item.kind === 'finished' ? item.colourId : item.materialId}
              >
                <td>{label(item)}</td>
                <td>{formatStockQuantity(before, capacity)}</td>
                <td>{formatStockQuantity(after, capacity)}</td>
              </tr>
            )
          })}
        </Table>
      )}
      {stock.movements.length > 0 && (
        <Table
          columns={[
            'Affected transaction',
            'Stock or carton movement',
            'Before',
            'After',
          ]}
        >
          {stock.movements.map((row, index) => {
            const finished = row.item.kind === 'finished' ? row.item : undefined
            return (
              <tr key={index}>
                <td>
                  {row.reference} · {row.businessDate} AD
                </td>
                <td>{label(row.item)}</td>
                <td>
                  {formatStockQuantity(
                    row.before,
                    finished?.packing.pairsPerCarton,
                  )}
                </td>
                <td>
                  {formatStockQuantity(
                    row.after,
                    finished?.packing.pairsPerCarton,
                  )}
                </td>
              </tr>
            )
          })}
        </Table>
      )}
      {stock.shortages.map((row) => (
        <p
          key={`${row.reference}-${row.materialId}`}
          role="status"
          className="text-sm"
        >
          Carton shortage on {row.reference} ({row.businessDate} AD). Uses{' '}
          {row.cartonsUsed} cartons and leaves {row.resultingQuantity}.
        </p>
      ))}
    </>
  )
}

export function ReturnReview({
  review,
  quote,
  name,
}: {
  review: Pick<
    CustomerReturnPreview,
    | 'lines'
    | 'credit'
    | 'knownSellableCostToReverse'
    | 'knownDamagedCostToRetain'
    | 'pairsWithUnknownCost'
    | 'accounting'
  >
  quote?: LinkedReturnQuote
  name: (article: string, colour: string) => string
}) {
  const { accounting } = review
  return (
    <div className="grid gap-3">
      {quote && (
        <p className="text-sm">
          Original dispatch {quote.dispatch.posting.reference} ·{' '}
          {quote.dispatch.businessDate} AD
        </p>
      )}
      <Table
        columns={[
          'Variant',
          ...(quote
            ? [
                'Original pairs',
                'Previously returned',
                'Remaining after return',
                'Credit per pair',
              ]
            : []),
          'Sellable packed pairs',
          'Sellable unpacked pairs',
          'Damaged pairs',
          'Return credit',
        ]}
      >
        {review.lines.map((line, index) => {
          const quoted = quote?.lines.find(
            (row) => row.position === line.dispatchPosition,
          )
          return (
            <tr key={index}>
              <td>{name(line.articleId, line.colourId)}</td>
              {quote && (
                <>
                  <td>{quoted?.original.totals.pairs}</td>
                  <td>{quoted?.previouslyReturnedPairs}</td>
                  <td>{quoted?.remainingPairsAfter}</td>
                  <td>
                    {quoted && npr(quoted.creditPerPair)}
                    {quoted?.overrideReason && (
                      <div>{quoted.overrideReason}</div>
                    )}
                  </td>
                </>
              )}
              <td>{line.packedPairs}</td>
              <td>{line.unpackedPairs}</td>
              <td>{line.damagedPairs}</td>
              <td>{npr(line.credit)}</td>
            </tr>
          )
        })}
      </Table>
      <Details
        entries={[
          ['Return credit', npr(review.credit)],
          [
            'Known estimated cost reversed',
            npr(review.knownSellableCostToReverse),
          ],
          [
            'Known damaged-stock cost retained',
            npr(review.knownDamagedCostToRetain),
          ],
          ['Pairs with unknown cost', review.pairsWithUnknownCost],
          ['Outstanding debt reduction', npr(accounting.debtReduction)],
          ['Outstanding after return', npr(accounting.outstandingAfter)],
          ['Cash-backed advance created', npr(accounting.advanceCreated)],
          ['Advance after return', npr(accounting.advanceAfter)],
          [
            'Known estimated realised margin adjustment',
            npr(accounting.knownRealisedMarginChange),
          ],
        ]}
      />
      {accounting.cashReallocations.length > 0 && (
        <Table
          columns={[
            'Original receipt',
            'Affected obligation',
            'Cash reallocated',
          ]}
        >
          {accounting.cashReallocations.map((row, index) => (
            <tr key={index}>
              <td>{row.receiptReference}</td>
              <td>
                {accounting.obligations.find(
                  (obligation) => obligation.eventId === row.obligationId,
                )?.reference ?? row.obligationId}
              </td>
              <td>{npr(row.cash)}</td>
            </tr>
          ))}
        </Table>
      )}
    </div>
  )
}
