import { ConsumptionEditor } from '../suppliers/consumption'
import { TransactionHistory } from '../suppliers/history'
import { MaterialLevels } from '../suppliers/stock-levels'
import { Purchases } from '../suppliers/purchases'
import type { TabId } from '../workspace/record-tabs'
import { StockWorkspace } from '../opening/stock'
import { useState } from 'react'
import { Button } from '../components/ui/button'
import { type RecordOf, useList } from './data'
import { Archive, Editor, quantity, value } from './editor'
import {
  Field,
  filters,
  Heading,
  Load,
  Message,
  Page,
  Picker,
  Section,
  SortSelect,
  StatusSelect,
  Table,
  Text,
  useListFilters,
} from './ui'

type Material = RecordOf<'material'>
type Unit = RecordOf<'unit'>
type Selection =
  | { type: 'material'; record?: Material }
  | { type: 'unit'; record?: Unit }
  | { type: 'archive'; record: Material | Unit }
const cartonUnit = '00000000-0000-4000-8000-000000000001'

export function MaterialEditor({
  record,
  units,
  onDismiss,
}: {
  record?: Material
  units: Unit[]
  onDismiss: () => void
}) {
  const [unitId, setUnitId] = useState(record?.unitId ?? '')
  return (
    <Editor
      title={record ? 'Edit material' : 'New material'}
      record={record}
      onDismiss={onDismiss}
      fields={
        <>
          <Field label="Material name">
            <Text
              name="name"
              data-initial-focus
              required
              maxLength={160}
              defaultValue={record?.name}
            />
          </Field>
          {record?.cartonMode ? (
            <Field label="Unit">
              <Text readOnly value="carton" />
            </Field>
          ) : (
            <Picker
              label="Unit"
              name="unitId"
              required
              value={unitId}
              onSelect={setUnitId}
              options={units
                .filter((unit) => !unit.archived || unit.id === record?.unitId)
                .map((unit) => ({ id: unit.id, label: unit.name }))}
            />
          )}
          <Field label="Recommended minimum stock">
            <Text
              name="minimum"
              required
              inputMode="decimal"
              pattern={quantity}
              maxLength={26}
              defaultValue={record?.minimumStock ?? '0'}
            />
          </Field>
        </>
      }
      read={(form) => {
        if (!unitId) throw new Error('Select a measurement unit.')
        return {
          kind: 'material',
          name: value(form, 'name'),
          unitId,
          minimumStock: value(form, 'minimum'),
        }
      }}
    />
  )
}

export function Materials({ onOpen }: { onOpen: (tab: TabId) => void }) {
  const units = useList('unit')
  const materials = useList('material')
  const filter = useListFilters()
  const [selection, setSelection] = useState<Selection>()
  const close = () => setSelection(undefined)
  const [view, setView] = useState<
    'catalogue' | 'stock' | 'purchases' | 'consumption'
  >('catalogue')
  const [using, setUsing] = useState(false)

  if (view === 'purchases')
    return (
      <Purchases
        onOpen={onOpen}
        onCatalogue={() => setView('catalogue')}
        onStock={() => setView('stock')}
      />
    )

  if (view === 'stock' || view === 'consumption') {
    return (
      <div className="space-y-5">
        <Heading
          title={view === 'stock' ? 'Materials' : 'Material consumption'}
        >
          <div className="flex flex-wrap gap-2">
            <Button variant="outline" onClick={() => setView('catalogue')}>
              Material catalogue
            </Button>
            <Button
              variant="outline"
              onClick={() =>
                setView(view === 'stock' ? 'consumption' : 'stock')
              }
            >
              {view === 'stock' ? 'Consumption history' : 'Stock levels'}
            </Button>
            <Button variant="primary" onClick={() => setUsing(true)}>
              Record consumption
            </Button>
          </div>
        </Heading>
        {view === 'stock' ? (
          <>
            <StockWorkspace kind="material" onOpen={onOpen} />
            <MaterialLevels onOpen={onOpen} />
          </>
        ) : (
          <TransactionHistory kind="consumption" onOpen={onOpen} />
        )}
        {using && (
          <ConsumptionEditor
            onDismiss={() => setUsing(false)}
            onPosted={({ eventId }) => onOpen(`consumption:${eventId}`)}
          />
        )}
      </div>
    )
  }

  return (
    <>
      <Heading title="Materials">
        <div className="flex flex-wrap gap-2">
          <Button variant="outline" onClick={() => setView('purchases')}>
            Purchases
          </Button>
          <Button variant="outline" onClick={() => setView('stock')}>
            Stock levels
          </Button>
          <Button
            variant="primary"
            onClick={() => setSelection({ type: 'material' })}
          >
            New material
          </Button>
        </div>
      </Heading>
      <div className={filters}>
        <Field label="Search materials">
          <Text
            type="search"
            value={filter.search}
            onChange={(e) => filter.setSearch(e.target.value)}
          />
        </Field>
        <StatusSelect value={filter.status} onChange={filter.setStatus} />
        <SortSelect value={filter.sort} onChange={filter.setSort} />
      </div>
      <Load queries={[materials, units]}>
        {() => {
          const availableUnits = units.data ?? []
          const unitNames = new Map(
            availableUnits.map((unit) => [unit.id, unit.name]),
          )
          const visible = (materials.data ?? [])
            .filter((row) =>
              filter.matches(
                row.archived,
                row.name,
                unitNames.get(row.unitId),
                row.cartonMode,
              ),
            )
            .sort(
              (a, b) =>
                filter.compare(a.name, b.name) || a.id.localeCompare(b.id),
            )
          return (
            <div className="space-y-7">
              {visible.length === 0 ? (
                <Message>No materials match your filters.</Message>
              ) : (
                <Page
                  key={JSON.stringify([
                    filter.search,
                    filter.status,
                    filter.sort,
                  ])}
                  rows={visible}
                >
                  {(page) => (
                    <Table
                      columns={[
                        'Material',
                        'Unit',
                        'Minimum stock',
                        'Status',
                        'Actions',
                      ]}
                    >
                      {page.map((row) => (
                        <tr key={row.id}>
                          <td>
                            <span className="font-medium">{row.name}</span>
                            {row.cartonMode && (
                              <span className="block text-xs text-muted-foreground">
                                {row.cartonMode === 'boxed'
                                  ? 'Boxed packing'
                                  : 'Loose packing'}
                              </span>
                            )}
                          </td>
                          <td>{unitNames.get(row.unitId) ?? '—'}</td>
                          <td className="tabular-nums">{row.minimumStock}</td>
                          <td>{row.archived ? 'Archived' : 'Active'}</td>
                          <td>
                            <div className="flex gap-1">
                              {!row.archived && (
                                <>
                                  <Button
                                    aria-label={`Edit ${row.name}`}
                                    onClick={() =>
                                      setSelection({
                                        type: 'material',
                                        record: row,
                                      })
                                    }
                                  >
                                    Edit
                                  </Button>
                                  {!row.cartonMode && (
                                    <Button
                                      aria-label={`Archive ${row.name}`}
                                      onClick={() =>
                                        setSelection({
                                          type: 'archive',
                                          record: row,
                                        })
                                      }
                                    >
                                      Archive
                                    </Button>
                                  )}
                                </>
                              )}
                            </div>
                          </td>
                        </tr>
                      ))}
                    </Table>
                  )}
                </Page>
              )}
              <Section
                title="Measurement units"
                action={
                  <Button
                    variant="outline"
                    onClick={() => setSelection({ type: 'unit' })}
                  >
                    New unit
                  </Button>
                }
              >
                <Table columns={['Unit', 'Status', 'Actions']}>
                  {[...availableUnits]
                    .sort((a, b) => a.name.localeCompare(b.name))
                    .map((unit) => (
                      <tr key={unit.id}>
                        <td className="font-medium">{unit.name}</td>
                        <td>
                          {unit.archived
                            ? 'Archived'
                            : unit.id === cartonUnit
                              ? 'Built-in'
                              : 'Active'}
                        </td>
                        <td>
                          <div className="flex gap-1">
                            {!unit.archived && unit.id !== cartonUnit && (
                              <>
                                <Button
                                  aria-label={`Edit unit ${unit.name}`}
                                  onClick={() =>
                                    setSelection({ type: 'unit', record: unit })
                                  }
                                >
                                  Edit
                                </Button>
                                <Button
                                  aria-label={`Archive unit ${unit.name}`}
                                  onClick={() =>
                                    setSelection({
                                      type: 'archive',
                                      record: unit,
                                    })
                                  }
                                >
                                  Archive
                                </Button>
                              </>
                            )}
                          </div>
                        </td>
                      </tr>
                    ))}
                </Table>
              </Section>
              {selection?.type === 'material' && (
                <MaterialEditor
                  record={selection.record}
                  units={availableUnits}
                  onDismiss={close}
                />
              )}
              {selection?.type === 'unit' && (
                <Editor
                  title={selection.record ? 'Edit unit' : 'New unit'}
                  record={selection.record}
                  onDismiss={close}
                  fields={
                    <Field label="Unit name">
                      <Text
                        name="name"
                        data-initial-focus
                        required
                        maxLength={80}
                        defaultValue={selection.record?.name}
                      />
                    </Field>
                  }
                  read={(form) => ({ kind: 'unit', name: value(form, 'name') })}
                />
              )}
              {selection?.type === 'archive' && (
                <Archive
                  title={`Archive ${selection.record.name}`}
                  record={selection.record}
                  description="The record will be kept in history and removed from active choices."
                  onDismiss={close}
                />
              )}
            </div>
          )
        }}
      </Load>
    </>
  )
}
