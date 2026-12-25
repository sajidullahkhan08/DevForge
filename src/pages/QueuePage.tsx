import { useMutation, useQueryClient } from '@tanstack/react-query';
import { Link } from 'react-router-dom';
import type { ReactNode } from 'react';
import {
  ArrowDown,
  ArrowUp,
  ListTodo,
  Pause,
  Play,
  RotateCcw,
  Trash2,
  X,
} from 'lucide-react';
import { toast } from 'sonner';

import { Badge, type BadgeTone } from '@/components/ui/Badge';
import { Button } from '@/components/ui/Button';
import { Card, CardContent } from '@/components/ui/Card';
import { EmptyState } from '@/components/ui/EmptyState';
import { Progress } from '@/components/ui/Progress';
import { LoadingState } from '@/components/ui/Spinner';
import { queryKeys, useQueueSnapshot } from '@/hooks/useDevForge';
import { commands } from '@/lib/tauri';
import type { InstallProgressEvent, QueueItemInfo, QueueItemState } from '@/lib/types';
import { errorMessage, formatRelative, installStateLabel, queueStateLabel } from '@/lib/utils';
import { useQueueProgressStore } from '@/store/appStore';

const stateTone: Record<QueueItemState, BadgeTone> = {
  pending: 'neutral',
  running: 'accent',
  completed: 'success',
  failed: 'danger',
  cancelled: 'neutral',
};

function QueueRow({
  item,
  index,
  total,
  event,
  onAction,
  activeKey,
}: {
  item: QueueItemInfo;
  index: number;
  total: number;
  event?: InstallProgressEvent;
  onAction: (key: string, label: string, run: () => Promise<unknown>) => void;
  activeKey: string | null;
}) {
  const isRunning = item.state === 'running';
  const progressEvent = isRunning ? event : undefined;
  const downloadingState =
    progressEvent && progressEvent.state.state === 'downloading' ? progressEvent.state : null;
  const percent = downloadingState ? downloadingState.progress : undefined;
  const message =
    progressEvent?.message ??
    (isRunning && progressEvent ? installStateLabel(progressEvent.state) : null);

  const actionButton = (
    key: string,
    label: string,
    icon: ReactNode,
    run: () => Promise<unknown>,
    className?: string,
    disabled?: boolean,
  ) => (
    <Button
      key={key}
      size="sm"
      variant="ghost"
      className={className}
      loading={activeKey === key}
      disabled={disabled}
      onClick={() => onAction(key, label, run)}
      title={label}
      aria-label={label}
    >
      {icon}
    </Button>
  );

  return (
    <li>
      <Card>
        <CardContent className="pt-3.5">
          <div className="flex items-start gap-3">
            <span className="mt-0.5 flex size-6 shrink-0 items-center justify-center rounded-md bg-surface-2 text-[11px] font-semibold text-muted">
              {index + 1}
            </span>
            <div className="min-w-0 flex-1">
              <div className="flex flex-wrap items-center gap-2">
                <span className="text-sm font-semibold text-fg">{String(item.packageId)}</span>
                {item.version ? <span className="text-[11px] text-muted">v{item.version}</span> : null}
                {item.isDependency ? <Badge tone="neutral">Dependency</Badge> : null}
                <Badge tone={stateTone[item.state]}>{queueStateLabel(item.state)}</Badge>
                {item.attempts > 1 ? (
                  <span className="text-[10px] text-muted">attempt {item.attempts}</span>
                ) : null}
                <span className="ml-auto text-[10px] text-muted" title={`Updated ${formatRelative(item.updatedAt)}`}>
                  queued {formatRelative(item.createdAt)}
                </span>
              </div>

              {isRunning ? (
                <div className="mt-2.5">
                  <Progress
                    value={percent}
                    indeterminate={percent == null}
                    tone="accent"
                  />
                  <div className="mt-1 flex items-center justify-between gap-2 text-[11px] text-muted">
                    <span>{message ?? 'Working…'}</span>
                    {percent != null ? <span>{Math.round(percent)}%</span> : null}
                  </div>
                </div>
              ) : null}

              {item.state === 'failed' && item.error ? (
                <p className="mt-2 rounded-md border border-danger/25 bg-danger/10 px-2.5 py-1.5 text-[11px] break-words text-danger">
                  {item.error}
                </p>
              ) : null}
            </div>

            <div className="flex shrink-0 items-center gap-0.5">
              {item.state === 'pending'
                ? [
                    actionButton(
                      `${item.id}:up`,
                      'Move up',
                      <ArrowUp className="size-4" />,
                      () => commands.queue.reorder(item.id, 'up'),
                      undefined,
                      index === 0,
                    ),
                    actionButton(
                      `${item.id}:down`,
                      'Move down',
                      <ArrowDown className="size-4" />,
                      () => commands.queue.reorder(item.id, 'down'),
                      undefined,
                      index === total - 1,
                    ),
                    actionButton(
                      `${item.id}:remove`,
                      'Remove from queue',
                      <Trash2 className="size-4" />,
                      () => commands.queue.remove(item.id),
                      'text-danger hover:bg-danger/10 hover:text-danger',
                    ),
                  ]
                : null}
              {item.state === 'running'
                ? actionButton(
                    `${item.id}:cancel`,
                    'Cancel install',
                    <X className="size-4" />,
                    () => commands.queue.cancel(item.id),
                    'text-danger hover:bg-danger/10 hover:text-danger',
                  )
                : null}
              {item.state === 'failed'
                ? [
                    actionButton(
                      `${item.id}:retry`,
                      'Retry',
                      <RotateCcw className="size-4" />,
                      () => commands.queue.retry(item.id),
                      'text-accent hover:bg-accent-soft',
                    ),
                    actionButton(
                      `${item.id}:remove`,
                      'Remove from queue',
                      <Trash2 className="size-4" />,
                      () => commands.queue.remove(item.id),
                      'text-danger hover:bg-danger/10 hover:text-danger',
                    ),
                  ]
                : null}
              {item.state === 'completed' || item.state === 'cancelled'
                ? actionButton(
                    `${item.id}:remove`,
                    'Remove from queue',
                    <Trash2 className="size-4" />,
                    () => commands.queue.remove(item.id),
                  )
                : null}
            </div>
          </div>
        </CardContent>
      </Card>
    </li>
  );
}

export function QueuePage() {
  const queryClient = useQueryClient();
  const { data: snapshot, isPending, isError, error, refetch } = useQueueSnapshot();
  const events = useQueueProgressStore((state) => state.events);

  const action = useMutation({
    mutationFn: (input: { key: string; label: string; run: () => Promise<unknown> }) => input.run(),
    onSuccess: (_result, input) => {
      toast.success(input.label);
      void queryClient.invalidateQueries({ queryKey: queryKeys.queue });
      void queryClient.invalidateQueries({ queryKey: queryKeys.dashboard });
      void queryClient.invalidateQueries({ queryKey: queryKeys.installed });
      void queryClient.invalidateQueries({ queryKey: queryKeys.history });
    },
    onError: (err) => toast.error(errorMessage(err)),
  });

  const onAction = (key: string, label: string, run: () => Promise<unknown>) => {
    action.mutate({ key, label, run });
  };
  const activeKey = action.isPending ? (action.variables?.key ?? null) : null;

  if (isPending) return <LoadingState label="Loading queue…" />;
  if (isError) {
    return (
      <EmptyState
        icon={ListTodo}
        title="Could not load the queue"
        description={errorMessage(error)}
        action={
          <Button size="sm" variant="secondary" onClick={() => void refetch()}>
            Retry
          </Button>
        }
      />
    );
  }

  const items = [...snapshot.items].sort((a, b) => a.position - b.position);
  const pending = items.filter((item) => item.state === 'pending').length;
  const running = items.filter((item) => item.state === 'running').length;
  const failed = items.filter((item) => item.state === 'failed').length;
  const completed = items.filter((item) => item.state === 'completed').length;
  const cancelled = items.filter((item) => item.state === 'cancelled').length;
  const finished = completed + failed + cancelled;

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex flex-wrap items-center gap-2 text-xs text-muted">
          <Badge tone={snapshot.paused ? 'warning' : running > 0 ? 'accent' : 'neutral'}>
            {snapshot.paused ? 'Paused' : running > 0 ? 'Running' : 'Idle'}
          </Badge>
          <span>
            {pending} pending · {running} running · {completed} completed
            {failed > 0 ? ` · ${failed} failed` : ''}
            {cancelled > 0 ? ` · ${cancelled} cancelled` : ''}
          </span>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          {snapshot.paused ? (
            <Button
              size="sm"
              onClick={() => onAction('resume', 'Queue resumed', () => commands.queue.resume())}
              loading={activeKey === 'resume'}
            >
              <Play className="size-3.5" aria-hidden="true" />
              Resume
            </Button>
          ) : (
            <Button
              size="sm"
              variant="secondary"
              onClick={() => onAction('pause', 'Queue paused', () => commands.queue.pause())}
              loading={activeKey === 'pause'}
              disabled={running === 0 && pending === 0}
            >
              <Pause className="size-3.5" aria-hidden="true" />
              Pause
            </Button>
          )}
          {failed > 0 ? (
            <Button
              size="sm"
              variant="outline"
              onClick={() =>
                onAction('retry-all', 'Retried all failed items', () =>
                  commands.queue.retryAllFailed(),
                )
              }
              loading={activeKey === 'retry-all'}
            >
              <RotateCcw className="size-3.5" aria-hidden="true" />
              Retry failed ({failed})
            </Button>
          ) : null}
          {finished > 0 ? (
            <Button
              size="sm"
              variant="ghost"
              onClick={() =>
                onAction('clear-finished', 'Cleared finished items', () =>
                  commands.queue.clearFinished(),
                )
              }
              loading={activeKey === 'clear-finished'}
            >
              <Trash2 className="size-3.5" aria-hidden="true" />
              Clear finished ({finished})
            </Button>
          ) : null}
        </div>
      </div>

      {snapshot.paused ? (
        <div className="rounded-lg border border-warning/30 bg-warning/10 px-3.5 py-2.5 text-xs text-warning">
          The queue is paused. Items will not start until you resume. A running install is allowed to
          finish unless cancelled.
        </div>
      ) : null}

      {items.length === 0 ? (
        <EmptyState
          icon={ListTodo}
          title="The queue is empty"
          description="Add packages from Discover or review a profile plan to see installs here."
          action={
            <Link to="/discover">
              <Button size="sm">Discover packages</Button>
            </Link>
          }
        />
      ) : (
        <ul className="space-y-2.5">
          {items.map((item, index) => (
            <QueueRow
              key={item.id}
              item={item}
              index={index}
              total={items.length}
              event={events[item.id]}
              onAction={onAction}
              activeKey={activeKey}
            />
          ))}
        </ul>
      )}
    </div>
  );
}
