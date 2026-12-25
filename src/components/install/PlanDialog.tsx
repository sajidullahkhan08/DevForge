import { useMutation, useQueryClient } from '@tanstack/react-query';
import { AlertTriangle, ArrowRight, CheckCircle2, Download, Info, Package, ShieldAlert } from 'lucide-react';
import { useNavigate } from 'react-router-dom';
import { toast } from 'sonner';

import { Badge, type BadgeTone } from '@/components/ui/Badge';
import { Button } from '@/components/ui/Button';
import { Dialog } from '@/components/ui/Dialog';
import { queryKeys } from '@/hooks/useDevForge';
import { commands } from '@/lib/tauri';
import type { PlanAction, PlanStep } from '@/lib/types';
import { cn, errorMessage, formatBytes, methodLabel } from '@/lib/utils';
import { useAppStore } from '@/store/appStore';

const actionTone: Record<PlanAction, BadgeTone> = {
  install: 'accent',
  update: 'info',
  reinstall: 'warning',
  skip: 'neutral',
};

const actionLabel: Record<PlanAction, string> = {
  install: 'Install',
  update: 'Update',
  reinstall: 'Reinstall',
  skip: 'Up to date',
};

function StepRow({ step }: { step: PlanStep }) {
  const skipped = step.action === 'skip';
  return (
    <li
      className={cn(
        'rounded-lg border border-border bg-surface-2/40 px-3.5 py-3',
        skipped && 'opacity-65',
      )}
    >
      <div className="flex flex-wrap items-center gap-2">
        <span className="flex size-5 shrink-0 items-center justify-center rounded-full bg-surface-2 text-[10px] font-semibold text-muted">
          {step.order}
        </span>
        <span className="text-sm font-semibold text-fg">{step.name}</span>
        {step.version ? <span className="text-xs text-muted">v{step.version}</span> : null}
        <Badge tone={actionTone[step.action]}>{actionLabel[step.action]}</Badge>
        {step.isDependency ? (
          <Badge tone="neutral">
            {step.dependencyKind === 'optional' ? 'Optional dependency' : 'Dependency'}
          </Badge>
        ) : null}
        <span className="ml-auto text-[11px] text-muted">{methodLabel(step.method)}</span>
      </div>

      {step.alreadyInstalledVersion && step.action !== 'install' ? (
        <p className="mt-1.5 text-[11px] text-muted">
          Currently installed: v{step.alreadyInstalledVersion}
          {step.action === 'skip' ? ' — nothing to do' : ''}
        </p>
      ) : null}
      {step.reason ? <p className="mt-1.5 text-xs text-muted">{step.reason}</p> : null}

      {step.requiresAdmin || step.requiresRestart || step.estimatedSizeBytes != null ? (
        <div className="mt-2 flex flex-wrap items-center gap-1.5">
          {step.requiresAdmin ? (
            <Badge tone="warning">
              <ShieldAlert className="size-3" aria-hidden="true" /> Needs administrator
            </Badge>
          ) : null}
          {step.requiresRestart ? <Badge tone="warning">Restart required</Badge> : null}
          {step.estimatedSizeBytes != null ? (
            <Badge tone="neutral">
              <Download className="size-3" aria-hidden="true" /> ~{formatBytes(step.estimatedSizeBytes)}
            </Badge>
          ) : null}
        </div>
      ) : null}

      {step.environmentChanges.length > 0 ? (
        <div className="mt-2">
          <p className="text-[11px] font-medium text-fg">Environment changes</p>
          <ul className="mt-0.5 space-y-0.5 text-[11px] text-muted">
            {step.environmentChanges.map((change) => (
              <li key={change} className="break-all">
                • {change}
              </li>
            ))}
          </ul>
        </div>
      ) : null}

      {step.verificationChecks.length > 0 ? (
        <div className="mt-2">
          <p className="text-[11px] font-medium text-fg">Verification checks</p>
          <ul className="mt-0.5 space-y-0.5 text-[11px] text-muted">
            {step.verificationChecks.map((check) => (
              <li key={check} className="break-all">
                • {check}
              </li>
            ))}
          </ul>
        </div>
      ) : null}

      {step.warnings.length > 0 ? (
        <ul className="mt-2 space-y-1">
          {step.warnings.map((warning) => (
            <li key={warning} className="flex items-start gap-1.5 text-[11px] text-warning">
              <AlertTriangle className="mt-px size-3 shrink-0" aria-hidden="true" />
              <span>{warning}</span>
            </li>
          ))}
        </ul>
      ) : null}
    </li>
  );
}

export function PlanDialog() {
  const plan = useAppStore((state) => state.pendingPlan);
  const title = useAppStore((state) => state.pendingPlanTitle);
  const closePlan = useAppStore((state) => state.closePlan);
  const navigate = useNavigate();
  const queryClient = useQueryClient();

  const execute = useMutation({
    mutationFn: (current: NonNullable<typeof plan>) => commands.install.execute(current),
    onSuccess: (items) => {
      toast.success(
        items.length === 0
          ? 'Already queued — nothing new to add'
          : `${items.length} package${items.length === 1 ? '' : 's'} added to the install queue`,
      );
      void queryClient.invalidateQueries({ queryKey: queryKeys.queue });
      void queryClient.invalidateQueries({ queryKey: queryKeys.dashboard });
      closePlan();
      navigate('/queue');
    },
    onError: (error) => toast.error(errorMessage(error)),
  });

  if (!plan) return null;

  const executable = plan.steps.filter((step) => step.action !== 'skip');
  const hasErrors = plan.errors.length > 0;
  const canQueue = !hasErrors && executable.length > 0 && !execute.isPending;
  const requiresAdmin = plan.requiresAdmin || executable.some((step) => step.requiresAdmin);
  const requiresRestart = plan.requiresRestart || executable.some((step) => step.requiresRestart);
  const warnings = Array.from(new Set([...plan.warnings, ...plan.steps.flatMap((s) => s.warnings)]));

  const handleExecute = () => {
    if (!canQueue) return;
    execute.mutate(plan);
  };

  return (
    <Dialog
      open
      onClose={() => {
        if (!execute.isPending) closePlan();
      }}
      title={title ? `Review plan — ${title}` : 'Review installation plan'}
      description={`${plan.steps.length} package${plan.steps.length === 1 ? '' : 's'} planned · ${executable.length} to install or update${plan.totalEstimatedSizeBytes > 0 ? ` · ~${formatBytes(plan.totalEstimatedSizeBytes)} download` : ''}`}
      size="lg"
      footer={
        <>
          <Button variant="ghost" onClick={closePlan} disabled={execute.isPending}>
            Cancel
          </Button>
          {executable.length > 0 ? (
            <Button onClick={handleExecute} disabled={!canQueue} loading={execute.isPending}>
              <Download className="size-4" aria-hidden="true" />
              Add {executable.length} to queue
            </Button>
          ) : (
            <Button variant="secondary" onClick={closePlan}>
              Close
            </Button>
          )}
        </>
      }
    >
      <div className="space-y-4">
        {hasErrors ? (
          <div
            role="alert"
            className="rounded-lg border border-danger/30 bg-danger/10 px-3.5 py-3 text-xs text-danger"
          >
            <p className="flex items-center gap-1.5 font-semibold">
              <AlertTriangle className="size-4" aria-hidden="true" />
              This plan cannot be executed
            </p>
            <ul className="mt-1 space-y-1">
              {plan.errors.map((error) => (
                <li key={error}>• {error}</li>
              ))}
            </ul>
          </div>
        ) : null}

        {executable.length === 0 && !hasErrors ? (
          <div className="flex items-start gap-2 rounded-lg border border-success/30 bg-success/10 px-3.5 py-3 text-xs text-success">
            <CheckCircle2 className="mt-0.5 size-4 shrink-0" aria-hidden="true" />
            <div>
              <p className="font-semibold">Everything is already installed</p>
              <p className="mt-0.5 opacity-90">
                The requested packages are present at the requested version. Nothing will be queued.
              </p>
            </div>
          </div>
        ) : null}

        {warnings.length > 0 ? (
          <div className="rounded-lg border border-warning/30 bg-warning/10 px-3.5 py-3 text-xs text-warning">
            <p className="flex items-center gap-1.5 font-semibold">
              <AlertTriangle className="size-4" aria-hidden="true" />
              Warnings
            </p>
            <ul className="mt-1 space-y-1">
              {warnings.map((warning) => (
                <li key={warning}>• {warning}</li>
              ))}
            </ul>
          </div>
        ) : null}

        {requiresAdmin || requiresRestart ? (
          <div className="flex flex-wrap gap-2">
            {requiresAdmin ? (
              <Badge tone="warning">
                <ShieldAlert className="size-3" aria-hidden="true" /> Administrator privileges required
              </Badge>
            ) : null}
            {requiresRestart ? <Badge tone="warning">Restart required afterwards</Badge> : null}
          </div>
        ) : null}

        {plan.steps.length > 0 ? (
          <ol className="space-y-2">
            {plan.steps.map((step) => (
              <StepRow key={`${step.order}-${step.packageId}`} step={step} />
            ))}
          </ol>
        ) : (
          <p className="flex items-center gap-2 text-xs text-muted">
            <Info className="size-4" aria-hidden="true" /> No packages were selected.
          </p>
        )}

        {plan.diskFreeBytes != null ? (
          <p className="flex items-center gap-1.5 text-[11px] text-muted">
            <Package className="size-3.5" aria-hidden="true" />
            Free disk space at install root: {formatBytes(plan.diskFreeBytes)}
            {executable.length > 0 ? (
              <>
                <ArrowRight className="size-3" aria-hidden="true" />
                {formatBytes(plan.totalEstimatedSizeBytes)} estimated download
              </>
            ) : null}
          </p>
        ) : null}

        <p className="text-[11px] text-muted">
          Packages are installed one at a time by the queue worker. You can watch progress and
          cancel at any time from the Queue page.
        </p>
      </div>
    </Dialog>
  );
}
