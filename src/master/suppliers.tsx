import { PurchaseEditor } from '../suppliers/purchases'
import { SupplierLedger } from '../suppliers/supplier-ledger'
import { AccountHistory } from '../opening/accounts'
import { useState } from 'react'
import { Button } from '../components/ui/button'
import { type SupplierType } from '../native/master'
import { type TabId } from '../workspace/record-tabs'
import { type RecordOf, useList } from './data'
import { Archive, Editor, optional, value } from './editor'
import { History } from './history'
import {
  LocationField,
  locationMap,
  type Location,
  locationValue,
  regions,
} from './locations'
import {
  Details,
  Field,
  filters,
  Heading,
  Load,
  Message,
  Page,
  Select,
  SortSelect,
  StatusSelect,
  Table,
  Text,
  useListFilters,
} from './ui'

type Supplier = RecordOf<'supplier'>
const types = {
  business: 'Business',
  individual: 'Individual',
  miscellaneous: 'Miscellaneous',
} satisfies Record<SupplierType, string>

function SupplierTypes() {
  return Object.entries(types).map(([key, label]) => (
    <option key={key} value={key}>
      {label}
    </option>
  ))
}

function SupplierEditor({
  record,
  locations,
  onDismiss,
  onSaved,
}: {
  record?: Supplier
  locations: Location[]
  onDismiss: () => void
  onSaved?: (row: Supplier) => void
}) {
  return (
    <Editor
      title={record ? 'Edit supplier' : 'New supplier'}
      record={record}
      onDismiss={onDismiss}
      onSaved={(row) => {
        if (row.kind === 'supplier') onSaved?.(row)
      }}
      fields={
        <>
          <Field label="Supplier name">
            <Text
              name="name"
              data-initial-focus
              required
              maxLength={160}
              defaultValue={record?.name}
            />
          </Field>
          <Field label="Supplier type">
            <Select
              name="type"
              defaultValue={record?.supplierType ?? 'business'}
            >
              <SupplierTypes />
            </Select>
          </Field>
          <div className="grid gap-3 sm:grid-cols-2">
            <Field label="PAN">
              <Text
                name="pan"
                maxLength={80}
                defaultValue={record?.pan ?? ''}
              />
            </Field>
            <Field label="Phone">
              <Text
                type="tel"
                name="phone"
                maxLength={80}
                defaultValue={record?.phone ?? ''}
              />
            </Field>
          </div>
          <Field label="Contact details">
            <Text
              name="contact"
              maxLength={500}
              defaultValue={record?.contactDetails ?? ''}
            />
          </Field>
          <LocationField
            label="Location"
            field="locationId"
            locations={locations}
            initial={record?.locationId}
          />
        </>
      }
      read={(form) => ({
        kind: 'supplier',
        name: value(form, 'name'),
        supplierType: value(form, 'type') as SupplierType,
        pan: optional(form, 'pan'),
        phone: optional(form, 'phone'),
        contactDetails: optional(form, 'contact'),
        locationId: locationValue(form, 'locationId'),
      })}
    />
  )
}

export function Suppliers({ onOpen }: { onOpen: (tab: TabId) => void }) {
  const suppliers = useList('supplier')
  const locations = useList('location')
  const f = useListFilters()
  const [type, setType] = useState('')
  const [create, setCreate] = useState(false)
  const place = locationMap(locations.data ?? [])
  const rows = (suppliers.data ?? [])
    .filter(
      (row) =>
        (!type || row.supplierType === type) &&
        f.matches(
          row.archived,
          row.name,
          row.pan,
          row.phone,
          row.locationId ? place.get(row.locationId)?.name : null,
        ),
    )
    .sort((a, b) => f.compare(a.name, b.name) || a.id.localeCompare(b.id))

  return (
    <>
      <Heading title="Suppliers">
        <Button variant="primary" onClick={() => setCreate(true)}>
          New supplier
        </Button>
      </Heading>
      <div className={filters}>
        <Field label="Search suppliers">
          <Text
            type="search"
            value={f.search}
            onChange={(e) => f.setSearch(e.target.value)}
          />
        </Field>
        <Field label="Type">
          <Select value={type} onChange={(e) => setType(e.target.value)}>
            <option value="">All types</option>
            <SupplierTypes />
          </Select>
        </Field>
        <StatusSelect value={f.status} onChange={f.setStatus} />
        <SortSelect value={f.sort} onChange={f.setSort} />
      </div>
      <Load queries={[suppliers, locations]}>
        {() =>
          rows.length ? (
            <Page
              key={JSON.stringify([f.search, f.status, f.sort, type])}
              rows={rows}
            >
              {(page) => (
                <Table
                  columns={['Supplier', 'Type', 'Location', 'Phone', 'Status']}
                >
                  {page.map((row) => (
                    <tr key={row.id}>
                      <td>
                        <Button
                          className="h-auto px-1 py-1 text-left text-foreground"
                          onClick={() => onOpen(`supplier:${row.id}`)}
                        >
                          {row.name}
                        </Button>
                      </td>
                      <td>{types[row.supplierType]}</td>
                      <td>
                        {row.locationId
                          ? (place.get(row.locationId)?.name ?? '—')
                          : '—'}
                      </td>
                      <td className="tabular-nums">{row.phone ?? '—'}</td>
                      <td>{row.archived ? 'Archived' : 'Active'}</td>
                    </tr>
                  ))}
                </Table>
              )}
            </Page>
          ) : (
            <Message>
              {suppliers.data?.length
                ? 'No suppliers match your filters.'
                : 'Add a supplier to keep their contact details in one place.'}
            </Message>
          )
        }
      </Load>
      {create && (
        <Load queries={[locations]}>
          {() => (
            <SupplierEditor
              locations={locations.data ?? []}
              onDismiss={() => setCreate(false)}
              onSaved={(row) => onOpen(`supplier:${row.id}`)}
            />
          )}
        </Load>
      )}
    </>
  )
}

export function SupplierDetail({
  record,
  onOpen,
}: {
  record: Supplier
  onOpen: (tab: TabId) => void
}) {
  const [showAccount, setShowAccount] = useState(false)
  const [buying, setBuying] = useState(false)
  const locations = useList('location')
  const [action, setAction] = useState<'edit' | 'archive'>()
  const place = locationMap(locations.data ?? [])
  const location = record.locationId ? place.get(record.locationId) : undefined

  return (
    <>
      <Heading title={record.name}>
        {record.archived ? (
          <span className="rounded-md bg-accent px-3 py-1 text-sm">
            Archived
          </span>
        ) : (
          <div className="flex flex-wrap gap-2">
            <Button variant="outline" onClick={() => setAction('archive')}>
              Archive supplier
            </Button>
            <Button variant="primary" onClick={() => setAction('edit')}>
              Edit supplier
            </Button>
          </div>
        )}
      </Heading>
      <div
        className="mb-4 flex flex-wrap gap-2"
        aria-label="Supplier detail views"
      >
        <Button
          variant={showAccount ? 'ghost' : 'outline'}
          aria-pressed={!showAccount}
          onClick={() => setShowAccount(false)}
        >
          Supplier profile
        </Button>
        <Button
          variant={showAccount ? 'outline' : 'ghost'}
          aria-pressed={showAccount}
          onClick={() => setShowAccount(true)}
        >
          Supplier account
        </Button>
      </div>
      {showAccount ? (
        <SupplierLedger
          id={record.id}
          onOpen={onOpen}
          onBuy={record.archived ? undefined : () => setBuying(true)}
        />
      ) : (
        <Load queries={[locations]}>
          {() => (
            <div className="space-y-6">
              <Details
                entries={[
                  ['Type', types[record.supplierType]],
                  ['PAN', record.pan],
                  ['Phone', record.phone],
                  ['Contact details', record.contactDetails],
                  ['Location', location?.name],
                  ['Region', location ? regions[location.region] : null],
                ]}
              />
              <History
                id={record.id}
                describe={(row) =>
                  row.kind === 'supplier'
                    ? [
                        ['Supplier name', row.name],
                        ['Type', types[row.supplierType]],
                        ['PAN', row.pan],
                        ['Phone', row.phone],
                        ['Contact details', row.contactDetails],
                        [
                          'Location',
                          row.locationId
                            ? (place.get(row.locationId)?.name ??
                              row.locationId)
                            : null,
                        ],
                      ]
                    : []
                }
              />
              <AccountHistory
                key={record.id}
                party={record}
                locations={locations.data ?? []}
              />
            </div>
          )}
        </Load>
      )}
      {action === 'edit' && (
        <Load queries={[locations]}>
          {() => (
            <SupplierEditor
              record={record}
              locations={locations.data ?? []}
              onDismiss={() => setAction(undefined)}
            />
          )}
        </Load>
      )}
      {action === 'archive' && (
        <Archive
          record={record}
          title="Archive supplier"
          description="The profile will leave the active list and remain available in history."
          onDismiss={() => setAction(undefined)}
        />
      )}
      {buying && (
        <PurchaseEditor
          supplier={record}
          onDismiss={() => setBuying(false)}
          onPosted={({ eventId }) => onOpen(`purchase:${eventId}`)}
        />
      )}
    </>
  )
}
