import { type TabId } from './record-tabs'
import { getInitialWorkspace, type Workspace } from './preferences'

type HistoryDirection = 'back' | 'forward'

export type TabAction =
  | { type: 'open'; id: TabId }
  | { type: 'close'; id: TabId }
  | { type: 'cycle'; offset: -1 | 1 }
  | { type: 'travel'; direction: HistoryDirection }

type TabState = Workspace & Record<HistoryDirection, TabId[]>

export function startTabs(): TabState {
  return { ...getInitialWorkspace(), back: [], forward: [] }
}

function activate(state: TabState, active: TabId): TabState {
  return {
    ...state,
    tabs: state.tabs.includes(active) ? state.tabs : [...state.tabs, active],
    active,
  }
}

function visit(state: TabState, active: TabId): TabState {
  if (active === state.active) return state
  return {
    ...activate(state, active),
    back: [...state.back, state.active],
    forward: [],
  }
}

export function updateTabs(state: TabState, action: TabAction): TabState {
  const { tabs, active } = state
  if (action.type === 'open') return visit(state, action.id)
  if (action.type === 'close') {
    const index = tabs.indexOf(action.id)
    if (action.id === 'overview' || index === -1) return state
    const remaining = { ...state, tabs: tabs.filter((id) => id !== action.id) }
    return active === action.id
      ? visit(remaining, tabs[index + 1] ?? tabs[index - 1] ?? 'overview')
      : remaining
  }
  if (action.type === 'cycle') {
    const index =
      (tabs.indexOf(active) + action.offset + tabs.length) % tabs.length
    return visit(state, tabs[index] ?? 'overview')
  }

  const from = action.direction
  const destination = state[from].at(-1)
  if (!destination) return state
  const to = from === 'back' ? 'forward' : 'back'
  return {
    ...activate(state, destination),
    [from]: state[from].slice(0, -1),
    [to]: [...state[to], active],
  }
}
