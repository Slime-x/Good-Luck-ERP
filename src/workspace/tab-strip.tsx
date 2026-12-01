import { X } from 'lucide-react'
import { type KeyboardEvent, useLayoutEffect, useRef } from 'react'
import { Button } from '../components/ui/button'
import { cn } from '../components/ui/cn'
import { modules, type ModuleId } from './modules'
import { type Workspace } from './preferences'

export function TabStrip({
  workspace: { tabs, active },
  onSelect,
  onClose,
}: {
  workspace: Workspace
  onSelect: (id: ModuleId) => void
  onClose: (id: ModuleId) => void
}) {
  const list = useRef<HTMLDivElement>(null)

  useLayoutEffect(() => {
    const strip = list.current
    if (!strip) return
    const revealTab = () => {
      strip
        .querySelector<HTMLElement>('[aria-selected="true"]')
        ?.parentElement?.scrollIntoView({ block: 'nearest', inline: 'nearest' })
    }
    revealTab()
    const resize = new ResizeObserver(revealTab)
    resize.observe(strip)
    return () => resize.disconnect()
  }, [active])

  function onTabKeyDown(event: KeyboardEvent<HTMLButtonElement>, id: ModuleId) {
    if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return
    const index = tabs.indexOf(id)
    let next: ModuleId | undefined

    switch (event.key) {
      case 'ArrowLeft':
        next = tabs[(index - 1 + tabs.length) % tabs.length]
        break
      case 'ArrowRight':
        next = tabs[(index + 1) % tabs.length]
        break
      case 'Home':
        next = tabs[0]
        break
      case 'End':
        next = tabs.at(-1)
        break
      case 'Delete':
        event.preventDefault()
        onClose(id)
        return
      default:
        return
    }

    event.preventDefault()
    if (next) onSelect(next)
  }

  return (
    <div
      ref={list}
      role="tablist"
      aria-label="Open modules"
      className="tab-list flex min-w-0 grow"
    >
      {tabs.map((id) => {
        const { label, icon: Icon } = modules[id]
        const selected = id === active
        return (
          <div
            role="presentation"
            className={cn(
              'workspace-tab flex shrink-0 items-center',
              selected && 'is-active',
            )}
            key={id}
          >
            <button
              id={`tab-${id}`}
              type="button"
              role="tab"
              aria-selected={selected}
              aria-controls={`panel-${id}`}
              tabIndex={selected ? 0 : -1}
              className={cn(
                'tab-target inline-flex h-full cursor-pointer items-center gap-2 px-3 text-xs font-medium whitespace-nowrap',
                id !== 'overview' && 'pr-1',
              )}
              onClick={() => onSelect(id)}
              onKeyDown={(event) => onTabKeyDown(event, id)}
            >
              <Icon size={14} strokeWidth={1.8} aria-hidden="true" />
              {label}
            </button>
            {id !== 'overview' && (
              <Button
                size="icon"
                className="mr-1.5 size-6"
                aria-label={`Close ${label} tab`}
                title={`Close ${label} tab`}
                tabIndex={-1}
                onClick={() => onClose(id)}
              >
                <X size={13} aria-hidden="true" />
              </Button>
            )}
          </div>
        )
      })}
    </div>
  )
}
