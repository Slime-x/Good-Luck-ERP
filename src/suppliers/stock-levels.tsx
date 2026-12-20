import { Button } from '../components/ui/button'
import { useList, useQuery } from '../master/data'
import { Details, Load, Message, Page, Section, Table } from '../master/ui'
import { suppliers, type MaterialStockLevel } from '../native/suppliers'
import { npr } from '../opening/posting'
import type { TabId } from '../workspace/record-tabs'
import { labelOf } from './material-lines'

function Levels({
  rows,
  onOpen,
}: {
  rows: MaterialStockLevel[]
  onOpen: (tab: TabId) => void
}) {
  const materials = useList('material')
  const units = useList('unit')
  return (
    <Load queries={[materials, units]}>
      {() => (
        <Page rows={rows}>
          {(page) => (
            <Table
              columns={[
                'Material',
                'Current stock',
                'Recommended minimum',
                'Status',
              ]}
            >
              {page.map((row) => (
                <tr key={row.materialId}>
                  <td>
                    <Button
                      onClick={() => onOpen(`materialStock:${row.materialId}`)}
                    >
                      {labelOf(materials.data!, row.materialId)}
                    </Button>
                  </td>
                  <td className="tabular-nums">
                    {row.quantity} {labelOf(units.data!, row.unitId)}
                  </td>
                  <td className="tabular-nums">
                    {row.minimumStock} {labelOf(units.data!, row.unitId)}
                  </td>
                  <td>
                    {row.negative && (
                      <span className="block font-medium">Negative stock</span>
                    )}
                    {row.belowMinimum
                      ? 'Below minimum'
                      : !row.negative && 'At or above minimum'}
                  </td>
                </tr>
              ))}
            </Table>
          )}
        </Page>
      )}
    </Load>
  )
}

export function MaterialLevels({ onOpen }: { onOpen: (tab: TabId) => void }) {
  const levels = useQuery(suppliers.stockLevels)
  return (
    <Section title="Current material levels">
      <Load queries={[levels]}>
        {() =>
          levels.data!.length ? (
            <Levels rows={levels.data!} onOpen={onOpen} />
          ) : (
            <Message>No active materials.</Message>
          )
        }
      </Load>
    </Section>
  )
}

export function MaterialsOverview({
  onOpen,
}: {
  onOpen: (tab: TabId) => void
}) {
  const query = useQuery(suppliers.overview)
  return (
    <Section
      title="Suppliers and materials"
      action={
        <Button variant="outline" onClick={() => onOpen('suppliers')}>
          Open suppliers
        </Button>
      }
    >
      <Load queries={[query]}>
        {() => {
          const data = query.data!
          const alerts = data.stock.filter(
            (row) => row.belowMinimum || row.negative,
          )
          return (
            <>
              <Details
                className="lg:grid-cols-3"
                entries={[
                  ['Supplier outstanding', npr(data.supplierOutstanding)],
                  ['Supplier advances', npr(data.supplierAdvances)],
                  [
                    'Materials below minimum',
                    data.stock
                      .filter((row) => row.belowMinimum)
                      .length.toString(),
                  ],
                ]}
              />
              {alerts.length ? (
                <Levels rows={alerts} onOpen={onOpen} />
              ) : (
                <Message>No material stock alerts.</Message>
              )}
            </>
          )
        }}
      </Load>
    </Section>
  )
}
