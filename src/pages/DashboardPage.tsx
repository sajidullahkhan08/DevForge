import { useMutation, useQuery } from '@tanstack/react-query';
import { Link } from 'react-router-dom';
import {
  Activity as ActivityIcon,
  ArrowUpCircle,
  HardDrive,
  Package,
  RefreshCw,
  ShieldCheck,
  Sparkles,
} from 'lucide-react';
import { toast } from 'sonner';

import { LoadingState } from '@/components/ui/Spinner';
import { Alert } from '@/components/ui/Alert';
import { Badge } from '@/components/ui/Badge';
import { Button } from '@/components/ui/Button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/Card';
import { EmptyState } from '@/components/ui/EmptyState';
import { queryKeys } from '@/hooks/useDevForge';
import { usePlanInstaller } from '@/hooks/usePlanInstaller';
import { commands } from '@/lib/tauri';
import type { Activity, UpdateInfo } from '@/lib/types';
import { errorMessage, formatDate, formatRelative, shortPath } from '@/lib/utils';
import { useAppStore } from '@/store/appStore';

const activityDot: Record<string, string> = {
  info: 'bg-info',
  warning: 'bg-warning',
  error: 'bg-danger',
  success: 'bg-success',
};

function ActivityRow({ activity }: { activity: Activity }) {
  return (
    <li className="flex items-start gap-2.5 py-2">
      <span
        className={`mt-1.5 size-1.5 shrink-0 rounded-full ${activityDot[activity.level] ?? 'bg-info'}`}
        aria-hidden="true"
      />
      <div className="min-w-0 flex-1">
        <p className="truncate text-xs font-medium text-fg">{activity.title}</p>
        {activity.message ? (
          <p className="mt-0.5 line-clamp-2 break-words text-[11px] text-muted">{activity.message}</p>
        ) : null}
      </div>
      <span className="shrink-0 text-[10px] whitespace-nowrap text-muted" title={formatDate(activity.createdAt)}>
        {formatRelative(activity.createdAt)}
      </span>
    </li>
  );
}

function SystemRow({ label, value }: { label: string; value: string }) {
  return (
    <div className="flex items-start justify-between gap-3 py-1.5">
      <span className="shrink-0 text-xs text-muted">{label}</span>
      <span className="min-w-0 break-all text-right text-xs font-medium text-fg" title={value}>
        {value}
      </span>
    </div>
  );
}

export function DashboardPage() {
  const dashboard = useQuery({
    queryKey: queryKeys.dashboard,
    queryFn: () => commands.dashboard(),
    refetchInterval: 20_000,
  });
  const updater = usePlanInstaller();
  const updateAll = useMutation({
    mutationFn: (updates: UpdateInfo[]) =>
      commands.install.plan(
        updates.map((update) => ({ packageId: String(update.packageId), version: null })),
      ),
    onSuccess: (plan) => {
      // Open the shared review dialog through the same store the hook uses.
      useAppStore.getState().openPlan(plan, 'Update all');
    },
    onError: (error) => toast.error(errorMessage(error)),
  });

  if (dashboard.isPending) return <LoadingState label="Loading dashboard…" />;
  if (dashboard.isError) {
    return (
      <Alert
        tone="danger"
        title="Could not load the dashboard"
        action={
          <Button size="sm" variant="secondary" onClick={() => void dashboard.refetch()}>
            Retry
          </Button>
        }
      >
        {errorMessage(dashboard.error)}
      </Alert>
    );
  }

  const data = dashboard.data;
  const activeQueue = data.queuePending + data.queueRunning;

  return (
    <div className="space-y-5">
      <div className="flex items-center justify-between gap-3">
        <p className="text-xs text-muted">
          Welcome back — managed tools live under{' '}
          <span className="font-mono text-fg">{shortPath(data.system.installDir, 42)}</span>
        </p>
        <Button
          size="sm"
          variant="outline"
          loading={dashboard.isFetching}
          onClick={() => void dashboard.refetch()}
        >
          <RefreshCw className="size-3.5" aria-hidden="true" />
          Refresh
        </Button>
      </div>

      <section aria-label="Summary" className="grid grid-cols-2 gap-4 xl:grid-cols-4">
        <Card>
          <CardContent className="flex items-center gap-3 pt-4">
            <div className="flex size-10 items-center justify-center rounded-lg bg-accent-soft text-accent">
              <Package className="size-5" aria-hidden="true" />
            </div>
            <div className="min-w-0">
              <p className="text-2xl leading-none font-semibold text-fg">{data.installedCount}</p>
              <p className="mt-1 text-xs text-muted">Installed packages</p>
            </div>
          </CardContent>
        </Card>
        <Card>
          <CardContent className="flex items-center gap-3 pt-4">
            <div className="flex size-10 items-center justify-center rounded-lg bg-success/10 text-success">
              <ShieldCheck className="size-5" aria-hidden="true" />
            </div>
            <div className="min-w-0">
              <p className="text-2xl leading-none font-semibold text-fg">
                {data.verifiedCount}
                <span className="text-sm font-normal text-muted"> / {data.installedCount}</span>
              </p>
              <p className="mt-1 text-xs text-muted">Verified installations</p>
            </div>
          </CardContent>
        </Card>
        <Card>
          <CardContent className="flex items-center gap-3 pt-4">
            <div className="flex size-10 items-center justify-center rounded-lg bg-info/10 text-info">
              <ArrowUpCircle className="size-5" aria-hidden="true" />
            </div>
            <div className="min-w-0">
              <p className="text-2xl leading-none font-semibold text-fg">{data.updatesAvailable}</p>
              <p className="mt-1 text-xs text-muted">Updates available</p>
            </div>
          </CardContent>
        </Card>
        <Card>
          <CardContent className="flex items-center gap-3 pt-4">
            <div className="flex size-10 items-center justify-center rounded-lg bg-warning/10 text-warning">
              <ActivityIcon className="size-5" aria-hidden="true" />
            </div>
            <div className="min-w-0">
              <p className="text-2xl leading-none font-semibold text-fg">{activeQueue}</p>
              <p className="mt-1 truncate text-xs text-muted">
                Queue · {data.queueRunning} running · {data.queuePending} pending
                {data.queueFailed > 0 ? ` · ${data.queueFailed} failed` : ''}
              </p>
            </div>
          </CardContent>
        </Card>
      </section>

      <div className="grid gap-5 xl:grid-cols-[1.35fr_1fr]">
        <div className="space-y-5">
          <Card>
            <CardHeader>
              <div>
                <CardTitle>Updates available</CardTitle>
                <CardDescription>
                  Installed packages with a newer version in the catalogue
                </CardDescription>
              </div>
              {data.updates.length > 0 ? (
                <Button
                  size="sm"
                  variant="secondary"
                  loading={updateAll.isPending}
                  onClick={() => updateAll.mutate(data.updates)}
                >
                  <ArrowUpCircle className="size-3.5" aria-hidden="true" />
                  Update all
                </Button>
              ) : null}
            </CardHeader>
            <CardContent>
              {data.updates.length === 0 ? (
                <EmptyState
                  icon={Sparkles}
                  title="Everything is up to date"
                  description="No newer versions were found for the packages you have installed."
                />
              ) : (
                <ul className="divide-y divide-border">
                  {data.updates.map((update) => (
                    <li key={String(update.packageId)} className="flex items-center gap-3 py-2.5 first:pt-0">
                      <div className="min-w-0 flex-1">
                        <p className="truncate text-sm font-medium text-fg">{update.name}</p>
                        <p className="mt-0.5 text-[11px] text-muted">
                          v{update.installedVersion} → v{update.latestVersion}
                        </p>
                      </div>
                      <Button
                        size="sm"
                        loading={updater.pending && updater.pendingPackageId === String(update.packageId)}
                        onClick={() =>
                          updater.review(
                            [{ packageId: String(update.packageId), version: null }],
                            update.name,
                          )
                        }
                      >
                        Review update
                      </Button>
                    </li>
                  ))}
                </ul>
              )}
            </CardContent>
          </Card>

          <Card>
            <CardHeader>
              <div>
                <CardTitle>Installed packages</CardTitle>
                <CardDescription>Your most recently recorded installations</CardDescription>
              </div>
              <Link
                to="/installed"
                className="text-xs font-medium text-accent hover:underline"
              >
                View all
              </Link>
            </CardHeader>
            <CardContent>
              {data.recentInstalls.length === 0 ? (
                <EmptyState
                  icon={Package}
                  title="No packages installed yet"
                  description="Head to Discover or pick a Profile to install your first tools."
                  action={
                    <Link to="/discover">
                      <Button size="sm">Browse catalogue</Button>
                    </Link>
                  }
                />
              ) : (
                <ul className="divide-y divide-border">
                  {data.recentInstalls.map((view) => (
                    <li
                      key={view.installation.id}
                      className="flex items-center gap-3 py-2.5 first:pt-0"
                    >
                      <div className="min-w-0 flex-1">
                        <p className="truncate text-sm font-medium text-fg">
                          {view.name}{' '}
                          <span className="font-mono text-[11px] font-normal text-muted">
                            v{view.installation.version}
                          </span>
                        </p>
                        <p className="mt-0.5 text-[11px] text-muted">
                          {view.category} · installed {formatRelative(view.installation.installedAt)}
                        </p>
                      </div>
                      {view.updateAvailable ? <Badge tone="info">Update available</Badge> : null}
                      <Badge tone={view.installation.verificationStatus === 'verified' ? 'success' : 'neutral'}>
                        {view.installation.verificationStatus}
                      </Badge>
                    </li>
                  ))}
                </ul>
              )}
            </CardContent>
          </Card>
        </div>

        <div className="space-y-5">
          <Card>
            <CardHeader>
              <div>
                <CardTitle>Recent activity</CardTitle>
                <CardDescription>Latest installs, changes and errors</CardDescription>
              </div>
              <Link to="/history" className="text-xs font-medium text-accent hover:underline">
                Full history
              </Link>
            </CardHeader>
            <CardContent>
              {data.recentActivities.length === 0 ? (
                <EmptyState icon={ActivityIcon} title="No activity yet" description="Actions will appear here as you use DevForge." />
              ) : (
                <ul className="divide-y divide-border">
                  {data.recentActivities.map((activity) => (
                    <ActivityRow key={activity.id} activity={activity} />
                  ))}
                </ul>
              )}
            </CardContent>
          </Card>

          <Card>
            <CardHeader>
              <div>
                <CardTitle>System health</CardTitle>
                <CardDescription>Environment DevForge is running in</CardDescription>
              </div>
              <Badge tone={data.system.isAdmin ? 'success' : 'neutral'}>
                {data.system.isAdmin ? 'Admin' : 'Standard user'}
              </Badge>
            </CardHeader>
            <CardContent className="divide-y divide-border">
              <SystemRow label="Operating system" value={`${data.system.os} ${data.system.osVersion}`} />
              <SystemRow label="Architecture" value={data.system.arch} />
              <SystemRow label="Catalogue" value={`${data.system.cataloguePackages} packages · ${data.system.catalogueProfiles} profiles`} />
              <SystemRow label="Data directory" value={shortPath(data.system.dataDir, 38)} />
              <SystemRow label="Install directory" value={shortPath(data.system.installDir, 38)} />
              <SystemRow label="Database" value={shortPath(data.system.dbPath, 38)} />
            </CardContent>
          </Card>
        </div>
      </div>

      <div className="flex items-center gap-2 text-[11px] text-muted">
        <HardDrive className="size-3.5" aria-hidden="true" />
        All installs are recorded in a local SQLite database. Environment changes are backed up before
        they are applied.
      </div>
    </div>
  );
}
