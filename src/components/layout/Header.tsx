import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useLocation, useNavigate } from 'react-router-dom';
import { Activity, Moon, ShieldAlert, ShieldCheck, Sun } from 'lucide-react';
import { toast } from 'sonner';

import { Badge } from '@/components/ui/Badge';
import { Button } from '@/components/ui/Button';
import { queryKeys, useQueueSnapshot, useSettings } from '@/hooks/useDevForge';
import { routeMeta } from '@/lib/navigation';
import { commands } from '@/lib/tauri';
import type { AppConfig, Theme } from '@/lib/types';
import { applyTheme, errorMessage } from '@/lib/utils';

export function Header() {
  const location = useLocation();
  const navigate = useNavigate();
  const queryClient = useQueryClient();
  const meta = routeMeta(location.pathname);
  const { data: queue } = useQueueSnapshot();
  const { data: settings } = useSettings();
  const { data: health } = useQuery({
    queryKey: ['systemHealth'],
    queryFn: () => commands.systemHealth(),
    staleTime: 60_000,
  });

  const themeMutation = useMutation({
    mutationFn: (theme: Theme) => commands.settings.update({ theme }),
    onSuccess: (updated) => {
      queryClient.setQueryData<AppConfig>(queryKeys.settings, updated);
      applyTheme(updated.theme);
      toast.success(`Theme set to ${updated.theme}`);
    },
    onError: (error) => toast.error(errorMessage(error)),
  });

  const running = queue?.items.find((item) => item.state === 'running');
  const pendingCount = queue ? queue.items.filter((item) => item.state === 'pending').length : 0;
  const currentTheme = settings?.theme ?? 'dark';
  const nextTheme: Theme = currentTheme === 'dark' ? 'light' : 'dark';

  return (
    <header className="flex h-14 shrink-0 items-center justify-between gap-4 border-b border-border bg-surface/70 px-6 backdrop-blur">
      <div className="min-w-0">
        <h1 className="truncate text-sm font-semibold text-fg">{meta.title}</h1>
        <p className="truncate text-[11px] text-muted">{meta.description}</p>
      </div>

      <div className="flex shrink-0 items-center gap-2">
        {running ? (
          <button
            type="button"
            onClick={() => navigate('/queue')}
            className="inline-flex cursor-pointer items-center gap-1.5 rounded-full border border-accent/30 bg-accent-soft px-2.5 py-1 text-[11px] font-medium text-accent transition-colors hover:brightness-110"
          >
            <Activity className="size-3.5 animate-pulse" aria-hidden="true" />
            <span className="max-w-32 truncate">Installing {running.packageId}</span>
          </button>
        ) : pendingCount > 0 ? (
          <button
            type="button"
            onClick={() => navigate('/queue')}
            className="inline-flex cursor-pointer items-center gap-1.5 rounded-full border border-border bg-surface-2 px-2.5 py-1 text-[11px] font-medium text-muted transition-colors hover:text-fg"
          >
            {pendingCount} queued
          </button>
        ) : null}

        {health ? (
          <Badge tone={health.isAdmin ? 'success' : 'neutral'}>
            {health.isAdmin ? (
              <ShieldCheck className="size-3" aria-hidden="true" />
            ) : (
              <ShieldAlert className="size-3" aria-hidden="true" />
            )}
            {health.isAdmin ? 'Administrator' : 'Standard user'}
          </Badge>
        ) : null}

        <Button
          variant="ghost"
          size="icon"
          aria-label={`Switch to ${nextTheme} theme`}
          title={`Switch to ${nextTheme} theme`}
          loading={themeMutation.isPending}
          onClick={() => themeMutation.mutate(nextTheme)}
        >
          {currentTheme === 'dark' ? <Sun className="size-4" /> : <Moon className="size-4" />}
        </Button>
      </div>
    </header>
  );
}
