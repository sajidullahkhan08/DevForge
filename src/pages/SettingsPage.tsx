import { useEffect, useState, type ReactNode } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import {
  Gauge,
  Info,
  Network,
  RotateCcw,
  Save,
  Server,
  Settings2,
  ShieldCheck,
  Sparkles,
} from 'lucide-react';
import { toast } from 'sonner';

import { Alert } from '@/components/ui/Alert';
import { Badge } from '@/components/ui/Badge';
import { Button } from '@/components/ui/Button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/Card';
import { Dialog } from '@/components/ui/Dialog';
import { Field, Input, Select } from '@/components/ui/Input';
import { LoadingState } from '@/components/ui/Spinner';
import { Switch } from '@/components/ui/Switch';
import { queryKeys, useSettings } from '@/hooks/useDevForge';
import { commands } from '@/lib/tauri';
import type { AppConfig, AppConfigPatch, EnvScope, InstallationMethod, PathStrategy, Theme } from '@/lib/types';
import { applyTheme, errorMessage } from '@/lib/utils';

const THEME_OPTIONS: { value: Theme; label: string }[] = [
  { value: 'system', label: 'System default' },
  { value: 'dark', label: 'Dark' },
  { value: 'light', label: 'Light' },
];

const STARTUP_PAGES = [
  { value: 'dashboard', label: 'Dashboard' },
  { value: 'discover', label: 'Discover' },
  { value: 'installed', label: 'Installed Software' },
  { value: 'profiles', label: 'Profiles' },
  { value: 'queue', label: 'Queue' },
];

const METHOD_OPTIONS: { value: InstallationMethod; label: string }[] = [
  { value: 'auto', label: 'Auto (recommended)' },
  { value: 'archive', label: 'Archive download' },
  { value: 'winget', label: 'WinGet (Windows)' },
  { value: 'officialInstaller', label: 'Official Installer' },
];

const SCOPE_OPTIONS: { value: EnvScope; label: string }[] = [
  { value: 'user', label: 'User' },
  { value: 'system', label: 'System (requires admin)' },
];

const STRATEGY_OPTIONS: { value: PathStrategy; label: string }[] = [
  { value: 'append', label: 'Append to end' },
  { value: 'prepend', label: 'Prepend to start' },
];

function ToggleRow({
  label,
  description,
  checked,
  onChange,
}: {
  label: string;
  description: string;
  checked: boolean;
  onChange: (checked: boolean) => void;
}) {
  return (
    <div className="flex items-center justify-between gap-4 py-2">
      <div className="min-w-0">
        <p className="text-xs font-medium text-fg">{label}</p>
        <p className="mt-0.5 text-[11px] leading-relaxed text-muted">{description}</p>
      </div>
      <Switch checked={checked} onCheckedChange={onChange} label={label} />
    </div>
  );
}

function SectionCard({
  icon,
  title,
  description,
  children,
}: {
  icon: ReactNode;
  title: string;
  description: string;
  children: ReactNode;
}) {
  return (
    <Card>
      <CardHeader>
        <div className="flex items-start gap-3">
          <div className="flex size-8 shrink-0 items-center justify-center rounded-lg bg-accent-soft text-accent">
            {icon}
          </div>
          <div>
            <CardTitle>{title}</CardTitle>
            <CardDescription>{description}</CardDescription>
          </div>
        </div>
      </CardHeader>
      <CardContent className="space-y-1">{children}</CardContent>
    </Card>
  );
}

function InfoRow({ label, value }: { label: string; value: string }) {
  return (
    <div className="flex items-start justify-between gap-3 py-1.5">
      <span className="shrink-0 text-xs text-muted">{label}</span>
      <span className="min-w-0 text-right text-xs font-medium break-all text-fg" title={value}>
        {value}
      </span>
    </div>
  );
}

export function SettingsPage() {
  const queryClient = useQueryClient();
  const settings = useSettings();
  const health = useQuery({
    queryKey: ['systemHealth'],
    queryFn: () => commands.systemHealth(),
    staleTime: 30_000,
  });
  const [form, setForm] = useState<AppConfig | null>(null);
  const [confirmReset, setConfirmReset] = useState(false);

  useEffect(() => {
    if (settings.data) setForm(settings.data);
  }, [settings.data]);

  const set = <K extends keyof AppConfig>(key: K, value: AppConfig[K]) => {
    setForm((previous) => (previous ? { ...previous, [key]: value } : previous));
  };

  const applySaved = (updated: AppConfig) => {
    queryClient.setQueryData(queryKeys.settings, updated);
    setForm(updated);
    applyTheme(updated.theme);
    void queryClient.invalidateQueries({ queryKey: queryKeys.dashboard });
    void queryClient.invalidateQueries({ queryKey: ['systemHealth'] });
    void queryClient.invalidateQueries({ queryKey: ['discovery'] });
  };

  const save = useMutation({
    mutationFn: (patch: AppConfigPatch) => commands.settings.update(patch),
    onSuccess: (updated) => {
      applySaved(updated);
      toast.success('Settings saved');
    },
    onError: (error) => toast.error(errorMessage(error)),
  });

  const reset = useMutation({
    mutationFn: () => commands.settings.reset(),
    onSuccess: (updated) => {
      applySaved(updated);
      setConfirmReset(false);
      toast.success('Settings restored to defaults');
    },
    onError: (error) => toast.error(errorMessage(error)),
  });

  if (settings.isPending) return <LoadingState label="Loading settings…" />;
  if (settings.isError) {
    return (
      <Alert
        tone="danger"
        title="Could not load settings"
        action={
          <Button size="sm" variant="secondary" onClick={() => void settings.refetch()}>
            Retry
          </Button>
        }
      >
        {errorMessage(settings.error)}
      </Alert>
    );
  }
  if (!form) return <LoadingState label="Loading settings…" />;

  const dirty = JSON.stringify(form) !== JSON.stringify(settings.data);

  const handleSave = () => {
    const patch: AppConfigPatch = {
      theme: form.theme,
      startupPage: form.startupPage,
      installDir: form.installDir,
      installScope: form.installScope,
      defaultMethod: form.defaultMethod,
      downloadDir: form.downloadDir,
      concurrentDownloads: form.concurrentDownloads,
      autoVerify: form.autoVerify,
      confirmInstall: form.confirmInstall,
      envScope: form.envScope,
      pathStrategy: form.pathStrategy,
      backupBeforeChange: form.backupBeforeChange,
      notifyOnComplete: form.notifyOnComplete,
      notifyOnFailure: form.notifyOnFailure,
      notifyOnUpdates: form.notifyOnUpdates,
      checkUpstreamUpdates: form.checkUpstreamUpdates,
      proxyUrl: form.proxyUrl,
    };
    save.mutate(patch);
  };

  return (
    <div className="space-y-5">
      <div className="grid gap-5 xl:grid-cols-[1.4fr_1fr]">
        <div className="space-y-5">
          <SectionCard
            icon={<Sparkles className="size-4" aria-hidden="true" />}
            title="Appearance"
            description="Theme and the page opened on launch"
          >
            <div className="grid gap-3 pb-2 sm:grid-cols-2">
              <Field label="Theme" htmlFor="settings-theme">
                <Select
                  id="settings-theme"
                  value={form.theme}
                  onChange={(event) => set('theme', event.target.value as Theme)}
                >
                  {THEME_OPTIONS.map((option) => (
                    <option key={option.value} value={option.value}>
                      {option.label}
                    </option>
                  ))}
                </Select>
              </Field>
              <Field label="Startup page" htmlFor="settings-startup">
                <Select
                  id="settings-startup"
                  value={form.startupPage}
                  onChange={(event) => set('startupPage', event.target.value)}
                >
                  {STARTUP_PAGES.map((option) => (
                    <option key={option.value} value={option.value}>
                      {option.label}
                    </option>
                  ))}
                </Select>
              </Field>
            </div>
          </SectionCard>

          <SectionCard
            icon={<Settings2 className="size-4" aria-hidden="true" />}
            title="Installation"
            description="Where packages are installed and which method is preferred"
          >
            <div className="grid gap-3 pb-2 sm:grid-cols-2">
              <Field
                label="Managed install directory"
                htmlFor="settings-install-dir"
                hint="Archive packages are extracted into versioned subfolders here."
              >
                <Input
                  id="settings-install-dir"
                  value={form.installDir}
                  onChange={(event) => set('installDir', event.target.value)}
                  spellCheck={false}
                />
              </Field>
              <Field
                label="Download cache directory"
                htmlFor="settings-download-dir"
                hint="Verified archives are cached here and reused on retry."
              >
                <Input
                  id="settings-download-dir"
                  value={form.downloadDir}
                  onChange={(event) => set('downloadDir', event.target.value)}
                  spellCheck={false}
                />
              </Field>
              <Field label="Default installation method" htmlFor="settings-method">
                <Select
                  id="settings-method"
                  value={form.defaultMethod}
                  onChange={(event) => set('defaultMethod', event.target.value as InstallationMethod)}
                >
                  {METHOD_OPTIONS.map((option) => (
                    <option key={option.value} value={option.value}>
                      {option.label}
                    </option>
                  ))}
                </Select>
              </Field>
              <Field
                label="Concurrent downloads"
                htmlFor="settings-concurrent"
                hint="Number of parallel download workers (1–3)."
              >
                <Input
                  id="settings-concurrent"
                  type="number"
                  min={1}
                  max={3}
                  value={form.concurrentDownloads}
                  onChange={(event) => {
                    const parsed = Number.parseInt(event.target.value, 10);
                    set('concurrentDownloads', Number.isNaN(parsed) ? 1 : Math.min(3, Math.max(1, parsed)));
                  }}
                />
              </Field>
              <Field label="Install scope" htmlFor="settings-install-scope">
                <Select
                  id="settings-install-scope"
                  value={form.installScope}
                  onChange={(event) => set('installScope', event.target.value as EnvScope)}
                >
                  {SCOPE_OPTIONS.map((option) => (
                    <option key={option.value} value={option.value}>
                      {option.label}
                    </option>
                  ))}
                </Select>
              </Field>
            </div>
            <div className="divide-y divide-border border-t border-border">
              <ToggleRow
                label="Verify installations automatically"
                description="Run the package's verification checks after every install and roll back on failure."
                checked={form.autoVerify}
                onChange={(value) => set('autoVerify', value)}
              />
              <ToggleRow
                label="Confirm before installing"
                description="Show the plan review dialog before packages are added to the queue."
                checked={form.confirmInstall}
                onChange={(value) => set('confirmInstall', value)}
              />
            </div>
          </SectionCard>

          <SectionCard
            icon={<ShieldCheck className="size-4" aria-hidden="true" />}
            title="Environment defaults"
            description="Scope and placement used when packages register PATH entries or variables"
          >
            <div className="grid gap-3 py-2 sm:grid-cols-2">
              <Field label="Default environment scope" htmlFor="settings-env-scope">
                <Select
                  id="settings-env-scope"
                  value={form.envScope}
                  onChange={(event) => set('envScope', event.target.value as EnvScope)}
                >
                  {SCOPE_OPTIONS.map((option) => (
                    <option key={option.value} value={option.value}>
                      {option.label}
                    </option>
                  ))}
                </Select>
              </Field>
              <Field label="PATH placement" htmlFor="settings-path-strategy">
                <Select
                  id="settings-path-strategy"
                  value={form.pathStrategy}
                  onChange={(event) => set('pathStrategy', event.target.value as PathStrategy)}
                >
                  {STRATEGY_OPTIONS.map((option) => (
                    <option key={option.value} value={option.value}>
                      {option.label}
                    </option>
                  ))}
                </Select>
              </Field>
            </div>
            <div className="border-t border-border">
              <ToggleRow
                label="Back up environment before changes"
                description="Snapshots are stored so PATH and variable edits can be reverted."
                checked={form.backupBeforeChange}
                onChange={(value) => set('backupBeforeChange', value)}
              />
            </div>
          </SectionCard>

          <SectionCard
            icon={<Network className="size-4" aria-hidden="true" />}
            title="Network"
            description="Proxy used for downloads and update checks"
          >
            <div className="pb-2">
              <Field
                label="Proxy URL"
                htmlFor="settings-proxy"
                hint="Leave empty for direct connections. Examples: http://127.0.0.1:7890 or socks5://host:1080. Changes apply after restarting DevForge."
              >
                <Input
                  id="settings-proxy"
                  value={form.proxyUrl}
                  onChange={(event) => set('proxyUrl', event.target.value)}
                  placeholder="http://127.0.0.1:7890"
                  spellCheck={false}
                />
              </Field>
            </div>
          </SectionCard>

          <SectionCard
            icon={<Gauge className="size-4" aria-hidden="true" />}
            title="Notifications & updates"
            description="Choose which events raise a toast notification"
          >
            <div className="divide-y divide-border">
              <ToggleRow
                label="Notify on successful installs"
                description="Show a toast when a queued item completes."
                checked={form.notifyOnComplete}
                onChange={(value) => set('notifyOnComplete', value)}
              />
              <ToggleRow
                label="Notify on failures"
                description="Show an error toast when an install fails."
                checked={form.notifyOnFailure}
                onChange={(value) => set('notifyOnFailure', value)}
              />
              <ToggleRow
                label="Notify about available updates"
                description="Highlight packages in Installed and on the Dashboard when a newer version exists."
                checked={form.notifyOnUpdates}
                onChange={(value) => set('notifyOnUpdates', value)}
              />
              <ToggleRow
                label="Check upstream for catalogue updates"
                description="Refresh catalogue metadata during discovery refresh."
                checked={form.checkUpstreamUpdates}
                onChange={(value) => set('checkUpstreamUpdates', value)}
              />
            </div>
          </SectionCard>
        </div>

        <div className="space-y-5">
          <Card className="xl:sticky xl:top-0">
            <CardHeader>
              <div>
                <CardTitle>Save changes</CardTitle>
                <CardDescription>
                  {dirty ? 'You have unsaved changes.' : 'All settings are saved.'}
                </CardDescription>
              </div>
              {dirty ? <Badge tone="warning">Unsaved</Badge> : <Badge tone="success">Saved</Badge>}
            </CardHeader>
            <CardContent className="space-y-3">
              <Button className="w-full" loading={save.isPending} disabled={!dirty} onClick={handleSave}>
                <Save className="size-4" aria-hidden="true" />
                Save settings
              </Button>
              <Button
                className="w-full"
                variant="outline"
                disabled={save.isPending}
                onClick={() => setConfirmReset(true)}
              >
                <RotateCcw className="size-4" aria-hidden="true" />
                Reset to defaults
              </Button>
              <p className="text-[11px] leading-relaxed text-muted">
                Saving updates the install engine immediately — new installs use the new install
                directory, environment scope and verification setting. Proxy changes apply on the next
                launch.
              </p>
            </CardContent>
          </Card>

          <Card>
            <CardHeader>
              <div className="flex items-start gap-3">
                <div className="flex size-8 shrink-0 items-center justify-center rounded-lg bg-surface-2 text-muted">
                  <Server className="size-4" aria-hidden="true" />
                </div>
                <div>
                  <CardTitle>System information</CardTitle>
                  <CardDescription>Read-only details about this machine</CardDescription>
                </div>
              </div>
            </CardHeader>
            <CardContent className="divide-y divide-border">
              {health.isPending ? (
                <LoadingState label="Reading system info…" className="py-6" />
              ) : health.isError ? (
                <Alert tone="danger">{errorMessage(health.error)}</Alert>
              ) : health.data ? (
                <>
                  <InfoRow label="Operating system" value={`${health.data.os} ${health.data.osVersion}`} />
                  <InfoRow label="Architecture" value={health.data.arch} />
                  <InfoRow label="Privileges" value={health.data.isAdmin ? 'Administrator' : 'Standard user'} />
                  <InfoRow label="Catalogue" value={`${health.data.cataloguePackages} packages · ${health.data.catalogueProfiles} profiles`} />
                  <InfoRow label="Data directory" value={health.data.dataDir} />
                  <InfoRow label="Install directory" value={health.data.installDir} />
                  <InfoRow label="Database" value={health.data.dbPath} />
                </>
              ) : null}
            </CardContent>
          </Card>

          <Alert tone="info" icon={Info}>
            DevForge keeps all metadata locally in SQLite. No telemetry is collected or sent anywhere.
          </Alert>
        </div>
      </div>

      <Dialog
        open={confirmReset}
        onClose={() => {
          if (!reset.isPending) setConfirmReset(false);
        }}
        title="Reset all settings to defaults?"
        description="Theme, directories, environment defaults, notifications and network settings return to their initial values."
        size="sm"
        footer={
          <>
            <Button variant="ghost" onClick={() => setConfirmReset(false)} disabled={reset.isPending}>
              Cancel
            </Button>
            <Button variant="danger" loading={reset.isPending} onClick={() => reset.mutate()}>
              <RotateCcw className="size-4" aria-hidden="true" />
              Reset settings
            </Button>
          </>
        }
      >
        <p className="text-xs leading-relaxed text-muted">
          Installed packages, the queue, history and environment backups are not affected. The
          managed install and download directories are reset beneath the DevForge data directory.
        </p>
      </Dialog>
    </div>
  );
}
