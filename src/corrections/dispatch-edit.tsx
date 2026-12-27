import { useCallback, useState } from 'react'
import { Button } from '../components/ui/button'
import { useList, useQuery } from '../master/data'
import { money, optional, requestId, value } from '../master/editor'
import { Details, Field, Load, Select, Table, Text } from '../master/ui'
import type { DispatchLineSnapshot, DispatchRecord } from '../native/dispatch'
import { historical, reviewed } from '../native/historical'
import { returns } from '../native/returns'
import { BusinessDate, exact, npr, whole } from '../opening/posting'
import { correctedDate } from './customer-records'
import {
  HistoricalStockImpact,
  CustomerImpact,
  customerConfirmation,
  dispatchShortages,
  nprChange,
  stockConfirmations,
} from './impact'
import {
  CustomerInstructionFields,
  EvidenceField,
  InstructionRows,
  ReasonField,
  advanceAmendments,
  manualReplacements,
} from './instructions'
import { CorrectionEditor } from './review'

type EditableLine = {
  id: string
  priorPosition: number | null
  original?: DispatchLineSnapshot
}

export function DispatchSnapshots({
  lines,
}: {
  lines: DispatchLineSnapshot[]
}) {
  const articles = useList('article')
  const colours = useList('colour')
  return (
    <Table
      columns={[
        'Article',
        'Colour',
        'Cartons',
        'Loose pairs',
        'Price per pair',
        'Estimated cost per pair',
      ]}
    >
      {lines.map((line, index) => (
        <tr key={index}>
          <td>
            {articles.data?.find((row) => row.id === line.articleId)
              ?.articleNumber ?? line.articleId}
          </td>
          <td>
            {colours.data?.find((row) => row.id === line.colourId)?.name ??
              line.colourId}
          </td>
          <td>
            {line.cartons} × {line.packing.pairsPerCarton}
          </td>
          <td>{line.loosePairs}</td>
          <td>{npr(line.sellingPricePerPair)}</td>
          <td>{npr(line.estimatedCostPerPair)}</td>
        </tr>
      ))}
    </Table>
  )
}

function DispatchEditForm({
  record,
  close,
}: {
  record: DispatchRecord
  close: () => void
}) {
  const [lines, setLines] = useState<EditableLine[]>(() =>
    record.lines.map((original, index) => ({
      id: requestId(),
      priorPosition: index + 1,
      original,
    })),
  )
  const { customerId } = record
  const [originalRevision] = useState(record.source.posting.revision)
  const branches = useList('branch', customerId)
  const articles = useList('article')
  const colours = useList('colour')
  const returnHistory = useQuery(
    useCallback(() => returns.history(customerId), [customerId]),
  )
  const dispatchId = record.source.posting.eventId
  const linked =
    returnHistory.data?.filter(
      (row) => row.dispatchId === dispatchId && !row.voided,
    ) ?? []
  return (
    <CorrectionEditor
      title="Correct dispatch"
      onDismiss={close}
      onPosted={() => {}}
      fields={
        <>
          <ReasonField />
          <BusinessDate initialDate={record.dates.ad} />
          <Field label="Delivery branch">
            <Select name="branch" defaultValue={record.branchId ?? ''}>
              <option value="">No delivery branch</option>
              {branches.data
                ?.filter((row) => !row.archived || row.id === record.branchId)
                .map((row) => (
                  <option key={row.id} value={row.id}>
                    {row.name}
                  </option>
                ))}
            </Select>
          </Field>
          <Load queries={[articles, colours]}>
            {() =>
              lines.map(({ id, original, priorPosition }) => (
                <fieldset
                  key={id}
                  className="grid gap-2 rounded-md border border-border p-3 sm:grid-cols-2"
                >
                  <legend className="px-1 text-sm font-medium">
                    {original
                      ? `Line ${priorPosition} · ${articles.data?.find((row) => row.id === original.articleId)?.articleNumber ?? original.articleId} · ${colours.data?.find((row) => row.id === original.colourId)?.name ?? original.colourId}`
                      : 'Added historical line'}
                  </legend>
                  {!original && (
                    <Field label="Article and colour">
                      <Select name={`variant-${id}`} required defaultValue="">
                        <option value="">Choose a variant</option>
                        {colours.data?.map((row) => (
                          <option value={row.id} key={row.id}>
                            {articles.data?.find(
                              (article) => article.id === row.articleId,
                            )?.articleNumber ?? row.articleId}{' '}
                            · {row.name}
                          </option>
                        ))}
                      </Select>
                    </Field>
                  )}
                  <Field label="Full cartons">
                    <Text
                      name={`cartons-${id}`}
                      required
                      pattern={whole}
                      inputMode="numeric"
                      defaultValue={original?.cartons ?? '0'}
                    />
                  </Field>
                  <Field label="Additional pairs">
                    <Text
                      name={`loose-${id}`}
                      required
                      pattern={whole}
                      inputMode="numeric"
                      defaultValue={original?.loosePairs ?? '0'}
                    />
                  </Field>
                  <Field label="Documented selling price (NPR per pair)">
                    <Text
                      name={`price-${id}`}
                      inputMode="decimal"
                      pattern={money}
                      required={!original}
                      placeholder={original?.sellingPricePerPair}
                    />
                  </Field>
                  <Field label="Documented estimated cost (NPR per pair)">
                    <Text
                      name={`cost-${id}`}
                      inputMode="decimal"
                      pattern={money}
                      required={!original}
                      placeholder={original?.estimatedCostPerPair}
                    />
                  </Field>
                  {lines.length > 1 && (
                    <Button
                      type="button"
                      onClick={() =>
                        setLines(lines.filter((line) => line.id !== id))
                      }
                    >
                      Remove dispatch line
                    </Button>
                  )}
                </fieldset>
              ))
            }
          </Load>
          <Button
            type="button"
            variant="outline"
            className="justify-self-start"
            onClick={() =>
              setLines([...lines, { id: requestId(), priorPosition: null }])
            }
          >
            Add dispatch line
          </Button>
          {linked.length > 0 && (
            <InstructionRows
              title="Documented return credit changes"
              add="Add return credit review"
            >
              {(id) => (
                <>
                  <Field label="Affected return">
                    <Select
                      name={`credit-return-${id}`}
                      required
                      defaultValue=""
                    >
                      <option value="">Select a return</option>
                      {linked.map((row) => (
                        <option
                          value={row.source.posting.eventId}
                          key={row.source.posting.eventId}
                        >
                          {row.source.posting.reference}
                        </option>
                      ))}
                    </Select>
                  </Field>
                  <Field label="Return line number">
                    <Text
                      name={`credit-position-${id}`}
                      inputMode="numeric"
                      pattern="[1-9][0-9]*"
                      required
                    />
                  </Field>
                  <Field label="Corrected return credit (NPR per pair)">
                    <Text
                      name={`credit-price-${id}`}
                      inputMode="decimal"
                      pattern={money}
                      required
                    />
                  </Field>
                  <Field label="Credit correction reason">
                    <Text
                      name={`credit-reason-${id}`}
                      required
                      maxLength={500}
                    />
                  </Field>
                  <EvidenceField
                    name={`credit-evidence-${id}`}
                    label="Return credit evidence"
                  />
                </>
              )}
            </InstructionRows>
          )}
          <CustomerInstructionFields customerId={customerId} />
        </>
      }
      prepare={async (form) => {
        const returnCredits = [...form.keys()]
          .filter((key) => key.startsWith('credit-return-'))
          .map((key) => {
            const id = key.slice('credit-return-'.length)
            const position = Number(value(form, `credit-position-${id}`))
            if (!Number.isSafeInteger(position) || position < 1)
              throw new Error('Enter the return line number.')
            return {
              returnId: value(form, key),
              position,
              creditPerPair: value(form, `credit-price-${id}`),
              reason: value(form, `credit-reason-${id}`),
              evidence: value(form, `credit-evidence-${id}`),
            }
          })
        const draft = {
          dispatchId,
          expectedDispatchRevision: originalRevision,
          businessDate: await correctedDate(form),
          branchId: optional(form, 'branch'),
          reason: value(form, 'reason'),
          recalculateDispatchStock: true,
          manualReplacements: manualReplacements(form),
          advanceAmendments: advanceAmendments(form),
          returnCredits,
          lines: lines.map(({ id, original, priorPosition }) => {
            const colourId = original?.colourId ?? value(form, `variant-${id}`)
            const variant =
              original ?? colours.data?.find((row) => row.id === colourId)
            if (!variant)
              throw new Error('Choose a variant for each added line.')
            const cartons = value(form, `cartons-${id}`)
            const loosePairs = value(form, `loose-${id}`)
            exact(cartons, 0, 'carton quantity')
            exact(loosePairs, 0, 'pair quantity')
            return {
              priorPosition,
              line: {
                articleId: variant.articleId,
                colourId,
                cartons,
                loosePairs,
                sellingPriceOverride: optional(form, `price-${id}`),
                estimatedCostOverride: optional(form, `cost-${id}`),
              },
            }
          }),
        }
        const result = await historical.dispatchEdit.preview(draft)
        return {
          summary: (
            <>
              <Details
                entries={[
                  ['Dispatch', result.previous.source.posting.reference],
                  [
                    'Date before and after (AD)',
                    `${result.previous.dates.ad} → ${result.dates.ad}`,
                  ],
                  [
                    'Pairs before and after',
                    `${result.previous.totals.pairs} → ${result.totals.pairs}`,
                  ],
                  [
                    'Revenue before and after',
                    nprChange(
                      result.previous.totals.revenue,
                      result.totals.revenue,
                    ),
                  ],
                  [
                    'Estimated cost before and after',
                    nprChange(
                      result.previous.totals.estimatedCost,
                      result.totals.estimatedCost,
                    ),
                  ],
                  ...(!result.accounting
                    ? [
                        [
                          'Outstanding before and after',
                          nprChange(
                            result.outstandingBefore,
                            result.outstandingAfter,
                          ),
                        ] as const,
                      ]
                    : []),
                ]}
              />
              <details className="space-y-2">
                <summary className="cursor-pointer">
                  Compare dispatch lines
                </summary>
                <p>Before</p>
                <DispatchSnapshots lines={result.previous.lines} />
                <p>After</p>
                <DispatchSnapshots lines={result.lines} />
              </details>
              {result.accounting && (
                <CustomerImpact
                  plan={result.accounting}
                  customerId={customerId}
                />
              )}
              <HistoricalStockImpact
                stock={result.stock}
                target={result.dispatchStock}
              />
            </>
          ),
          confirmations: [
            ...customerConfirmation(result.accounting),
            ...stockConfirmations(result.stock, result.stockShortages),
            ...(result.requiresCostConfirmation
              ? ['Confirm the documented historical estimated costs.']
              : []),
            ...(result.requiresArchiveConfirmation
              ? ['Confirm dispatch of the recorded archived stock.']
              : []),
            ...(returnCredits.length
              ? ['Confirm the documented return credit changes.']
              : []),
          ],
          commit: (id) =>
            historical.dispatchEdit.commit({
              ...reviewed(result, id, draft),
              confirmEstimatedCost: result.requiresCostConfirmation,
              confirmArchivedStock: result.requiresArchiveConfirmation,
              stockShortages: result.stockShortages,
              cartonShortages: result.stock.shortages,
              historicalDispatchShortages: dispatchShortages(result.stock),
              manualMaterialShortages:
                result.stock.manualMaterialShortages ?? [],
              manualReceipts: result.accounting?.affectedManualReceipts ?? [],
              confirmAdvanceAmendments:
                result.accounting?.approvedAdvanceChanges.map(
                  (row) => row.dispatchId,
                ) ?? [],
              confirmReturnCredits: returnCredits.length > 0,
            }),
        }
      }}
    />
  )
}

export function DispatchEditAction({ record }: { record: DispatchRecord }) {
  const [open, setOpen] = useState(false)
  return (
    <>
      {record.effective !== false && (
        <Button variant="outline" onClick={() => setOpen(true)}>
          Correct dispatch
        </Button>
      )}
      {open && (
        <DispatchEditForm record={record} close={() => setOpen(false)} />
      )}
    </>
  )
}

export function DispatchOriginalVersions({
  record,
}: {
  record: DispatchRecord
}) {
  const query = useQuery(
    useCallback(
      () => historical.dispatchVersions(record.source.posting.eventId),
      [record.source.posting.eventId],
    ),
  )
  return (
    <Load queries={[query]}>
      {() =>
        (query.data ?? []).slice(0, -1).map((version) => (
          <details className="space-y-2" key={version.source.posting.revision}>
            <summary className="cursor-pointer">
              Dispatch version · {version.dates.ad} AD · revision{' '}
              {version.source.posting.revision}
            </summary>
            <Details
              entries={[
                ['Reference', version.source.posting.reference],
                ['Reason', version.source.reason],
                ['Revenue', npr(version.totals.revenue)],
                ['Estimated cost', npr(version.totals.estimatedCost)],
              ]}
            />
            <DispatchSnapshots lines={version.lines} />
          </details>
        ))
      }
    </Load>
  )
}
