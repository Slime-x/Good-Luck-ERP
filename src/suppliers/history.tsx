import { useCallback, useState } from 'react'
import { Button } from '../components/ui/button'
import { useList, useQuery } from '../master/data'
import {
  Field,
  Load,
  Message,
  Page,
  searchMatches,
  Table,
  Text,
} from '../master/ui'
import {
  suppliers,
  type SupplierMaterialQuery,
  type SupplierMaterialRecord,
} from '../native/suppliers'
import { npr } from '../opening/posting'
import { PeriodFilter, type DateRange } from '../production/period'
import type { TabId } from '../workspace/record-tabs'
import { labelOf } from './material-lines'
import { transactionName } from './transaction-editor'

export function useSupplierTransaction(id: string, includeHistory = false) {
  return useQuery(
    useCallback(
      () => suppliers.history({ eventId: id, includeHistory }),
      [id, includeHistory],
    ),
  )
}

export function transactionTab(row: SupplierMaterialRecord): TabId {
  const kind = row.kind === 'payment' ? 'supplierPayment' : row.kind
  return `${kind}:${row.source.posting.eventId}`
}

export function TransactionHistory({
  kind,
  supplierId,
  onOpen,
}: {
  kind: SupplierMaterialQuery['kind']
  supplierId?: string
  onOpen: (tab: TabId) => void
}) {
  const [calendar, setCalendar] = useState<'bs' | 'ad'>('bs')
  const [range, setRange] = useState<DateRange>({})
  const [search, setSearch] = useState('')
  const names = useList('supplier')
  const materials = useList('material')
  const rows = useQuery(
    useCallback(
      () => suppliers.history({ ...range, kind, supplierId }),
      [range, kind, supplierId],
    ),
  )
  return (
    <>
      <div className="grid gap-3">
        <Field label="Search transactions">
          <Text
            type="search"
            value={search}
            onChange={(event) => setSearch(event.target.value)}
          />
        </Field>
        <PeriodFilter
          label="Transaction period"
          calendar={calendar}
          onCalendar={setCalendar}
          onRange={setRange}
        />
      </div>
      <Load queries={[rows, names, materials]}>
        {() => {
          const supplierName = (row: SupplierMaterialRecord) =>
            row.supplierId ? labelOf(names.data!, row.supplierId) : ''
          const matching = rows.data!.filter((row) =>
            searchMatches(
              search,
              row.source.posting.reference,
              supplierName(row),
              row.notes,
              ...row.lines.map((line) =>
                labelOf(materials.data!, line.materialId),
              ),
            ),
          )
          return matching.length ? (
            <Page
              key={JSON.stringify([search, range, kind, supplierId])}
              rows={matching}
            >
              {(page) => (
                <Table
                  columns={[
                    `Business date (${calendar.toUpperCase()})`,
                    'Reference',
                    ...(!supplierId && kind !== 'consumption'
                      ? ['Supplier']
                      : []),
                    kind === 'consumption' ? 'Material lines' : 'Amount',
                    'Status',
                  ]}
                >
                  {page.map((row) => (
                    <tr key={row.source.posting.eventId}>
                      <td>{row.dates[calendar]}</td>
                      <td>
                        <Button onClick={() => onOpen(transactionTab(row))}>
                          {row.source.posting.reference}
                        </Button>
                      </td>
                      {!supplierId && kind !== 'consumption' && (
                        <td>{supplierName(row)}</td>
                      )}
                      <td>
                        {kind === 'consumption'
                          ? row.lines.length
                          : row.amount === null
                            ? '—'
                            : npr(row.amount)}
                      </td>
                      <td>
                        {row.action === 'void'
                          ? 'Voided'
                          : row.action === 'edit'
                            ? 'Corrected'
                            : transactionName[row.kind]}
                      </td>
                    </tr>
                  ))}
                </Table>
              )}
            </Page>
          ) : (
            <Message>No transactions match these filters.</Message>
          )
        }}
      </Load>
    </>
  )
}
