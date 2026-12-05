import { CustomerDispatches } from '../dispatch/customer'
import { AccountHistory } from '../opening/accounts'
import { useState } from 'react'
import { Button } from '../components/ui/button'
import { type TabId } from '../workspace/record-tabs'
import { type RecordOf, useList } from './data'
import { Archive, Editor, value } from './editor'
import { CustomerRecords } from './customer-records'
import { History } from './history'
import {
  LocationField,
  locationMap,
  type Location,
  locationValue,
  RegionFilter,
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
  SortSelect,
  StatusSelect,
  Table,
  Text,
  useListFilters,
} from './ui'

type Customer = RecordOf<'customer'>

function CustomerEditor({
  record,
  locations,
  onDismiss,
  onSaved,
}: {
  record?: Customer
  locations: Location[]
  onDismiss: () => void
  onSaved?: (row: Customer) => void
}) {
  return (
    <Editor
      title={record ? 'Edit customer' : 'New customer'}
      record={record}
      onDismiss={onDismiss}
      onSaved={(row) => {
        if (row.kind === 'customer') onSaved?.(row)
      }}
      fields={
        <>
          <Field label="Business name">
            <Text
              name="name"
              maxLength={160}
              required
              data-initial-focus
              defaultValue={record?.name}
            />
          </Field>
          <Field label="PAN">
            <Text
              name="pan"
              required
              inputMode="numeric"
              pattern="[0-9]{9}"
              title="Enter exactly nine digits"
              defaultValue={record?.pan}
            />
          </Field>
          <LocationField
            label="Collection location"
            field="collectionLocationId"
            required
            locations={locations}
            initial={record?.collectionLocationId}
          />
        </>
      }
      read={(form) => ({
        kind: 'customer',
        name: value(form, 'name'),
        pan: value(form, 'pan'),
        collectionLocationId: locationValue(form, 'collectionLocationId', true),
      })}
    />
  )
}

export function Customers({ onOpen }: { onOpen: (tab: TabId) => void }) {
  const customers = useList('customer')
  const locations = useList('location')
  const f = useListFilters()
  const [region, setRegion] = useState('')
  const [create, setCreate] = useState(false)
  const place = locationMap(locations.data ?? [])
  const rows = (customers.data ?? [])
    .filter((row) => {
      const location = place.get(row.collectionLocationId)
      return (
        (!region || location?.region === region) &&
        f.matches(row.archived, row.name, row.pan, location?.name)
      )
    })
    .sort((a, b) => f.compare(a.name, b.name) || a.id.localeCompare(b.id))

  return (
    <>
      <Heading title="Customers">
        <Button variant="primary" onClick={() => setCreate(true)}>
          New customer
        </Button>
      </Heading>
      <div className={filters}>
        <Field label="Search customers">
          <Text
            type="search"
            value={f.search}
            onChange={(e) => f.setSearch(e.target.value)}
          />
        </Field>
        <RegionFilter region={region} onChange={setRegion} />
        <StatusSelect value={f.status} onChange={f.setStatus} />
        <SortSelect value={f.sort} onChange={f.setSort} />
      </div>
      <Load queries={[customers, locations]}>
        {() =>
          rows.length ? (
            <Page
              key={JSON.stringify([f.search, f.status, f.sort, region])}
              rows={rows}
            >
              {(page) => (
                <Table
                  columns={[
                    'Customer',
                    'PAN',
                    'Collection location',
                    'Region',
                    'Status',
                  ]}
                >
                  {page.map((row) => {
                    const location = place.get(row.collectionLocationId)
                    return (
                      <tr key={row.id}>
                        <td>
                          <Button
                            className="h-auto px-1 py-1 text-left text-foreground"
                            onClick={() => onOpen(`customer:${row.id}`)}
                          >
                            {row.name}
                          </Button>
                        </td>
                        <td className="tabular-nums">{row.pan}</td>
                        <td>{location?.name ?? '—'}</td>
                        <td>{location ? regions[location.region] : '—'}</td>
                        <td>{row.archived ? 'Archived' : 'Active'}</td>
                      </tr>
                    )
                  })}
                </Table>
              )}
            </Page>
          ) : (
            <Message>
              {customers.data?.length
                ? 'No customers match your filters.'
                : 'Add a customer to manage their branches, phones and article prices.'}
            </Message>
          )
        }
      </Load>
      {create && (
        <Load queries={[locations]}>
          {() => (
            <CustomerEditor
              locations={locations.data ?? []}
              onDismiss={() => setCreate(false)}
              onSaved={(row) => onOpen(`customer:${row.id}`)}
            />
          )}
        </Load>
      )}
    </>
  )
}

export function CustomerDetail({
  record,
  onOpen,
}: {
  record: Customer
  onOpen: (id: TabId) => void
}) {
  const locations = useList('location')
  const [action, setAction] = useState<'edit' | 'archive'>()
  const [showAccount, setShowAccount] = useState(false)
  const place = locationMap(locations.data ?? [])
  const collection = place.get(record.collectionLocationId)

  return (
    <>
      <Heading title={record.name}>
        <div className="flex flex-wrap gap-2">
          <Button
            variant="outline"
            onClick={() => setShowAccount((current) => !current)}
          >
            {showAccount ? 'View profile' : 'View account'}
          </Button>
          {record.archived ? (
            <span className="rounded-md bg-accent px-3 py-1 text-sm">
              Archived
            </span>
          ) : (
            <>
              <Button variant="outline" onClick={() => setAction('archive')}>
                Archive customer
              </Button>
              <Button variant="primary" onClick={() => setAction('edit')}>
                Edit customer
              </Button>
            </>
          )}
        </div>
      </Heading>
      <Load queries={[locations]}>
        {() => (
          <div className="space-y-6">
            {showAccount ? (
              <CustomerDispatches
                key={record.id}
                customerId={record.id}
                onOpen={onOpen}
              />
            ) : (
              <>
                <Details
                  entries={[
                    ['PAN', record.pan],
                    ['Collection location', collection?.name],
                    [
                      'Collection region',
                      collection ? regions[collection.region] : null,
                    ],
                  ]}
                />
                <CustomerRecords
                  customer={record}
                  locations={locations.data ?? []}
                />
                <History
                  id={record.id}
                  describe={(row) =>
                    row.kind === 'customer'
                      ? [
                          ['Business name', row.name],
                          ['PAN', row.pan],
                          [
                            'Collection location',
                            place.get(row.collectionLocationId)?.name ??
                              row.collectionLocationId,
                          ],
                        ]
                      : []
                  }
                />
              </>
            )}
            <AccountHistory
              key={record.id}
              party={record}
              locations={locations.data ?? []}
            />
            {action === 'edit' && (
              <CustomerEditor
                record={record}
                locations={locations.data ?? []}
                onDismiss={() => setAction(undefined)}
              />
            )}
            {action === 'archive' && (
              <Archive
                record={record}
                title="Archive customer"
                description="The profile, its branches, phones and prices will stay in history. The customer will leave the active list."
                onDismiss={() => setAction(undefined)}
              />
            )}
          </div>
        )}
      </Load>
    </>
  )
}
