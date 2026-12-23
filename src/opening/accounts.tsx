import { ExcelExports } from '../artifacts/exports'
import { BackupManagement } from '../artifacts/backups'
import { useCallback, useState } from 'react'
import { Button } from '../components/ui/button'
import { useList, useQuery, type RecordOf } from '../master/data'
import { money, optional, value } from '../master/editor'
import {
  Details,
  Field,
  Heading,
  Load,
  Message,
  Picker,
  Section,
  Select,
  Table,
  Text,
} from '../master/ui'
import {
  openingInventory,
  type OpeningAccount,
  type OpeningLine,
} from '../native/opening-inventory'
import { exact, npr, PostingEditor } from './posting'

type Party = RecordOf<'customer'> | RecordOf<'supplier'>

export function OpeningAccounts() {
  const customers = useList('customer', undefined, false)
  const suppliers = useList('supplier', undefined, false)
  const locations = useList('location')
  const [kind, setKind] = useState<'customer' | 'supplier'>('customer')
  const [id, setId] = useState('')
  return (
    <>
      <Heading title="Data & backups" />
      <ExcelExports />
      <BackupManagement />
      <Section title="Opening accounts">
        <Load queries={[customers, suppliers, locations]}>
          {() => {
            const parties =
              (kind === 'customer' ? customers.data : suppliers.data) ?? []
            const party = parties.find((record) => record.id === id)
            return (
              <div className="space-y-4">
                <div className="grid gap-3 sm:grid-cols-2">
                  <Field label="Account type">
                    <Select
                      value={kind}
                      onChange={(e) => {
                        setKind(
                          e.target.value === 'supplier'
                            ? 'supplier'
                            : 'customer',
                        )
                        setId('')
                      }}
                    >
                      <option value="customer">Customer receivable</option>
                      <option value="supplier">Supplier payable</option>
                    </Select>
                  </Field>
                  <Picker
                    key={kind}
                    label={kind === 'customer' ? 'Customer' : 'Supplier'}
                    name="party"
                    value={id}
                    onSelect={setId}
                    options={parties.map((row) => ({
                      id: row.id,
                      label:
                        row.kind === 'customer'
                          ? `${row.name} · PAN ${row.pan}`
                          : row.name,
                    }))}
                  />
                </div>
                {party ? (
                  <AccountHistory
                    key={party.id}
                    party={party}
                    locations={locations.data ?? []}
                  />
                ) : (
                  <Message>
                    {parties.length
                      ? 'Select an account to enter or review its opening balance.'
                      : 'Create an active customer or supplier profile before entering its opening balance.'}
                  </Message>
                )}
              </div>
            )
          }}
        </Load>
      </Section>
    </>
  )
}

export function AccountHistory({
  party,
  locations,
}: {
  party: Party
  locations: RecordOf<'location'>[]
}) {
  const query = useQuery(
    useCallback(() => openingInventory.accountHistory(party.id), [party.id]),
  )
  const [editor, setEditor] = useState<{ prior?: OpeningAccount }>()
  const [notice, setNotice] = useState('')
  const current = query.data?.find((row) => row.effective)
  const locationName = (id: string) =>
    locations.find((location) => location.id === id)?.name ?? id
  const customer = party.kind === 'customer'
  const amount = customer ? 'Customer due (NPR)' : 'Supplier payable (NPR)'
  return (
    <Section
      title="Opening balance history"
      action={
        query.data &&
        (current || !party.archived) && (
          <Button
            variant="outline"
            onClick={() => {
              setNotice('')
              setEditor({ prior: current })
            }}
          >
            {current ? 'Correct opening balance' : 'Enter opening balance'}
          </Button>
        )
      }
    >
      {notice && (
        <p role="status" className="text-sm">
          {notice}
        </p>
      )}
      <Load queries={[query]}>
        {() =>
          query.data?.length ? (
            <Table
              columns={[
                'Business date (AD)',
                'Reference',
                customer ? 'Opening receivable' : 'Opening payable',
                ...(customer ? ['Historical cost', 'Collection location'] : []),
                'Status',
                'Reason',
              ]}
            >
              {query.data.map((row) => (
                <tr key={row.source.posting.revision}>
                  <td>{row.source.businessDate}</td>
                  <td>{row.source.posting.reference}</td>
                  <td>{npr(row.amount)}</td>
                  {customer && (
                    <>
                      <td>
                        {row.historicalCost === null
                          ? 'Unknown'
                          : npr(row.historicalCost)}
                      </td>
                      <td>
                        {row.collectionLocationId &&
                          locationName(row.collectionLocationId)}
                      </td>
                    </>
                  )}
                  <td>{row.effective ? 'Current' : 'Superseded'}</td>
                  <td>{row.source.reason ?? '—'}</td>
                </tr>
              ))}
            </Table>
          ) : (
            <Message>No opening balance recorded.</Message>
          )
        }
      </Load>
      {editor && (
        <PostingEditor
          title={
            editor.prior ? 'Correct opening balance' : 'Enter opening balance'
          }
          initialDate={editor.prior?.source.businessDate}
          onDismiss={() => setEditor(undefined)}
          onPosted={(posted) =>
            setNotice(`Opening balance saved · ${posted.reference}`)
          }
          fields={
            <>
              <p className="text-sm font-medium">{party.name}</p>
              <Field label={amount}>
                <Text
                  name="amount"
                  inputMode="decimal"
                  required
                  pattern={money}
                  defaultValue={editor.prior?.amount}
                />
              </Field>
              {customer && (
                <Field label="Historical production cost (NPR, blank if unknown)">
                  <Text
                    name="cost"
                    inputMode="decimal"
                    pattern={money}
                    defaultValue={editor.prior?.historicalCost ?? ''}
                  />
                </Field>
              )}
              {editor.prior && (
                <Field label="Correction reason">
                  <Text name="reason" required maxLength={500} />
                </Field>
              )}
            </>
          }
          prepare={(form) => {
            const input = value(form, 'amount')
            exact(input, 2, 'amount')
            const cost = optional(form, 'cost')
            if (cost !== null) exact(cost, 2, 'historical cost')
            const line: OpeningLine = customer
              ? {
                  kind: 'customer',
                  customerId: party.id,
                  amount: input,
                  historicalCost: cost,
                }
              : { kind: 'supplier', supplierId: party.id, amount: input }
            const prior = editor.prior
            const reason = value(form, 'reason')
            if (prior && !reason) throw new Error('Enter a correction reason.')
            return {
              change: prior
                ? {
                    operation: 'correctOpening',
                    eventId: prior.source.posting.eventId,
                    expectedRevision: prior.source.eventRevision,
                    reason,
                    line,
                  }
                : { operation: 'open', lines: [line] },
              summary: (
                <Details
                  entries={[
                    [customer ? 'Customer' : 'Supplier', party.name],
                    [
                      customer ? 'Opening receivable' : 'Opening payable',
                      npr(input),
                    ],
                    ...(party.kind === 'customer'
                      ? ([
                          ['PAN', party.pan],
                          [
                            'Historical production cost',
                            cost === null ? 'Unknown' : npr(cost),
                          ],
                          [
                            'Collection location',
                            locationName(
                              prior?.collectionLocationId ??
                                party.collectionLocationId,
                            ),
                          ],
                        ] as [string, string][])
                      : []),
                    ...(prior
                      ? ([
                          ['Previous amount', npr(prior.amount)],
                          ['Correction reason', reason],
                        ] as [string, string][])
                      : []),
                  ]}
                />
              ),
            }
          }}
        />
      )}
    </Section>
  )
}
