import { Details, Field, Message, Section, Table, Text } from '../master/ui'
import { Button } from '../components/ui/button'
import type { TabId } from '../workspace/record-tabs'
import { value } from '../master/editor'
import {
  openingInventory,
  type InventoryState,
  type StockCount,
} from '../native/opening-inventory'
import { exact, npr, PostingEditor } from './posting'
import {
  materialText,
  readCost,
  readCount,
  StockFields,
  stockLabel,
  stockTarget,
  type StockSelection,
} from './stock-fields'

type Movement = InventoryState['history'][number]
type StockQuantity = InventoryState['quantity']

function asCount(state: InventoryState, quantity = state.quantity): StockCount {
  const { item } = state
  if (item.kind === 'finished' && quantity.kind === 'finished') {
    return {
      kind: 'finished',
      articleId: item.articleId,
      colourId: item.colourId,
      packedCartons: (
        BigInt(quantity.packedPairs) / BigInt(item.packing.pairsPerCarton)
      ).toString(),
      unpackedPairs: quantity.unpackedPairs,
      damagedPairs: quantity.damagedPairs,
    }
  }
  if (item.kind === 'material' && quantity.kind === 'material') {
    return {
      kind: 'material',
      materialId: item.materialId,
      unitId: item.unitId,
      quantity: quantity.quantity,
    }
  }
  throw new Error(
    'The stock item and quantities no longer match. Reload the item.',
  )
}

function signed(value: bigint) {
  return value > 0n ? `+${value}` : value.toString()
}

function StockComparison({
  selection,
  before,
  after,
  shortageBefore,
}: {
  selection: StockSelection
  before: StockCount
  after: StockCount
  shortageBefore: bigint
}) {
  let rows: [string, string, string, string][]
  if (
    selection.kind === 'finished' &&
    before.kind === 'finished' &&
    after.kind === 'finished'
  ) {
    const capacity = BigInt(selection.article.packing.pairsPerCarton)
    const packedBefore = BigInt(before.packedCartons) * capacity
    const packedAfter = BigInt(after.packedCartons) * capacity
    const sellableBefore =
      packedBefore + BigInt(before.unpackedPairs) - shortageBefore
    const sellableAfter = packedAfter + BigInt(after.unpackedPairs)
    rows = [
      [
        'Packed cartons',
        before.packedCartons,
        after.packedCartons,
        signed(BigInt(after.packedCartons) - BigInt(before.packedCartons)),
      ],
      [
        'Packed sellable pairs',
        packedBefore.toString(),
        packedAfter.toString(),
        signed(packedAfter - packedBefore),
      ],
      [
        'Unpacked sellable pairs',
        before.unpackedPairs,
        after.unpackedPairs,
        signed(BigInt(after.unpackedPairs) - BigInt(before.unpackedPairs)),
      ],
      [
        'Total sellable pairs',
        sellableBefore.toString(),
        sellableAfter.toString(),
        signed(sellableAfter - sellableBefore),
      ],
      [
        'Damaged pairs',
        before.damagedPairs,
        after.damagedPairs,
        signed(BigInt(after.damagedPairs) - BigInt(before.damagedPairs)),
      ],
      ...(shortageBefore
        ? [
            [
              'Shortage pairs',
              shortageBefore.toString(),
              '0',
              signed(-shortageBefore),
            ] as [string, string, string, string],
          ]
        : []),
    ]
  } else if (
    selection.kind === 'material' &&
    before.kind === 'material' &&
    after.kind === 'material'
  ) {
    const delta =
      exact(after.quantity, 6, 'actual quantity') -
      exact(before.quantity, 6, 'previous quantity', true)
    rows = [
      [
        `Quantity (${selection.unitName})`,
        before.quantity,
        after.quantity,
        `${delta > 0n ? '+' : ''}${materialText(delta)}`,
      ],
    ]
  } else {
    throw new Error('The stock item changed. Review it again.')
  }
  return (
    <Table
      columns={[
        'Stock bucket',
        'Previously recorded',
        'Actual quantity',
        'Adjustment',
      ]}
    >
      {rows.map(([label, previous, actual, difference]) => (
        <tr key={label}>
          <td>{label}</td>
          <td>{previous}</td>
          <td>{actual}</td>
          <td>{difference}</td>
        </tr>
      ))}
    </Table>
  )
}

export function StockAdjustment({
  selection,
  state,
  prior,
  onDismiss,
  onPosted,
}: {
  selection: StockSelection
  state: InventoryState
  prior?: Movement
  onDismiss: () => void
  onPosted: (reference: string) => void
}) {
  const initial = asCount(state, prior?.counted ?? undefined)
  return (
    <PostingEditor
      title={prior ? 'Correct opening stock' : 'Record physical count'}
      initialDate={prior?.source.businessDate}
      onDismiss={onDismiss}
      onPosted={(posted) => onPosted(posted.reference)}
      fields={
        <>
          <p className="text-sm font-medium">{stockLabel(selection)}</p>
          <StockFields
            selection={selection}
            prefix="actual"
            initial={initial}
            historicalCost={!!prior}
            initialCost={prior?.historicalCostPerPair}
          />
          <Field label="Correction reason">
            <Text name="reason" required maxLength={500} />
          </Field>
        </>
      }
      prepare={async (form, date) => {
        const reason = value(form, 'reason')
        if (!reason) throw new Error('Enter a correction reason.')
        const count = readCount(form, selection, 'actual')
        const target = stockTarget(selection)
        const atDate = prior
          ? state
          : await openingInventory.stock({ target, throughDate: date })
        const before = asCount(atDate, prior?.counted ?? undefined)
        const cost = prior ? readCost(form, 'actual') : null
        const change = prior
          ? {
              operation: 'correctOpening' as const,
              eventId: prior.source.posting.eventId,
              expectedRevision: prior.source.eventRevision,
              reason,
              line: {
                kind: 'stock' as const,
                count,
                historicalCostPerPair: cost,
              },
            }
          : {
              operation: 'count' as const,
              expectedStockRevision: atDate.stockRevision,
              reason,
              count,
            }
        const belowMinimum =
          count.kind === 'material' &&
          atDate.item.kind === 'material' &&
          exact(count.quantity, 6, 'actual quantity') <
            exact(atDate.item.minimumStock, 6, 'minimum stock')
        const laterCount = state.history.some(
          (row) =>
            row.kind === 'count' &&
            (prior
              ? row.source.businessDate >= prior.source.businessDate
              : row.source.businessDate > date),
        )
        return {
          change,
          summary: (
            <>
              <Details
                entries={[
                  ['Item', stockLabel(selection)],
                  ['Correction reason', reason],
                  ...(prior && count.kind === 'finished'
                    ? ([
                        [
                          'Historical cost per pair',
                          cost === null ? 'Unknown' : npr(cost),
                        ],
                      ] as [string, string][])
                    : []),
                ]}
              />
              <StockComparison
                selection={selection}
                before={before}
                after={count}
                shortageBefore={
                  !prior && atDate.quantity.kind === 'finished'
                    ? BigInt(atDate.quantity.shortagePairs ?? '0')
                    : 0n
                }
              />
              {belowMinimum && (
                <Message>
                  Actual quantity is below the recommended minimum.
                </Message>
              )}
              {laterCount && (
                <Message>
                  Later physical counts stay recorded. Their effective
                  adjustments may change.
                </Message>
              )}
            </>
          ),
        }
      }}
    />
  )
}

const movementNames = {
  materialPurchase: 'Material purchase',
  manualConsumption: 'Manual consumption',
  opening: 'Opening stock',
  openingCorrection: 'Opening correction',
  count: 'Physical count',
  production: 'Shoe production',
  dispatch: 'Dispatch',
  return: 'Customer return',
}

function describe(
  selection: StockSelection,
  quantity: StockQuantity,
  delta = false,
) {
  const format = (value: string) =>
    delta && BigInt(value) > 0n ? `+${value}` : value
  if (selection.kind === 'finished' && quantity.kind === 'finished') {
    const cartons =
      BigInt(quantity.packedPairs) /
      BigInt(selection.article.packing.pairsPerCarton)
    const shortage = quantity.shortagePairs
      ? `, ${format(quantity.shortagePairs)} shortage pairs`
      : ''
    return `${format(cartons.toString())} cartons, ${format(quantity.unpackedPairs)} unpacked pairs, ${format(quantity.damagedPairs)} damaged pairs${shortage}`
  }
  if (selection.kind === 'material' && quantity.kind === 'material') {
    return `${delta && /^[1-9]|^0[.]0*[1-9]/.test(quantity.quantity) ? '+' : ''}${quantity.quantity} ${selection.unitName}`
  }
  return '—'
}

export function MovementHistory({
  state,
  selection,
  onOpen,
}: {
  state: InventoryState
  selection: StockSelection
  onOpen?: (tab: TabId) => void
}) {
  return (
    <Section title="Stock movement history">
      {state.history.length === 0 ? (
        <Message>No stock movements recorded.</Message>
      ) : (
        <Table
          columns={[
            'Business date (AD)',
            'Reference',
            'Movement',
            'Recorded quantity',
            'Adjustment',
            'Reason',
          ]}
        >
          {[...state.history].reverse().map((movement) => {
            const posted = describe(selection, movement.postedDelta, true)
            const projected =
              movement.effectiveDelta &&
              describe(selection, movement.effectiveDelta, true)
            const cost = movement.historicalCostPerPair
            const { eventId, reference } = movement.source.posting
            const related =
              movement.kind === 'materialPurchase'
                ? (`purchase:${eventId}` as const)
                : movement.kind === 'manualConsumption'
                  ? (`consumption:${eventId}` as const)
                  : movement.kind === 'dispatch' || movement.kind === 'return'
                    ? (`${movement.kind}:${eventId}` as const)
                    : undefined
            return (
              <tr key={movement.source.posting.revision}>
                <td>{movement.source.businessDate}</td>
                <td>
                  {onOpen && related ? (
                    <Button
                      className="underline underline-offset-2"
                      onClick={() => onOpen(related)}
                    >
                      {reference}
                    </Button>
                  ) : (
                    reference
                  )}
                </td>
                <td>
                  {movementNames[movement.kind]}
                  {!projected && (
                    <span className="block text-xs text-muted-foreground">
                      {movement.kind === 'return'
                        ? 'Voided'
                        : movement.kind === 'dispatch'
                          ? 'Cancelled'
                          : 'Superseded'}
                    </span>
                  )}
                  {projected &&
                    movement.reconciliationRevision &&
                    projected !== posted && (
                      <span className="block text-xs text-muted-foreground">
                        Reconciled
                      </span>
                    )}
                  {(movement.kind === 'opening' ||
                    movement.kind === 'openingCorrection') &&
                    selection.kind === 'finished' && (
                      <span className="block text-xs text-muted-foreground">
                        {cost === null
                          ? 'Cost unknown'
                          : `${npr(cost)} per pair`}
                      </span>
                    )}
                </td>
                <td>
                  {movement.counted
                    ? describe(selection, movement.counted)
                    : '—'}
                </td>
                <td>
                  {projected ?? 'No current adjustment'}
                  {projected !== posted && (
                    <span className="block text-xs text-muted-foreground">
                      Posted adjustment · {posted}
                    </span>
                  )}
                </td>
                <td>{movement.source.reason ?? '—'}</td>
              </tr>
            )
          })}
        </Table>
      )}
    </Section>
  )
}
