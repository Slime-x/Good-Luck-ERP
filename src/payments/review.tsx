import { Details, Message, Table } from '../master/ui'
import { type RealisedMargin, type ReceiptPreview } from '../native/accounting'
import { npr } from '../opening/posting'

export function MarginValue({ margin }: { margin: RealisedMargin }) {
  return (
    <>
      {npr(margin.known)} known
      {margin.unknownCash !== '0.00' && (
        <div>Unknown margin on {npr(margin.unknownCash)} allocated cash</div>
      )}
      {margin.unknownWaiver !== '0.00' && (
        <div>Unknown margin on {npr(margin.unknownWaiver)} waived debt</div>
      )}
    </>
  )
}

export function ReceiptReview({
  preview,
  settlement = false,
}: {
  preview: ReceiptPreview
  settlement?: boolean
}) {
  return (
    <>
      <Details
        entries={[
          ['Outstanding before entry', npr(preview.outstandingBefore)],
          ['Actual cash received', npr(preview.actualCash)],
          ['Cash allocated', npr(preview.allocatedCash)],
          ...(settlement
            ? ([
                ['Debt waived', npr(preview.waived)],
                [
                  'Known margin effect of waiver',
                  npr(preview.waiverMarginEffect),
                ],
              ] as [string, string][])
            : [
                ['New unallocated advance', npr(preview.newAdvance)] as [
                  string,
                  string,
                ],
              ]),
          ['Outstanding after entry', npr(preview.outstandingAfter)],
          ['Available advance after entry', npr(preview.availableAdvanceAfter)],
          [
            'Estimated realised gross margin from this entry',
            <MarginValue margin={preview.realisedMargin} />,
          ],
        ]}
      />
      {preview.allocations.length ? (
        <Table
          columns={[
            'Obligation',
            'Allocated cash',
            ...(settlement ? ['Debt waived'] : []),
            'Remaining due',
            'Realised margin',
          ]}
        >
          {preview.allocations.map((row) => (
            <tr key={row.obligationId}>
              <td>{row.reference}</td>
              <td>{npr(row.cash)}</td>
              {settlement && <td>{npr(row.waiver)}</td>}
              <td>{npr(row.outstandingAfter)}</td>
              <td>
                {row.realisedMargin === null
                  ? 'Unknown cost'
                  : npr(row.realisedMargin)}
              </td>
            </tr>
          ))}
        </Table>
      ) : (
        <Message>This receipt is held as a customer advance.</Message>
      )}
    </>
  )
}
