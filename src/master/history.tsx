import { useCallback, useState } from 'react'
import { master, type MasterRecord } from '../native/master'
import { useQuery } from './data'
import { Load, Message, panel } from './ui'

type Describe = (record: MasterRecord) => [string, string | null | undefined][]

const formatter = new Intl.DateTimeFormat('en-GB', {
  timeZone: 'Asia/Kathmandu',
  dateStyle: 'medium',
  timeStyle: 'short',
})

export function History({ id, describe }: { id: string; describe: Describe }) {
  const [open, setOpen] = useState(false)
  return (
    <details
      className={panel}
      onToggle={(event) => setOpen(event.currentTarget.open)}
    >
      <summary className="cursor-pointer px-4 py-3 text-sm font-semibold">
        Audit history
      </summary>
      {open && <HistoryRows id={id} describe={describe} />}
    </details>
  )
}

function HistoryRows({ id, describe }: { id: string; describe: Describe }) {
  const records = useQuery(useCallback(() => master.history(id), [id]))
  return (
    <div className="border-t border-border p-4">
      <Load queries={[records]}>
        {() =>
          records.data?.length ? (
            <ol className="divide-y divide-border text-sm">
              {records.data.map(({ action, atUtc, previous, record }) => {
                const earlier = new Map(previous ? describe(previous) : [])
                const changed =
                  action === 'archive'
                    ? []
                    : describe(record).filter(
                        ([field, value]) => earlier.get(field) !== value,
                      )
                return (
                  <li
                    className="space-y-1.5 py-3 first:pt-0 last:pb-0"
                    key={record.revision}
                  >
                    <div className="flex flex-wrap items-center justify-between gap-2">
                      <strong className="font-medium">
                        {
                          {
                            create: 'Created',
                            update: 'Updated',
                            archive: 'Archived',
                          }[action]
                        }
                      </strong>
                      <time
                        dateTime={atUtc}
                        className="text-xs text-muted-foreground"
                      >
                        {formatter.format(new Date(atUtc))}
                      </time>
                    </div>
                    {changed.length > 0 && (
                      <dl className="grid gap-1.5">
                        {changed.map(([field, value]) => (
                          <div
                            className="grid grid-cols-[minmax(7rem,auto)_1fr] gap-2 break-words"
                            key={field}
                          >
                            <dt className="text-muted-foreground">{field}</dt>
                            <dd>
                              {previous && (
                                <>
                                  <span className="text-muted-foreground">
                                    {earlier.get(field) || '—'}
                                  </span>
                                  <span
                                    className="mx-2"
                                    aria-label="changed to"
                                  >
                                    →
                                  </span>
                                </>
                              )}
                              {value || '—'}
                            </dd>
                          </div>
                        ))}
                      </dl>
                    )}
                    {action === 'update' && changed.length === 0 && (
                      <p className="text-muted-foreground">
                        Saved with the same profile values.
                      </p>
                    )}
                  </li>
                )
              })}
            </ol>
          ) : (
            <Message>No audit entries yet.</Message>
          )
        }
      </Load>
    </div>
  )
}
