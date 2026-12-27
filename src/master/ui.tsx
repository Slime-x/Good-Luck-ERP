import {
  type ReactNode,
  type ComponentProps,
  useEffect,
  useId,
  useMemo,
  useState,
} from 'react'
import { Button } from '../components/ui/button'
import { cn } from '../components/ui/cn'
import { useDraftChange } from './editor'

export const control =
  'min-h-9 w-full min-w-0 rounded-md border border-border bg-card px-2.5 py-1.5 text-sm text-foreground disabled:opacity-65'
export const panel = 'rounded-xl border border-border bg-card'
export const filters =
  'mb-4 grid items-end gap-3 sm:grid-cols-[minmax(12rem,1fr)_repeat(3,minmax(0,auto))]'

export function Field({
  label,
  children,
}: {
  label: string
  children: ReactNode
}) {
  return (
    <label className="grid gap-1.5 text-sm font-medium">
      {label}
      {children}
    </label>
  )
}

export function Text({ className, ...props }: ComponentProps<'input'>) {
  return <input className={cn(control, className)} {...props} />
}

export function Select({ className, ...props }: ComponentProps<'select'>) {
  return <select className={cn(control, className)} {...props} />
}

export function Heading({
  title,
  children,
}: {
  title: string
  children?: ReactNode
}) {
  return (
    <header className="mb-5 flex flex-wrap items-center justify-between gap-3">
      <h1 className="text-[2rem] leading-tight font-semibold tracking-[-0.045em]">
        {title}
      </h1>
      {children}
    </header>
  )
}

export function Section({
  title,
  action,
  children,
}: {
  title: string
  action?: ReactNode
  children: ReactNode
}) {
  const id = useId()
  return (
    <section aria-labelledby={id} className="space-y-3">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <h2 id={id} className="text-lg font-semibold">
          {title}
        </h2>
        {action}
      </div>
      {children}
    </section>
  )
}

export function Message({ children }: { children: ReactNode }) {
  return (
    <p className={cn(panel, 'p-5 text-sm text-muted-foreground')}>{children}</p>
  )
}

export function Load({
  queries,
  children,
}: {
  queries: { error?: string; data?: unknown; retry: () => void }[]
  children: () => ReactNode
}) {
  const error = queries.find((query) => query.error)
  if (error)
    return (
      <div className={cn(panel, 'space-y-3 p-5')}>
        <p role="alert">{error.error}</p>
        <Button variant="outline" onClick={error.retry}>
          Retry
        </Button>
      </div>
    )
  if (queries.some((query) => query.data === undefined))
    return (
      <p role="status" className="text-sm text-muted-foreground">
        Loading…
      </p>
    )
  return children()
}

export function Table({
  columns,
  children,
}: {
  columns: string[]
  children: ReactNode
}) {
  return (
    <div className={cn(panel, 'overflow-x-auto')}>
      <table className="w-full border-collapse text-left text-sm">
        <thead className="bg-sidebar text-muted-foreground">
          <tr>
            {columns.map((label) => (
              <th scope="col" key={label} className="px-3 py-2 font-medium">
                {label}
              </th>
            ))}
          </tr>
        </thead>
        <tbody className="[&_td]:border-t [&_td]:border-border [&_td]:px-3 [&_td]:py-2 [&_td]:align-middle">
          {children}
        </tbody>
      </table>
    </div>
  )
}

export function Details({
  entries,
  className,
}: {
  entries: readonly (readonly [string, ReactNode])[]
  className?: string
}) {
  return (
    <dl
      className={cn(panel, 'grid gap-4 p-4 text-sm sm:grid-cols-2', className)}
    >
      {entries.map(([label, value]) => (
        <div key={label} className="min-w-0 break-words">
          <dt className="text-muted-foreground">{label}</dt>
          <dd className="mt-1 font-medium">{value ?? '—'}</dd>
        </div>
      ))}
    </dl>
  )
}

export type StatusFilter = 'active' | 'archived' | 'all'
export function StatusSelect({
  value,
  onChange,
}: {
  value: StatusFilter
  onChange: (value: StatusFilter) => void
}) {
  return (
    <Field label="Status">
      <Select
        value={value}
        onChange={(e) => onChange(e.target.value as StatusFilter)}
      >
        <option value="active">Active</option>
        <option value="archived">Archived</option>
        <option value="all">All records</option>
      </Select>
    </Field>
  )
}

export function SortSelect({
  value,
  onChange,
}: {
  value: string
  onChange: (value: string) => void
}) {
  return (
    <Field label="Sort">
      <Select value={value} onChange={(e) => onChange(e.target.value)}>
        <option value="asc">A–Z</option>
        <option value="desc">Z–A</option>
      </Select>
    </Field>
  )
}

const collator = new Intl.Collator('en', { numeric: true, sensitivity: 'base' })
export function searchKey(value: string) {
  return value.trim().toLowerCase().replace(/\s+/g, ' ')
}
export function searchMatches(
  query: string,
  ...values: (string | null | undefined)[]
) {
  return values.some(
    (value) => value != null && searchKey(value).includes(searchKey(query)),
  )
}
export function useListFilters() {
  const [search, setSearch] = useState('')
  const [status, setStatus] = useState<StatusFilter>('active')
  const [sort, setSort] = useState('asc')
  return {
    search,
    setSearch,
    status,
    setStatus,
    sort,
    setSort,
    matches: (archived: boolean, ...values: (string | null | undefined)[]) =>
      (status === 'all' || archived === (status === 'archived')) &&
      searchMatches(search, ...values),
    compare: (a: string, b: string) =>
      (sort === 'asc' ? 1 : -1) * collator.compare(a, b),
  }
}

export function Page<T>({
  rows,
  children,
}: {
  rows: T[]
  children: (rows: T[]) => ReactNode
}) {
  const [page, setPage] = useState(0)
  const count = Math.ceil(rows.length / 100)
  const current = Math.max(0, Math.min(page, count - 1))
  const start = current * 100
  return (
    <>
      {children(rows.slice(start, start + 100))}
      {count > 1 && (
        <nav
          aria-label="Pages"
          className="mt-3 flex items-center justify-end gap-3 text-sm"
        >
          <Button
            variant="outline"
            disabled={current === 0}
            onClick={() => setPage(current - 1)}
          >
            Previous
          </Button>
          <span>
            {start + 1}–{Math.min(start + 100, rows.length)} of {rows.length}
          </span>
          <Button
            variant="outline"
            disabled={current + 1 === count}
            onClick={() => setPage(current + 1)}
          >
            Next
          </Button>
        </nav>
      )}
    </>
  )
}

type Option = { id: string; label: string }
export function Picker({
  label,
  name,
  options,
  value,
  onSelect,
  required,
  disabled,
  initialFocus,
}: {
  label: string
  name: string
  options: Option[]
  value: string
  onSelect: (id: string) => void
  required?: boolean
  disabled?: boolean
  initialFocus?: boolean
}) {
  const id = useId()
  const [query, setQuery] = useState<string>()
  const [index, setIndex] = useState(0)
  const choices = useMemo(
    () =>
      options
        .filter((option) => searchMatches(query ?? '', option.label))
        .slice(0, 20),
    [options, query],
  )
  const selected = options.find((option) => option.id === value)
  const open = query !== undefined && !disabled
  useEffect(() => {
    if (open)
      document
        .getElementById(`${id}-choice-${index}`)
        ?.scrollIntoView({ block: 'nearest' })
  }, [open, id, index])

  const markDirty = useDraftChange()
  function choose(option: Option) {
    if (value !== option.id) markDirty()
    onSelect(option.id)
    setQuery(undefined)
  }

  return (
    <div
      className="relative grid gap-1.5 text-sm font-medium"
      onBlur={(e) => {
        if (!e.currentTarget.contains(e.relatedTarget)) setQuery(undefined)
      }}
    >
      <label htmlFor={id}>{label}</label>
      <Text
        id={id}
        data-initial-focus={initialFocus || undefined}
        role="combobox"
        autoComplete="off"
        aria-expanded={open}
        aria-controls={`${id}-choices`}
        aria-autocomplete="list"
        aria-activedescendant={
          open && choices[index] ? `${id}-choice-${index}` : undefined
        }
        required={required && !value}
        disabled={disabled}
        value={open ? query : (selected?.label ?? '')}
        onChange={(e) => {
          e.stopPropagation()
          setQuery(e.target.value)
          setIndex(0)
        }}
        onClick={() => {
          if (!open) {
            setQuery('')
            setIndex(0)
          }
        }}
        onKeyDown={(e) => {
          if (e.key === 'Escape' && open) {
            e.preventDefault()
            e.stopPropagation()
            setQuery(undefined)
          }
          if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
            e.preventDefault()
            if (!open) {
              setQuery('')
              setIndex(0)
            } else
              setIndex((i) =>
                Math.max(
                  0,
                  Math.min(
                    choices.length - 1,
                    i + (e.key === 'ArrowDown' ? 1 : -1),
                  ),
                ),
              )
          }
          if (open && e.key === 'Enter') {
            e.preventDefault()
            const option = choices[index]
            if (option) choose(option)
          }
        }}
      />
      <input type="hidden" name={name} value={value} />
      <ul
        id={`${id}-choices`}
        role="listbox"
        aria-label={label}
        hidden={!open}
        className={cn(
          panel,
          'absolute top-full z-10 mt-1 max-h-48 w-full overflow-y-auto shadow-md',
        )}
      >
        {choices.map((option, i) => (
          <li
            role="option"
            aria-selected={i === index}
            id={`${id}-choice-${i}`}
            key={option.id}
            className={cn(
              'cursor-pointer px-3 py-2',
              i === index && 'bg-accent',
            )}
            onMouseDown={(e) => e.preventDefault()}
            onClick={() => choose(option)}
          >
            {option.label}
          </li>
        ))}
        {choices.length === 0 && (
          <li role="presentation" className="px-3 py-2 text-muted-foreground">
            No matches
          </li>
        )}
      </ul>
    </div>
  )
}
