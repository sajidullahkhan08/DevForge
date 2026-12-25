import { create } from 'zustand';

import type { InstallProgressEvent, InstallationPlan } from '@/lib/types';

interface AppStore {
  sidebarCollapsed: boolean;
  toggleSidebar: () => void;
  setSidebarCollapsed: (collapsed: boolean) => void;
  pendingPlan: InstallationPlan | null;
  pendingPlanTitle: string | null;
  openPlan: (plan: InstallationPlan, title?: string) => void;
  closePlan: () => void;
}

export const useAppStore = create<AppStore>((set) => ({
  sidebarCollapsed: false,
  toggleSidebar: () => set((state) => ({ sidebarCollapsed: !state.sidebarCollapsed })),
  setSidebarCollapsed: (collapsed) => set({ sidebarCollapsed: collapsed }),
  pendingPlan: null,
  pendingPlanTitle: null,
  openPlan: (plan, title) => set({ pendingPlan: plan, pendingPlanTitle: title ?? null }),
  closePlan: () => set({ pendingPlan: null, pendingPlanTitle: null }),
}));

interface QueueProgressState {
  /** Latest progress event per queue item id. */
  events: Record<string, InstallProgressEvent>;
  setEvent: (event: InstallProgressEvent) => void;
  clearItem: (itemId: string) => void;
  clearAll: () => void;
}

export const useQueueProgressStore = create<QueueProgressState>((set) => ({
  events: {},
  setEvent: (event) =>
    set((state) => ({ events: { ...state.events, [event.itemId]: event } })),
  clearItem: (itemId) =>
    set((state) => {
      const next = { ...state.events };
      delete next[itemId];
      return { events: next };
    }),
  clearAll: () => set({ events: {} }),
}));
