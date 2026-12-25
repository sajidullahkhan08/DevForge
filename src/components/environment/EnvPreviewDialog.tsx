import { CheckCircle2, MinusCircle, Pencil, PlusCircle } from 'lucide-react';

import { Badge, type BadgeTone } from '@/components/ui/Badge';
import { Button } from '@/components/ui/Button';
import { Dialog } from '@/components/ui/Dialog';
import type { ChangeType, EnvPreview } from '@/lib/types';
import { describeMutation, scopeLabel } from '@/lib/utils';

export interface PendingEnvAction {
  title: string;
  mutations: import('@/lib/types').EnvMutation[];
  preview: EnvPreview;
}

const changeTone: Record<ChangeType, BadgeTone> = {
  added: 'success',
  modified: 'info',
  removed: 'danger',
  unchanged: 'neutral',
};

const changeIcon: Record<ChangeType, typeof PlusCircle> = {
  added: PlusCircle,
  modified: Pencil,
  removed: MinusCircle,
  unchanged: CheckCircle2,
};

export interface EnvPreviewDialogProps {
  action: PendingEnvAction | null;
  onClose: () => void;
  onApply: () => void;
  applying?: boolean;
}

export function EnvPreviewDialog({ action, onClose, onApply, applying = false }: EnvPreviewDialogProps) {
  if (!action) return null;
  const { preview } = action;
  const hasChanges = preview.changes.length > 0;

  return (
    <Dialog
      open
      onClose={() => {
        if (!applying) onClose();
      }}
      title={action.title}
      description={
        hasChanges
          ? `${preview.changes.length} change${preview.changes.length === 1 ? '' : 's'} will be applied. Review before continuing.`
          : 'No environment changes are required.'
      }
      size="lg"
      footer={
        <>
          <Button variant="ghost" onClick={onClose} disabled={applying}>
            Cancel
          </Button>
          {hasChanges ? (
            <Button onClick={onApply} loading={applying}>
              Apply changes
            </Button>
          ) : (
            <Button variant="secondary" onClick={onClose}>
              Close
            </Button>
          )}
        </>
      }
    >
      <div className="space-y-4">
        <div className="rounded-lg border border-border bg-surface-2/40 px-3.5 py-3">
          <p className="text-[11px] font-semibold tracking-wider text-muted uppercase">Requested</p>
          <ul className="mt-1 space-y-1 text-xs text-fg">
            {action.mutations.map((mutation, index) => (
              <li key={index} className="break-all">
                • {describeMutation(mutation)}
              </li>
            ))}
          </ul>
        </div>

        {hasChanges ? (
          <ul className="space-y-2">
            {preview.changes.map((change, index) => {
              const Icon = changeIcon[change.changeType];
              return (
                <li
                  key={`${change.name}-${index}`}
                  className="rounded-lg border border-border bg-surface px-3.5 py-3"
                >
                  <div className="flex flex-wrap items-center gap-2">
                    <Icon className="size-4 text-muted" aria-hidden="true" />
                    <span className="font-mono text-xs font-semibold text-fg">{change.name}</span>
                    <Badge tone={changeTone[change.changeType]}>{change.changeType}</Badge>
                    <Badge tone="neutral">{scopeLabel(change.scope)}</Badge>
                  </div>
                  <div className="mt-2 space-y-1 text-[11px] leading-relaxed">
                    {change.oldValue != null && change.oldValue !== '' ? (
                      <p className="break-all text-danger">
                        <span className="font-semibold">Before:</span> {change.oldValue}
                      </p>
                    ) : (
                      <p className="text-muted">Before: (not set)</p>
                    )}
                    {change.newValue != null && change.newValue !== '' ? (
                      <p className="break-all text-success">
                        <span className="font-semibold">After:</span> {change.newValue}
                      </p>
                    ) : (
                      <p className="text-muted">After: (removed)</p>
                    )}
                  </div>
                </li>
              );
            })}
          </ul>
        ) : (
          <div className="flex items-start gap-2 rounded-lg border border-success/30 bg-success/10 px-3.5 py-3 text-xs text-success">
            <CheckCircle2 className="mt-0.5 size-4 shrink-0" aria-hidden="true" />
            <div>
              <p className="font-semibold">Already satisfied</p>
              <p className="mt-0.5 opacity-90">
                The environment already matches what was requested, so nothing will be written.
              </p>
            </div>
          </div>
        )}
      </div>
    </Dialog>
  );
}
