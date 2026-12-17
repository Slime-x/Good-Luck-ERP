import { useCallback, useState } from 'react'
import { Button } from '../components/ui/button'
import { useList, useQuery } from '../master/data'
import { requestId, value } from '../master/editor'
import { Field, Load, Message, Picker, Select, Text } from '../master/ui'
import { dispatch } from '../native/dispatch'
import type { Posting } from '../native/opening-inventory'
import {
  quoteLinkedReturn,
  returns,
  type CustomerReturnDraft,
} from '../native/returns'
import { DatedPostingEditor, exact, npr, whole } from '../opening/posting'
import { ReturnReview, StockReview } from './review'

export function useVariantName() {
  const articles = useList('article')
  const colours = useList('colour')
  function name(articleId: string, colourId: string) {
    const article = articles.data?.find((row) => row.id === articleId)
    const colour = colours.data?.find((row) => row.id === colourId)
    return `${article?.articleNumber ?? articleId} · ${colour?.name ?? colourId}${article?.archived || colour?.archived ? ' (archived)' : ''}`
  }
  return { articles, colours, name }
}

function IntakeFields({ id }: { id: string }) {
  return (
    <div className="grid gap-2 sm:grid-cols-3">
      {(
        [
          ['cartons', 'Sellable full cartons'],
          ['unpacked', 'Sellable unpacked pairs'],
          ['damaged', 'Damaged pairs'],
        ] as const
      ).map(([key, label]) => (
        <Field key={key} label={label}>
          <Text
            name={`${key}-${id}`}
            defaultValue="0"
            required
            pattern={whole}
            inputMode="numeric"
          />
        </Field>
      ))}
    </div>
  )
}

function intake(form: FormData, id: string) {
  const packedCartons = value(form, `cartons-${id}`)
  const unpackedPairs = value(form, `unpacked-${id}`)
  const damagedPairs = value(form, `damaged-${id}`)
  if (
    [packedCartons, unpackedPairs, damagedPairs].every(
      (count) => exact(count, 0, 'pair or carton count') === 0n,
    )
  )
    throw new Error('Enter a positive quantity on each selected return line.')
  return { packedCartons, unpackedPairs, damagedPairs }
}

export function ReturnEditor({
  onDismiss,
  onPosted,
}: {
  onDismiss: () => void
  onPosted: (posting: Posting) => void
}) {
  const customers = useList('customer')
  const { articles, colours, name } = useVariantName()
  const [customerId, chooseCustomer] = useState('')
  const [dispatchId, chooseDispatch] = useState('')
  const [mode, setMode] = useState<'linked' | 'legacy'>('linked')
  const [selected, setSelected] = useState<number[]>([])
  const [legacy, setLegacy] = useState(() => [{ id: requestId(), colour: '' }])
  const choices = useQuery(
    useCallback(
      () =>
        customerId && mode === 'linked'
          ? dispatch.customer(customerId).then((result) => result.history)
          : Promise.resolve([]),
      [customerId, mode],
    ),
  )
  const original = useQuery(
    useCallback(async () => {
      if (!dispatchId || mode !== 'linked') return null
      const record = await dispatch.record(dispatchId)
      return {
        record,
        quantities:
          record.effective === false
            ? []
            : await returns.returnedQuantities(dispatchId),
      }
    }, [dispatchId, mode]),
  )
  const dispatchOptions = (choices.data ?? [])
    .filter((row) => row.effective !== false)
    .map((row) => ({
      id: row.eventId,
      label: `${row.reference} · ${row.dates.bs} BS · ${row.dates.ad} AD${row.articleNumbers ? ` · ${row.articleNumbers}` : ''}`,
    }))
  return (
    <DatedPostingEditor
      title="New customer return"
      className="max-w-4xl"
      onDismiss={onDismiss}
      onPosted={onPosted}
      fields={
        <>
          <Load queries={[customers, articles, colours]}>
            {() => (
              <Picker
                label="Return customer"
                name="customerId"
                value={customerId}
                required
                initialFocus
                options={(customers.data ?? []).map((row) => ({
                  id: row.id,
                  label: `${row.name}${row.archived ? ' (archived)' : ''}`,
                }))}
                onSelect={(id) => {
                  chooseCustomer(id)
                  chooseDispatch('')
                  setSelected([])
                }}
              />
            )}
          </Load>
          <Field label="Return type">
            <Select
              value={mode}
              onChange={(event) =>
                setMode(event.target.value === 'legacy' ? 'legacy' : 'linked')
              }
            >
              <option value="linked">Linked to a dispatch</option>
              <option value="legacy">Legacy return</option>
            </Select>
          </Field>
          {mode === 'linked' ? (
            <>
              <Load queries={[choices]}>
                {() => (
                  <Picker
                    label="Original dispatch"
                    name="dispatchId"
                    value={dispatchId}
                    required
                    disabled={!customerId}
                    options={dispatchOptions}
                    onSelect={(id) => {
                      chooseDispatch(id)
                      setSelected([])
                    }}
                  />
                )}
              </Load>
              {dispatchId && (
                <Load queries={[original]}>
                  {() => {
                    const data = original.data
                    if (!data) return null
                    if (data.record.effective === false)
                      return (
                        <Message>
                          Choose an effective dispatch to post a linked return.
                        </Message>
                      )
                    return data.record.lines.map((line, index) => {
                      const position = index + 1
                      const returned = data.quantities[index] ?? '0'
                      const remaining =
                        BigInt(line.totals.pairs) - BigInt(returned)
                      return (
                        <div
                          key={position}
                          className="grid gap-2 rounded-lg border border-border p-3"
                        >
                          <label className="flex items-start gap-2 text-sm">
                            <input
                              type="checkbox"
                              checked={selected.includes(position)}
                              disabled={remaining <= 0n}
                              onChange={(event) =>
                                setSelected(
                                  event.target.checked
                                    ? [...selected, position]
                                    : selected.filter(
                                        (item) => item !== position,
                                      ),
                                )
                              }
                            />
                            <span>
                              {name(line.articleId, line.colourId)} ·{' '}
                              {line.totals.pairs} original · {returned} returned
                              · {remaining.toString()} available
                              <br />
                              {line.packing.pairsPerCarton} pairs per carton ·{' '}
                              {npr(line.sellingPricePerPair)} per pair
                            </span>
                          </label>
                          {selected.includes(position) && (
                            <>
                              <IntakeFields id={String(position)} />
                              <div className="grid gap-2 sm:grid-cols-2">
                                <Field label="Override credit per pair (NPR)">
                                  <Text
                                    name={`price-${position}`}
                                    inputMode="decimal"
                                  />
                                </Field>
                                <Field label="Override reason">
                                  <Text
                                    name={`reason-${position}`}
                                    maxLength={500}
                                  />
                                </Field>
                              </div>
                            </>
                          )}
                        </div>
                      )
                    })
                  }}
                </Load>
              )}
            </>
          ) : (
            <>
              <Field label="Reason for missing dispatch">
                <Text name="legacyReason" maxLength={500} required />
              </Field>
              {legacy.map((line) => (
                <div
                  key={line.id}
                  className="grid gap-2 rounded-lg border border-border p-3"
                >
                  <Picker
                    label="Returned article and colour"
                    name={`colour-${line.id}`}
                    required
                    value={line.colour}
                    options={(colours.data ?? []).map((colour) => ({
                      id: colour.id,
                      label: name(colour.articleId, colour.id),
                    }))}
                    onSelect={(id) =>
                      setLegacy(
                        legacy.map((entry) =>
                          entry.id === line.id
                            ? { ...entry, colour: id }
                            : entry,
                        ),
                      )
                    }
                  />
                  <IntakeFields id={line.id} />
                  <div className="grid gap-2 sm:grid-cols-2">
                    <Field label="Line credit (NPR)">
                      <Text
                        name={`credit-${line.id}`}
                        required
                        inputMode="decimal"
                      />
                    </Field>
                    <Field label="Known historical cost per pair (NPR)">
                      <Text
                        name={`cost-${line.id}`}
                        placeholder="Unknown when blank"
                        inputMode="decimal"
                      />
                    </Field>
                  </div>
                  {legacy.length > 1 && (
                    <Button
                      type="button"
                      onClick={() =>
                        setLegacy(
                          legacy.filter((entry) => entry.id !== line.id),
                        )
                      }
                    >
                      Remove line
                    </Button>
                  )}
                </div>
              ))}
              <Button
                type="button"
                variant="outline"
                onClick={() =>
                  setLegacy([...legacy, { id: requestId(), colour: '' }])
                }
              >
                Add legacy line
              </Button>
            </>
          )}
          <Field label="Return note">
            <Text name="notes" maxLength={500} />
          </Field>
        </>
      }
      prepare={async (form, businessDate, allowBackdate) => {
        if (!customerId) throw new Error('Select a customer.')
        let source: CustomerReturnDraft['source']
        if (mode === 'linked') {
          if (!dispatchId || !selected.length)
            throw new Error('Select a dispatch and at least one return line.')
          source = {
            kind: 'linked',
            dispatchId,
            lines: [...selected]
              .sort((a, b) => a - b)
              .map((position) => {
                const creditPerPair = value(form, `price-${position}`)
                const reason = value(form, `reason-${position}`)
                if (creditPerPair && !reason)
                  throw new Error('Enter a reason for the credit override.')
                return {
                  position,
                  ...intake(form, String(position)),
                  priceOverride: creditPerPair
                    ? { creditPerPair, reason }
                    : undefined,
                }
              }),
          }
        } else {
          source = {
            kind: 'legacy',
            reason: value(form, 'legacyReason'),
            lines: legacy.map(({ id, colour }) => {
              const variant = colours.data?.find((row) => row.id === colour)
              if (!variant)
                throw new Error(
                  'Select an article and colour for each return line.',
                )
              return {
                articleId: variant.articleId,
                colourId: variant.id,
                ...intake(form, id),
                credit: value(form, `credit-${id}`),
                historicalCostPerPair: value(form, `cost-${id}`) || undefined,
              }
            }),
          }
        }
        const draft = {
          customerId,
          businessDate,
          notes: value(form, 'notes'),
          source,
        }
        const quote =
          source.kind === 'linked'
            ? await quoteLinkedReturn({
                customerId,
                businessDate,
                dispatchId: source.dispatchId,
                lines: source.lines,
              })
            : undefined
        const review = await returns.preview(draft)
        if (quote && quote.dataRevision !== review.dataRevision)
          throw new Error(
            'The dispatch changed during review. Review the return again.',
          )
        const id = requestId()
        return {
          summary: (
            <>
              <ReturnReview review={review} quote={quote} name={name} />
              <StockReview stock={review.stockReconciliation} />
            </>
          ),
          confirmation: review.stockReconciliation.shortages.length
            ? 'I confirm the effect on later carton shortages.'
            : undefined,
          commit: (allowCartonShortage) =>
            returns.write({
              requestId: id,
              expectedDataRevision: review.dataRevision,
              confirmed: true,
              allowBackdate,
              allowCartonShortage,
              draft,
            }),
        }
      }}
    />
  )
}
