import { Keyboard, Layers3, Moon, ShieldCheck, Sun } from 'lucide-react'
import { Button } from '../components/ui/button'
import { cn } from '../components/ui/cn'
import { moduleGroups, modules, type ModuleId } from './modules'
import { type Theme } from './preferences'

export function Sidebar({
  active,
  onOpenModule,
  onShowShortcuts,
}: {
  active: ModuleId
  onOpenModule: (id: ModuleId) => void
  onShowShortcuts: () => void
}) {
  return (
    <aside className="workspace-sidebar flex min-h-0 flex-col border-r border-border bg-sidebar">
      <div className="flex h-[68px] shrink-0 items-center gap-3 px-5">
        <div className="grid size-9 shrink-0 place-items-center rounded-[10px] bg-brand text-brand-foreground">
          <Layers3 size={21} strokeWidth={1.75} aria-hidden="true" />
        </div>
        <div>
          <div className="text-[15px] leading-5 font-semibold tracking-tight">
            Good Luck
          </div>
          <div className="text-[10px] font-semibold tracking-[0.12em] text-muted-foreground uppercase">
            Footwear ERP
          </div>
        </div>
      </div>
      <nav
        aria-label="Modules"
        className="sidebar-nav min-h-0 grow overflow-y-auto px-3 pb-3"
      >
        {moduleGroups.map(({ label, items }) => (
          <div className="mt-4 first:mt-2" key={label}>
            <h2 className="mb-1.5 px-2.5 text-[10px] font-semibold tracking-[0.1em] text-muted-foreground uppercase">
              {label}
            </h2>
            <ul className="grid gap-0.5">
              {items.map((id) => {
                const { icon: Icon, label } = modules[id]
                return (
                  <li key={id}>
                    <Button
                      aria-current={id === active ? 'page' : undefined}
                      className={cn(
                        'h-[34px] w-full justify-start gap-2.5 px-2.5 text-[13px]',
                        id === active &&
                          'bg-accent font-semibold text-accent-foreground',
                      )}
                      onClick={() => onOpenModule(id)}
                    >
                      <Icon size={16} strokeWidth={1.75} aria-hidden="true" />
                      {label}
                    </Button>
                  </li>
                )
              })}
            </ul>
          </div>
        ))}
      </nav>
      <div className="flex items-center justify-between gap-1 border-t border-border px-4 py-2.5">
        <span className="flex items-center gap-2 text-xs font-medium text-muted-foreground">
          <ShieldCheck size={15} strokeWidth={1.75} aria-hidden="true" />
          Local workspace
        </span>
        <Button
          size="icon"
          className="size-8"
          aria-label="Keyboard shortcuts"
          title="Keyboard shortcuts"
          onClick={onShowShortcuts}
        >
          <Keyboard size={16} aria-hidden="true" />
        </Button>
      </div>
    </aside>
  )
}

export function ThemeButton({
  theme,
  onToggle,
}: {
  theme: Theme
  onToggle: () => void
}) {
  const Icon = theme === 'light' ? Moon : Sun
  const label = `Switch to ${theme === 'light' ? 'dark' : 'light'} theme`
  return (
    <Button
      size="icon"
      className="size-8"
      aria-label={label}
      aria-keyshortcuts="Control+Shift+L"
      title={`${label} (Ctrl+Shift+L)`}
      onClick={onToggle}
    >
      <Icon size={17} strokeWidth={1.75} aria-hidden="true" />
    </Button>
  )
}
