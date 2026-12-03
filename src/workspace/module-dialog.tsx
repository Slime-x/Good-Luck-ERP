import { ArrowUpRight, Search } from 'lucide-react'
import {
  type KeyboardEvent,
  useId,
  useLayoutEffect,
  useRef,
  useState,
} from 'react'
import { cn } from '../components/ui/cn'
import { Dialog } from '../components/ui/dialog'
import { Keycap } from '../components/ui/keycap'
import { moduleGroups, modules, type ModuleId } from './modules'

const moduleIds = moduleGroups.flatMap(({ items }) => items)

export function ModuleDialog({
  onOpenModule,
  onDismiss,
}: {
  onOpenModule: (id: ModuleId) => void
  onDismiss: () => void
}) {
  const [query, setQuery] = useState('')
  const [highlight, setHighlight] = useState(0)
  const listId = useId()
  const resultList = useRef<HTMLDivElement>(null)
  const terms = query.toLowerCase().trim().split(/\s+/)
  const results = moduleIds.filter((id) => {
    const { label, description } = modules[id]
    const text = `${label} ${description}`.toLowerCase()
    return terms.every((term) => text.includes(term))
  })
  const highlighted = results[highlight]
  const optionId = (id: ModuleId) => `${listId}-${id}`

  useLayoutEffect(() => {
    resultList.current
      ?.querySelector<HTMLElement>('[aria-selected="true"]')
      ?.scrollIntoView({ block: 'nearest' })
  }, [highlight, query])

  function onSearchKeyDown(event: KeyboardEvent<HTMLInputElement>) {
    if (event.nativeEvent.isComposing) return
    if (event.key === 'Enter' && highlighted) {
      event.preventDefault()
      onOpenModule(highlighted)
    }
    if (
      (event.key === 'ArrowDown' || event.key === 'ArrowUp') &&
      results.length
    ) {
      event.preventDefault()
      const offset = event.key === 'ArrowDown' ? 1 : -1
      setHighlight((highlight + offset + results.length) % results.length)
    }
  }

  return (
    <Dialog title="Go to module" onDismiss={onDismiss}>
      <div className="relative m-4">
        <Search
          className="pointer-events-none absolute top-3 left-3 text-muted-foreground"
          size={16}
          aria-hidden="true"
        />
        <input
          data-initial-focus
          role="combobox"
          type="search"
          aria-label="Find a module"
          aria-autocomplete="list"
          aria-controls={listId}
          aria-expanded="true"
          aria-activedescendant={
            highlighted ? optionId(highlighted) : undefined
          }
          className="h-10 w-full rounded-md border border-border bg-background pr-3 pl-9 text-sm placeholder:text-muted-foreground"
          placeholder="Search modules…"
          value={query}
          onChange={(event) => {
            setQuery(event.target.value)
            setHighlight(0)
          }}
          onKeyDown={onSearchKeyDown}
        />
      </div>
      <div
        id={listId}
        ref={resultList}
        role="listbox"
        aria-label="Matching modules"
        className="max-h-[min(40vh,320px)] overflow-y-auto px-2.5 pb-2.5"
      >
        {results.map((id) => {
          const { label, description, icon: Icon } = modules[id]
          return (
            <div
              id={optionId(id)}
              key={id}
              role="option"
              aria-selected={id === highlighted}
              className={cn(
                'flex cursor-pointer items-center gap-3 rounded-md px-3 py-2 hover:bg-muted',
                id === highlighted &&
                  'bg-accent text-accent-foreground hover:bg-accent',
              )}
              onClick={() => onOpenModule(id)}
            >
              <Icon size={16} className="shrink-0" aria-hidden="true" />
              <span className="grow">
                <span className="block text-sm font-medium">{label}</span>
                <span className="block text-xs leading-5 text-muted-foreground">
                  {description}
                </span>
              </span>
              {id === highlighted && (
                <ArrowUpRight size={15} aria-hidden="true" />
              )}
            </div>
          )
        })}
      </div>
      {results.length === 0 && (
        <p role="status" className="px-5 pb-5 text-sm text-muted-foreground">
          No matching modules.
        </p>
      )}
      <div className="flex gap-4 border-t border-border px-5 py-3 text-xs text-muted-foreground">
        <span className="flex items-center gap-1.5">
          <Keycap>↑ ↓</Keycap> Move
        </span>
        <span className="flex items-center gap-1.5">
          <Keycap>Enter</Keycap> Open
        </span>
        <span className="flex items-center gap-1.5">
          <Keycap>Esc</Keycap> Close
        </span>
      </div>
    </Dialog>
  )
}

const shortcuts = [
  ['Go to module', 'Ctrl+K'],
  ['Next tab', 'Ctrl+Tab'],
  ['Previous tab', 'Ctrl+Shift+Tab'],
  ['Go back in page history', 'Alt+←'],
  ['Go forward in page history', 'Alt+→'],
  ['Close active tab', 'Ctrl+W'],
  ['Switch theme', 'Ctrl+Shift+L'],
  ['Move between focused tabs', '← / →'],
  ['Jump to first or last focused tab', 'Home / End'],
  ['Close focused tab', 'Delete'],
]

export function ShortcutDialog({ onDismiss }: { onDismiss: () => void }) {
  return (
    <Dialog title="Keyboard shortcuts" onDismiss={onDismiss}>
      <dl className="divide-y divide-border px-5 py-1.5">
        {shortcuts.map(([action, keys]) => (
          <div
            key={action}
            className="flex items-center justify-between gap-3 py-2.5 text-sm"
          >
            <dt>{action}</dt>
            <dd>
              <Keycap>{keys}</Keycap>
            </dd>
          </div>
        ))}
      </dl>
    </Dialog>
  )
}
