// Typed wrappers around Tauri `invoke`. Every backend command used by the UI
// lives here so components never pass raw command strings.

import { invoke } from '@tauri-apps/api/core';

import type {
  Activity,
  ActivityFilter,
  AppConfig,
  AppConfigPatch,
  AppInfo,
  DashboardSummary,
  DetectionResult,
  EnvBackupInfo,
  EnvMutation,
  EnvPreview,
  EnvScope,
  InstallDispatch,
  InstallationPlan,
  InstallRequest,
  InstalledPackageView,
  PackageCategory,
  PackageDefinition,
  ProfileDefinition,
  ProjectActivation,
  ProjectConfig,
  ProjectScanResult,
  QueueItemInfo,
  QueueSnapshot,
  RefreshResult,
  ReorderDirection,
  SearchResponse,
  SystemHealth,
  UpdateInfo,
  VerificationRun,
} from './types';

export const commands = {
  appInfo: () => invoke<AppInfo>('app_info'),

  systemHealth: () => invoke<SystemHealth>('system_health'),
  dashboard: () => invoke<DashboardSummary>('dashboard_summary'),

  discovery: {
    search: (query: string, category?: PackageCategory | null) =>
      invoke<SearchResponse>('discovery_search', { query, category: category ?? null }),
    refresh: () => invoke<RefreshResult>('discovery_refresh'),
    getPackage: (id: string) => invoke<PackageDefinition | null>('discovery_get_package', { id }),
  },

  profiles: {
    list: () => invoke<ProfileDefinition[]>('profiles_list'),
    get: (id: string) => invoke<ProfileDefinition>('profile_get', { id }),
    plan: (profileId: string, includeOptional: boolean) =>
      invoke<InstallationPlan>('profile_plan', { profileId, includeOptional }),
  },

  install: {
    plan: (requests: InstallRequest[]) => invoke<InstallationPlan>('install_plan', { requests }),
    execute: (plan: InstallationPlan) =>
      invoke<QueueItemInfo[]>('install_execute', { plan }),
    package: (packageId: string, version?: string | null) =>
      invoke<InstallDispatch>('install_package', { packageId, version: version ?? null }),
    cancel: (itemId: string) => invoke<void>('install_cancel', { itemId }),
    retry: (itemId: string) => invoke<void>('install_retry', { itemId }),
    uninstall: (packageId: string) => invoke<void>('install_uninstall', { packageId }),
    verify: (packageId: string) => invoke<VerificationRun>('install_verify', { packageId }),
    verificationHistory: (packageId: string) =>
      invoke<VerificationRun[]>('verification_history', { packageId }),
  },

  queue: {
    snapshot: () => invoke<QueueSnapshot>('queue_snapshot'),
    enqueue: (packageId: string, version?: string | null) =>
      invoke<QueueItemInfo>('queue_enqueue', { packageId, version: version ?? null }),
    pause: () => invoke<void>('queue_pause'),
    resume: () => invoke<void>('queue_resume'),
    cancel: (itemId: string) => invoke<void>('queue_cancel', { itemId }),
    retry: (itemId: string) => invoke<void>('queue_retry', { itemId }),
    retryAllFailed: () => invoke<number>('queue_retry_all_failed'),
    remove: (itemId: string) => invoke<void>('queue_remove', { itemId }),
    reorder: (itemId: string, direction: ReorderDirection) =>
      invoke<void>('queue_reorder', { itemId, direction }),
    clearFinished: () => invoke<number>('queue_clear_finished'),
  },

  installed: {
    list: (refresh = false) => invoke<InstalledPackageView[]>('installed_list', { refresh }),
    updates: () => invoke<UpdateInfo[]>('updates_list'),
  },

  detection: {
    detect: (packageId: string) => invoke<DetectionResult>('detection_detect', { packageId }),
    detectAll: () => invoke<DetectionResult[]>('detection_detect_all'),
  },

  environment: {
    preview: (mutations: EnvMutation[]) =>
      invoke<EnvPreview>('environment_preview', { mutations }),
    apply: (mutations: EnvMutation[]) => invoke<EnvPreview>('environment_apply', { mutations }),
    revert: (backupId: string) => invoke<void>('environment_revert', { backupId }),
    listBackups: () => invoke<EnvBackupInfo[]>('environment_list_backups'),
    getPath: (scope: EnvScope) => invoke<string[]>('environment_get_path', { scope }),
    getVariable: (scope: EnvScope, name: string) =>
      invoke<string | null>('environment_get_variable', { scope, name }),
    setVariable: (scope: EnvScope, name: string, value: string) =>
      invoke<EnvPreview>('environment_set_variable', { scope, name, value }),
    removeVariable: (scope: EnvScope, name: string) =>
      invoke<EnvPreview>('environment_remove_variable', { scope, name }),
  },

  settings: {
    get: () => invoke<AppConfig>('settings_get'),
    update: (patch: AppConfigPatch) => invoke<AppConfig>('settings_update', { patch }),
    reset: () => invoke<AppConfig>('settings_reset'),
  },

  projects: {
    list: () => invoke<ProjectConfig[]>('projects_list'),
    get: (id: string) => invoke<ProjectConfig>('project_get', { id }),
    scan: (path: string) => invoke<ProjectScanResult>('project_scan', { path }),
    create: (name: string, path: string) =>
      invoke<ProjectConfig>('project_create', { name, path }),
    delete: (id: string) => invoke<void>('project_delete', { id }),
    pinVersion: (id: string, packageId: string, version: string) =>
      invoke<ProjectConfig>('project_pin_version', { id, packageId, version }),
    unpinVersion: (id: string, packageId: string) =>
      invoke<ProjectConfig>('project_unpin_version', { id, packageId }),
    plan: (id: string) => invoke<InstallationPlan>('project_plan', { id }),
    activationPreview: (id: string) =>
      invoke<ProjectActivation>('project_activation_preview', { id }),
    generateScripts: (id: string) =>
      invoke<ProjectActivation>('project_generate_scripts', { id }),
  },

  history: {
    list: (filter?: ActivityFilter | null) =>
      invoke<Activity[]>('history_list', { filter: filter ?? null }),
    clear: () => invoke<number>('history_clear'),
  },
};

export type Commands = typeof commands;
