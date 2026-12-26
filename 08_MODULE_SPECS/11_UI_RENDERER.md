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

### Phase 6 Implementation (2026-12-25)
- Actual structure lives under `src/`: `lib/{types,tauri,utils,navigation,events}.ts`, `store/appStore.ts`, `hooks/{useDevForge,usePlanInstaller}.ts`, `components/{ui,layout,packages,install,environment}/`, `pages/*Page.tsx`, `test/{fixtures.ts,helpers.tsx,setup.ts}`.
- Router: `HashRouter` with routes `/`, `/discover`, `/installed`, `/profiles`, `/projects`, `/queue`, `/environment`, `/history`, `/settings` nested under `MainLayout`.
- UI primitives are custom Tailwind CSS 4 components (no Radix): `Button`, `Card`, `Badge`, `Input`/`Select`/`Field`, `Switch`, `Progress`, `Dialog` (portal, focus trap, Escape/overlay close), `Tabs`, `Alert`, `EmptyState`, `Spinner`.
- Theme: CSS variables in `:root` / `.dark`, mapped through `@theme inline`; `applyTheme` toggles the `dark` class and listens to `prefers-color-scheme` for `system`.
- Data layer: TanStack Query (`retry: 1`, no refetch on focus, 5s queue snapshot poll) + `queue:event` Tauri event bridge that pushes progress into a Zustand store and invalidates caches; mutations toast via `sonner`.
- Pages differ slightly from the original page list: `InstalledPage` handles verify/history/update/uninstall (no separate Version Manager page), and Profiles is a dedicated workflow page.
- Keyboard: `/` focuses Discover search, Ctrl/Cmd+B toggles the sidebar; dialogs handle Escape and Tab trapping; interactive controls expose accessible labels/roles.
- `src/lib/types.ts` mirrors Rust's camelCase JSON shapes (`Activity.type`, tagged `EnvMutation`, `InstallState`, `QueueEvent`).

### Phase 7 Implementation (2026-12-25)
- `ProjectsPage` is now a full master-detail workflow: left project list, right detail card with pinned tools (catalogue names, version/installed-state badges, unpin, package/version picker), "Install pinned" (plans via `project_plan` and opens the shared `PlanDialog`), "Generate scripts", and a PowerShell/Bash activation script preview with warnings, clipboard copy and file paths.
- Add-project dialog (`Scan folder` → selectable suggestions → create + sequential pins) uses `project_scan`, `project_create` and `project_pin_version`; removing a project requires confirmation and only deletes the record.
- Frontend additions: `ProjectConfig` / `ProjectActivation` / `ProjectScanResult` types, `commands.projects.*` wrappers, `queryKeys.projects` / `projectActivation` / `catalogue`, and a `useCatalogue` query hook. Tests in `ProjectsPage.test.tsx` cover empty state, previews/generation/planning, pin/unpin, scan + create and delete confirmation.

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
- [x] Tauri bridge (typed `commands` wrapper over `invoke` + `queue:event` listener)
- [x] React Query setup
- [x] Zustand store
- [x] Layout components
- [x] Dashboard page
- [x] Discover page
- [x] Installed Software page
- [x] Queue page
- [x] Environment page
- [x] Settings page
- [x] Profiles page
- [x] Projects page
- [x] Dark/light theme
- [x] Keyboard navigation
- [x] Accessibility
- [x] Tests written (Vitest + Testing Library; 49 tests across 13 files)

### Phase 8 Implementation (2026-12-26)
- `App.tsx` wraps the `QueryClientProvider`/`HashRouter` tree in `ErrorBoundary`, which shows an accessible `role="alert"` recovery card with the error message and a **Reload DevForge** button (`window.location.reload()`), and logs details to the webview console. Covered by `ErrorBoundary.test.tsx`.
- `MainLayout` includes a visually-hidden "Skip to main content" link that becomes visible on focus and targets `<main id="main-content" tabIndex={-1}>`.
- `index.html` adds a description and theme-color meta tag; the Tauri window is configured with a dark `backgroundColor` to avoid a white flash before the webview renders.
- Release bundle metadata (publisher, copyright, category, descriptions, homepage) is set in `src-tauri/tauri.conf.json`; the NSIS installer was built and the release exe smoke-tested (see `10_BUILD_DEPLOY.md`).

### Typography Update (2026-12-26)
- A single global type scale is defined in `src/index.css` via Tailwind 4 `@theme` overrides: `--text-xs` 13px/19.2px, `--text-sm` 15px/23.2px, `--text-base` 17px/25.6px, `--text-lg` 20px/28px, `--text-xl` 24px/32px, `--text-2xl` 30px/36px, `--text-3xl` 36px/40px. `body` uses the base 17px size.
- Every arbitrary pixel text class (`text-[8px]`, `text-[10px]`, `text-[11px]`, `text-[13px]`) was replaced on all pages and shared components with `text-xs`/`text-sm`; Header and Sidebar chrome heights were raised to `h-16`, the sidebar badge/icon containers and plan step number were enlarged so the larger text fits, and the environment list index widened to `w-7`. Shared primitives (`Badge`, `Input`, `Tabs`) and dialogs use the same tokens, so no section is left at a smaller ad-hoc size.