import { fireEvent, render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { StrictMode } from 'react'
import { describe, expect, it, vi } from 'vitest'
import { App } from './app'
import { moduleGroups, modules } from './modules'
import { getInitialTheme, themeKey, workspaceKey } from './preferences'

vi.mock('../native/master', () => ({ master: { list: async () => [] } }))
vi.mock('../native/dispatch', () => ({ dispatch: { history: async () => [] } }))

function renderShell(theme = getInitialTheme()) {
  return render(
    <StrictMode>
      <App initialTheme={theme} />
    </StrictMode>,
  )
}

function sidebar() {
  return within(screen.getByRole('navigation', { name: 'Modules' }))
}

function selectedTab() {
  return screen.getByRole('tab', { selected: true })
}

describe('M01 shell · AC05', () => {
  it('opens every module and keeps upcoming modules free of posting controls', async () => {
    const user = userEvent.setup()
    renderShell('light')
    const ids = moduleGroups.flatMap(({ items }) => items)
    expect(new Set(ids).size).toBe(Object.keys(modules).length)

    for (const id of ids) {
      const { label } = modules[id]
      await user.click(sidebar().getByRole('button', { name: label }))
      expect(
        screen.getByRole('heading', { name: label, level: 1 }),
      ).toBeVisible()
      expect(selectedTab().textContent).toBe(label)
      const actions = {
        catalogue: 'New article',
        materials: 'New material',
        customers: 'New customer',
        locations: 'New location',
        suppliers: 'New supplier',
        production: 'Record shoe production',
        dispatches: 'New dispatch',
        returns: 'New customer return',
        payments: 'New payment',
        wages: 'Record wage payment',
      }
      if (id in actions) {
        expect(
          screen.getByRole('button', {
            name: actions[id as keyof typeof actions],
          }),
        ).toBeVisible()
      } else if (id === 'inventory') {
        expect(
          screen.getByRole('heading', { name: 'Finished stock' }),
        ).toBeVisible()
      } else if (id === 'data') {
        expect(
          screen.getByRole('heading', { name: 'Opening accounts' }),
        ).toBeVisible()
      } else if (id === 'reports') {
        expect(screen.getByRole('heading', { name: 'Reports' })).toBeVisible()
        expect(screen.getByRole('combobox', { name: 'Report' })).toBeVisible()
        expect(
          within(screen.getByRole('tabpanel')).queryByRole('button', {
            name: /^New|^Record/,
          }),
        ).toBeNull()
      } else if (id !== 'overview') {
        expect(
          screen.getByRole('heading', {
            name: 'Available in a future milestone',
          }),
        ).toBeVisible()
        expect(
          within(screen.getByRole('tabpanel')).getAllByRole('button'),
        ).toHaveLength(1)
      }
    }
    expect(screen.getAllByRole('tab')).toHaveLength(ids.length)
  })

  it('reuses an open tab and selects the right or left neighbour when closing', async () => {
    const user = userEvent.setup()
    renderShell('light')
    await user.click(sidebar().getByRole('button', { name: 'Catalogue' }))
    await user.click(sidebar().getByRole('button', { name: 'Inventory' }))
    await user.click(sidebar().getByRole('button', { name: 'Catalogue' }))
    expect(screen.getAllByRole('tab')).toHaveLength(3)

    await user.click(
      screen.getByRole('button', { name: 'Close Catalogue tab' }),
    )
    expect(selectedTab().textContent).toBe('Inventory')
    expect(selectedTab()).toHaveFocus()
    await user.click(
      screen.getByRole('button', { name: 'Close Inventory tab' }),
    )
    expect(selectedTab().textContent).toBe('Overview')
    expect(screen.getAllByRole('tab')).toHaveLength(1)
    expect(
      screen.queryByRole('button', { name: 'Close Overview tab' }),
    ).toBeNull()
  })

  it('preserves the active tab when another tab is closed', async () => {
    const user = userEvent.setup()
    renderShell('light')
    await user.click(sidebar().getByRole('button', { name: 'Catalogue' }))
    await user.click(sidebar().getByRole('button', { name: 'Inventory' }))
    await user.click(
      screen.getByRole('button', { name: 'Close Catalogue tab' }),
    )
    expect(selectedTab().textContent).toBe('Inventory')
    expect(screen.queryByRole('tab', { name: 'Catalogue' })).toBeNull()
  })

  it('cycles tabs, handles their focus keys and closes with the keyboard', async () => {
    const user = userEvent.setup()
    renderShell('light')
    await user.click(sidebar().getByRole('button', { name: 'Catalogue' }))
    await user.click(sidebar().getByRole('button', { name: 'Inventory' }))
    await user.keyboard('{Control>}{Tab}{/Control}')
    expect(selectedTab().textContent).toBe('Overview')
    await user.keyboard('{Control>}{Shift>}{Tab}{/Shift}{/Control}')
    expect(selectedTab().textContent).toBe('Inventory')
    await user.keyboard('{Control>}{Tab}{/Control}')
    fireEvent.keyDown(window, {
      key: 'Unidentified',
      code: 'Tab',
      ctrlKey: true,
      shiftKey: true,
    })
    expect(selectedTab().textContent).toBe('Inventory')
    await user.keyboard('{ArrowLeft}')
    expect(selectedTab().textContent).toBe('Catalogue')
    expect(selectedTab()).toHaveFocus()
    await user.keyboard('{Home}')
    expect(selectedTab().textContent).toBe('Overview')
    await user.keyboard('{End}{Delete}')
    expect(selectedTab().textContent).toBe('Catalogue')
    await user.keyboard('{Control>}w{/Control}')
    expect(selectedTab().textContent).toBe('Overview')
    await user.keyboard('{Control>}w{/Control}')
    expect(screen.getAllByRole('tab')).toHaveLength(1)
  })

  it('finds modules by name or description and opens one with the keyboard', async () => {
    const user = userEvent.setup()
    renderShell('light')
    await user.keyboard('{Control>}k{/Control}')
    const dialog = screen.getByRole('dialog', { name: 'Go to module' })
    const search = within(dialog).getByRole('combobox')
    expect(search).toHaveFocus()
    await user.type(search, 'zzz')
    expect(screen.getByRole('status').textContent).toMatch(
      /No matching modules/,
    )
    await user.clear(search)
    await user.type(search, 'customer')
    await user.keyboard('{ArrowDown}{Enter}')
    expect(screen.queryByRole('dialog')).toBeNull()
    expect(selectedTab().textContent).toBe('Returns')
    expect(selectedTab()).toHaveFocus()
  })

  it('returns focus when a dialog is dismissed and opens a quick module with the mouse', async () => {
    const user = userEvent.setup()
    renderShell('light')
    const browse = screen.getByRole('button', { name: 'Browse modules' })
    await user.click(browse)
    expect(screen.getByRole('dialog')).toBeVisible()
    await user.keyboard('{Escape}')
    expect(screen.queryByRole('dialog')).toBeNull()
    expect(browse).toHaveFocus()
    const quickModules = within(
      screen.getByRole('region', { name: 'Open a module' }),
    )
    await user.click(quickModules.getByRole('button', { name: /Dispatches/ }))
    expect(selectedTab().textContent).toBe('Dispatches')
  })

  it('switches themes using both inputs and restores preferences on reopen', async () => {
    const user = userEvent.setup()
    const first = renderShell('light')
    await user.click(
      screen.getByRole('button', { name: 'Switch to dark theme' }),
    )
    expect(document.documentElement.dataset.theme).toBe('dark')
    expect(localStorage.getItem(themeKey)).toBe('dark')
    await user.keyboard('{Control>}{Shift>}L{/Shift}{/Control}')
    expect(document.documentElement.dataset.theme).toBe('light')
    await user.click(
      screen.getByRole('button', { name: 'Switch to dark theme' }),
    )
    await user.click(sidebar().getByRole('button', { name: 'Production' }))
    first.unmount()

    renderShell()
    expect(
      screen.getByRole('button', { name: 'Switch to light theme' }),
    ).toBeVisible()
    expect(selectedTab().textContent).toBe('Production')
  })

  it('recovers stale or malformed tab preferences', () => {
    localStorage.setItem(
      workspaceKey,
      JSON.stringify({
        tabs: ['catalogue', 'catalogue', 'toString', 4],
        active: 'production',
      }),
    )
    const withStaleTabs = renderShell('light')
    expect(screen.getAllByRole('tab').map((tab) => tab.textContent)).toEqual([
      'Overview',
      'Catalogue',
    ])
    expect(selectedTab().textContent).toBe('Overview')
    withStaleTabs.unmount()
    localStorage.setItem(workspaceKey, '{')
    renderShell('light')
    expect(screen.getAllByRole('tab')).toHaveLength(1)
  })
})

function sideButton(button: 3 | 4) {
  // One physical press can generate all three compatibility events.
  expect(fireEvent.mouseDown(selectedTab(), { button })).toBe(false)
  expect(fireEvent.mouseUp(selectedTab(), { button })).toBe(false)
  expect(
    fireEvent(
      selectedTab(),
      new MouseEvent('auxclick', { button, bubbles: true, cancelable: true }),
    ),
  ).toBe(false)
}

describe('Workspace history · AC05', () => {
  it('handles one step per press, keeps history distinct from tab order and discards an abandoned forward branch', async () => {
    const user = userEvent.setup()
    renderShell('light')
    sideButton(3)
    await user.keyboard('{Alt>}{ArrowRight}{/Alt}')
    expect(selectedTab()).toHaveTextContent('Overview')
    for (const name of ['Inventory', 'Production', 'Overview', 'Inventory']) {
      await user.click(sidebar().getByRole('button', { name }))
    }

    sideButton(3)
    expect(selectedTab()).toHaveTextContent('Overview')
    expect(selectedTab()).toHaveFocus()
    await user.keyboard('{Alt>}{ArrowLeft}{/Alt}')
    expect(selectedTab()).toHaveTextContent('Production')
    fireEvent.keyDown(window, { altKey: true, key: 'ArrowLeft', repeat: true })
    expect(selectedTab()).toHaveTextContent('Production')
    sideButton(4)
    expect(selectedTab()).toHaveTextContent('Overview')

    await user.click(sidebar().getByRole('button', { name: 'Reports' }))
    await user.keyboard('{Alt>}{ArrowRight}{/Alt}')
    expect(selectedTab()).toHaveTextContent('Reports')
    expect(screen.getAllByRole('tab')).toHaveLength(4)
    await user.keyboard('{Control>}{Tab}{/Control}')
    expect(selectedTab()).toHaveTextContent('Overview')
    await user.keyboard('{Control>}{Shift>}{Tab}{/Shift}{/Control}')
    expect(selectedTab()).toHaveTextContent('Reports')
  })

  it('consumes both shortcuts while a draft is open and preserves the forward destination', async () => {
    const user = userEvent.setup()
    renderShell('light')
    await user.click(sidebar().getByRole('button', { name: 'Materials' }))
    await user.click(sidebar().getByRole('button', { name: 'Catalogue' }))
    await user.click(sidebar().getByRole('button', { name: 'Reports' }))
    await user.keyboard('{Alt>}{ArrowLeft}{/Alt}')
    expect(selectedTab()).toHaveTextContent('Catalogue')
    await user.click(screen.getByRole('button', { name: 'New article' }))
    const draft = screen.getByRole('textbox', { name: 'Article number' })
    await user.type(draft, 'draft-901')

    expect(fireEvent.mouseDown(draft, { button: 3 })).toBe(false)
    expect(fireEvent.mouseDown(draft, { button: 4 })).toBe(false)
    expect(fireEvent.keyDown(draft, { altKey: true, key: 'ArrowLeft' })).toBe(
      false,
    )
    expect(fireEvent.keyDown(draft, { altKey: true, key: 'ArrowRight' })).toBe(
      false,
    )
    expect(draft).toHaveValue('draft-901')
    expect(selectedTab()).toHaveTextContent('Catalogue')
    await user.keyboard('{Escape}')
    await user.click(screen.getByRole('button', { name: 'Discard changes' }))
    sideButton(4)
    expect(selectedTab()).toHaveTextContent('Reports')
  })
})
