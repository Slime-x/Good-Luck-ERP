import { useCallback, useEffect, useRef, useState, type ReactNode } from 'react'
import { invoke } from '@tauri-apps/api/core'
import { useDataRefresh, useQuery } from '../master/data'
import { DraftDialog, requestId } from '../master/editor'
import { Load, Section, Table } from '../master/ui'
import type { Posting, Source } from '../native/opening-inventory'
import { npr } from '../opening/posting'

type Review = {
  summary: ReactNode
  confirmation?: string
  confirmations?: string[]
  commit: (id: string, confirmed: boolean) => Promise<Posting>
}

export function CorrectionEditor({
  title,
  fields,
  prepare,
  onDismiss,
  onPosted,
}: {
  title: string
  fields: ReactNode
  prepare: (form: FormData) => Promise<Review>
  onDismiss: () => void
  onPosted: (posting: Posting) => void
}) {
  const [review, setReview] = useState<Review & { id: string }>()
  const [checked, setChecked] = useState<string[]>([])
  const heading = useRef<HTMLHeadingElement>(null)
  const refresh = useDataRefresh()
  useEffect(() => {
    if (review) heading.current?.focus()
  }, [review])
  return (
    <DraftDialog
      title={title}
      className="max-w-4xl"
      fields={fields}
      onDismiss={onDismiss}
      submitLabel={review ? 'Confirm correction' : 'Review correction'}
      onEdit={() => {
        setReview(undefined)
        setChecked([])
      }}
      review={
        review && (
          <div className="grid gap-3">
            <h3 ref={heading} tabIndex={-1} className="font-semibold">
              Review historical correction
            </h3>
            {review.summary}
            {[
              ...(review.confirmation ? [review.confirmation] : []),
              ...(review.confirmations ?? []),
            ].map((label) => (
              <label key={label} className="flex gap-2 text-sm">
                <input
                  type="checkbox"
                  checked={checked.includes(label)}
                  onChange={(event) =>
                    setChecked(
                      event.target.checked
                        ? [...checked, label]
                        : checked.filter((item) => item !== label),
                    )
                  }
                />
                {label}
              </label>
            ))}
          </div>
        )
      }
      onSubmit={async (form) => {
        if (!review) {
          setReview({ ...(await prepare(form)), id: requestId() })
          return
        }
        const required = [
          ...(review.confirmation ? [review.confirmation] : []),
          ...(review.confirmations ?? []),
        ]
        if (!required.every((label) => checked.includes(label)))
          throw new Error('Confirm each reviewed effect before posting.')
        let result: Posting
        try {
          result = await review.commit(
            review.id,
            !!review.confirmation && checked.includes(review.confirmation),
          )
        } catch (error) {
          if (
            typeof error === 'object' &&
            error &&
            'code' in error &&
            error.code === 'staleRevision'
          ) {
            setReview(undefined)
            setChecked([])
          }
          throw error
        }
        refresh()
        onDismiss()
        onPosted(result)
      }}
    />
  )
}

export type CorrectionVersion = {
  source: Source
  operation: keyof typeof changeNames
  effectiveCash: string | null
}
const changeNames = {
  void: 'Voided',
  reverse: 'Reversed',
  metadata: 'Method or note corrected',
  receiptVoid: 'Receipt voided',
  receiptEdit: 'Receipt amount corrected',
  receiptDate: 'Receipt date corrected',
  dispatchEdit: 'Dispatch corrected',
  refundVoid: 'Duplicate refund entry voided',
  refundEdit: 'Refund entry corrected',
  returnReplay: 'Return reconciled',
}

export function useCorrectionHistory(eventId: string) {
  return useQuery(
    useCallback(
      () => invoke<CorrectionVersion[]>('correction_history', { eventId }),
      [eventId],
    ),
  )
}

export function CorrectionHistory({
  query,
}: {
  query: ReturnType<typeof useCorrectionHistory>
}) {
  return (
    <Load queries={[query]}>
      {() =>
        query.data?.length ? (
          <Section title="Correction history">
            <Table
              columns={[
                'Correction reference',
                'Action',
                'Reason',
                'Effective date (AD)',
                'Recorded at (UTC)',
                'Effective cash',
              ]}
            >
              {query.data.map(({ source, operation, effectiveCash }) => (
                <tr key={source.posting.revision}>
                  <td>{source.posting.reference}</td>
                  <td>{changeNames[operation]}</td>
                  <td>{source.reason}</td>
                  <td>{source.businessDate}</td>
                  <td>{source.postedAtUtc}</td>
                  <td>{effectiveCash === null ? '—' : npr(effectiveCash)}</td>
                </tr>
              ))}
            </Table>
          </Section>
        ) : null
      }
    </Load>
  )
}
