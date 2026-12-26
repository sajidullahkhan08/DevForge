import { useEffect } from 'react';
import { Outlet, useLocation } from 'react-router-dom';
import { useQueryClient } from '@tanstack/react-query';
import { Toaster, toast } from 'sonner';

import { PlanDialog } from '@/components/install/PlanDialog';
import { Header } from '@/components/layout/Header';
import { Sidebar } from '@/components/layout/Sidebar';
import { queryKeys, useSettings } from '@/hooks/useDevForge';
import { onQueueEvent } from '@/lib/events';
import type { QueueEvent } from '@/lib/types';
import { applyTheme } from '@/lib/utils';
import { useAppStore, useQueueProgressStore } from '@/store/appStore';

/** Keeps the document theme in sync with saved settings. */
function ThemeSync() {
  const { data: settings } = useSettings();
  useEffect(() => {
    applyTheme(settings?.theme ?? 'dark');
  }, [settings?.theme]);

  useEffect(() => {
    if (typeof window === 'undefined' || typeof window.matchMedia !== 'function') return;
    const media = window.matchMedia('(prefers-color-scheme: dark)');
    const listener = () => {
      if ((settings?.theme ?? 'dark') === 'system') applyTheme('system');
    };
    media.addEventListener?.('change', listener);
    return () => media.removeEventListener?.('change', listener);
  }, [settings?.theme]);

  return null;
}

/** Bridges backend queue events into React Query caches and toast notifications. */
function QueueEventBridge() {
  const queryClient = useQueryClient();

  useEffect(() => {
    const unsubscribe = onQueueEvent((event: QueueEvent) => {
      if (event.kind === 'progress') {
        useQueueProgressStore.getState().setEvent(event);
        const terminal =
          event.state.state === 'completed' ||
          event.state.state === 'failed' ||
          event.state.state === 'cancelled';
        if (terminal) {
          const label = event.version ? `${event.packageId} ${event.version}` : event.packageId;
          if (event.state.state === 'completed') {
            toast.success(`Installed ${label}`);
          } else if (event.state.state === 'failed') {
            toast.error(`Install failed for ${label}`, {
              description: event.message ?? undefined,
            });
          } else {
            toast.info(`Cancelled ${label}`);
          }
          window.setTimeout(() => useQueueProgressStore.getState().clearItem(event.itemId), 4000);
          void queryClient.invalidateQueries({ queryKey: queryKeys.queue });
          void queryClient.invalidateQueries({ queryKey: queryKeys.dashboard });
          void queryClient.invalidateQueries({ queryKey: queryKeys.installed });
          void queryClient.invalidateQueries({ queryKey: queryKeys.history });
        }
        return;
      }
      // Snapshot events carry the full queue state.
      queryClient.setQueryData(queryKeys.queue, event.snapshot);
      void queryClient.invalidateQueries({ queryKey: queryKeys.dashboard });
      void queryClient.invalidateQueries({ queryKey: queryKeys.installed });
    });
    return unsubscribe;
  }, [queryClient]);

  return null;
}

export function MainLayout() {
  const location = useLocation();
  const { data: settings } = useSettings();
  const toggleSidebar = useAppStore((state) => state.toggleSidebar);

  // Ctrl/Cmd+B toggles the sidebar (and "/" is handled by the Discover search).
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'b') {
        event.preventDefault();
        toggleSidebar();
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [toggleSidebar]);

  return (
    <div className="flex h-full overflow-hidden bg-bg text-fg">
      <ThemeSync />
      <QueueEventBridge />
      <a
        href="#main-content"
        className="sr-only rounded-lg bg-accent px-3 py-2 text-xs font-medium text-accent-fg focus:not-sr-only focus:absolute focus:top-3 focus:left-3 focus:z-50"
      >
        Skip to main content
      </a>
      <Sidebar />
      <div className="flex min-w-0 flex-1 flex-col">
        <Header />
        <main
          id="main-content"
          tabIndex={-1}
          className="min-h-0 flex-1 overflow-y-auto px-6 py-5 focus:outline-none"
        >
          <div key={location.pathname} className="df-animate-fade mx-auto w-full max-w-[1400px]">
            <Outlet />
          </div>
        </main>
      </div>
      <PlanDialog />
      <Toaster
        position="bottom-right"
        theme={settings?.theme ?? 'dark'}
        richColors
        closeButton
        toastOptions={{ duration: 4000 }}
      />
    </div>
  );
}
