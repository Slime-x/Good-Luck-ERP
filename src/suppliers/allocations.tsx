import { Button } from '../components/ui/button'
import { Table } from '../master/ui'
import type { SupplierMaterialRecord } from '../native/suppliers'
import { npr } from '../opening/posting'
import type { TabId } from '../workspace/record-tabs'

export function AllocationTable({
  record,
  references,
  onOpen,
}: {
  record: SupplierMaterialRecord
  references: Map<string, string>
  onOpen?: (tab: TabId) => void
}) {
  if (!record.allocations.length) return null
  return (
    <Table columns={['Cash payment', 'Obligation', 'Allocated (NPR)']}>
      {record.allocations.map((row) => {
        const payment =
          references.get(row.paymentId) ??
          (record.kind === 'payment' ? 'New payment' : row.paymentId)
        const obligation = references.get(row.obligationId) ?? row.obligationId
        return (
          <tr key={row.obligationRevision}>
            <td>
              {onOpen && record.kind === 'advanceApplication' ? (
                <Button
                  onClick={() => onOpen(`supplierPayment:${row.paymentId}`)}
                >
                  {payment}
                </Button>
              ) : (
                payment
              )}
            </td>
            <td>
              {row.opening ? (
                `${obligation} · Opening due`
              ) : onOpen ? (
                <Button onClick={() => onOpen(`purchase:${row.obligationId}`)}>
                  {obligation}
                </Button>
              ) : (
                obligation
              )}
            </td>
            <td>{npr(row.amount)}</td>
          </tr>
        )
      })}
    </Table>
  )
}
