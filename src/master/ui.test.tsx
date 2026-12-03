import { render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { useState } from 'react'
import { expect, it } from 'vitest'
import { Picker } from './ui'

it('preserves a selected relationship when escaping a search and selects a different option by keyboard', async () => {
  const user = userEvent.setup()
  function Fixture() {
    const [value, setValue] = useState('junction')
    return (
      <Picker
        label="Location"
        name="place"
        options={[
          { id: 'junction', label: 'Test Junction' },
          { id: 'market', label: 'Test Market' },
        ]}
        value={value}
        onSelect={setValue}
      />
    )
  }
  render(<Fixture />)
  const picker = screen.getByRole('combobox', { name: 'Location' })
  expect(picker).toHaveValue('Test Junction')
  await user.click(picker)
  await user.type(picker, 'market')
  const options = screen.getByRole('listbox')
  expect(
    within(options).getByRole('option', {
      name: 'Test Market',
      selected: true,
    }),
  ).toBeVisible()
  await user.keyboard('{Escape}')
  expect(picker).toHaveValue('Test Junction')
  await user.keyboard('{ArrowDown}{ArrowDown}{Enter}')
  expect(picker).toHaveValue('Test Market')
})
