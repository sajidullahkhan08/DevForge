import { useEffect, useRef, useState } from 'react';
import { keepPreviousData, useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useNavigate } from 'react-router-dom';
import { PackageSearch, RefreshCw, Search, X } from 'lucide-react';
import { toast } from 'sonner';

import { Alert } from '@/components/ui/Alert';
import { Badge } from '@/components/ui/Badge';
import { Button } from '@/components/ui/Button';
import { EmptyState } from '@/components/ui/EmptyState';
import { Input, Select } from '@/components/ui/Input';
import { PackageCard, PackageCardSkeleton } from '@/components/packages/PackageCard';
import { PackageDetailDialog } from '@/components/packages/PackageDetailDialog';
import { queryKeys, useSettings } from '@/hooks/useDevForge';
import { usePlanInstaller } from '@/hooks/usePlanInstaller';
import { commands } from '@/lib/tauri';
import { PACKAGE_CATEGORIES, type DiscoveryResult, type PackageCategory, type PackageDefinition } from '@/lib/types';
import { errorMessage } from '@/lib/utils';

type CategoryFilter = 'all' | PackageCategory;

export function DiscoverPage() {
  const queryClient = useQueryClient();
  const navigate = useNavigate();
  const searchRef = useRef<HTMLInputElement>(null);
  const [query, setQuery] = useState('');
  const [category, setCategory] = useState<CategoryFilter>('all');
  const [selected, setSelected] = useState<PackageDefinition | null>(null);
  const { data: settings } = useSettings();
  const planner = usePlanInstaller();

  const search = useQuery({
    queryKey: queryKeys.discovery(query, category),
    queryFn: () => commands.discovery.search(query, category === 'all' ? null : category),
    placeholderData: keepPreviousData,
    staleTime: 30_000,
  });

  const installed = useQuery({
    queryKey: queryKeys.installed,
    queryFn: () => commands.installed.list(false),
    staleTime: 15_000,
  });
  const installedMap = new Map(
    (installed.data ?? []).map((view) => [
      String(view.installation.packageId),
      { version: view.installation.version, updateAvailable: view.updateAvailable },
    ]),
  );

  const refresh = useMutation({
    mutationFn: () => commands.discovery.refresh(),
    onSuccess: (result) => {
      toast.success(
        `Catalogue refreshed: ${result.packagesLoaded} packages and ${result.profilesLoaded} profiles in ${result.durationMs} ms`,
      );
      void queryClient.invalidateQueries({ queryKey: ['discovery'] });
      void queryClient.invalidateQueries({ queryKey: queryKeys.installed });
      void queryClient.invalidateQueries({ queryKey: queryKeys.dashboard });
    },
    onError: (error) => toast.error(errorMessage(error)),
  });

  const quickInstall = useMutation({
    mutationFn: (input: { id: string; name: string }) => commands.install.package(input.id, null),
    onSuccess: (dispatch, input) => {
      const count = dispatch.items.length;
      toast.success(
        count === 0
          ? `${input.name} is already in the install queue`
          : `${input.name} added to the install queue`,
      );
      void queryClient.invalidateQueries({ queryKey: queryKeys.queue });
      void queryClient.invalidateQueries({ queryKey: queryKeys.dashboard });
      if (count > 0) navigate('/queue');
    },
    onError: (error) => toast.error(errorMessage(error)),
  });

  // Focus search with "/" for keyboard-first navigation.
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key !== '/' || event.ctrlKey || event.metaKey || event.altKey) return;
      const target = event.target as HTMLElement | null;
      const tag = target?.tagName?.toLowerCase();
      if (tag === 'input' || tag === 'textarea' || tag === 'select' || target?.isContentEditable) return;
      event.preventDefault();
      searchRef.current?.focus();
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, []);

  const handleInstall = (pkg: PackageDefinition, name = pkg.name) => {
    if (settings && settings.confirmInstall === false) {
      quickInstall.mutate({ id: String(pkg.id), name });
    } else {
      planner.review([{ packageId: String(pkg.id), version: null }], name);
    }
  };

  const handleResultInstall = (result: DiscoveryResult) => {
    handleInstall(result.package, result.package.name);
  };

  const busyFor = (pkgId: string): boolean =>
    (planner.pending && planner.pendingPackageId === pkgId) ||
    (quickInstall.isPending && quickInstall.variables?.id === pkgId);

  const results = search.data?.results ?? [];
  const hasFilters = query.trim().length > 0 || category !== 'all';

  return (
    <div className="space-y-5">
      <div className="flex flex-wrap items-center gap-2.5">
        <div className="relative min-w-64 flex-1">
          <Search
            className="pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2 text-muted"
            aria-hidden="true"
          />
          <Input
            ref={searchRef}
            type="search"
            value={query}
            onChange={(event) => setQuery(event.target.value)}
            placeholder="Search packages, tools, aliases… (press /)"
            aria-label="Search packages"
            className="pr-9 pl-9"
          />
          {query ? (
            <button
              type="button"
              aria-label="Clear search"
              onClick={() => {
                setQuery('');
                searchRef.current?.focus();
              }}
              className="absolute top-1/2 right-2.5 -translate-y-1/2 cursor-pointer rounded p-0.5 text-muted hover:text-fg"
            >
              <X className="size-4" />
            </button>
          ) : null}
        </div>
        <Select
          aria-label="Filter by category"
          value={category}
          onChange={(event) => setCategory(event.target.value as CategoryFilter)}
          className="w-44"
        >
          <option value="all">All categories</option>
          {PACKAGE_CATEGORIES.map((option) => (
            <option key={option.value} value={option.value}>
              {option.label}
            </option>
          ))}
        </Select>
        <Button variant="outline" loading={refresh.isPending} onClick={() => refresh.mutate()}>
          <RefreshCw className="size-4" aria-hidden="true" />
          Refresh catalogue
        </Button>
      </div>

      <div className="flex items-center justify-between gap-3 text-xs text-muted">
        <span aria-live="polite">
          {search.isPending
            ? 'Searching…'
            : `${search.data?.total ?? 0} package${(search.data?.total ?? 0) === 1 ? '' : 's'}${query.trim() ? ` matching “${query.trim()}”` : ''}`}
        </span>
        <div className="flex items-center gap-2">
          {search.data?.cached ? <Badge tone="neutral">Cached</Badge> : null}
          {search.data ? <span>{search.data.tookMs} ms</span> : null}
        </div>
      </div>

      {search.isError ? (
        <Alert
          tone="danger"
          title="Search failed"
          action={
            <Button size="sm" variant="secondary" onClick={() => void search.refetch()}>
              Retry
            </Button>
          }
        >
          {errorMessage(search.error)}
        </Alert>
      ) : null}

      {search.isPending ? (
        <div className="grid gap-4 md:grid-cols-2 2xl:grid-cols-3">
          {Array.from({ length: 6 }).map((_, index) => (
            <PackageCardSkeleton key={index} />
          ))}
        </div>
      ) : results.length === 0 && !search.isError ? (
        <EmptyState
          icon={PackageSearch}
          title="No packages found"
          description={
            hasFilters
              ? 'Try a different search term or clear the category filter.'
              : 'The catalogue is empty. Refresh it to reload the bundled packages.'
          }
          action={
            hasFilters ? (
              <Button
                variant="secondary"
                size="sm"
                onClick={() => {
                  setQuery('');
                  setCategory('all');
                }}
              >
                Clear filters
              </Button>
            ) : undefined
          }
        />
      ) : (
        <div className="grid gap-4 md:grid-cols-2 2xl:grid-cols-3">
          {results.map((result) => {
            const id = String(result.package.id);
            const info = installedMap.get(id);
            return (
              <PackageCard
                key={id}
                result={result}
                installedVersion={info?.version ?? null}
                updateAvailable={info?.updateAvailable ?? false}
                busy={busyFor(id)}
                onInstall={() => handleResultInstall(result)}
                onDetails={() => setSelected(result.package)}
              />
            );
          })}
        </div>
      )}

      <p className="text-[11px] text-muted">
        Tip: packages are installed with verified checksums whenever the upstream release publishes
        one. Archive installs are kept inside your managed install directory.
      </p>

      <PackageDetailDialog
        pkg={selected}
        installedVersion={selected ? (installedMap.get(String(selected.id))?.version ?? null) : null}
        updateAvailable={selected ? (installedMap.get(String(selected.id))?.updateAvailable ?? false) : false}
        busy={selected ? busyFor(String(selected.id)) : false}
        onClose={() => setSelected(null)}
        onInstall={(pkg) => {
          setSelected(null);
          handleInstall(pkg, pkg.name);
        }}
      />
    </div>
  );
}
