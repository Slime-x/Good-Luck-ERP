import { type ReactNode } from 'react'

export function Keycap({ children }: { children: ReactNode }) {
  return (
    <kbd className="inline-flex min-h-5 shrink-0 items-center justify-center rounded border border-border bg-muted px-1.5 font-sans text-[10px] font-semibold whitespace-nowrap text-muted-foreground">
      {children}
    </kbd>
  )
}
