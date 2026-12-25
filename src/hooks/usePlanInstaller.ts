import { useMutation } from '@tanstack/react-query';
import { toast } from 'sonner';

import { commands } from '@/lib/tauri';
import type { InstallRequest } from '@/lib/types';
import { errorMessage } from '@/lib/utils';
import { useAppStore } from '@/store/appStore';

/**
 * Plans one or more install requests and opens the shared Plan Review dialog.
 * Used by Discover, Profiles, Installed (updates) and Dashboard (update all).
 */
export function usePlanInstaller() {
  const openPlan = useAppStore((state) => state.openPlan);
  const mutation = useMutation({
    mutationFn: (input: { requests: InstallRequest[]; title?: string }) =>
      commands.install.plan(input.requests),
    onSuccess: (plan, input) => openPlan(plan, input.title),
    onError: (error) => toast.error(errorMessage(error)),
  });

  return {
    review: (requests: InstallRequest[], title?: string) => mutation.mutate({ requests, title }),
    pending: mutation.isPending,
    pendingPackageId: mutation.isPending
      ? (mutation.variables?.requests[0]?.packageId ?? null)
      : null,
  };
}
