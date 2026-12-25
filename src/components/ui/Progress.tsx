import { cn } from '@/lib/utils';

export interface ProgressProps {
  value?: number | null;
  indeterminate?: boolean;
  tone?: 'accent' | 'success' | 'danger' | 'warning';
  className?: string;
}

const toneClasses = {
  accent: 'bg-accent',
  success: 'bg-success',
  danger: 'bg-danger',
  warning: 'bg-warning',
} as const;

export function Progress({ value, indeterminate = false, tone = 'accent', className }: ProgressProps) {
  const pct = Math.max(0, Math.min(100, value ?? 0));
  return (
    <div
      role="progressbar"
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={indeterminate ? undefined : Math.round(pct)}
      className={cn('h-1.5 w-full overflow-hidden rounded-full bg-surface-2', className)}
    >
      <div
        className={cn(
          'h-full rounded-full transition-[width] duration-300',
          toneClasses[tone],
          indeterminate && 'w-1/3 animate-pulse',
        )}
        style={indeterminate ? undefined : { width: `${pct}%` }}
      />
    </div>
  );
}
