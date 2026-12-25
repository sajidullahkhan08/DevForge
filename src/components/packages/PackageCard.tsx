import { CheckCircle2, Download, Info, RefreshCw, ShieldAlert } from 'lucide-react';

import { Badge } from '@/components/ui/Badge';
import { Button } from '@/components/ui/Button';
import { Card } from '@/components/ui/Card';
import type { DiscoveryResult } from '@/lib/types';
import { categoryLabel, cn, formatBytes, methodLabel, shortId } from '@/lib/utils';

export interface PackageCardProps {
  result: DiscoveryResult;
  installedVersion?: string | null;
  updateAvailable?: boolean;
  busy?: boolean;
  onInstall: () => void;
  onDetails: () => void;
}

export function PackageCard({
  result,
  installedVersion,
  updateAvailable = false,
  busy = false,
  onInstall,
  onDetails,
}: PackageCardProps) {
  const { package: pkg, versions } = result;
  const defaultVersion = versions.find((v) => v.isDefault) ?? versions[0];
  const installed = Boolean(installedVersion);
  const installLabel = !installed ? 'Install' : updateAvailable ? 'Update' : 'Reinstall';

  return (
    <Card className="flex flex-col transition-colors hover:border-accent/40">
      <div className="flex items-start gap-3 px-4 pt-4">
        <div className="flex size-10 shrink-0 items-center justify-center rounded-lg bg-accent-soft text-sm font-bold text-accent">
          {pkg.name.slice(0, 2).toUpperCase()}
        </div>
        <div className="min-w-0 flex-1">
          <div className="flex items-center gap-2">
            <h3 className="truncate text-sm font-semibold text-fg">{pkg.name}</h3>
            {installed ? (
              <Badge tone="success">
                <CheckCircle2 className="size-3" aria-hidden="true" />
                {updateAvailable ? `v${installedVersion}` : 'Installed'}
              </Badge>
            ) : null}
          </div>
          <p className="mt-0.5 flex flex-wrap items-center gap-x-1.5 text-[11px] text-muted">
            <span className="font-mono">{pkg.id}</span>
            {defaultVersion ? <span>· v{defaultVersion.version}</span> : null}
            <span>· {categoryLabel(pkg.category)}</span>
          </p>
        </div>
        <Badge tone="neutral">{methodLabel(pkg.installationMethod)}</Badge>
      </div>

      <div className="flex-1 px-4 pt-2.5">
        <p className="line-clamp-2 text-xs leading-relaxed text-muted">{pkg.description}</p>
        {pkg.tags.length > 0 ? (
          <div className="mt-2.5 flex flex-wrap gap-1">
            {pkg.tags.slice(0, 4).map((tag) => (
              <span
                key={tag}
                className="rounded bg-surface-2 px-1.5 py-0.5 text-[10px] text-muted"
              >
                {tag}
              </span>
            ))}
          </div>
        ) : null}
      </div>

      <div className="mt-3 flex items-center justify-between gap-2 border-t border-border px-4 py-2.5">
        <div className="flex min-w-0 items-center gap-1.5 text-[11px] text-muted">
          {defaultVersion?.sizeBytes != null ? (
            <span>{formatBytes(defaultVersion.sizeBytes)}</span>
          ) : (
            <span className="truncate">Size published upstream</span>
          )}
          {pkg.requiresAdmin ? (
            <span title="Requires administrator privileges" className="text-warning">
              <ShieldAlert className="size-3.5" aria-hidden="true" />
            </span>
          ) : null}
        </div>
        <div className="flex items-center gap-1.5">
          <Button variant="ghost" size="icon-sm" onClick={onDetails} aria-label={`Details for ${pkg.name}`}>
            <Info className="size-4" />
          </Button>
          <Button
            size="sm"
            variant={updateAvailable ? 'primary' : installed ? 'secondary' : 'primary'}
            loading={busy}
            onClick={onInstall}
          >
            {updateAvailable ? (
              <RefreshCw className="size-3.5" aria-hidden="true" />
            ) : (
              <Download className="size-3.5" aria-hidden="true" />
            )}
            {installLabel}
          </Button>
        </div>
      </div>
    </Card>
  );
}

export function PackageCardSkeleton() {
  return (
    <Card className={cn('flex h-44 animate-pulse flex-col p-4')}>
      <div className="flex gap-3">
        <div className="size-10 rounded-lg bg-surface-2" />
        <div className="flex-1 space-y-2">
          <div className="h-3.5 w-1/2 rounded bg-surface-2" />
          <div className="h-2.5 w-2/3 rounded bg-surface-2" />
        </div>
      </div>
      <div className="mt-4 space-y-2">
        <div className="h-2.5 w-full rounded bg-surface-2" />
        <div className="h-2.5 w-4/5 rounded bg-surface-2" />
      </div>
    </Card>
  );
}

export function versionSummary(version: { version: string; sizeBytes?: number | null }): string {
  return version.sizeBytes != null
    ? `v${version.version} · ${formatBytes(version.sizeBytes)}`
    : `v${version.version}`;
}

export function shortPackageId(id: string): string {
  return shortId(id, 8);
}
