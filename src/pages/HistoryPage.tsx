import { useEffect, useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import {
  Activity as ActivityIcon,
  Download,
  History as HistoryIcon,
  Search,
  ShieldCheck,
  SlidersHorizontal,
  Trash2,
  TriangleAlert,
} from 'lucide-react';
import { toast } from 'sonner';

import { Alert } from '@/components/ui/Alert';
import { Badge, type BadgeTone } from '@/components/ui/Badge';
import { Button } from '@/components/ui/Button';
import { Card, CardContent } from '@/components/ui/Card';
import { Dialog } from '@/components/ui/Dialog';
import { EmptyState } from '@/components/ui/EmptyState';
import { Input, Select } from '@/components/ui/Input';
import { LoadingState } from '@/components/ui/Spinner';
import { queryKeys } from '@/hooks/useDevForge';
import { commands } from '@/lib/tauri';
import type { Activity, ActivityFilter } from '@/lib/types';
import { errorMessage, formatDate, formatRelative } from '@/lib/utils';

const TYPE_OPTIONS = [
  { value: 'all', label: 'All types' },
  { value: 'install', label: 'Install' },
  { value: 'uninstall', label: 'Uninstall' },
  { value: 'verify', label: 'Verify' },
  { value: 'env', label: 'Environment' },
  { value: 'error', label: 'Error' },
];

const LEVEL_OPTIONS = [
  { value: 'all', label: 'All levels' },
  { value: 'info', label: 'Info' },
  { value: 'success', label: 'Success' },
  { value: 'warning', label: 'Warning' },
  { value: 'error', label: 'Error' },
];

function typeIcon(type: string) {
  switch (type) {
    case 'install':
      return Download;
    case 'uninstall':
      return Trash2;
    case 'verify':
      return ShieldCheck;
    case 'env':
      return SlidersHorizontal;
    case 'error':
      return TriangleAlert;
    default:
      return ActivityIcon;
  }
}

function levelTone(level: string): BadgeTone {
  switch (level) {
    case 'success':
      return 'success';
    case 'warning':
      return 'warning';
    case 'error':
      return 'danger';
    default:
      return 'info';
  }
}

export function HistoryPage() {
  const queryClient = useQueryClient();
  const [typeFilter, setTypeFilter] = useState('all');
  const [levelFilter, setLevelFilter] = useState('all');
  const [searchInput, setSearchInput] = useState('');
  const [search, setSearch] = useState('');
  const [confirmClear, setConfirmClear] = useState(false);

  // Debounce the search box so typing does not hit the database on every key.
  useEffect(() => {
    const timer = window.setTimeout(() => setSearch(searchInput.trim()), 250);
    return () => window.clearTimeout(timer);
  }, [searchInput]);

  const filter: ActivityFilter = {
    type: typeFilter === 'all' ? null : typeFilter,
    level: levelFilter === 'all' ? null : levelFilter,
    search: search.length > 0 ? search : null,
    limit: 250,
  };

  const history = useQuery({
    queryKey: [...queryKeys.history, filter.type, filter.level, filter.search],
    queryFn: () => commands.history.list(filter),
  });

  const clear = useMutation({
    mutationFn: () => commands.history.clear(),
    onSuccess: (removed) => {
      toast.success(`Cleared ${removed} activity entr${removed === 1 ? 'y' : 'ies'}`);
      setConfirmClear(false);
      void queryClient.invalidateQueries({ queryKey: queryKeys.history });
      void queryClient.invalidateQueries({ queryKey: queryKeys.dashboard });
    },
    onError: (error) => toast.error(errorMessage(error)),
  });

  const hasFilters = typeFilter !== 'all' || levelFilter !== 'all' || searchInput.trim().length > 0;

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center gap-2.5">
        <div className="relative min-w-56 flex-1">
          <Search
            className="pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2 text-muted"
            aria-hidden="true"
          />
          <Input
            type="search"
            value={searchInput}
            onChange={(event) => setSearchInput(event.target.value)}
            placeholder="Search titles, messages and package ids…"
            aria-label="Search activity"
            className="pl-9"
          />
        </div>
        <Select
          aria-label="Filter by type"
          value={typeFilter}
          onChange={(event) => setTypeFilter(event.target.value)}
          className="w-40"
        >
          {TYPE_OPTIONS.map((option) => (
            <option key={option.value} value={option.value}>
              {option.label}
            </option>
          ))}
        </Select>
        <Select
          aria-label="Filter by level"
          value={levelFilter}
          onChange={(event) => setLevelFilter(event.target.value)}
          className="w-36"
        >
          {LEVEL_OPTIONS.map((option) => (
            <option key={option.value} value={option.value}>
              {option.label}
            </option>
          ))}
        </Select>
        <Button
          variant="outline"
          className="text-danger hover:border-danger/40 hover:text-danger"
          onClick={() => setConfirmClear(true)}
          disabled={history.isPending || (history.data?.length ?? 0) === 0}
        >
          <Trash2 className="size-4" aria-hidden="true" />
          Clear history
        </Button>
      </div>

      <div className="flex items-center gap-2 text-xs text-muted" aria-live="polite">
        <HistoryIcon className="size-3.5" aria-hidden="true" />
        {history.isPending
          ? 'Loading history…'
          : `${history.data?.length ?? 0} entr${(history.data?.length ?? 0) === 1 ? 'y' : 'ies'}${hasFilters ? ' matching filters' : ''}`}
      </div>

      {history.isError ? (
        <Alert tone="danger" title="Could not load history">
          {errorMessage(history.error)}
        </Alert>
      ) : history.isPending ? (
        <LoadingState label="Loading history…" />
      ) : (history.data?.length ?? 0) === 0 ? (
        <EmptyState
          icon={HistoryIcon}
          title={hasFilters ? 'No matching activity' : 'No activity yet'}
          description={
            hasFilters
              ? 'Try clearing some filters or searching for something else.'
              : 'Installs, uninstalls, verification runs and environment changes will be recorded here.'
          }
          action={
            hasFilters ? (
              <Button
                variant="secondary"
                size="sm"
                onClick={() => {
                  setTypeFilter('all');
                  setLevelFilter('all');
                  setSearchInput('');
                }}
              >
                Clear filters
              </Button>
            ) : undefined
          }
        />
      ) : (
        <Card>
          <CardContent className="pt-2">
            <ul className="divide-y divide-border">
              {history.data.map((activity: Activity) => {
                const Icon = typeIcon(activity.type);
                return (
                  <li key={activity.id} className="flex items-start gap-3 py-3">
                    <div className="mt-0.5 flex size-8 shrink-0 items-center justify-center rounded-lg bg-surface-2 text-muted">
                      <Icon className="size-4" aria-hidden="true" />
                    </div>
                    <div className="min-w-0 flex-1">
                      <div className="flex flex-wrap items-center gap-2">
                        <p className="text-sm font-medium text-fg">{activity.title}</p>
                        <Badge tone="neutral">{activity.type}</Badge>
                        <Badge tone={levelTone(activity.level)}>{activity.level}</Badge>
                        {activity.packageId ? (
                          <span className="font-mono text-[10px] text-muted">{activity.packageId}</span>
                        ) : null}
                      </div>
                      {activity.message ? (
                        <p className="mt-1 text-xs break-words text-muted">{activity.message}</p>
                      ) : null}
                    </div>
                    <span
                      className="shrink-0 text-[11px] whitespace-nowrap text-muted"
                      title={formatDate(activity.createdAt)}
                    >
                      {formatRelative(activity.createdAt)}
                    </span>
                  </li>
                );
              })}
            </ul>
          </CardContent>
        </Card>
      )}

      <Dialog
        open={confirmClear}
        onClose={() => {
          if (!clear.isPending) setConfirmClear(false);
        }}
        title="Clear all history?"
        description="This permanently deletes every activity entry, including failed installs and environment changes."
        size="sm"
        footer={
          <>
            <Button variant="ghost" onClick={() => setConfirmClear(false)} disabled={clear.isPending}>
              Cancel
            </Button>
            <Button variant="danger" loading={clear.isPending} onClick={() => clear.mutate()}>
              <Trash2 className="size-4" aria-hidden="true" />
              Clear history
            </Button>
          </>
        }
      >
        <p className="text-xs leading-relaxed text-muted">
          Installed package records, verification runs and environment backups are not affected. Only
          the activity log is cleared.
        </p>
      </Dialog>
    </div>
  );
}
