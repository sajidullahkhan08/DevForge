import { useEffect, useMemo, useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import {
  AlertTriangle,
  CheckCircle2,
  Copy,
  FolderGit2,
  FolderPlus,
  FolderSearch,
  ListPlus,
  Package as PackageIcon,
  Pin,
  PinOff,
  ScrollText,
  Trash2,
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
import { queryKeys, useCatalogue } from '@/hooks/useDevForge';
import { commands } from '@/lib/tauri';
import type {
  ActivationScript,
  InstalledPackageView,
  ProjectConfig,
  ProjectScanResult,
  ProjectSuggestion,
  ScriptPlatform,
} from '@/lib/types';
import { categoryLabel, cn, errorMessage, formatRelative, shortPath } from '@/lib/utils';
import { useAppStore } from '@/store/appStore';

function pinCandidate(suggestion: ProjectSuggestion): string | null {
  return suggestion.resolvedVersion ?? suggestion.latestVersion;
}

function AddProjectDialog({
  onClose,
  onCreated,
}: {
  onClose: () => void;
  onCreated: (project: ProjectConfig) => void;
}) {
  const queryClient = useQueryClient();
  const [path, setPath] = useState('');
  const [name, setName] = useState('');
  const [scan, setScan] = useState<ProjectScanResult | null>(null);
  const [selectedPins, setSelectedPins] = useState<Record<string, string>>({});

  const scanMutation = useMutation({
    mutationFn: (target: string) => commands.projects.scan(target),
    onSuccess: (result) => {
      setScan(result);
      setName((current) => (current.trim() ? current : result.name));
      const initial: Record<string, string> = {};
      for (const suggestion of result.suggestions) {
        const version = pinCandidate(suggestion);
        if (version) initial[suggestion.packageId] = version;
      }
      setSelectedPins(initial);
    },
    onError: (error) => {
      setScan(null);
      setSelectedPins({});
      toast.error(errorMessage(error));
    },
  });

  const createMutation = useMutation({
    mutationFn: async () => {
      const project = await commands.projects.create(name.trim(), path.trim());
      const failed: string[] = [];
      for (const [packageId, version] of Object.entries(selectedPins)) {
        try {
          await commands.projects.pinVersion(project.id, packageId, version);
        } catch (error) {
          failed.push(`${packageId}: ${errorMessage(error)}`);
        }
      }
      return { project, failed, pinCount: Object.keys(selectedPins).length };
    },
    onSuccess: ({ project, failed, pinCount }) => {
      void queryClient.invalidateQueries({ queryKey: queryKeys.projects });
      void queryClient.invalidateQueries({ queryKey: queryKeys.dashboard });
      void queryClient.invalidateQueries({ queryKey: queryKeys.history });
      if (failed.length > 0) {
        toast.warning(`Added ${project.name}, but some pins could not be applied`, {
          description: failed.join('; '),
        });
      } else if (pinCount > 0) {
        toast.success(`Added ${project.name}`, {
          description: `${pinCount} version pin${pinCount === 1 ? '' : 's'} applied`,
        });
      } else {
        toast.success(`Added ${project.name}`);
      }
      onCreated(project);
    },
    onError: (error) => toast.error(errorMessage(error)),
  });

  const handleScan = () => {
    const target = path.trim();
    if (!target) {
      toast.error('Enter a project folder path first');
      return;
    }
    scanMutation.mutate(target);
  };

  const toggleSuggestion = (suggestion: ProjectSuggestion) => {
    const version = pinCandidate(suggestion);
    if (!version) return;
    setSelectedPins((previous) => {
      const next = { ...previous };
      if (next[suggestion.packageId]) delete next[suggestion.packageId];
      else next[suggestion.packageId] = version;
      return next;
    });
  };

  const canCreate = path.trim().length > 0 && !createMutation.isPending;
  const selectedCount = Object.keys(selectedPins).length;

  return (
    <Dialog
      open
      onClose={() => {
        if (!createMutation.isPending) onClose();
      }}
      title="Add project"
      description="Register a local folder and optionally pin the tool versions it expects."
      size="lg"
      footer={
        <>
          <Button variant="ghost" onClick={onClose} disabled={createMutation.isPending}>
            Cancel
          </Button>
          <Button
            loading={createMutation.isPending}
            disabled={!canCreate}
            onClick={() => createMutation.mutate()}
          >
            <FolderPlus className="size-4" aria-hidden="true" />
            Create project
          </Button>
        </>
      }
    >
      <div className="space-y-4">
        <div className="grid gap-3 sm:grid-cols-[1fr_220px]">
          <Field
            label="Project folder"
            htmlFor="project-path"
            hint="Paste the full path to an existing project directory."
          >
            <div className="flex gap-2">
              <Input
                id="project-path"
                value={path}
                onChange={(event) => setPath(event.target.value)}
                placeholder={'C:\\dev\\my-project'}
                autoComplete="off"
                spellCheck={false}
              />
              <Button
                variant="outline"
                loading={scanMutation.isPending}
                onClick={handleScan}
                title="Inspect the folder for toolchain files"
              >
                <FolderSearch className="size-4" aria-hidden="true" />
                Scan folder
              </Button>
            </div>
          </Field>
          <Field label="Display name" htmlFor="project-name" hint="Defaults to the folder name.">
            <Input
              id="project-name"
              value={name}
              onChange={(event) => setName(event.target.value)}
              placeholder="My project"
              autoComplete="off"
            />
          </Field>
        </div>

        {scan ? (
          <div className="space-y-3 rounded-xl border border-border bg-surface-2/40 p-3.5">
            <div className="flex flex-wrap items-start justify-between gap-2">
              <div className="min-w-0">
                <p className="text-xs font-semibold text-fg">Scan results</p>
                <p className="mt-0.5 font-mono text-[11px] break-all text-muted">{scan.path}</p>
              </div>
              {scan.detectedFiles.length > 0 ? (
                <div className="flex flex-wrap items-center gap-1">
                  {scan.detectedFiles.map((file) => (
                    <Badge key={file} tone="neutral">
                      {file}
                    </Badge>
                  ))}
                </div>
              ) : null}
            </div>

            {scan.suggestions.length === 0 ? (
              <p className="text-xs text-muted">
                No known toolchain files were detected. You can create the project and pin versions
                manually afterwards.
              </p>
            ) : (
              <div>
                <p className="pb-1 text-[11px] font-semibold tracking-wider text-muted uppercase">
                  Suggested pins ({selectedCount} of {scan.suggestions.length} selected)
                </p>
                <ul className="divide-y divide-border rounded-lg border border-border bg-surface">
                  {scan.suggestions.map((suggestion) => {
                    const candidate = pinCandidate(suggestion);
                    const checked = Boolean(selectedPins[suggestion.packageId]);
                    const unmatched =
                      suggestion.requestedVersion !== '' && suggestion.resolvedVersion === null;
                    return (
                      <li key={suggestion.packageId} className="px-3 py-2.5">
                        <label
                          className={cn(
                            'flex items-start gap-2.5',
                            candidate ? 'cursor-pointer' : 'cursor-not-allowed opacity-70',
                          )}
                        >
                          <input
                            type="checkbox"
                            className="mt-0.5 size-4 shrink-0 accent-[var(--color-accent)]"
                            checked={checked}
                            disabled={!candidate}
                            aria-label={`Pin ${suggestion.packageName}`}
                            onChange={() => toggleSuggestion(suggestion)}
                          />
                          <span className="min-w-0 flex-1">
                            <span className="flex flex-wrap items-center gap-2">
                              <span className="text-sm font-medium text-fg">
                                {suggestion.packageName}
                              </span>
                              <span className="font-mono text-[11px] text-muted">
                                {suggestion.packageId}
                              </span>
                              {candidate ? (
                                <Badge tone={checked ? 'accent' : 'neutral'}>v{candidate}</Badge>
                              ) : (
                                <Badge tone="warning">No catalogue version</Badge>
                              )}
                              {suggestion.source ? (
                                <span className="font-mono text-[10px] text-muted">
                                  {suggestion.source}
                                </span>
                              ) : null}
                            </span>
                            <span className="mt-0.5 block text-[11px] leading-relaxed text-muted">
                              {suggestion.reason}
                            </span>
                            {unmatched ? (
                              <span className="mt-0.5 block text-[11px] leading-relaxed text-warning">
                                Requested {suggestion.requestedVersion} is not in the catalogue
                                {suggestion.latestVersion
                                  ? ` — v${suggestion.latestVersion} will be pinned instead`
                                  : ''}
                                .
                              </span>
                            ) : null}
                            {suggestion.requestedVersion && suggestion.resolvedVersion ? (
                              <span className="mt-0.5 block text-[11px] text-success">
                                Matches requested {suggestion.requestedVersion}
                              </span>
                            ) : null}
                          </span>
                        </label>
                      </li>
                    );
                  })}
                </ul>
              </div>
            )}

            {scan.notes.length > 0 ? (
              <Alert tone="info" icon={AlertTriangle} title="Scan notes">
                <ul className="list-disc space-y-0.5 pl-4">
                  {scan.notes.map((note) => (
                    <li key={note}>{note}</li>
                  ))}
                </ul>
              </Alert>
            ) : null}
          </div>
        ) : (
          <p className="text-[11px] leading-relaxed text-muted">
            Tip: use <span className="font-medium text-fg">Scan folder</span> to detect toolchain
            files such as <span className="font-mono">.nvmrc</span>,{' '}
            <span className="font-mono">rust-toolchain.toml</span>,{' '}
            <span className="font-mono">go.mod</span> or{' '}
            <span className="font-mono">pyproject.toml</span> and pin the matching catalogue
            versions automatically.
          </p>
        )}
      </div>
    </Dialog>
  );
}

export function ProjectsPage() {
  const queryClient = useQueryClient();
  const openPlan = useAppStore((state) => state.openPlan);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [addOpen, setAddOpen] = useState(false);
  const [deleteTarget, setDeleteTarget] = useState<ProjectConfig | null>(null);
  const [scriptPlatform, setScriptPlatform] = useState<ScriptPlatform>('windows');
  const [pinPackageId, setPinPackageId] = useState('');
  const [pinVersion, setPinVersion] = useState('');

  const projects = useQuery({
    queryKey: queryKeys.projects,
    queryFn: () => commands.projects.list(),
  });
  const catalogue = useCatalogue();
  const installed = useQuery({
    queryKey: queryKeys.installed,
    queryFn: () => commands.installed.list(false),
  });

  const packages = useMemo(
    () => catalogue.data?.results.map((result) => result.package) ?? [],
    [catalogue.data],
  );
  const packageById = useMemo(
    () => new Map(packages.map((pkg) => [String(pkg.id), pkg])),
    [packages],
  );
  const installedByPackage = useMemo(() => {
    const map = new Map<string, InstalledPackageView>();
    for (const view of installed.data ?? []) {
      map.set(String(view.installation.packageId), view);
    }
    return map;
  }, [installed.data]);

  const list = projects.data ?? [];
  const selected = list.find((project) => project.id === selectedId) ?? list[0];
  const selectedKey = selected?.id ?? '';
  const pinnedEntries = useMemo(
    () =>
      Object.entries(selected?.pinnedVersions ?? {}).sort(([a], [b]) => {
        const nameA = packageById.get(a)?.name ?? a;
        const nameB = packageById.get(b)?.name ?? b;
        return nameA.localeCompare(nameB);
      }),
    [selected, packageById],
  );

  const activation = useQuery({
    queryKey: queryKeys.projectActivation(selectedKey),
    queryFn: () => commands.projects.activationPreview(selectedKey),
    enabled: selectedKey.length > 0,
  });

  useEffect(() => {
    setPinPackageId('');
    setPinVersion('');
  }, [selectedKey]);

  const invalidateProjects = () => {
    void queryClient.invalidateQueries({ queryKey: queryKeys.projects });
  };
  const invalidateSideEffects = () => {
    void queryClient.invalidateQueries({ queryKey: queryKeys.dashboard });
    void queryClient.invalidateQueries({ queryKey: queryKeys.history });
  };

  const pin = useMutation({
    mutationFn: (input: { packageId: string; version: string; label: string }) =>
      commands.projects
        .pinVersion(selectedKey, input.packageId, input.version)
        .then((project) => ({ project, ...input })),
    onSuccess: ({ label, version }) => {
      toast.success(`Pinned ${label} v${version}`);
      invalidateProjects();
    },
    onError: (error) => toast.error(errorMessage(error)),
  });

  const unpin = useMutation({
    mutationFn: (input: { packageId: string; label: string }) =>
      commands.projects
        .unpinVersion(selectedKey, input.packageId)
        .then((project) => ({ project, ...input })),
    onSuccess: ({ label }) => {
      toast.success(`Unpinned ${label}`);
      invalidateProjects();
    },
    onError: (error) => toast.error(errorMessage(error)),
  });

  const plan = useMutation({
    mutationFn: (project: ProjectConfig) => commands.projects.plan(project.id),
    onSuccess: (installationPlan, project) =>
      openPlan(installationPlan, `${project.name} pinned tools`),
    onError: (error) => toast.error(errorMessage(error)),
  });

  const generate = useMutation({
    mutationFn: (project: ProjectConfig) =>
      commands.projects.generateScripts(project.id).then((result) => ({ result, project })),
    onSuccess: ({ result, project }) => {
      queryClient.setQueryData(queryKeys.projectActivation(project.id), result);
      invalidateSideEffects();
      if (result.warnings.length > 0) {
        toast.warning(
          `Activation scripts written with ${result.warnings.length} warning${result.warnings.length === 1 ? '' : 's'}`,
          { description: 'Review the warnings below the script preview.' },
        );
      } else {
        toast.success('Activation scripts written', {
          description: '.devforge/activate.ps1 and .devforge/activate.sh are ready.',
        });
      }
    },
    onError: (error) => toast.error(errorMessage(error)),
  });

  const remove = useMutation({
    mutationFn: (project: ProjectConfig) =>
      commands.projects.delete(project.id).then(() => project),
    onSuccess: (project) => {
      toast.success(`Removed ${project.name}`, {
        description: 'Generated activation scripts were left in the project folder.',
      });
      setDeleteTarget(null);
      setSelectedId(null);
      invalidateProjects();
      invalidateSideEffects();
    },
    onError: (error) => toast.error(errorMessage(error)),
  });

  if (projects.isPending) return <LoadingState label="Loading projects…" />;
  if (projects.isError) {
    return (
      <Alert
        tone="danger"
        title="Could not load projects"
        action={
          <Button size="sm" variant="secondary" onClick={() => void projects.refetch()}>
            Retry
          </Button>
        }
      >
        {errorMessage(projects.error)}
      </Alert>
    );
  }

  if (list.length === 0) {
    return (
      <>
        <EmptyState
          icon={FolderGit2}
          title="No projects yet"
          description="Add a project folder to pin the exact tool versions it needs and generate activation scripts for PowerShell and Bash."
          action={
            <Button onClick={() => setAddOpen(true)}>
              <FolderPlus className="size-4" aria-hidden="true" />
              Add project
            </Button>
          }
        />
        {addOpen ? (
          <AddProjectDialog
            onClose={() => setAddOpen(false)}
            onCreated={(project) => {
              setSelectedId(project.id);
              setAddOpen(false);
            }}
          />
        ) : null}
      </>
    );
  }

  const selectedPackage = packageById.get(pinPackageId);
  const versions = selectedPackage?.versions ?? [];
  const alreadyPinned = selected ? Boolean(selected.pinnedVersions[pinPackageId]) : false;
  const scripts = activation.data?.scripts ?? [];
  const activeScript =
    scripts.find((script) => script.platform === scriptPlatform) ?? scripts[0] ?? null;

  const handlePackageChange = (value: string) => {
    setPinPackageId(value);
    const pkg = packageById.get(value);
    const preferred = pkg?.versions.find((version) => version.isDefault) ?? pkg?.versions[0];
    setPinVersion(preferred?.version ?? '');
  };

  const copyScript = async (script: ActivationScript) => {
    try {
      if (!navigator.clipboard?.writeText) throw new Error('Clipboard is not available');
      await navigator.clipboard.writeText(script.content);
      toast.success(`${script.platform === 'windows' ? 'PowerShell' : 'Bash'} script copied`);
    } catch (error) {
      toast.error(errorMessage(error));
    }
  };

  return (
    <div className="grid gap-5 lg:grid-cols-[300px_1fr]">
      <div className="space-y-2">
        <div className="flex items-center justify-between gap-2 px-1">
          <p className="text-[11px] font-semibold tracking-wider text-muted uppercase">
            Projects ({list.length})
          </p>
          <Button size="sm" onClick={() => setAddOpen(true)}>
            <FolderPlus className="size-3.5" aria-hidden="true" />
            Add project
          </Button>
        </div>
        <ul className="space-y-1.5">
          {list.map((project) => {
            const active = project.id === selected?.id;
            const pinCount = Object.keys(project.pinnedVersions).length;
            return (
              <li key={project.id}>
                <button
                  type="button"
                  onClick={() => setSelectedId(project.id)}
                  aria-current={active ? 'true' : undefined}
                  className={cn(
                    'w-full cursor-pointer rounded-xl border px-3.5 py-3 text-left transition-colors focus-visible:ring-2 focus-visible:ring-accent/60 focus-visible:outline-none',
                    active
                      ? 'border-accent/50 bg-accent-soft'
                      : 'border-border bg-surface hover:bg-surface-2/60',
                  )}
                >
                  <div className="flex items-center justify-between gap-2">
                    <span
                      className={cn(
                        'truncate text-sm font-semibold',
                        active ? 'text-accent' : 'text-fg',
                      )}
                    >
                      {project.name}
                    </span>
                    <Badge tone={pinCount > 0 ? 'accent' : 'neutral'}>
                      {pinCount} pin{pinCount === 1 ? '' : 's'}
                    </Badge>
                  </div>
                  <p
                    className="mt-1 truncate font-mono text-[11px] text-muted"
                    title={project.path}
                  >
                    {shortPath(project.path, 34)}
                  </p>
                  <p className="mt-1 text-[10px] text-muted">
                    Updated {formatRelative(project.updatedAt)}
                  </p>
                </button>
              </li>
            );
          })}
        </ul>
      </div>

      {selected ? (
        <Card className="self-start">
          <CardHeader>
            <div className="flex flex-wrap items-start justify-between gap-3">
              <div className="min-w-0">
                <div className="flex flex-wrap items-center gap-2">
                  <CardTitle className="text-base">{selected.name}</CardTitle>
                  <Badge tone="neutral">
                    {pinnedEntries.length} pin{pinnedEntries.length === 1 ? '' : 's'}
                  </Badge>
                </div>
                <CardDescription className="mt-1 font-mono text-[11px] break-all">
                  {selected.path}
                </CardDescription>
              </div>
              <div className="flex flex-wrap items-center gap-1.5">
                <Button
                  size="sm"
                  loading={plan.isPending && plan.variables?.id === selected.id}
                  disabled={pinnedEntries.length === 0}
                  title={
                    pinnedEntries.length === 0
                      ? 'Pin at least one tool version first'
                      : 'Review an install plan for every pinned tool'
                  }
                  onClick={() => plan.mutate(selected)}
                >
                  <ListPlus className="size-3.5" aria-hidden="true" />
                  Install pinned
                </Button>
                <Button
                  size="sm"
                  variant="secondary"
                  loading={generate.isPending && generate.variables?.id === selected.id}
                  onClick={() => generate.mutate(selected)}
                >
                  <ScrollText className="size-3.5" aria-hidden="true" />
                  Generate scripts
                </Button>
                <Button
                  size="sm"
                  variant="ghost"
                  className="text-danger hover:bg-danger/10 hover:text-danger"
                  onClick={() => setDeleteTarget(selected)}
                >
                  <Trash2 className="size-3.5" aria-hidden="true" />
                  Remove
                </Button>
              </div>
            </div>
          </CardHeader>
          <CardContent className="space-y-5">
            <section aria-labelledby="pinned-heading">
              <h3
                id="pinned-heading"
                className="pb-1 text-[11px] font-semibold tracking-wider text-muted uppercase"
              >
                Pinned versions
              </h3>
              {pinnedEntries.length === 0 ? (
                <p className="rounded-lg border border-dashed border-border px-3.5 py-3 text-xs text-muted">
                  No versions pinned yet. Pick a package and version below, or remove the project
                  and re-add it with <span className="font-medium text-fg">Scan folder</span> to
                  detect toolchain files automatically.
                </p>
              ) : (
                <ul className="divide-y divide-border">
                  {pinnedEntries.map(([packageId, version]) => {
                    const pkg = packageById.get(packageId);
                    const installedView = installedByPackage.get(packageId);
                    const activeVersion = installedView?.installation.version;
                    const matches =
                      activeVersion != null &&
                      activeVersion.replace(/^v/i, '') === version.replace(/^v/i, '');
                    const label = pkg?.name ?? packageId;
                    return (
                      <li key={packageId} className="flex flex-wrap items-center gap-2.5 py-2.5">
                        <div className="flex size-8 shrink-0 items-center justify-center rounded-lg bg-surface-2 text-muted">
                          <PackageIcon className="size-4" aria-hidden="true" />
                        </div>
                        <div className="min-w-0 flex-1">
                          <p className="truncate text-sm font-medium text-fg">
                            {label}
                            <span className="ml-1.5 font-mono text-[11px] font-normal text-muted">
                              {packageId}
                            </span>
                          </p>
                          <p className="truncate text-[11px] text-muted">
                            {pkg ? categoryLabel(pkg.category) : 'Not in the current catalogue'}
                          </p>
                        </div>
                        <Badge tone="accent">v{version}</Badge>
                        {activeVersion == null ? (
                          <Badge tone="neutral">Not installed</Badge>
                        ) : matches ? (
                          <Badge tone="success">
                            <CheckCircle2 className="size-3" aria-hidden="true" />
                            Installed
                          </Badge>
                        ) : (
                          <Badge tone="warning">Active v{activeVersion}</Badge>
                        )}
                        <Button
                          size="icon-sm"
                          variant="ghost"
                          aria-label={`Unpin ${label}`}
                          title="Unpin"
                          loading={
                            unpin.isPending && unpin.variables?.packageId === packageId
                          }
                          onClick={() => unpin.mutate({ packageId, label })}
                        >
                          <PinOff className="size-3.5" />
                        </Button>
                      </li>
                    );
                  })}
                </ul>
              )}

              <div className="mt-3 grid gap-2 rounded-lg border border-border bg-surface-2/40 p-3 sm:grid-cols-[1fr_180px_auto]">
                <Select
                  aria-label="Package to pin"
                  value={pinPackageId}
                  onChange={(event) => handlePackageChange(event.target.value)}
                >
                  <option value="">Select package…</option>
                  {packages.map((pkg) => (
                    <option key={String(pkg.id)} value={String(pkg.id)}>
                      {pkg.name}
                    </option>
                  ))}
                </Select>
                <Select
                  aria-label="Version to pin"
                  value={pinVersion}
                  onChange={(event) => setPinVersion(event.target.value)}
                  disabled={!selectedPackage || versions.length === 0}
                >
                  {!selectedPackage ? <option value="">Version</option> : null}
                  {versions.map((version) => (
                    <option key={version.version} value={version.version}>
                      v{version.version}
                      {version.isDefault ? ' (default)' : ''}
                    </option>
                  ))}
                </Select>
                <Button
                  variant="secondary"
                  loading={pin.isPending}
                  disabled={!pinPackageId || !pinVersion}
                  onClick={() =>
                    pin.mutate({
                      packageId: pinPackageId,
                      version: pinVersion,
                      label: packageById.get(pinPackageId)?.name ?? pinPackageId,
                    })
                  }
                >
                  <Pin className="size-3.5" aria-hidden="true" />
                  {alreadyPinned ? 'Update pin' : 'Pin version'}
                </Button>
              </div>
              {catalogue.isError ? (
                <p className="mt-2 text-[11px] text-danger">
                  Could not load the catalogue for the package picker: {errorMessage(catalogue.error)}
                </p>
              ) : null}
            </section>

            <section aria-labelledby="activation-heading" className="border-t border-border pt-4">
              <div className="flex flex-wrap items-start justify-between gap-2 pb-2">
                <div>
                  <h3
                    id="activation-heading"
                    className="text-[11px] font-semibold tracking-wider text-muted uppercase"
                  >
                    Activation scripts
                  </h3>
                  <p className="mt-1 text-[11px] leading-relaxed text-muted">
                    Scripts are written to <span className="font-mono">.devforge/</span> in the
                    project folder. Source them in a shell to prepend pinned tool directories to
                    PATH and export pinned variables for that session only.
                  </p>
                </div>
              </div>

              {activation.isPending ? (
                <LoadingState label="Rendering activation scripts…" />
              ) : activation.isError ? (
                <Alert tone="danger" title="Could not render activation scripts">
                  {errorMessage(activation.error)}
                </Alert>
              ) : activation.data ? (
                <div className="space-y-3">
                  {activation.data.warnings.length > 0 ? (
                    <Alert
                      tone="warning"
                      icon={AlertTriangle}
                      title="Pins that will not add PATH entries"
                    >
                      <ul className="list-disc space-y-0.5 pl-4">
                        {activation.data.warnings.map((warning) => (
                          <li key={warning}>{warning}</li>
                        ))}
                      </ul>
                    </Alert>
                  ) : null}

                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <Tabs<ScriptPlatform>
                      value={activeScript?.platform ?? scriptPlatform}
                      onChange={setScriptPlatform}
                      ariaLabel="Script platform"
                      options={[
                        { value: 'windows', label: 'PowerShell' },
                        { value: 'unix', label: 'Bash' },
                      ]}
                    />
                    {activeScript ? (
                      <span
                        className="min-w-0 truncate font-mono text-[11px] text-muted"
                        title={activeScript.path}
                      >
                        {shortPath(activeScript.path, 52)}
                      </span>
                    ) : null}
                  </div>

                  {activeScript ? (
                    <div className="overflow-hidden rounded-lg border border-border bg-surface-2/40">
                      <div className="flex flex-wrap items-center justify-between gap-2 border-b border-border px-3 py-1.5">
                        <span className="text-[11px] text-muted">
                          Preview only — use{' '}
                          <span className="font-medium text-fg">Generate scripts</span> to write
                          both files.
                        </span>
                        <Button
                          size="sm"
                          variant="ghost"
                          onClick={() => void copyScript(activeScript)}
                        >
                          <Copy className="size-3.5" aria-hidden="true" />
                          Copy
                        </Button>
                      </div>
                      <pre className="max-h-72 overflow-auto p-3 font-mono text-[11px] leading-relaxed text-fg">
                        {activeScript.content}
                      </pre>
                    </div>
                  ) : null}
                </div>
              ) : null}
            </section>
          </CardContent>
        </Card>
      ) : null}

      {addOpen ? (
        <AddProjectDialog
          onClose={() => setAddOpen(false)}
          onCreated={(project) => {
            setSelectedId(project.id);
            setAddOpen(false);
          }}
        />
      ) : null}

      <Dialog
        open={Boolean(deleteTarget)}
        onClose={() => {
          if (!remove.isPending) setDeleteTarget(null);
        }}
        title={deleteTarget ? `Remove ${deleteTarget.name}?` : 'Remove project'}
        description="This only removes the project record from DevForge."
        size="sm"
        footer={
          <>
            <Button
              variant="ghost"
              onClick={() => setDeleteTarget(null)}
              disabled={remove.isPending}
            >
              Cancel
            </Button>
            <Button
              variant="danger"
              loading={remove.isPending}
              onClick={() => {
                if (deleteTarget) remove.mutate(deleteTarget);
              }}
            >
              <Trash2 className="size-4" aria-hidden="true" />
              Remove project
            </Button>
          </>
        }
      >
        {deleteTarget ? (
          <div className="space-y-2 text-xs leading-relaxed text-muted">
            <p>
              <span className="font-medium text-fg">{deleteTarget.name}</span> will no longer be
              tracked by DevForge. Installed packages are not uninstalled.
            </p>
            <p>
              Files already generated under{' '}
              <span className="font-mono">.devforge/</span> in the project folder are left in
              place — delete them manually if you no longer need them.
            </p>
          </div>
        ) : null}
      </Dialog>
    </div>
  );
}
