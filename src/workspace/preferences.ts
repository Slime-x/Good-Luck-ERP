import { isModuleId, type ModuleId } from './modules'

export const themeKey = 'glf.shell.theme'
export const workspaceKey = 'glf.shell.tabs'

export interface Workspace {
  tabs: ModuleId[]
  active: ModuleId
}

export type Theme = 'light' | 'dark'

export function readPreference(key: string) {
  try {
    return localStorage.getItem(key)
  } catch {
    return null
  }
}

export function writePreference(key: string, value: string) {
  try {
    localStorage.setItem(key, value)
  } catch {
    // The session can still run when local preferences are unavailable.
  }
}

export function getInitialTheme(): Theme {
  const value = readPreference(themeKey)
  if (value === 'light' || value === 'dark') return value
  return window.matchMedia('(prefers-color-scheme: dark)').matches
    ? 'dark'
    : 'light'
}

export function getInitialWorkspace(): Workspace {
  const saved = readPreference(workspaceKey)
  const tabs: ModuleId[] = ['overview']
  if (saved) {
    try {
      const value: unknown = JSON.parse(saved)
      if (value && typeof value === 'object') {
        if ('tabs' in value && Array.isArray(value.tabs)) {
          for (const tab of value.tabs) {
            if (isModuleId(tab) && !tabs.includes(tab)) tabs.push(tab)
          }
        }
        const active = 'active' in value ? value.active : null
        return {
          tabs,
          active:
            isModuleId(active) && tabs.includes(active) ? active : 'overview',
        }
      }
    } catch {
      // Reset malformed preferences to the shell default.
    }
  }
  return { tabs, active: 'overview' }
}
