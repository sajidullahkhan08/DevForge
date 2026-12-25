// Shared React Query keys and small hooks.

import { useQuery } from '@tanstack/react-query';

import { commands } from '@/lib/tauri';
import type { PackageDefinition } from '@/lib/types';

export const queryKeys = {
  appInfo: ['appInfo'] as const,
  settings: ['settings'] as const,
  queue: ['queue'] as const,
  dashboard: ['dashboard'] as const,
  installed: ['installed'] as const,
  profiles: ['profiles'] as const,
  history: ['history'] as const,
  envBackups: ['env', 'backups'] as const,
  envPath: (scope: string) => ['env', 'path', scope] as const,
  discovery: (query: string, category: string) => ['discovery', query, category] as const,
  catalogue: ['discovery', '', 'all'] as const,
  package: (id: string) => ['package', id] as const,
  projects: ['projects'] as const,
  projectActivation: (id: string) => ['projects', id, 'activation'] as const,
};

/** Queue snapshot; refreshed on events by the app shell and polled as a safety net. */
export function useQueueSnapshot() {
  return useQuery({
    queryKey: queryKeys.queue,
    queryFn: () => commands.queue.snapshot(),
    refetchInterval: 5000,
  });
}

export function useSettings() {
  return useQuery({
    queryKey: queryKeys.settings,
    queryFn: () => commands.settings.get(),
  });
}

/** Resolve catalogue metadata for a package id (cached). */
export function usePackage(id: string) {
  return useQuery({
    queryKey: queryKeys.package(id),
    queryFn: () => commands.discovery.getPackage(id),
    staleTime: 5 * 60 * 1000,
    enabled: id.length > 0,
  });
}

/** Convenience: name for a package id with graceful fallback to the id. */
export function usePackageName(id: string): string {
  const { data } = usePackage(id);
  return data?.name ?? id;
}

export function usePackageLookup(id: string): PackageDefinition | null {
  const { data } = usePackage(id);
  return data ?? null;
}

/** The whole catalogue (used by pickers such as project version pinning). */
export function useCatalogue() {
  return useQuery({
    queryKey: queryKeys.catalogue,
    queryFn: () => commands.discovery.search('', null),
    staleTime: 5 * 60 * 1000,
  });
}
