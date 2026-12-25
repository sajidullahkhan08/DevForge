import { useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { Link } from 'react-router-dom';
import {
  ArrowUpCircle,
  CheckCircle2,
  History,
  Package as PackageIcon,
  RefreshCw,
  ShieldCheck,
  Trash2,
  XCircle,
} from 'lucide-react';
import { toast } from 'sonner';

import { Alert } from '@/components/ui/Alert';
import { Badge, type BadgeTone } from '@/components/ui/Badge';
import { Button } from '@/components/ui/Button';
import { Card, CardContent } from '@/components/ui/Card';
import { Dialog } from '@/components/ui/Dialog';
import { EmptyState } from '@/components/ui/EmptyState';
import { LoadingState } from '@/components/ui/Spinner';
import { queryKeys } from '@/hooks/useDevForge';
import { usePlanInstaller } from '@/hooks/usePlanInstaller';
import { commands } from '@/lib/tauri';
import type { InstalledPackageView, VerificationOutcome, VerificationRun } from '@/lib/types';
import {
  errorMessage,
  formatDate,
  formatDuration,
  formatRelative,
  methodLabel,
  shortPath,
  verificationLabel,
} from '@/lib/utils';

function statusTone(status: string): BadgeTone {
  switch (status) {
    case 'verified':
      return 'success';
    case 'failed':
      return 'danger';
    case 'partial':
      return 'warning';
    default:
      return 'neutral';
  }
}

function outcomeTone(outcome: VerificationOutcome): BadgeTone {
  switch (outcome) {
    case 'verified':
      return 'success';
    case 'partial':
      return 'warning';
    case 'failed':
      return 'danger';
    default:
      return 'neutral';
  }
}

function VerificationHistoryDialog({
  target,
  onClose,
}: {
  target: InstalledPackageView | null;
  onClose: () => void;
}) {
  const id = target ? String(target.installation.packageId) : '';
  const history = useQuery({
    queryKey: ['verificationHistory', id],
    queryFn: () => commands.install.verificationHistory(id),
    enabled: Boolean(target),
  });
  if (!target) return null;

  return (
    <Dialog
      open
      onClose={onClose}
      title={`Verification history — ${target.name}`}
      description="Every verification run recorded for this package"
      size="lg"
      footer={
        <Button variant="secondary" onClick={onClose}>
          Close
        </Button>
      }
    >
      {history.isPending ? (
        <LoadingState label="Loading verification runs…" />
      ) : history.isError ? (
        <Alert tone="danger">{errorMessage(history.error)}</Alert>
      ) : history.data.length === 0 ? (
        <EmptyState
          icon={ShieldCheck}
          title="No verification runs yet"
          description="Run Verify on this package to create the first recorded run."
        />
      ) : (
        <ul className="space-y-3">
          {history.data.map((run: VerificationRun) => (
            <li key={run.id} className="rounded-lg border border-border bg-surface-2/40 px-3.5 py-3">
              <div className="flex flex-wrap items-center gap-2">
                <Badge tone={outcomeTone(run.outcome)}>{verificationLabel(run.outcome)}</Badge>
                <span className="text-xs text-muted" title={formatDate(run.runAt)}>
                  {formatDate(run.runAt)}
                </span>
                <span className="ml-auto text-[11px] text-muted">
                  {run.checks.filter((check) => check.passed).length}/{run.checks.length} checks passed
                </span>
              </div>
              {run.checks.length > 0 ? (
                <ul className="mt-2 space-y-1">
                  {run.checks.map((check, index) => (
                    <li key={`${check.name}-${index}`} className="flex items-start gap-2 text-[11px]">
                      {check.passed ? (
                        <CheckCircle2 className="mt-px size-3.5 shrink-0 text-success" aria-hidden="true" />
                      ) : (
                        <XCircle className="mt-px size-3.5 shrink-0 text-danger" aria-hidden="true" />
                      )}
                      <div className="min-w-0">
                        <span className="text-fg">
                          {check.checkType}: {check.name}
                        </span>
                        <span className="ml-1.5 text-muted">{formatDuration(check.durationMs)}</span>
                        {check.evidence ? (
                          <p className="break-all text-muted">{check.evidence}</p>
                        ) : null}
                        {check.error ? <p className="break-all text-danger">{check.error}</p> : null}
                      </div>
                    </li>
                  ))}
                </ul>
              ) : null}
            </li>
          ))}
        </ul>
      )}
    </Dialog>
  );
}

export function InstalledPage() {
  const queryClient = useQueryClient();
  const planner = usePlanInstaller();
  const [uninstallTarget, setUninstallTarget] = useState<InstalledPackageView | null>(null);
  const [historyTarget, setHistoryTarget] = useState<InstalledPackageView | null>(null);

  const installed = useQuery({
    queryKey: queryKeys.installed,
    queryFn: () => commands.installed.list(false),
  });

  const invalidate = () => {
    void queryClient.invalidateQueries({ queryKey: queryKeys.installed });
    void queryClient.invalidateQueries({ queryKey: queryKeys.dashboard });
    void queryClient.invalidateQueries({ queryKey: queryKeys.history });
  };

  const refresh = useMutation({
    mutationFn: () => commands.installed.list(true),
    onSuccess: (data) => {
      queryClient.setQueryData(queryKeys.installed, data);
      void queryClient.invalidateQueries({ queryKey: queryKeys.dashboard });
      toast.success('Re-checked installed packages on the system');
    },
    onError: (error) => toast.error(errorMessage(error)),
  });

  const verify = useMutation({
    mutationFn: (target: InstalledPackageView) =>
      commands.install.verify(String(target.installation.packageId)).then((run) => ({ run, target })),
    onSuccess: ({ run, target }) => {
      const message = `Verification for ${target.name}: ${verificationLabel(run.outcome)}`;
      if (run.outcome === 'verified') toast.success(message);
      else if (run.outcome === 'failed') toast.error(message);
      else toast.warning(message);
      invalidate();
      void queryClient.invalidateQueries({ queryKey: ['verificationHistory'] });
    },
    onError: (error) => toast.error(errorMessage(error)),
  });

  const uninstall = useMutation({
    mutationFn: (target: InstalledPackageView) =>
      commands.install.uninstall(String(target.installation.packageId)).then(() => target),
    onSuccess: (target) => {
      toast.success(`Uninstalled ${target.name}`);
      setUninstallTarget(null);
      invalidate();
    },
    onError: (error) => toast.error(errorMessage(error)),
  });

  if (installed.isPending) return <LoadingState label="Loading installed packages…" />;
  if (installed.isError) {
    return (
      <Alert
        tone="danger"
        title="Could not load installed packages"
        action={
          <Button size="sm" variant="secondary" onClick={() => void installed.refetch()}>
            Retry
          </Button>
        }
      >
        {errorMessage(installed.error)}
      </Alert>
    );
  }

  const views = installed.data;
  const updates = views.filter((view) => view.updateAvailable);

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <p className="text-xs text-muted">
          {views.length} active installation{views.length === 1 ? '' : 's'}
          {views.length > 0
            ? ` · ${views.filter((v) => v.installation.verificationStatus === 'verified').length} verified`
            : ''}
          {updates.length > 0 ? ` · ${updates.length} update${updates.length === 1 ? '' : 's'} available` : ''}
        </p>
        <div className="flex items-center gap-2">
          {updates.length > 0 ? (
            <Button
              size="sm"
              loading={planner.pending}
              onClick={() =>
                planner.review(
                  updates.map((view) => ({
                    packageId: String(view.installation.packageId),
                    version: null,
                  })),
                  'Updates',
                )
              }
            >
              <ArrowUpCircle className="size-4" aria-hidden="true" />
              Review all updates
            </Button>
          ) : null}
          <Button
            size="sm"
            variant="outline"
            loading={refresh.isPending}
            onClick={() => refresh.mutate()}
          >
            <RefreshCw className="size-3.5" aria-hidden="true" />
            Refresh detection
          </Button>
        </div>
      </div>

      {views.length === 0 ? (
        <EmptyState
          icon={PackageIcon}
          title="No packages installed yet"
          description="Browse the catalogue or pick a profile to install your first developer tools."
          action={
            <Link to="/discover">
              <Button>Discover packages</Button>
            </Link>
          }
        />
      ) : (
        <ul className="space-y-3">
          {views.map((view) => {
            const inst = view.installation;
            const id = String(inst.packageId);
            const verifying = verify.isPending && String(verify.variables?.installation.packageId) === id;
            return (
              <li key={inst.id}>
                <Card>
                  <CardContent className="pt-4">
                    <div className="flex flex-wrap items-start justify-between gap-3">
                      <div className="min-w-0 flex-1">
                        <div className="flex flex-wrap items-center gap-2">
                          <h3 className="text-sm font-semibold text-fg">{view.name}</h3>
                          <span className="font-mono text-[11px] text-muted">{id}</span>
                          <Badge tone="neutral">v{inst.version}</Badge>
                          {view.updateAvailable && view.latestVersion ? (
                            <Badge tone="info">
                              <ArrowUpCircle className="size-3" aria-hidden="true" />
                              v{view.latestVersion} available
                            </Badge>
                          ) : null}
                          <Badge tone={statusTone(inst.verificationStatus)}>
                            {inst.verificationStatus === 'verified' ? (
                              <ShieldCheck className="size-3" aria-hidden="true" />
                            ) : null}
                            {verificationLabel(inst.verificationStatus)}
                          </Badge>
                        </div>
                        {view.description ? (
                          <p className="mt-1 line-clamp-2 text-xs text-muted">{view.description}</p>
                        ) : null}
                        <dl className="mt-2.5 flex flex-wrap gap-x-5 gap-y-1 text-[11px] text-muted">
                          <div className="flex gap-1">
                            <dt>Method:</dt>
                            <dd className="text-fg">{methodLabel(inst.method)}</dd>
                          </div>
                          <div className="flex gap-1">
                            <dt>Environment:</dt>
                            <dd className="text-fg">{inst.envStatus}</dd>
                          </div>
                          <div className="flex gap-1">
                            <dt>Installed:</dt>
                            <dd className="text-fg" title={formatDate(inst.installedAt)}>
                              {formatRelative(inst.installedAt)}
                            </dd>
                          </div>
                          {inst.installDir ? (
                            <div className="flex min-w-0 gap-1" title={inst.installDir}>
                              <dt>Location:</dt>
                              <dd className="truncate font-mono text-fg">{shortPath(inst.installDir, 44)}</dd>
                            </div>
                          ) : null}
                        </dl>
                      </div>

                      <div className="flex flex-wrap items-center gap-1.5">
                        {view.updateAvailable ? (
                          <Button
                            size="sm"
                            loading={planner.pending && planner.pendingPackageId === id}
                            onClick={() =>
                              planner.review([{ packageId: id, version: null }], view.name)
                            }
                          >
                            <ArrowUpCircle className="size-3.5" aria-hidden="true" />
                            Update
                          </Button>
                        ) : null}
                        <Button
                          size="sm"
                          variant="secondary"
                          loading={verifying}
                          onClick={() => verify.mutate(view)}
                        >
                          <ShieldCheck className="size-3.5" aria-hidden="true" />
                          Verify
                        </Button>
                        <Button
                          size="icon-sm"
                          variant="ghost"
                          aria-label={`Verification history for ${view.name}`}
                          title="Verification history"
                          onClick={() => setHistoryTarget(view)}
                        >
                          <History className="size-4" />
                        </Button>
                        <Button
                          size="sm"
                          variant="ghost"
                          className="text-danger hover:bg-danger/10 hover:text-danger"
                          onClick={() => setUninstallTarget(view)}
                        >
                          <Trash2 className="size-3.5" aria-hidden="true" />
                          Uninstall
                        </Button>
                      </div>
                    </div>
                  </CardContent>
                </Card>
              </li>
            );
          })}
        </ul>
      )}

      <Dialog
        open={Boolean(uninstallTarget)}
        onClose={() => {
          if (!uninstall.isPending) setUninstallTarget(null);
        }}
        title={uninstallTarget ? `Uninstall ${uninstallTarget.name}?` : 'Uninstall package'}
        description="This removes the package from DevForge's records and cleans up what it manages."
        size="sm"
        footer={
          <>
            <Button
              variant="ghost"
              onClick={() => setUninstallTarget(null)}
              disabled={uninstall.isPending}
            >
              Cancel
            </Button>
            <Button
              variant="danger"
              loading={uninstall.isPending}
              onClick={() => {
                if (uninstallTarget) uninstall.mutate(uninstallTarget);
              }}
            >
              <Trash2 className="size-4" aria-hidden="true" />
              Uninstall
            </Button>
          </>
        }
      >
        {uninstallTarget ? (
          <div className="space-y-3 text-xs leading-relaxed text-muted">
            <p>
              <span className="font-medium text-fg">{uninstallTarget.name}</span> v
              {uninstallTarget.installation.version} was installed via{' '}
              {methodLabel(uninstallTarget.installation.method)}.
            </p>
            <ul className="list-disc space-y-1 pl-5">
              <li>Archive installs: the version directory inside the managed install root is removed and its PATH entries are cleaned up.</li>
              <li>WinGet installs: <span className="font-mono">winget uninstall</span> is run in silent mode.</li>
              <li>The installation remains in the history/audit log, but is no longer active.</li>
            </ul>
            <p className="flex items-start gap-1.5 text-warning">
              <span aria-hidden="true">!</span>
              <span>
                {methodLabel(uninstallTarget.installation.method)} uninstalls may prompt or leave
                files that are currently in use. Close related tools first.
              </span>
            </p>
          </div>
        ) : null}
      </Dialog>

      <VerificationHistoryDialog target={historyTarget} onClose={() => setHistoryTarget(null)} />
    </div>
  );
}
