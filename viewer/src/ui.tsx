import {
  ArrowDown,
  ArrowUp,
  ChevronLeft,
  ChevronRight,
  Search,
} from 'lucide-react'
import type { ReactNode } from 'react'

export function SearchBox({
  value,
  change,
  label,
}: {
  value: string
  change: (value: string) => void
  label: string
}) {
  return (
    <label className="search">
      <Search size={17} aria-hidden="true" />
      <input
        type="search"
        aria-label={label}
        placeholder={label}
        value={value}
        maxLength={160}
        onChange={(event) => change(event.target.value)}
      />
    </label>
  )
}

export function Pager({
  count,
  page,
  change,
}: {
  count: number
  page: number
  change: (page: number) => void
}) {
  if (count <= 100) return null
  return (
    <footer className="pager">
      <span>
        {page * 100 + 1}–{Math.min((page + 1) * 100, count)} of {count}
      </span>
      <button
        type="button"
        aria-label="Previous page"
        disabled={!page}
        onClick={() => change(page - 1)}
      >
        <ChevronLeft size={18} />
      </button>
      <button
        type="button"
        aria-label="Next page"
        disabled={(page + 1) * 100 >= count}
        onClick={() => change(page + 1)}
      >
        <ChevronRight size={18} />
      </button>
    </footer>
  )
}

export function DataTable({
  title,
  headings,
  rows,
  empty,
  sort,
  changeSort,
}: {
  title: string
  headings: readonly string[]
  rows: readonly { id: string; cells: readonly ReactNode[] }[]
  empty?: string
  sort?: { column: number; descending: boolean }
  changeSort?: (column: number) => void
}) {
  return rows.length ? (
    <div className="table-frame" role="region" tabIndex={0} aria-label={title}>
      <table role="table" aria-label={title}>
        <thead role="rowgroup">
          <tr role="row">
            {headings.map((heading, i) => (
              <th
                key={heading}
                scope="col"
                role="columnheader"
                aria-sort={
                  sort?.column === i
                    ? sort.descending
                      ? 'descending'
                      : 'ascending'
                    : undefined
                }
              >
                {changeSort ? (
                  <button
                    type="button"
                    className="column-sort"
                    onClick={() => changeSort(i)}
                  >
                    {heading}
                    {sort?.column === i &&
                      (sort.descending ? (
                        <ArrowDown size={14} />
                      ) : (
                        <ArrowUp size={14} />
                      ))}
                  </button>
                ) : (
                  heading
                )}
              </th>
            ))}
          </tr>
        </thead>
        <tbody role="rowgroup">
          {rows.map((row) => (
            <tr role="row" key={row.id}>
              {row.cells.map((cell, i) => (
                <td role="cell" data-column={headings[i]} key={i}>
                  {cell}
                </td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  ) : (
    <p className="empty">{empty ?? 'No records match these filters.'}</p>
  )
}

export function Metric({
  label,
  children,
  note,
}: {
  label: string
  children: ReactNode
  note?: string
}) {
  return (
    <div className="metric">
      <div>{label}</div>
      <strong>{children}</strong>
      {note && <small>{note}</small>}
    </div>
  )
}
