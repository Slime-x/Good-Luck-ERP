import { useList } from '../master/data'
import { Load } from '../master/ui'
import type { Posting } from '../native/opening-inventory'
import type { SupplierMaterialRecord } from '../native/suppliers'
import {
  MaterialLines,
  readMaterialLines,
  type Material,
} from './material-lines'
import { NotesField, readNotes, TransactionEditor } from './transaction-editor'

export function ConsumptionEditor({
  material,
  record,
  onDismiss,
  onPosted,
}: {
  material?: Material
  record?: SupplierMaterialRecord
  onDismiss: () => void
  onPosted: (posting: Posting) => void
}) {
  const materials = useList('material')
  const units = useList('unit')
  const lines =
    record?.lines.map((line) => ({
      ...line,
      quantity: line.quantity.replace(/^-/, ''),
    })) ??
    (material
      ? [{ materialId: material.id, unitId: material.unitId, quantity: '' }]
      : [])
  return (
    <Load queries={[materials, units]}>
      {() => (
        <TransactionEditor
          title={
            record
              ? 'Correct material consumption'
              : 'Record material consumption'
          }
          record={record}
          materials={materials.data!}
          units={units.data!}
          onDismiss={onDismiss}
          onPosted={onPosted}
          fields={
            <>
              <MaterialLines
                materials={materials.data!}
                units={units.data!}
                initial={lines}
              />
              <NotesField initial={record?.notes} />
            </>
          }
          read={(form) => ({
            kind: 'consumption',
            notes: readNotes(form),
            lines: readMaterialLines(form, materials.data!).map(
              ({ materialId, unitId, quantity }) => ({
                materialId,
                unitId,
                quantity,
              }),
            ),
          })}
        />
      )}
    </Load>
  )
}
