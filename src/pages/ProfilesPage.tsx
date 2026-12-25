import { useState } from 'react';
import { useQuery } from '@tanstack/react-query';
import { Layers, ListPlus, Package as PackageIcon } from 'lucide-react';

import { LoadingState } from '@/components/ui/Spinner';
import { Alert } from '@/components/ui/Alert';
import { Badge } from '@/components/ui/Badge';
import { Button } from '@/components/ui/Button';
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/Card';
import { EmptyState } from '@/components/ui/EmptyState';
import { Switch } from '@/components/ui/Switch';
import { queryKeys, usePackage } from '@/hooks/useDevForge';
import { usePlanInstaller } from '@/hooks/usePlanInstaller';
import { commands } from '@/lib/tauri';
import type { ProfileDefinition, ProfilePackage } from '@/lib/types';
import { categoryLabel, cn, errorMessage } from '@/lib/utils';

function ProfilePackageRow({ entry }: { entry: ProfilePackage }) {
  const { data: pkg } = usePackage(String(entry.packageId));
  const latest = pkg?.versions.find((version) => version.isDefault) ?? pkg?.versions[0];
  return (
    <li className="flex items-center gap-3 py-2.5">
      <div className="flex size-8 shrink-0 items-center justify-center rounded-lg bg-surface-2 text-muted">
        <PackageIcon className="size-4" aria-hidden="true" />
      </div>
      <div className="min-w-0 flex-1">
        <p className="truncate text-sm font-medium text-fg">
          {pkg?.name ?? String(entry.packageId)}
          {latest ? <span className="ml-1.5 text-[11px] font-normal text-muted">v{latest.version}</span> : null}
        </p>
        <p className="truncate text-[11px] text-muted">
          <span className="font-mono">{String(entry.packageId)}</span>
          {pkg ? ` · ${categoryLabel(pkg.category)}` : ''}
        </p>
      </div>
      {entry.optional ? <Badge tone="neutral">Optional</Badge> : <Badge tone="accent">Required</Badge>}
    </li>
  );
}

export function ProfilesPage() {
  const profiles = useQuery({
    queryKey: queryKeys.profiles,
    queryFn: () => commands.profiles.list(),
    staleTime: 5 * 60_000,
  });
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [includeOptional, setIncludeOptional] = useState(false);
  const planner = usePlanInstaller();

  if (profiles.isPending) return <LoadingState label="Loading profiles…" />;
  if (profiles.isError) {
    return <Alert tone="danger" title="Could not load profiles">{errorMessage(profiles.error)}</Alert>;
  }

  const list = profiles.data;
  const selected: ProfileDefinition | undefined =
    list.find((profile) => profile.id === selectedId) ?? list[0];

  if (!selected) {
    return (
      <EmptyState
        icon={Layers}
        title="No profiles available"
        description="The catalogue does not contain any profiles yet."
      />
    );
  }

  const optionalCount = selected.packages.filter((entry) => entry.optional).length;
  const selectedPackages = selected.packages.filter((entry) => includeOptional || !entry.optional);

  const handleReview = () => {
    planner.review(
      selectedPackages.map((entry) => ({ packageId: String(entry.packageId), version: null })),
      selected.name,
    );
  };

  return (
    <div className="grid gap-5 lg:grid-cols-[280px_1fr]">
      <div className="space-y-2">
        <p className="px-1 text-[11px] font-semibold tracking-wider text-muted uppercase">
          Curated profiles
        </p>
        <ul className="space-y-1.5">
          {list.map((profile) => {
            const active = profile.id === selected.id;
            return (
              <li key={profile.id}>
                <button
                  type="button"
                  onClick={() => {
                    setSelectedId(profile.id);
                    setIncludeOptional(false);
                  }}
                  aria-current={active ? 'true' : undefined}
                  className={cn(
                    'w-full cursor-pointer rounded-xl border px-3.5 py-3 text-left transition-colors focus-visible:ring-2 focus-visible:ring-accent/60 focus-visible:outline-none',
                    active
                      ? 'border-accent/50 bg-accent-soft'
                      : 'border-border bg-surface hover:bg-surface-2/60',
                  )}
                >
                  <div className="flex items-center justify-between gap-2">
                    <span className={cn('text-sm font-semibold', active ? 'text-accent' : 'text-fg')}>
                      {profile.name}
                    </span>
                    {profile.builtin ? <Badge tone="neutral">Built-in</Badge> : null}
                  </div>
                  <p className="mt-1 line-clamp-2 text-[11px] leading-relaxed text-muted">
                    {profile.description}
                  </p>
                  <p className="mt-1.5 text-[10px] text-muted">
                    {profile.packages.length} package{profile.packages.length === 1 ? '' : 's'}
                  </p>
                </button>
              </li>
            );
          })}
        </ul>
      </div>

      <Card className="self-start">
        <CardHeader>
          <div>
            <div className="flex flex-wrap items-center gap-2">
              <CardTitle className="text-base">{selected.name}</CardTitle>
              {selected.builtin ? <Badge tone="accent">Built-in</Badge> : null}
              {selected.tags.map((tag) => (
                <Badge key={tag} tone="neutral">
                  {tag}
                </Badge>
              ))}
            </div>
            <CardDescription className="mt-1 text-xs">{selected.description}</CardDescription>
          </div>
        </CardHeader>
        <CardContent className="space-y-4">
          {optionalCount > 0 ? (
            <div className="flex items-center justify-between gap-3 rounded-lg border border-border bg-surface-2/40 px-3.5 py-2.5">
              <div>
                <p className="text-xs font-medium text-fg">Include optional packages</p>
                <p className="mt-0.5 text-[11px] text-muted">
                  {optionalCount} optional package{optionalCount === 1 ? '' : 's'} in this profile
                </p>
              </div>
              <Switch
                checked={includeOptional}
                onCheckedChange={setIncludeOptional}
                label="Include optional packages"
              />
            </div>
          ) : null}

          <div>
            <p className="pb-1 text-[11px] font-semibold tracking-wider text-muted uppercase">
              Packages ({selectedPackages.length})
            </p>
            <ul className="divide-y divide-border">
              {selectedPackages.map((entry) => (
                <ProfilePackageRow key={`${entry.packageId}-${entry.optional}`} entry={entry} />
              ))}
            </ul>
          </div>

          <div className="flex flex-wrap items-center justify-between gap-3 border-t border-border pt-4">
            <p className="text-[11px] text-muted">
              You will be able to review dependencies, warnings and environment changes before
              anything is queued.
            </p>
            <Button
              loading={planner.pending}
              disabled={selectedPackages.length === 0}
              onClick={handleReview}
            >
              <ListPlus className="size-4" aria-hidden="true" />
              Review install plan
            </Button>
          </div>
        </CardContent>
      </Card>
    </div>
  );
}
