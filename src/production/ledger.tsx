import type { TabId } from '../workspace/record-tabs'
import { Fragment, useCallback, useState } from 'react'
import { Button } from '../components/ui/button'
import { Dialog } from '../components/ui/dialog'
import { useList, useQuery } from '../master/data'
import {
  Field,
  Heading,
  Load,
  Message,
  Page,
  Select,
  Table,
  Text,
  searchMatches,
} from '../master/ui'
import {
  production,
  type Department,
  type ProductionLine,
  type ProductionRecord,
} from '../native/production'
import {
  ProductionEditor,
  productionNames,
  type ProductionEdit,
  type ProductionNames,
} from './editor'
import { PeriodFilter, type DateRange } from './period'

function Line({
  line,
  names,
}: {
  line?: ProductionLine
  names: ProductionNames
}) {
  if (!line) return '—'
  return (
    <>
      <span className="font-medium">
        {names.articles.get(line.articleId) ?? 'Article'}
      </span>
      <span className="block text-xs text-muted-foreground">
        {names.colours.get(line.colourId) ?? 'Colour'} · {line.pairs} pairs
      </span>
    </>
  )
}

function Coverage({
  row,
  onOpen,
}: {
  row: ProductionRecord
  onOpen: (tab: TabId) => void
}) {
  const settlement = row.settlement
  if (!settlement) return row.effective ? 'Unpaid' : '—'
  return (
    <div>
      <div>{row.effective ? 'Paid' : 'Historical coverage'}</div>
      <Button
        className="h-auto px-0 text-foreground underline underline-offset-4"
        onClick={() =>
          onOpen(`wageSettlement:${settlement.source.posting.eventId}`)
        }
      >
        {settlement.source.posting.reference}
      </Button>
      <div className="whitespace-nowrap text-xs text-muted-foreground">
        {settlement.dates.bs} BS
      </div>
    </div>
  )
}

function Audit({
  department,
  record,
  names,
  onDismiss,
  onOpen,
}: {
  department: Department
  record: ProductionRecord
  names: ProductionNames
  onDismiss: () => void
  onOpen: (tab: TabId) => void
}) {
  const eventId = record.source.posting.eventId
  const history = useQuery(
    useCallback(
      () => production.history({ department, eventId, includeHistory: true }),
      [department, eventId],
    ),
  )
  const revisions = [...(history.data?.records ?? [])].sort((a, b) =>
    BigInt(a.source.posting.revision) < BigInt(b.source.posting.revision)
      ? 1
      : -1,
  )
  return (
    <Dialog
      title={`History · ${record.source.posting.reference}`}
      onDismiss={onDismiss}
    >
      <div className="p-5">
        <Load queries={[history]}>
          {() => (
            <Table
              columns={[
                'Revision',
                'Business date',
                'Action',
                'Pairs and lines',
                'Reason',
                'Settlement',
              ]}
            >
              {revisions.map((entry) => (
                <tr key={entry.source.posting.revision}>
                  <td>{entry.source.posting.revision}</td>
                  <td>{entry.businessDateBs} BS</td>
                  <td>
                    {entry.action}
                    {entry.effective && ' · current'}
                  </td>
                  <td>
                    {entry.totalPairs} pairs
                    {entry.lines.map((line, index) => (
                      <div key={index}>
                        <Line line={line} names={names} />
                      </div>
                    ))}
                  </td>
                  <td>{entry.source.reason ?? '—'}</td>
                  <td>
                    <Coverage
                      row={entry}
                      onOpen={(tab) => {
                        onDismiss()
                        onOpen(tab)
                      }}
                    />
                  </td>
                </tr>
              ))}
            </Table>
          )}
        </Load>
      </div>
    </Dialog>
  )
}

export function ProductionWorkspace({
  onOpen = () => {},
}: {
  onOpen?: (tab: TabId) => void
}) {
  const [department, setDepartment] = useState<Department>('shoe')
  return (
    <>
      <Heading title="Production" />
      <div
        role="group"
        aria-label="Production department"
        className="mb-5 flex gap-2"
      >
        <Button
          aria-pressed={department === 'shoe'}
          variant={department === 'shoe' ? 'primary' : 'outline'}
          onClick={() => setDepartment('shoe')}
        >
          Shoes
        </Button>
        <Button
          aria-pressed={department === 'upper'}
          variant={department === 'upper' ? 'primary' : 'outline'}
          onClick={() => setDepartment('upper')}
        >
          Uppers
        </Button>
      </div>
      <ProductionLedger
        key={department}
        department={department}
        onOpen={onOpen}
      />
    </>
  )
}

function ProductionLedger({
  department,
  onOpen,
}: {
  department: Department
  onOpen: (tab: TabId) => void
}) {
  const [calendar, setCalendar] = useState<'bs' | 'ad'>('bs')
  const [range, setRange] = useState<DateRange>({})
  const [search, setSearch] = useState('')
  const [order, setOrder] = useState('new')
  const [coverageStatus, setCoverageStatus] = useState('all')
  const [edit, setEdit] = useState<ProductionEdit>()
  const [audit, setAudit] = useState<ProductionRecord>()
  const [expanded, setExpanded] = useState<string[]>([])
  const [notice, setNotice] = useState('')
  const [showVoided, setShowVoided] = useState(false)
  const ledger = useQuery(
    useCallback(
      () =>
        production.history({
          department,
          ...range,
          includeHistory: showVoided,
        }),
      [department, range, showVoided],
    ),
  )
  const articles = useList('article')
  const colours = useList('colour')
  const materials = useList('material')
  const choices = {
    articles: articles.data ?? [],
    colours: colours.data ?? [],
    materials: materials.data ?? [],
  }
  const names = productionNames(choices)
  const queries =
    department === 'shoe'
      ? [ledger, articles, colours, materials]
      : [ledger, articles, colours]
  const name = department === 'shoe' ? 'Shoe' : 'Upper'
  const records = (ledger.data?.records ?? []).filter(
    (row) =>
      (row.effective || row.action === 'void') &&
      (coverageStatus === 'all' ||
        (row.effective &&
          (coverageStatus === 'paid' ? row.settlement : !row.settlement))) &&
      (searchMatches(
        search,
        row.source.posting.reference,
        row.source.businessDate,
        row.businessDateBs,
      ) ||
        row.lines.some((line) =>
          searchMatches(
            search,
            `${names.articles.get(line.articleId)} ${names.colours.get(line.colourId)}`,
          ),
        )),
  )
  if (order === 'old') records.reverse()

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <h2 className="text-lg font-semibold">{name} production</h2>
        <Button
          variant="primary"
          disabled={
            !articles.data ||
            !colours.data ||
            (department === 'shoe' && !materials.data)
          }
          onClick={() => setEdit({ operation: 'post' })}
        >
          Record {name.toLowerCase()} production
        </Button>
      </div>
      <div className="flex flex-wrap items-start gap-x-6 gap-y-3">
        <PeriodFilter
          calendar={calendar}
          onCalendar={setCalendar}
          onRange={setRange}
        />
        <Field label="Search production">
          <Text
            type="search"
            value={search}
            onChange={(event) => setSearch(event.target.value)}
          />
        </Field>
        <Field label="Production settlement status">
          <Select
            value={coverageStatus}
            onChange={(event) => setCoverageStatus(event.target.value)}
          >
            <option value="all">All statuses</option>
            <option value="paid">Paid</option>
            <option value="unpaid">Unpaid</option>
          </Select>
        </Field>
        <Field label="Sort production">
          <Select
            value={order}
            onChange={(event) => setOrder(event.target.value)}
          >
            <option value="new">Newest first</option>
            <option value="old">Oldest first</option>
          </Select>
        </Field>
      </div>
      <label className="flex items-center gap-2 text-sm">
        <input
          type="checkbox"
          checked={showVoided}
          onChange={(event) => setShowVoided(event.target.checked)}
        />
        Show voided records
      </label>
      {notice && (
        <p role="status" className="text-sm">
          {notice}
        </p>
      )}
      <Load queries={queries}>
        {() => (
          <>
            <p className="font-medium tabular-nums">
              Period total · {ledger.data?.totalPairs ?? '0'} pairs
            </p>
            {ledger.data?.unsettledPairs !== undefined && (
              <p className="text-sm tabular-nums">
                Unpaid production · {ledger.data.unsettledPairs} pairs
              </p>
            )}
            {records.length === 0 ? (
              <Message>No production records match this view.</Message>
            ) : (
              <Page
                key={JSON.stringify([search, range, order, coverageStatus])}
                rows={records}
              >
                {(page) => (
                  <Table
                    columns={[
                      `Date (${calendar.toUpperCase()})`,
                      'Total pairs',
                      'First line',
                      'Second line',
                      'Settlement',
                      'Actions',
                    ]}
                  >
                    {page.map((row) => {
                      const id = row.source.posting.eventId
                      const isExpanded = expanded.includes(id)
                      const date =
                        calendar === 'bs'
                          ? row.businessDateBs
                          : row.source.businessDate
                      return (
                        <Fragment key={id}>
                          <tr>
                            <td>
                              <div className="whitespace-nowrap">{date}</div>
                              <span className="text-xs text-muted-foreground">
                                {row.source.posting.reference}
                              </span>
                            </td>
                            <td className="tabular-nums font-medium">
                              {row.effective ? row.totalPairs : 'Voided'}
                            </td>
                            <td>
                              <Line line={row.lines[0]} names={names} />
                            </td>
                            <td>
                              <Line line={row.lines[1]} names={names} />
                            </td>
                            <td>
                              <Coverage row={row} onOpen={onOpen} />
                            </td>
                            <td>
                              <div className="flex flex-wrap gap-1">
                                {row.lines.length > 2 && (
                                  <Button
                                    className="h-8 px-2"
                                    variant="ghost"
                                    aria-expanded={isExpanded}
                                    onClick={() =>
                                      setExpanded((ids) =>
                                        isExpanded
                                          ? ids.filter((item) => item !== id)
                                          : [...ids, id],
                                      )
                                    }
                                  >
                                    {isExpanded
                                      ? 'Hide lines'
                                      : `+${row.lines.length - 2} lines`}
                                  </Button>
                                )}
                                {row.effective && (
                                  <>
                                    <Button
                                      className="h-8 px-2"
                                      variant="ghost"
                                      onClick={() =>
                                        setEdit({
                                          operation: 'edit',
                                          record: row,
                                        })
                                      }
                                    >
                                      Edit
                                    </Button>
                                    <Button
                                      className="h-8 px-2"
                                      variant="ghost"
                                      onClick={() =>
                                        setEdit({
                                          operation: 'void',
                                          record: row,
                                        })
                                      }
                                    >
                                      Void
                                    </Button>
                                  </>
                                )}
                                <Button
                                  className="h-8 px-2"
                                  variant="ghost"
                                  onClick={() => setAudit(row)}
                                >
                                  History
                                </Button>
                              </div>
                            </td>
                          </tr>
                          {isExpanded && row.lines.length > 2 && (
                            <tr>
                              <td colSpan={6}>
                                <ul className="grid gap-3 sm:grid-cols-3">
                                  {row.lines.slice(2).map((line, index) => (
                                    <li key={index}>
                                      <Line line={line} names={names} />
                                    </li>
                                  ))}
                                </ul>
                              </td>
                            </tr>
                          )}
                        </Fragment>
                      )
                    })}
                  </Table>
                )}
              </Page>
            )}
          </>
        )}
      </Load>
      {edit && (
        <ProductionEditor
          department={department}
          edit={edit}
          choices={choices}
          onDismiss={() => setEdit(undefined)}
          onPosted={(reference) =>
            setNotice(
              `Production ${edit.operation === 'void' ? 'voided' : 'saved'} · ${reference}`,
            )
          }
        />
      )}
      {audit && (
        <Audit
          department={department}
          record={audit}
          names={names}
          onOpen={onOpen}
          onDismiss={() => setAudit(undefined)}
        />
      )}
    </div>
  )
}
