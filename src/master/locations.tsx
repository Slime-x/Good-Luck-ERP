import { useId, useRef, useState } from 'react'
import { Button } from '../components/ui/button'
import { type Region } from '../native/master'
import { errorMessage, type RecordOf, useList } from './data'
import {
  Archive,
  Editor,
  FormError,
  useDraftChange,
  useSave,
  value,
} from './editor'
import {
  Field,
  filters,
  Heading,
  Load,
  Message,
  Page,
  Picker,
  Select,
  SortSelect,
  StatusSelect,
  Table,
  Text,
  useListFilters,
} from './ui'

export type Location = RecordOf<'location'>
export const regions = {
  east: 'East',
  west: 'West',
  others: 'Others',
  notGiven: 'Not Given',
} satisfies Record<Region, string>

function RegionOptions() {
  return Object.entries(regions).map(([key, label]) => (
    <option value={key} key={key}>
      {label}
    </option>
  ))
}

export function RegionFilter({
  region,
  onChange,
}: {
  region: string
  onChange: (region: string) => void
}) {
  return (
    <Field label="Region">
      <Select value={region} onChange={(e) => onChange(e.target.value)}>
        <option value="">All regions</option>
        <RegionOptions />
      </Select>
    </Field>
  )
}

export function locationMap(locations: Location[]) {
  return new Map(locations.map((location) => [location.id, location]))
}

export function LocationField({
  label,
  field,
  locations,
  initial,
  required,
}: {
  label: string
  field: string
  locations: Location[]
  initial?: string | null
  required?: boolean
}) {
  const [id, setId] = useState(initial ?? '')
  const [added, setAdded] = useState<Location>()
  const [creating, setCreating] = useState(false)
  const [name, setName] = useState('')
  const [region, setRegion] = useState<Region>('notGiven')
  const [error, setError] = useState('')
  const [busy, setBusy] = useState(false)
  const save = useSave()
  const markDirty = useDraftChange()
  const newName = useRef<HTMLInputElement>(null)
  const trigger = useRef<HTMLButtonElement>(null)
  const heading = useId()

  const choices = locations.filter(
    (entry) => !entry.archived || entry.id === initial,
  )
  if (added && !choices.some((entry) => entry.id === added.id))
    choices.push(added)
  const options = choices.map((entry) => ({ id: entry.id, label: entry.name }))

  function finish() {
    setCreating(false)
    setError('')
    setName('')
    setRegion('notGiven')
    requestAnimationFrame(() => trigger.current?.focus())
  }

  async function create() {
    if (busy) return
    if (!name.trim()) {
      setError('Enter a location name.')
      newName.current?.focus()
      return
    }
    setBusy(true)
    setError('')
    try {
      const location = await save({
        operation: 'create',
        data: { kind: 'location', name, region },
      })
      if (location.kind === 'location') {
        setAdded(location)
        setId(location.id)
        finish()
      }
    } catch (failure) {
      setError(errorMessage(failure))
    } finally {
      setBusy(false)
    }
  }

  return (
    <div className="space-y-2">
      <Picker
        label={label}
        name={field}
        options={options}
        value={id}
        onSelect={setId}
        required={required && !creating}
        disabled={creating}
      />
      <div className="flex flex-wrap gap-1">
        {!creating && (
          <Button
            ref={trigger}
            className="h-8 px-2"
            onClick={() => {
              setCreating(true)
              requestAnimationFrame(() => newName.current?.focus())
            }}
          >
            Add location
          </Button>
        )}
        {!required && id && !creating && (
          <Button
            className="h-8 px-2"
            onClick={() => {
              setId('')
              markDirty()
            }}
          >
            Clear location
          </Button>
        )}
      </div>
      {creating && (
        <div
          aria-labelledby={heading}
          className="space-y-3 rounded-lg border border-border bg-sidebar p-3"
          role="group"
          onKeyDown={(event) => {
            if (
              event.key === 'Enter' &&
              event.target instanceof HTMLInputElement
            ) {
              event.preventDefault()
              void create()
            }
          }}
        >
          <p id={heading} className="text-sm font-medium">
            Add reusable location
          </p>
          <input type="hidden" name="pendingLocation" value="yes" />
          <Field label="Location name">
            <Text
              ref={newName}
              maxLength={160}
              value={name}
              onChange={(e) => setName(e.target.value)}
              disabled={busy}
            />
          </Field>
          <Field label="New location region">
            <Select
              value={region}
              onChange={(e) => setRegion(e.target.value as Region)}
              disabled={busy}
            >
              <RegionOptions />
            </Select>
          </Field>
          {error && <FormError message={error} />}
          <div className="flex flex-wrap gap-2">
            <Button variant="outline" disabled={busy} onClick={finish}>
              Cancel location
            </Button>
            <Button
              variant="primary"
              disabled={busy}
              onClick={() => void create()}
            >
              Create location
            </Button>
          </div>
        </div>
      )}
    </div>
  )
}

export function locationValue(
  form: FormData,
  field: string,
  required: true,
): string
export function locationValue(
  form: FormData,
  field: string,
  required?: false,
): string | null
export function locationValue(form: FormData, field: string, required = false) {
  if (form.has('pendingLocation'))
    throw new Error('Finish creating the location or cancel it before saving.')
  const id = value(form, field)
  if (required && !id) throw new Error('Select a location.')
  return id || null
}

export function Locations() {
  const query = useList('location')
  const f = useListFilters()
  const [region, setRegion] = useState('')
  const [editing, setEditing] = useState<{ record?: Location }>()
  const [archiving, setArchiving] = useState<Location>()
  const rows = (query.data ?? [])
    .filter(
      (row) =>
        (!region || row.region === region) &&
        f.matches(row.archived, row.name, regions[row.region]),
    )
    .sort((a, b) => f.compare(a.name, b.name) || a.id.localeCompare(b.id))
  return (
    <>
      <Heading title="Locations">
        <Button variant="primary" onClick={() => setEditing({})}>
          New location
        </Button>
      </Heading>
      <div className={filters}>
        <Field label="Search locations">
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
      <Load queries={[query]}>
        {() =>
          rows.length ? (
            <Page
              key={JSON.stringify([f.search, f.status, f.sort, region])}
              rows={rows}
            >
              {(page) => (
                <Table columns={['Location', 'Region', 'Status', 'Actions']}>
                  {page.map((row) => (
                    <tr key={row.id}>
                      <td className="font-medium">{row.name}</td>
                      <td>{regions[row.region]}</td>
                      <td>{row.archived ? 'Archived' : 'Active'}</td>
                      <td>
                        {!row.archived && (
                          <div className="flex gap-1">
                            <Button
                              aria-label={`Edit location ${row.name}`}
                              onClick={() => setEditing({ record: row })}
                            >
                              Edit
                            </Button>
                            <Button
                              aria-label={`Archive location ${row.name}`}
                              onClick={() => setArchiving(row)}
                            >
                              Archive
                            </Button>
                          </div>
                        )}
                      </td>
                    </tr>
                  ))}
                </Table>
              )}
            </Page>
          ) : (
            <Message>
              {query.data?.length
                ? 'No locations match your filters.'
                : 'Add a location to share it across business records.'}
            </Message>
          )
        }
      </Load>
      {editing && (
        <Editor
          title={editing.record ? 'Edit location' : 'New location'}
          record={editing.record}
          onDismiss={() => setEditing(undefined)}
          fields={
            <>
              <Field label="Location name">
                <Text
                  name="name"
                  data-initial-focus
                  required
                  maxLength={160}
                  defaultValue={editing.record?.name}
                />
              </Field>
              <Field label="Region">
                <Select
                  name="region"
                  defaultValue={editing.record?.region ?? 'notGiven'}
                >
                  <RegionOptions />
                </Select>
              </Field>
            </>
          }
          read={(form) => ({
            kind: 'location',
            name: value(form, 'name'),
            region: value(form, 'region') as Region,
          })}
        />
      )}
      {archiving && (
        <Archive
          title={`Archive location ${archiving.name}`}
          record={archiving}
          description="Existing profiles will keep this location. It will leave the active location choices."
          onDismiss={() => setArchiving(undefined)}
        />
      )}
    </>
  )
}
