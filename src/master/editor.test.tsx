import { render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { expect, it, vi } from 'vitest'
import { master, type MasterRecord } from '../native/master'
import { Editor, value } from './editor'
import { MasterProvider } from './data'

it('keeps an edit bound to the revision that populated the form', async () => {
  const user = userEvent.setup()
  const initial = {
    kind: 'unit',
    id: '97aa97f7-c402-44a7-af28-a571429fc41d',
    revision: '1',
    archived: false,
    name: 'metre',
  } satisfies MasterRecord
  const refreshed = { ...initial, revision: '2', name: 'newer unit' }
  const write = vi.spyOn(master, 'write').mockRejectedValue({
    code: 'staleRevision',
    message: 'The record changed. Reload it and review the change again.',
  })
  try {
    const editor = (record: typeof initial) => (
      <Editor
        title="Edit unit"
        record={record}
        onDismiss={vi.fn()}
        fields={
          <label>
            Unit name <input defaultValue={record.name} name="name" />
          </label>
        }
        read={(form) => ({ kind: 'unit', name: value(form, 'name') })}
      />
    )
    const view = render(editor(initial), { wrapper: MasterProvider })
    const input = screen.getByRole('textbox', { name: 'Unit name' })
    await user.clear(input)
    await user.type(input, 'draft unit')
    view.rerender(editor(refreshed))
    await user.click(screen.getByRole('button', { name: 'Save' }))
    expect(
      await screen.findByRole('alert', { name: /The record changed/ }),
    ).toHaveTextContent('The record changed.')
    expect(write.mock.calls[0]?.[0].change).toMatchObject({
      expectedRevision: '1',
      data: { name: 'draft unit' },
    })
    expect(input).toHaveValue('draft unit')
  } finally {
    write.mockRestore()
  }
})
