import { Download, ExternalLink, ShieldAlert } from 'lucide-react';

import { Badge } from '@/components/ui/Badge';
import { Button } from '@/components/ui/Button';
import { Dialog } from '@/components/ui/Dialog';
import type { PackageDefinition } from '@/lib/types';
import { categoryLabel, formatBytes, methodLabel } from '@/lib/utils';

export interface PackageDetailDialogProps {
  pkg: PackageDefinition | null;
  installedVersion?: string | null;
  updateAvailable?: boolean;
  busy?: boolean;
  onClose: () => void;
  onInstall: (pkg: PackageDefinition) => void;
}

function SectionTitle({ children }: { children: string }) {
  return (
    <h4 className="text-[11px] font-semibold tracking-wider text-muted uppercase">{children}</h4>
  );
}

export function PackageDetailDialog({
  pkg,
  installedVersion,
  updateAvailable = false,
  busy = false,
  onClose,
  onInstall,
}: PackageDetailDialogProps) {
  if (!pkg) return null;
  const env = pkg.environment;
  const pathEntries = env?.pathEntries ?? [];
  const variables = env?.variables ?? [];
  const commands = pkg.verification.commands;
  const hasVerification =
    commands.length > 0 ||
    pkg.verification.files.length > 0 ||
    pkg.verification.registryKeys.length > 0 ||
    pkg.verification.services.length > 0;
  const hasDetection =
    pkg.detection.commands.length > 0 ||
    pkg.detection.paths.length > 0 ||
    pkg.detection.registryKeys.length > 0 ||
    pkg.detection.services.length > 0;
  const installed = Boolean(installedVersion);

  return (
    <Dialog
      open
      onClose={onClose}
      title={pkg.name}
      description={`${pkg.id} · ${categoryLabel(pkg.category)} · ${methodLabel(pkg.installationMethod)}`}
      size="lg"
      footer={
        <>
          <Button variant="ghost" onClick={onClose}>
            Close
          </Button>
          <Button loading={busy} onClick={() => onInstall(pkg)}>
            <Download className="size-4" aria-hidden="true" />
            {!installed ? 'Review install plan' : updateAvailable ? 'Review update plan' : 'Review reinstall plan'}
          </Button>
        </>
      }
    >
      <div className="space-y-5">
        <p className="text-sm leading-relaxed text-muted">{pkg.description}</p>

        <div className="flex flex-wrap items-center gap-1.5">
          {installed ? (
            <Badge tone="success">
              {updateAvailable ? `Installed v${installedVersion} · update available` : `Installed v${installedVersion}`}
            </Badge>
          ) : null}
          {pkg.bundled ? <Badge tone="accent">Bundled catalogue</Badge> : null}
          {pkg.requiresAdmin ? (
            <Badge tone="warning">
              <ShieldAlert className="size-3" aria-hidden="true" /> Administrator
            </Badge>
          ) : null}
          {pkg.requiresRestart ? <Badge tone="warning">Restart required</Badge> : null}
          {pkg.architectures.map((arch) => (
            <Badge key={arch} tone="neutral">
              {arch}
            </Badge>
          ))}
          {pkg.platforms.map((os) => (
            <Badge key={os} tone="neutral">
              {os}
            </Badge>
          ))}
        </div>

        {pkg.homepage || pkg.license ? (
          <div className="flex flex-wrap items-center gap-x-4 gap-y-1 text-xs text-muted">
            {pkg.homepage ? (
              <span className="inline-flex items-center gap-1 break-all">
                <ExternalLink className="size-3.5 shrink-0" aria-hidden="true" />
                {pkg.homepage}
              </span>
            ) : null}
            {pkg.license ? <span>License: {pkg.license}</span> : null}
          </div>
        ) : null}

        <section className="space-y-2">
          <SectionTitle>Versions</SectionTitle>
          <ul className="space-y-1.5">
            {pkg.versions.map((version) => (
              <li
                key={version.version}
                className="flex flex-wrap items-center gap-2 rounded-lg border border-border bg-surface-2/40 px-3 py-2 text-xs"
              >
                <span className="font-mono font-medium text-fg">v{version.version}</span>
                {version.isDefault ? <Badge tone="accent">Latest</Badge> : null}
                {version.releaseDate ? <span className="text-muted">{version.releaseDate}</span> : null}
                {version.sizeBytes != null ? (
                  <span className="text-muted">{formatBytes(version.sizeBytes)}</span>
                ) : null}
                <span className="ml-auto text-[11px] text-muted">
                  {version.assets.length > 0
                    ? `${version.assets.length} platform build${version.assets.length === 1 ? '' : 's'}`
                    : version.downloadUrl
                      ? 'Direct download'
                      : 'No download asset'}
                </span>
              </li>
            ))}
          </ul>
        </section>

        {pkg.dependencies.length > 0 ? (
          <section className="space-y-2">
            <SectionTitle>Dependencies</SectionTitle>
            <ul className="space-y-1 text-xs text-muted">
              {pkg.dependencies.map((dep) => (
                <li key={`${dep.packageId}-${dep.kind}`}>
                  <span className="font-mono text-fg">{dep.packageId}</span>{' '}
                  <Badge tone={dep.kind === 'required' ? 'warning' : 'neutral'}>{dep.kind}</Badge>
                  {dep.versionConstraint ? <span> · {dep.versionConstraint}</span> : null}
                  {dep.reason ? <span> — {dep.reason}</span> : null}
                </li>
              ))}
            </ul>
          </section>
        ) : null}

        {env && (pathEntries.length > 0 || variables.length > 0) ? (
          <section className="space-y-2">
            <SectionTitle>Environment changes</SectionTitle>
            <ul className="space-y-1 text-xs text-muted">
              {pathEntries.map((entry) => (
                <li key={entry} className="break-all">
                  PATH += <span className="font-mono text-fg">{entry}</span>
                </li>
              ))}
              {variables.map((variable) => (
                <li key={`${variable.scope}-${variable.name}`} className="break-all">
                  <span className="font-mono text-fg">{variable.name}</span> ={' '}
                  <span>{variable.value}</span>{' '}
                  <span className="text-[11px]">({variable.scope})</span>
                </li>
              ))}
            </ul>
          </section>
        ) : null}

        {hasDetection ? (
          <section className="space-y-2">
            <SectionTitle>Detection hints</SectionTitle>
            <ul className="space-y-1 text-xs text-muted">
              {pkg.detection.commands.map((command) => (
                <li key={command} className="break-all">
                  Run <span className="font-mono text-fg">{command}</span>
                </li>
              ))}
              {pkg.detection.paths.map((path) => (
                <li key={path} className="break-all">
                  Path <span className="font-mono text-fg">{path}</span>
                </li>
              ))}
              {pkg.detection.registryKeys.map((key) => (
                <li key={key} className="break-all">
                  Registry <span className="font-mono text-fg">{key}</span>
                </li>
              ))}
              {pkg.detection.services.map((service) => (
                <li key={service} className="break-all">
                  Service <span className="font-mono text-fg">{service}</span>
                </li>
              ))}
            </ul>
          </section>
        ) : null}

        {hasVerification ? (
          <section className="space-y-2">
            <SectionTitle>Verification</SectionTitle>
            <ul className="space-y-1 text-xs text-muted">
              {commands.map((cmd) => (
                <li key={`${cmd.command}-${cmd.args.join(' ')}`} className="break-all">
                  <span className="font-mono text-fg">
                    {cmd.command} {cmd.args.join(' ')}
                  </span>
                  {cmd.expectedOutput ? <span> → expects “{cmd.expectedOutput}”</span> : null}
                </li>
              ))}
              {pkg.verification.files.map((file) => (
                <li key={file} className="break-all">
                  File exists: <span className="font-mono text-fg">{file}</span>
                </li>
              ))}
              {pkg.verification.registryKeys.map((key) => (
                <li key={key} className="break-all">
                  Registry key: <span className="font-mono text-fg">{key}</span>
                </li>
              ))}
              {pkg.verification.services.map((service) => (
                <li key={service} className="break-all">
                  Service running: <span className="font-mono text-fg">{service}</span>
                </li>
              ))}
            </ul>
          </section>
        ) : null}
      </div>
    </Dialog>
  );
}
