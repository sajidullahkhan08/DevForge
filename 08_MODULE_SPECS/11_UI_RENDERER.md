# Module Spec: UI Renderer

## Overview

The UI Renderer is the React-based frontend that communicates with the Rust backend via Tauri commands.

## Requirements

- React 19 + TypeScript
- Tauri command integration
- React Query for data fetching
- Zustand for UI state
- Tailwind CSS for styling
- Radix UI for components
- Dark/light theme support
- Responsive design (min 1024x768)
- Keyboard navigation
- Accessibility (WCAG 2.1 AA)

## Design

### Architecture

```
┌─────────────────────────────────────────┐
│  React Components                       │
│  ├── Pages (Dashboard, Discover, etc.)   │
│  ├── Components (PackageCard, etc.)     │
│  └── Hooks (usePackages, useInstall)    │
├─────────────────────────────────────────┤
│  State Management                       │
│  ├── Zustand (UI state)                 │
│  └── React Query (server state)         │
├─────────────────────────────────────────┤
│  Tauri Bridge                           │
│  └── invoke() calls to Rust backend     │
└─────────────────────────────────────────┘
```

### Tauri Command Wrapper

```typescript
// lib/tauri.ts
import { invoke } from '@tauri-apps/api/core';

export const commands = {
    discovery: {
        search: (query: string) =>
            invoke<DiscoverySearchResponse>('discovery_search', { query }),
        refresh: () =>
            invoke<DiscoveryRefreshResult>('discovery_refresh'),
        getPackage: (id: string) =>
            invoke<PackageDefinition | null>('discovery_get_package', { id }),
    },
    install: {
        plan: (requests: InstallRequest[]) =>
            invoke<InstallationPlan>('install_plan', { requests }),
        execute: (planId: string) =>
            invoke<InstallResult>('install_execute', { planId }),
        cancel: (itemId: string) =>
            invoke<void>('install_cancel', { itemId }),
        retry: (itemId: string) =>
            invoke<void>('install_retry', { itemId }),
    },
    detection: {
        detect: (packageId: string) =>
            invoke<DetectionResult>('detection_detect', { packageId }),
        detectAll: () =>
            invoke<DetectionResult[]>('detection_detect_all'),
    },
    environment: {
        preview: (mutations: EnvMutation[]) =>
            invoke<EnvPreview>('environment_preview', { mutations }),
        apply: (mutations: EnvMutation[]) =>
            invoke<EnvPreview>('environment_apply', { mutations }),
        getPath: (scope: EnvScope) =>
            invoke<string[]>('environment_get_path', { scope }),
    },
    settings: {
        get: () => invoke<AppSettings>('settings_get'),
        update: (patch: Partial<AppSettings>) =>
            invoke<AppSettings>('settings_update', { patch }),
    },
};
```

### React Query Integration

```typescript
// hooks/useDiscovery.ts
import { useQuery } from '@tanstack/react-query';
import { commands } from '../lib/tauri';

export function useDiscoverySearch(query: string) {
    return useQuery({
        queryKey: ['discovery', 'search', query],
        queryFn: () => commands.discovery.search(query),
        enabled: query.length >= 2,
        staleTime: 5 * 60 * 1000, // 5 minutes
    });
}

export function useDiscoveryRefresh() {
    const queryClient = useQueryClient();
    return useMutation({
        mutationFn: () => commands.discovery.refresh(),
        onSuccess: () => {
            queryClient.invalidateQueries({ queryKey: ['discovery'] });
        },
    });
}
```

### Zustand Store

```typescript
// store/appStore.ts
import { create } from 'zustand';

interface AppStore {
    theme: 'dark' | 'light' | 'system';
    currentPage: string;
    sidebarCollapsed: boolean;
    setTheme: (theme: AppStore['theme']) => void;
    setCurrentPage: (page: string) => void;
    toggleSidebar: () => void;
}

export const useAppStore = create<AppStore>((set) => ({
    theme: 'system',
    currentPage: 'dashboard',
    sidebarCollapsed: false,
    setTheme: (theme) => set({ theme }),
    setCurrentPage: (page) => set({ currentPage: page }),
    toggleSidebar: () => set((s) => ({ sidebarCollapsed: !s.sidebarCollapsed })),
}));
```

### Page Structure

```
src/pages/
├── Dashboard.tsx
├── Discover.tsx
├── InstalledSoftware.tsx
├── Queue.tsx
├── EnvironmentVariables.tsx
├── VersionManager.tsx
├── History.tsx
├── Settings.tsx
├── Projects.tsx
└── Profiles.tsx
```

### Component Structure

```
src/components/
├── ui/                    # Radix-based primitives
│   ├── Button.tsx
│   ├── Card.tsx
│   ├── Dialog.tsx
│   ├── Input.tsx
│   └── ...
├── layout/
│   ├── Sidebar.tsx
│   ├── Header.tsx
│   └── MainLayout.tsx
├── packages/
│   ├── PackageCard.tsx
│   ├── PackageList.tsx
│   └── PackageDetail.tsx
├── install/
│   ├── InstallProgress.tsx
│   ├── QueueItem.tsx
│   └── PlanReview.tsx
└── environment/
    ├── PathEditor.tsx
    ├── VariableEditor.tsx
    └── EnvPreview.tsx
```

## Implementation Notes

### Original Reference
- `../src/` - Original React frontend
- `../src/pages/` - Original pages
- `../src/components/` - Original components

### Key Improvements
1. Tauri commands instead of Electron IPC
2. React Query for server state (no manual fetching)
3. Zustand for UI state (simpler than Redux)
4. Tailwind CSS (same as original)
5. Better type safety (shared types from Rust)

### Cross-Platform Considerations
- Use Tauri's platform detection
- Conditional rendering for platform-specific features
- Responsive design for different screen sizes

## Status

- [x] Project setup
- [x] Tauri bridge (health-check command `app_info`)
- [ ] React Query setup
- [ ] Zustand store
- [ ] Layout components
- [ ] Dashboard page
- [ ] Discover page
- [ ] Installed Software page
- [ ] Queue page
- [ ] Environment page
- [ ] Settings page
- [ ] Dark/light theme
- [ ] Keyboard navigation
- [ ] Accessibility
- [ ] Tests written