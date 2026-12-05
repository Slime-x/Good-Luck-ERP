import { X } from 'lucide-react'
import { type ReactNode, useId, useLayoutEffect, useRef } from 'react'
import { Button } from './button'

export function Dialog({
  title,
  children,
  onDismiss,
  className,
}: {
  title: string
  children: ReactNode
  onDismiss: () => void
  className?: string
}) {
  const titleId = useId()
  const ref = useRef<HTMLDialogElement>(null)

  useLayoutEffect(() => {
    const dialog = ref.current
    if (!dialog) return
    const trigger = document.activeElement
    dialog.showModal()
    dialog.querySelector<HTMLElement>('[data-initial-focus]')?.focus()
    return () => {
      dialog.close()
      if (trigger instanceof HTMLElement && trigger.isConnected) trigger.focus()
    }
  }, [])

  return (
    <dialog
      ref={ref}
      aria-labelledby={titleId}
      className={`shell-dialog rounded-xl border border-border bg-card p-0 text-foreground shadow-2xl ${className ?? ''}`}
      onCancel={(event) => {
        event.preventDefault()
        onDismiss()
      }}
      onKeyDown={(event) => {
        if (event.key === 'Escape' && !event.nativeEvent.isComposing) {
          event.preventDefault()
          onDismiss()
        }
      }}
      onClick={(event) => {
        if (event.target === event.currentTarget) onDismiss()
      }}
    >
      <div>
        <div className="flex items-center justify-between gap-3 border-b border-border px-5 py-3">
          <h2 id={titleId} className="m-0 text-sm font-semibold">
            {title}
          </h2>
          <Button size="icon" aria-label="Close dialog" onClick={onDismiss}>
            <X size={17} aria-hidden="true" />
          </Button>
        </div>
        {children}
      </div>
    </dialog>
  )
}
