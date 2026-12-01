import { type ComponentPropsWithRef } from 'react'
import { cn } from './cn'

const variants = {
  primary: 'bg-primary text-primary-foreground hover:bg-primary-hover',
  outline: 'border border-border bg-card text-foreground hover:bg-accent',
  ghost: 'text-muted-foreground hover:bg-accent hover:text-foreground',
}

type ButtonProps = ComponentPropsWithRef<'button'> & {
  variant?: keyof typeof variants
  size?: 'normal' | 'icon'
}

export function Button({
  variant = 'ghost',
  size = 'normal',
  type = 'button',
  className,
  ...props
}: ButtonProps) {
  return (
    <button
      type={type}
      className={cn(
        'inline-flex shrink-0 cursor-pointer items-center justify-center gap-2 rounded-md text-sm font-medium transition-colors disabled:cursor-default disabled:opacity-50',
        size === 'icon' ? 'size-9' : 'h-9 px-3.5',
        variants[variant],
        className,
      )}
      {...props}
    />
  )
}
