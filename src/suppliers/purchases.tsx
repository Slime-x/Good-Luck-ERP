import { useState } from 'react'
import { Button } from '../components/ui/button'
import { type RecordOf, useList } from '../master/data'
import { money, value } from '../master/editor'
import { Field, Heading, Load, Picker, Select, Text } from '../master/ui'
import type { Posting } from '../native/opening-inventory'
import type { SupplierMaterialRecord } from '../native/suppliers'
import { exact } from '../opening/posting'
import type { TabId } from '../workspace/record-tabs'
import { TransactionHistory } from './history'
import { labelOf, MaterialLines, readMaterialLines } from './material-lines'
import { NotesField, readNotes, TransactionEditor } from './transaction-editor'

export function PurchaseEditor({
  supplier,
  record,
  onDismiss,
  onPosted,
}: {
  supplier?: RecordOf<'supplier'>
  record?: SupplierMaterialRecord
  onDismiss: () => void
  onPosted: (posting: Posting) => void
}) {
  const suppliers = useList('supplier')
  const materials = useList('material')
  const units = useList('unit')
  const [supplierId, setSupplier] = useState(
    supplier?.id ?? record?.supplierId ?? '',
  )
  const [individual, setIndividual] = useState(record?.pricing !== 'totalOnly')
  return (
    <Load queries={[suppliers, materials, units]}>
      {() => (
        <TransactionEditor
          title={record ? 'Correct material purchase' : 'New material purchase'}
          record={record}
          party={supplierId ? labelOf(suppliers.data!, supplierId) : undefined}
          materials={materials.data!}
          units={units.data!}
          onDismiss={onDismiss}
          onPosted={onPosted}
          fields={
            <>
              {supplier || record ? (
                <Field label="Supplier">
                  <Text readOnly value={labelOf(suppliers.data!, supplierId)} />
                </Field>
              ) : (
                <Picker
                  label="Supplier"
                  name="supplier"
                  initialFocus
                  required
                  value={supplierId}
                  onSelect={setSupplier}
                  options={suppliers
                    .data!.filter((row) => !row.archived)
                    .map((row) => ({ id: row.id, label: row.name }))}
                />
              )}
              <Field label="Purchase pricing">
                <Select
                  name="pricing"
                  value={individual ? 'individual' : 'totalOnly'}
                  onChange={(event) =>
                    setIndividual(event.target.value === 'individual')
                  }
                >
                  <option value="individual">Individual unit prices</option>
                  <option value="totalOnly">Total only</option>
                </Select>
              </Field>
              <MaterialLines
                materials={materials.data!}
                units={units.data!}
                individual={individual}
                initial={record?.lines}
              />
              <div hidden={individual}>
                <Field label="Purchase total (NPR)">
                  <Text
                    disabled={individual}
                    name="total"
                    required
                    inputMode="decimal"
                    pattern={money}
                    maxLength={23}
                    defaultValue={
                      record?.pricing === 'totalOnly'
                        ? (record.amount ?? '')
                        : ''
                    }
                  />
                </Field>
              </div>
              <NotesField initial={record?.notes} />
            </>
          }
          read={(form) => {
            if (!supplierId) throw new Error('Select a supplier.')
            const total = value(form, 'total')
            if (!individual) exact(total, 2, 'purchase total')
            return {
              kind: 'purchase',
              supplierId,
              pricing: individual
                ? { mode: 'individual' }
                : { mode: 'totalOnly', total },
              lines: readMaterialLines(form, materials.data!, individual),
              notes: readNotes(form),
            }
          }}
        />
      )}
    </Load>
  )
}

export function Purchases({
  onOpen,
  onCatalogue,
  onStock,
}: {
  onOpen: (tab: TabId) => void
  onCatalogue: () => void
  onStock: () => void
}) {
  const [editing, setEditing] = useState(false)
  return (
    <div className="space-y-4">
      <Heading title="Material purchases">
        <div className="flex flex-wrap gap-2">
          <Button variant="outline" onClick={onCatalogue}>
            Material catalogue
          </Button>
          <Button variant="outline" onClick={onStock}>
            Stock levels
          </Button>
          <Button variant="primary" onClick={() => setEditing(true)}>
            New purchase
          </Button>
        </div>
      </Heading>
      <TransactionHistory kind="purchase" onOpen={onOpen} />
      {editing && (
        <PurchaseEditor
          onDismiss={() => setEditing(false)}
          onPosted={({ eventId }) => onOpen(`purchase:${eventId}`)}
        />
      )}
    </div>
  )
}
