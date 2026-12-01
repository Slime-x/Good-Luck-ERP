import { type LucideIcon } from 'lucide-react'
import { type ReactNode } from 'react'
import { cn } from './cn'

export function EmptyState({
  icon: Icon,
  title,
  description,
  children,
  featured = false,
}: {
  icon: LucideIcon
  title: string
  description?: string
  children?: ReactNode
  featured?: boolean
}) {
  return (
    <div
      className={cn(
        'rounded-xl border border-border bg-card px-6 py-9 sm:px-9 sm:py-11',
        featured ? 'featured-empty' : 'text-center',
      )}
    >
      <div
        className={cn('relative', featured ? 'max-w-md' : 'mx-auto max-w-sm')}
      >
        <div
          className={cn(
            'mb-5 inline-grid size-12 place-items-center rounded-xl border border-primary/15 bg-accent text-accent-foreground',
            featured && 'bg-card',
          )}
        >
          <Icon size={23} strokeWidth={1.65} aria-hidden="true" />
        </div>
        <h2 className="text-xl font-semibold tracking-tight">{title}</h2>
        <p className="mt-2 text-sm leading-6 text-muted-foreground">
          {description}
        </p>
        {children && <div className="mt-5">{children}</div>}
      </div>
    </div>
  )
}
