import { type ModuleId } from './modules'
import { type Workspace } from './preferences'

export type TabAction =
  { type: 'open' | 'close'; id: ModuleId } | { type: 'cycle'; offset: -1 | 1 }

export function updateTabs(state: Workspace, action: TabAction): Workspace {
  const { tabs, active } = state
  if (action.type === 'open') {
    if (active === action.id) return state
    return {
      tabs: tabs.includes(action.id) ? tabs : [...tabs, action.id],
      active: action.id,
    }
  }
  if (action.type === 'close') {
    const index = tabs.indexOf(action.id)
    if (action.id === 'overview' || index === -1) return state
    return {
      tabs: tabs.filter((id) => id !== action.id),
      active:
        active === action.id
          ? (tabs[index + 1] ?? tabs[index - 1] ?? 'overview')
          : active,
    }
  }
  if (action.type === 'cycle') {
    const index =
      (tabs.indexOf(active) + action.offset + tabs.length) % tabs.length
    const next = tabs[index] ?? 'overview'
    return next === active ? state : { tabs, active: next }
  }
  return state
}
