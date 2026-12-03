import { useState } from 'react'
import { Button } from '../components/ui/button'
import { type RecordOf, useList } from './data'
import { Archive, Editor, money, optional, value } from './editor'
import {
  LocationField,
  locationMap,
  type Location,
  locationValue,
  regions,
} from './locations'
import { Field, Load, Message, Page, Picker, Section, Table, Text } from './ui'

type Customer = RecordOf<'customer'>
type Article = RecordOf<'article'>
type ChildKind = 'branch' | 'phone' | 'customerPrice'
type Child = RecordOf<ChildKind>
type Draft = { kind: ChildKind; record?: Child }
const labels = {
  branch: 'branch',
  phone: 'phone number',
  customerPrice: 'article price',
}

function PricePicker({
  articles,
  current,
}: {
  articles: Article[]
  current?: string
}) {
  const [id, setId] = useState(current ?? '')
  return (
    <Picker
      label="Article"
      name="articleId"
      value={id}
      onSelect={setId}
      required
      disabled={!!current}
      options={articles
        .filter((row) => !row.archived || row.id === current)
        .map((row) => ({
          id: row.id,
          label: `${row.articleNumber} · ${row.sizeRange}`,
        }))}
    />
  )
}

function ChildEditor({
  draft,
  customer,
  locations,
  articles,
  dismiss,
}: {
  draft: Draft
  customer: Customer
  locations: Location[]
  articles: Article[]
  dismiss: () => void
}) {
  const { record, kind } = draft
  let fields
  switch (kind) {
    case 'branch': {
      const branch = record?.kind === 'branch' ? record : undefined
      fields = (
        <>
          <Field label="Branch name">
            <Text
              name="name"
              data-initial-focus
              required
              maxLength={160}
              defaultValue={branch?.name}
            />
          </Field>
          <LocationField
            label="Branch location"
            field="locationId"
            locations={locations}
            initial={branch?.locationId}
            required
          />
          <Field label="Address">
            <Text
              name="address"
              maxLength={500}
              defaultValue={branch?.address ?? ''}
            />
          </Field>
        </>
      )
      break
    }
    case 'phone':
      fields = (
        <Field label="Phone number">
          <Text
            type="tel"
            name="phone"
            data-initial-focus
            required
            maxLength={80}
            defaultValue={record?.kind === 'phone' ? record.phone : undefined}
          />
        </Field>
      )
      break
    case 'customerPrice': {
      const price = record?.kind === 'customerPrice' ? record : undefined
      fields = (
        <>
          <PricePicker articles={articles} current={price?.articleId} />
          <Field label="Default selling price per pair (NPR)">
            <Text
              name="price"
              data-initial-focus={price ? true : undefined}
              required
              inputMode="decimal"
              pattern={money}
              maxLength={23}
              defaultValue={price?.sellingPrice}
            />
          </Field>
        </>
      )
      break
    }
  }
  return (
    <Editor
      title={`${record ? 'Edit' : 'New'} ${labels[kind]}`}
      record={record}
      fields={fields}
      onDismiss={dismiss}
      read={(form) => {
        const customerId = customer.id
        switch (kind) {
          case 'branch':
            return {
              kind,
              customerId,
              name: value(form, 'name'),
              locationId: locationValue(form, 'locationId', true),
              address: optional(form, 'address'),
            }
          case 'phone':
            return { kind, customerId, phone: value(form, 'phone') }
          case 'customerPrice': {
            const articleId = value(form, 'articleId')
            if (!articleId) throw new Error('Select an article.')
            return {
              kind,
              customerId,
              articleId,
              sellingPrice: value(form, 'price'),
            }
          }
        }
      }}
    />
  )
}

export function CustomerRecords({
  customer,
  locations,
}: {
  customer: Customer
  locations: Location[]
}) {
  const branches = useList('branch', customer.id)
  const phones = useList('phone', customer.id)
  const prices = useList('customerPrice', customer.id)
  const articles = useList('article')
  const [draft, setDraft] = useState<Draft>()
  const [archive, setArchive] = useState<Child>()
  const [showArchived, setShowArchived] = useState(false)
  const places = locationMap(locations)
  const catalogue = new Map(articles.data?.map((row) => [row.id, row]))
  const visible = (row: Child) =>
    customer.archived || showArchived || !row.archived

  function add(kind: ChildKind, label: string, disabled = false) {
    if (customer.archived) return
    return (
      <Button
        variant="outline"
        disabled={disabled}
        onClick={() => setDraft({ kind })}
      >
        {label}
      </Button>
    )
  }

  function actions(row: Child, label: string, canEdit = true) {
    if (row.archived || customer.archived) return
    return (
      <div className="flex gap-1">
        {canEdit && (
          <Button
            aria-label={`Edit ${label}`}
            onClick={() => setDraft({ kind: row.kind, record: row })}
          >
            Edit
          </Button>
        )}
        <Button aria-label={`Archive ${label}`} onClick={() => setArchive(row)}>
          Archive
        </Button>
      </div>
    )
  }

  const branchRows = (branches.data ?? [])
    .filter(visible)
    .sort((a, b) => a.name.localeCompare(b.name))
  const phoneRows = (phones.data ?? [])
    .filter(visible)
    .sort((a, b) => a.phone.localeCompare(b.phone))
  const priceRows = (prices.data ?? [])
    .filter(visible)
    .sort((a, b) =>
      (catalogue.get(a.articleId)?.articleNumber ?? '').localeCompare(
        catalogue.get(b.articleId)?.articleNumber ?? '',
      ),
    )

  return (
    <Load queries={[branches, phones, prices, articles]}>
      {() => (
        <>
          {!customer.archived && (
            <label className="flex items-center gap-2 text-sm">
              <input
                type="checkbox"
                checked={showArchived}
                onChange={(e) => setShowArchived(e.target.checked)}
              />
              Show archived branches, phones and prices
            </label>
          )}
          <Section title="Branches" action={add('branch', 'New branch')}>
            {branchRows.length ? (
              <Page rows={branchRows}>
                {(page) => (
                  <Table
                    columns={[
                      'Branch',
                      'Location',
                      'Region',
                      'Address',
                      'Status',
                      'Actions',
                    ]}
                  >
                    {page.map((row) => {
                      const place = places.get(row.locationId)
                      return (
                        <tr key={row.id}>
                          <td className="font-medium">{row.name}</td>
                          <td>{place?.name ?? '—'}</td>
                          <td>{place ? regions[place.region] : '—'}</td>
                          <td>{row.address || '—'}</td>
                          <td>{row.archived ? 'Archived' : 'Active'}</td>
                          <td>{actions(row, `branch ${row.name}`)}</td>
                        </tr>
                      )
                    })}
                  </Table>
                )}
              </Page>
            ) : (
              <Message>No branches to show.</Message>
            )}
          </Section>
          <Section
            title="Phone numbers"
            action={add('phone', 'New phone number')}
          >
            {phoneRows.length ? (
              <Page rows={phoneRows}>
                {(page) => (
                  <Table columns={['Phone', 'Status', 'Actions']}>
                    {page.map((row) => (
                      <tr key={row.id}>
                        <td className="tabular-nums">{row.phone}</td>
                        <td>{row.archived ? 'Archived' : 'Active'}</td>
                        <td>{actions(row, `phone ${row.phone}`)}</td>
                      </tr>
                    ))}
                  </Table>
                )}
              </Page>
            ) : (
              <Message>No phone numbers to show.</Message>
            )}
          </Section>
          <Section
            title="Customer article prices"
            action={add(
              'customerPrice',
              'New article price',
              !articles.data?.some((row) => !row.archived),
            )}
          >
            {priceRows.length ? (
              <Page rows={priceRows}>
                {(page) => (
                  <Table
                    columns={[
                      'Article',
                      'Selling price per pair',
                      'Status',
                      'Actions',
                    ]}
                  >
                    {page.map((row) => {
                      const article = catalogue.get(row.articleId)
                      return (
                        <tr key={row.id}>
                          <td>{article?.articleNumber ?? '—'}</td>
                          <td className="tabular-nums">
                            NPR {row.sellingPrice}
                          </td>
                          <td>
                            {row.archived
                              ? 'Archived'
                              : article?.archived
                                ? 'Article archived'
                                : 'Active'}
                          </td>
                          <td>
                            {actions(
                              row,
                              `price for article ${article?.articleNumber ?? '—'}`,
                              !!article && !article.archived,
                            )}
                          </td>
                        </tr>
                      )
                    })}
                  </Table>
                )}
              </Page>
            ) : (
              <Message>
                {articles.data?.some((row) => !row.archived)
                  ? 'No custom article prices to show.'
                  : 'Add an active article in Catalogue to set a customer price.'}
              </Message>
            )}
          </Section>
          {draft && (
            <ChildEditor
              draft={draft}
              customer={customer}
              locations={locations}
              articles={articles.data ?? []}
              dismiss={() => setDraft(undefined)}
            />
          )}
          {archive && (
            <Archive
              title={`Archive ${labels[archive.kind]}`}
              record={archive}
              description="This entry will leave the active list and remain in history."
              onDismiss={() => setArchive(undefined)}
            />
          )}
        </>
      )}
    </Load>
  )
}
