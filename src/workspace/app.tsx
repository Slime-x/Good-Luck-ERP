import { isTauri } from '@tauri-apps/api/core'
import { artifacts } from '../native/artifacts'
import { Keyboard, Search } from 'lucide-react'
import {
  useEffect,
  useEffectEvent,
  useLayoutEffect,
  useReducer,
  useRef,
  useState,
} from 'react'
import { Button } from '../components/ui/button'
import { Keycap } from '../components/ui/keycap'
import { ModuleDialog, ShortcutDialog } from './module-dialog'
import type { ReportSelection } from '../reporting/workspace'
import { ModuleView } from './module-view'
import { isModuleId } from './modules'
import { recordTab, type TabId } from './record-tabs'
import { MasterProvider } from '../master/data'
import { RecordView } from '../master/record-view'
import { Sidebar, ThemeButton } from './navigation'
import {
  themeKey,
  type Theme,
  workspaceKey,
  writePreference,
} from './preferences'
import { TabStrip } from './tab-strip'
import { startTabs, updateTabs } from './tabs'

function focusTab(id: TabId) {
  document.getElementById(`tab-${id}`)?.focus({ preventScroll: true })
}

export function App({ initialTheme }: { initialTheme: Theme }) {
  return (
    <MasterProvider>
      <WorkspaceApp initialTheme={initialTheme} />
    </MasterProvider>
  )
}

function WorkspaceApp({ initialTheme }: { initialTheme: Theme }) {
  const [workspace, dispatch] = useReducer(updateTabs, undefined, startTabs)
  const { tabs, active } = workspace
  const [theme, setTheme] = useState(initialTheme)
  const [dialog, setDialog] = useState<'modules' | 'shortcuts' | null>(null)
  const focusActive = useRef(false)
  const [reportSelection, setReportSelection] = useState<
    ReportSelection & { key: number }
  >()

  useLayoutEffect(() => {
    if (focusActive.current) {
      focusActive.current = false
      focusTab(workspace.active)
    }
  })

  useEffect(() => {
    writePreference(workspaceKey, JSON.stringify({ tabs, active }))
  }, [tabs, active])

  useEffect(() => {
    if (isTauri()) void artifacts.saveTheme(theme).catch(() => {})
  }, [theme])

  function openModule(id: TabId) {
    if (id === workspace.active && dialog === null) {
      focusTab(id)
      return
    }
    focusActive.current = true
    dispatch({ type: 'open', id })
    setDialog(null)
  }

  function closeModule(id: TabId) {
    if (id === 'overview') return
    focusActive.current = true
    dispatch({ type: 'close', id })
  }

  function toggleTheme() {
    const next = theme === 'light' ? 'dark' : 'light'
    document.documentElement.dataset.theme = next
    writePreference(themeKey, next)
    setTheme(next)
  }

  function travelHistory(direction: 'back' | 'forward') {
    if (
      !workspace[direction].length ||
      dialog ||
      document.querySelector('dialog[open]')
    )
      return
    focusActive.current = true
    dispatch({ type: 'travel', direction })
  }

  const handleSideButton = useEffectEvent((event: MouseEvent) => {
    if (event.button !== 3 && event.button !== 4) return
    // Handle the press once and suppress the WebView's default on release too.
    if (event.type === 'mousedown' && !event.defaultPrevented) {
      travelHistory(event.button === 3 ? 'back' : 'forward')
    }
    event.preventDefault()
  })

  const handleShortcut = useEffectEvent((event: KeyboardEvent) => {
    if (event.defaultPrevented || event.isComposing || event.metaKey) return
    if (event.altKey) {
      if (
        !event.ctrlKey &&
        !event.shiftKey &&
        (event.key === 'ArrowLeft' || event.key === 'ArrowRight')
      ) {
        event.preventDefault()
        if (!event.repeat)
          travelHistory(event.key === 'ArrowLeft' ? 'back' : 'forward')
      }
      return
    }
    if (!event.ctrlKey || (!dialog && document.querySelector('dialog[open]')))
      return
    const key = event.key.toLowerCase()
    if (key === 'k' && !event.shiftKey) {
      event.preventDefault()
      if (!event.repeat) setDialog(dialog === 'modules' ? null : 'modules')
      return
    }
    if (dialog) return
    // WebKitGTK can report Shift+Tab as an unidentified key.
    if (key === 'tab' || event.code === 'Tab') {
      event.preventDefault()
      if (workspace.tabs.length > 1) {
        focusActive.current = true
        dispatch({ type: 'cycle', offset: event.shiftKey ? -1 : 1 })
      }
    } else if (key === 'w' && !event.shiftKey) {
      event.preventDefault()
      if (!event.repeat) closeModule(workspace.active)
    } else if (key === 'l' && event.shiftKey) {
      event.preventDefault()
      if (!event.repeat) toggleTheme()
    }
  })

  useEffect(() => {
    const listener = (event: KeyboardEvent) => handleShortcut(event)
    const onMouse = (event: MouseEvent) => handleSideButton(event)
    const mouseEvents = ['mousedown', 'mouseup', 'auxclick'] as const
    window.addEventListener('keydown', listener)
    for (const name of mouseEvents) window.addEventListener(name, onMouse, true)
    return () => {
      window.removeEventListener('keydown', listener)
      for (const name of mouseEvents)
        window.removeEventListener(name, onMouse, true)
    }
  }, [])

  function browseModules() {
    setDialog('modules')
  }

  function showShortcuts() {
    setDialog('shortcuts')
  }

  return (
    <div className="workspace-shell bg-background text-foreground">
      <a
        className="skip-link absolute top-3 left-3 z-10 rounded-md bg-primary px-3 py-2 text-sm text-primary-foreground"
        href={`#panel-${workspace.active}`}
      >
        Skip to module
      </a>
      <Sidebar
        active={
          isModuleId(workspace.active)
            ? workspace.active
            : recordTab(workspace.active).module
        }
        onOpenModule={openModule}
        onShowShortcuts={showShortcuts}
      />
      <div className="flex min-h-0 min-w-0 flex-col">
        <header className="tab-bar flex shrink-0 items-end border-b border-border bg-toolbar">
          <TabStrip
            workspace={workspace}
            onSelect={openModule}
            onClose={closeModule}
          />
          <div className="toolbar-actions flex shrink-0 items-center gap-1.5 self-stretch border-l border-border px-2.5">
            <Button
              className="h-8 gap-2 px-2.5 text-xs"
              aria-label="Go to module"
              aria-keyshortcuts="Control+K"
              title="Go to module (Ctrl+K)"
              onClick={browseModules}
            >
              <Search size={15} strokeWidth={1.8} aria-hidden="true" />
              <span className="module-search-label">Go to module</span>
              <span className="module-search-key" aria-hidden="true">
                <Keycap>Ctrl K</Keycap>
              </span>
            </Button>
            <ThemeButton theme={theme} onToggle={toggleTheme} />
            <Button
              size="icon"
              className="compact-shortcuts size-8"
              aria-label="Keyboard shortcuts"
              title="Keyboard shortcuts"
              onClick={showShortcuts}
            >
              <Keyboard size={16} aria-hidden="true" />
            </Button>
          </div>
        </header>

        <main className="flex min-h-0 grow flex-col">
          {workspace.tabs.map((id) => (
            <div
              key={id}
              className="module-panel min-h-0 grow overflow-y-auto"
              id={`panel-${id}`}
              role="tabpanel"
              aria-labelledby={`tab-${id}`}
              tabIndex={0}
              hidden={id !== workspace.active}
            >
              {isModuleId(id) ? (
                <ModuleView
                  active={id}
                  onOpenModule={openModule}
                  onBrowse={browseModules}
                  reportSelection={reportSelection}
                  onReport={(view, period, calendar) => {
                    setReportSelection((previous) => ({
                      view,
                      period,
                      calendar,
                      key: (previous?.key ?? 0) + 1,
                    }))
                    openModule('reports')
                  }}
                />
              ) : (
                <RecordView tab={id} onOpen={openModule} />
              )}
            </div>
          ))}
        </main>
      </div>
      {dialog === 'modules' && (
        <ModuleDialog
          onOpenModule={openModule}
          onDismiss={() => setDialog(null)}
        />
      )}
      {dialog === 'shortcuts' && (
        <ShortcutDialog onDismiss={() => setDialog(null)} />
      )}
    </div>
  )
}
