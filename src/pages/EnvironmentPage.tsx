import { useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import {
  FolderPlus,
  Info,
  Plus,
  RefreshCw,
  RotateCcw,
  Search,
  Trash2,
  Undo2,
} from 'lucide-react';
import { toast } from 'sonner';

import { Alert } from '@/components/ui/Alert';
import { Badge } from '@/components/ui/Badge';
import { Button } from '@/components/ui/Button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/Card';
import { Dialog } from '@/components/ui/Dialog';
import { EmptyState } from '@/components/ui/EmptyState';
import { Field, Input, Select } from '@/components/ui/Input';
import { LoadingState } from '@/components/ui/Spinner';
import { Tabs } from '@/components/ui/Tabs';
import { EnvPreviewDialog, type PendingEnvAction } from '@/components/environment/EnvPreviewDialog';
import { queryKeys } from '@/hooks/useDevForge';
import { commands } from '@/lib/tauri';
import type { EnvBackupInfo, EnvMutation, EnvScope, PathStrategy } from '@/lib/types';
import {
  errorMessage,
  formatDate,
  formatRelative,
  scopeLabel,
  shortId,
} from '@/lib/utils';

const textareaClasses =
  'w-full rounded-lg border border-border bg-surface px-3 py-2 text-xs text-fg placeholder:text-muted/60 transition-shadow focus:border-accent/60 focus:ring-2 focus:ring-accent/40 focus:outline-none';

export function EnvironmentPage() {
  const queryClient = useQueryClient();
  const [scope, setScope] = useState<EnvScope>('user');
  const [pathInput, setPathInput] = useState('');
  const [strategy, setStrategy] = useState<PathStrategy>('append');
  const [varName, setVarName] = useState('');
  const [varValue, setVarValue] = useState('');
  const [lookup, setLookup] = useState<{ name: string; value: string | null } | null>(null);
  const [pending, setPending] = useState<PendingEnvAction | null>(null);
  const [revertTarget, setRevertTarget] = useState<EnvBackupInfo | null>(null);

  const pathQuery = useQuery({
    queryKey: queryKeys.envPath(scope),
    queryFn: () => commands.environment.getPath(scope),
  });
  const backupsQuery = useQuery({
    queryKey: queryKeys.envBackups,
    queryFn: () => commands.environment.listBackups(),
  });

  const invalidate = () => {
    void queryClient.invalidateQueries({ queryKey: ['env'] });
    void queryClient.invalidateQueries({ queryKey: queryKeys.history });
    void queryClient.invalidateQueries({ queryKey: queryKeys.installed });
    void queryClient.invalidateQueries({ queryKey: queryKeys.dashboard });
  };

  const preview = useMutation({
    mutationFn: async (input: { title: string; mutations: EnvMutation[] }) => ({
      ...input,
      preview: await commands.environment.preview(input.mutations),
    }),
    onSuccess: (data) =>
      setPending({ title: data.title, mutations: data.mutations, preview: data.preview }),
    onError: (error) => toast.error(errorMessage(error)),
  });

  const apply = useMutation({
    mutationFn: (action: PendingEnvAction) => commands.environment.apply(action.mutations),
    onSuccess: (result, action) => {
      setPending(null);
      if (result.changes.length === 0) {
        toast.info('No changes were needed');
      } else {
        toast.success(
          `Applied ${result.changes.length} environment change${result.changes.length === 1 ? '' : 's'}`,
        );
      }
      if (action.mutations.some((mutation) => mutation.type === 'addPath')) setPathInput('');
      invalidate();
    },
    onError: (error) => toast.error(errorMessage(error)),
  });

  const revert = useMutation({
    mutationFn: (backup: EnvBackupInfo) => commands.environment.revert(backup.id),
    onSuccess: (_result, backup) => {
      toast.success(`Restored environment backup ${shortId(backup.id)}`);
      setRevertTarget(null);
      invalidate();
    },
    onError: (error) => toast.error(errorMessage(error)),
  });

  const lookupVar = useMutation({
    mutationFn: (name: string) => commands.environment.getVariable(scope, name),
    onSuccess: (value, name) => setLookup({ name, value }),
    onError: (error) => toast.error(errorMessage(error)),
  });

  const requestPreview = (title: string, mutations: EnvMutation[]) =>
    preview.mutate({ title, mutations });

  const handleAddPath = () => {
    const entries = pathInput
      .split(/\r?\n/)
      .map((entry) => entry.trim())
      .filter((entry) => entry.length > 0);
    if (entries.length === 0) {
      toast.error('Enter at least one directory to add to PATH');
      return;
    }
    requestPreview(`Add to PATH (${scopeLabel(scope)})`, [
      { type: 'addPath', scope, entries, strategy },
    ]);
  };

  const handleSetVariable = () => {
    const name = varName.trim();
    if (!name) {
      toast.error('Enter a variable name');
      return;
    }
    requestPreview(`Set variable ${name} (${scopeLabel(scope)})`, [
      { type: 'setVariable', scope, name, value: varValue },
    ]);
  };

  const handleRemoveVariable = () => {
    const name = varName.trim();
    if (!name) {
      toast.error('Enter a variable name to remove');
      return;
    }
    requestPreview(`Remove variable ${name} (${scopeLabel(scope)})`, [
      { type: 'removeVariable', scope, name },
    ]);
  };

  const handleLookup = () => {
    const name = varName.trim();
    if (!name) {
      toast.error('Enter a variable name to look up');
      return;
    }
    lookupVar.mutate(name);
  };

  const pathEntries = pathQuery.data ?? [];
  const backups = backupsQuery.data ?? [];

  return (
    <div className="space-y-5">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <Tabs
          ariaLabel="Environment scope"
          value={scope}
          onChange={setScope}
          options={[
            { value: 'user', label: 'User environment' },
            { value: 'system', label: 'System environment' },
          ]}
        />
        <Button
          size="sm"
          variant="outline"
          loading={pathQuery.isFetching || backupsQuery.isFetching}
          onClick={() => {
            void pathQuery.refetch();
            void backupsQuery.refetch();
          }}
        >
          <RefreshCw className="size-3.5" aria-hidden="true" />
          Refresh
        </Button>
      </div>

      <Alert tone="info" icon={Info}>
        Every change is previewed first and applied with an automatic backup. Paths are written to
        the {scopeLabel(scope).toLowerCase()} scope and take effect in new terminals immediately after
        apply. Backups can be reverted from this page.
      </Alert>

      <div className="grid gap-5 xl:grid-cols-[1.25fr_1fr]">
        <div className="space-y-5">
          <Card>
            <CardHeader>
              <div>
                <CardTitle>PATH entries — {scopeLabel(scope)}</CardTitle>
                <CardDescription>
                  {pathEntries.length} entr{pathEntries.length === 1 ? 'y' : 'ies'} currently on PATH
                </CardDescription>
              </div>
              {pathEntries.length > 1 ? (
                <Button
                  size="sm"
                  variant="outline"
                  loading={preview.isPending}
                  onClick={() =>
                    requestPreview(`Remove duplicate PATH entries (${scopeLabel(scope)})`, [
                      { type: 'dedupePath', scope },
                    ])
                  }
                >
                  <Trash2 className="size-3.5" aria-hidden="true" />
                  Dedupe
                </Button>
              ) : null}
            </CardHeader>
            <CardContent className="space-y-4">
              {pathQuery.isPending ? (
                <LoadingState label="Reading PATH…" className="py-8" />
              ) : pathQuery.isError ? (
                <Alert tone="danger">{errorMessage(pathQuery.error)}</Alert>
              ) : pathEntries.length === 0 ? (
                <EmptyState
                  icon={FolderPlus}
                  title="PATH is empty"
                  description={`No PATH entries were found for the ${scopeLabel(scope).toLowerCase()} scope.`}
                />
              ) : (
                <ol className="max-h-72 space-y-1.5 overflow-y-auto pr-1">
                  {pathEntries.map((entry, index) => (
                    <li
                      key={`${entry}-${index}`}
                      className="group flex items-center gap-2 rounded-lg border border-border bg-surface-2/40 py-1.5 pr-1.5 pl-3"
                    >
                      <span className="w-5 shrink-0 text-right text-[10px] text-muted">
                        {index + 1}
                      </span>
                      <span className="min-w-0 flex-1 font-mono text-[11px] break-all text-fg">
                        {entry}
                      </span>
                      <Button
                        size="icon-sm"
                        variant="ghost"
                        aria-label={`Remove ${entry} from PATH`}
                        title="Remove from PATH"
                        onClick={() =>
                          requestPreview(`Remove from PATH (${scopeLabel(scope)})`, [
                            { type: 'removePath', scope, entries: [entry] },
                          ])
                        }
                      >
                        <Trash2 className="size-3.5" />
                      </Button>
                    </li>
                  ))}
                </ol>
              )}

              <div className="space-y-2 rounded-lg border border-border bg-surface-2/30 p-3">
                <Field
                  label="Add directories to PATH"
                  htmlFor="env-path-input"
                  hint="One directory per line. Directories that already exist are skipped automatically."
                >
                  <textarea
                    id="env-path-input"
                    rows={2}
                    value={pathInput}
                    onChange={(event) => setPathInput(event.target.value)}
                    placeholder={'C:\\Tools\\bin\nC:\\Users\\me\\.local\\bin'}
                    className={textareaClasses}
                  />
                </Field>
                <div className="flex flex-wrap items-end gap-2">
                  <Field label="Placement" htmlFor="env-path-strategy" className="w-40">
                    <Select
                      id="env-path-strategy"
                      value={strategy}
                      onChange={(event) => setStrategy(event.target.value as PathStrategy)}
                    >
                      <option value="append">Append to end</option>
                      <option value="prepend">Prepend to start</option>
                    </Select>
                  </Field>
                  <Button
                    className="ml-auto"
                    loading={preview.isPending}
                    onClick={handleAddPath}
                  >
                    <Plus className="size-4" aria-hidden="true" />
                    Preview add
                  </Button>
                </div>
              </div>
            </CardContent>
          </Card>

          <Card>
            <CardHeader>
              <div>
                <CardTitle>Variables — {scopeLabel(scope)}</CardTitle>
                <CardDescription>
                  Look up, set or remove a {scopeLabel(scope).toLowerCase()} environment variable
                </CardDescription>
              </div>
            </CardHeader>
            <CardContent className="space-y-3">
              <div className="grid gap-3 sm:grid-cols-2">
                <Field label="Variable name" htmlFor="env-var-name">
                  <Input
                    id="env-var-name"
                    value={varName}
                    onChange={(event) => {
                      setVarName(event.target.value);
                      setLookup(null);
                    }}
                    placeholder="e.g. GOPATH"
                    spellCheck={false}
                    autoComplete="off"
                  />
                </Field>
                <Field label="Value" htmlFor="env-var-value">
                  <Input
                    id="env-var-value"
                    value={varValue}
                    onChange={(event) => setVarValue(event.target.value)}
                    placeholder="e.g. C:\Users\me\go"
                    spellCheck={false}
                    autoComplete="off"
                  />
                </Field>
              </div>
              <div className="flex flex-wrap items-center gap-2">
                <Button
                  variant="secondary"
                  size="sm"
                  loading={lookupVar.isPending}
                  onClick={handleLookup}
                >
                  <Search className="size-3.5" aria-hidden="true" />
                  Look up
                </Button>
                <Button size="sm" loading={preview.isPending} onClick={handleSetVariable}>
                  <Plus className="size-3.5" aria-hidden="true" />
                  Preview set
                </Button>
                <Button
                  size="sm"
                  variant="ghost"
                  className="text-danger hover:bg-danger/10 hover:text-danger"
                  onClick={handleRemoveVariable}
                >
                  <Trash2 className="size-3.5" aria-hidden="true" />
                  Preview remove
                </Button>
              </div>
              {lookup ? (
                <div className="rounded-lg border border-border bg-surface-2/40 px-3.5 py-2.5 text-xs">
                  <span className="font-mono font-medium text-fg">{lookup.name}</span> ={' '}
                  {lookup.value != null ? (
                    <span className="font-mono break-all text-fg">{lookup.value}</span>
                  ) : (
                    <span className="text-muted">(not set in {scopeLabel(scope).toLowerCase()} scope)</span>
                  )}
                </div>
              ) : null}
            </CardContent>
          </Card>
        </div>

        <div className="space-y-5">
          <Card>
            <CardHeader>
              <div>
                <CardTitle>Environment backups</CardTitle>
                <CardDescription>
                  Snapshots created before each applied change · newest first
                </CardDescription>
              </div>
              <Badge tone="neutral">{backups.length}</Badge>
            </CardHeader>
            <CardContent>
              {backupsQuery.isPending ? (
                <LoadingState label="Loading backups…" className="py-8" />
              ) : backupsQuery.isError ? (
                <Alert tone="danger">{errorMessage(backupsQuery.error)}</Alert>
              ) : backups.length === 0 ? (
                <EmptyState
                  icon={RotateCcw}
                  title="No backups yet"
                  description="A backup is made automatically whenever DevForge applies an environment change."
                />
              ) : (
                <ul className="space-y-2">
                  {backups.map((backup) => (
                    <li
                      key={backup.id}
                      className="rounded-lg border border-border bg-surface-2/40 px-3.5 py-2.5"
                    >
                      <div className="flex items-center gap-2">
                        <span className="font-mono text-xs font-medium text-fg">
                          {shortId(backup.id)}
                        </span>
                        <Badge tone="neutral">{scopeLabel(backup.scope)}</Badge>
                        <span
                          className="ml-auto text-[10px] text-muted"
                          title={formatDate(backup.createdAt)}
                        >
                          {formatRelative(backup.createdAt)}
                        </span>
                      </div>
                      {backup.description ? (
                        <p className="mt-1 text-[11px] text-muted">{backup.description}</p>
                      ) : null}
                      <div className="mt-2 flex justify-end">
                        <Button
                          size="sm"
                          variant="outline"
                          onClick={() => setRevertTarget(backup)}
                        >
                          <Undo2 className="size-3.5" aria-hidden="true" />
                          Revert
                        </Button>
                      </div>
                    </li>
                  ))}
                </ul>
              )}
            </CardContent>
          </Card>

          <Card>
            <CardHeader>
              <CardTitle>How it works</CardTitle>
            </CardHeader>
            <CardContent className="space-y-2 text-[11px] leading-relaxed text-muted">
              <p>
                <span className="font-medium text-fg">Preview first.</span> Values are shown as
                before/after before anything is written to the registry or shell profile.
              </p>
              <p>
                <span className="font-medium text-fg">Backups.</span> Each apply stores a backup of
                the affected keys. Reverting restores them to the pre-change state.
              </p>
              <p>
                <span className="font-medium text-fg">Detection.</span> After applying changes,
                DevForge re-checks installed tools so newly available commands are recognised.
              </p>
            </CardContent>
          </Card>
        </div>
      </div>

      <EnvPreviewDialog
        action={pending}
        onClose={() => setPending(null)}
        onApply={() => {
          if (pending) apply.mutate(pending);
        }}
        applying={apply.isPending}
      />

      <Dialog
        open={Boolean(revertTarget)}
        onClose={() => {
          if (!revert.isPending) setRevertTarget(null);
        }}
        title="Revert environment backup?"
        description={
          revertTarget
            ? `Restores ${scopeLabel(revertTarget.scope).toLowerCase()} environment values saved at ${formatDate(revertTarget.createdAt)}.`
            : undefined
        }
        size="sm"
        footer={
          <>
            <Button
              variant="ghost"
              onClick={() => setRevertTarget(null)}
              disabled={revert.isPending}
            >
              Cancel
            </Button>
            <Button
              variant="danger"
              loading={revert.isPending}
              onClick={() => {
                if (revertTarget) revert.mutate(revertTarget);
              }}
            >
              <Undo2 className="size-4" aria-hidden="true" />
              Revert backup
            </Button>
          </>
        }
      >
        <p className="text-xs leading-relaxed text-muted">
          Newer changes made after this backup will be replaced by the backup's values. The backup
          entry is consumed after a successful revert.
        </p>
      </Dialog>
    </div>
  );
}
