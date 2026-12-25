import { clsx, type ClassValue } from 'clsx';
import { twMerge } from 'tailwind-merge';

import type {
  EnvMutation,
  EnvScope,
  InstallationMethod,
  InstallState,
  PackageCategory,
  QueueItemState,
  Theme,
  VerificationOutcome,
} from './types';
import { PACKAGE_CATEGORIES } from './types';

export function cn(...inputs: ClassValue[]): string {
  return twMerge(clsx(inputs));
}

// ---- Formatting ----------------------------------------------------------

export function formatBytes(bytes?: number | null, decimals = 1): string {
  if (bytes == null || Number.isNaN(bytes)) return 'Unknown';
  if (bytes <= 0) return '0 B';
  const k = 1024;
  const units = ['B', 'KB', 'MB', 'GB', 'TB'];
  const i = Math.min(Math.floor(Math.log(bytes) / Math.log(k)), units.length - 1);
  const value = bytes / k ** i;
  return `${value.toFixed(i === 0 ? 0 : decimals)} ${units[i]}`;
}

export function formatDate(iso?: string | null): string {
  if (!iso) return '—';
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return '—';
  return date.toLocaleString(undefined, {
    year: 'numeric',
    month: 'short',
    day: 'numeric',
    hour: '2-digit',
    minute: '2-digit',
  });
}

export function formatRelative(iso?: string | null): string {
  if (!iso) return '—';
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return '—';
  const diffMs = Date.now() - date.getTime();
  const sec = Math.round(diffMs / 1000);
  if (sec < 0) return formatDate(iso);
  if (sec < 45) return 'just now';
  const min = Math.round(sec / 60);
  if (min < 60) return `${min}m ago`;
  const hr = Math.round(min / 60);
  if (hr < 24) return `${hr}h ago`;
  const days = Math.round(hr / 24);
  if (days < 30) return `${days}d ago`;
  return date.toLocaleDateString();
}

export function formatDuration(ms?: number | null): string {
  if (ms == null || Number.isNaN(ms)) return '—';
  if (ms < 1000) return `${Math.round(ms)} ms`;
  if (ms < 60_000) return `${(ms / 1000).toFixed(1)} s`;
  const minutes = Math.floor(ms / 60_000);
  const seconds = Math.round((ms % 60_000) / 1000);
  return `${minutes}m ${seconds}s`;
}

export function errorMessage(error: unknown): string {
  if (typeof error === 'string') return error;
  if (error && typeof error === 'object' && 'message' in error) {
    const message = (error as { message?: unknown }).message;
    if (typeof message === 'string' && message.length > 0) return message;
  }
  if (error instanceof Error) return error.message;
  return 'Something went wrong';
}

// ---- Labels --------------------------------------------------------------

export function categoryLabel(category: string): string {
  const found = PACKAGE_CATEGORIES.find((c) => c.value === (category as PackageCategory));
  if (found) return found.label;
  return category ? category.charAt(0).toUpperCase() + category.slice(1) : 'Other';
}

export function methodLabel(method: InstallationMethod | string): string {
  switch (method) {
    case 'winget':
      return 'WinGet';
    case 'archive':
      return 'Archive';
    case 'officialInstaller':
      return 'Official Installer';
    case 'projectRecipe':
      return 'Project Recipe';
    case 'auto':
      return 'Auto';
    default:
      return method;
  }
}

export function scopeLabel(scope: EnvScope | string): string {
  return scope === 'system' ? 'System' : 'User';
}

export function queueStateLabel(state: QueueItemState): string {
  switch (state) {
    case 'pending':
      return 'Pending';
    case 'running':
      return 'Running';
    case 'completed':
      return 'Completed';
    case 'failed':
      return 'Failed';
    case 'cancelled':
      return 'Cancelled';
  }
}

export function verificationLabel(outcome: VerificationOutcome | string): string {
  switch (outcome) {
    case 'verified':
      return 'Verified';
    case 'partial':
      return 'Partial';
    case 'failed':
      return 'Failed';
    case 'unknown':
      return 'Unknown';
    default:
      return outcome;
  }
}

export function installStateLabel(state: InstallState): string {
  switch (state.state) {
    case 'queued':
      return 'Queued';
    case 'preparing':
      return 'Preparing';
    case 'downloading':
      return `Downloading ${Math.round(state.progress)}%`;
    case 'installing':
      return 'Installing';
    case 'configuring':
      return 'Configuring environment';
    case 'verifying':
      return 'Verifying';
    case 'completed':
      return 'Completed';
    case 'failed':
      return 'Failed';
    case 'cancelled':
      return 'Cancelled';
  }
}

export function describeMutation(mutation: EnvMutation): string {
  switch (mutation.type) {
    case 'setVariable':
      return `Set ${mutation.name} = ${mutation.value} (${scopeLabel(mutation.scope)})`;
    case 'removeVariable':
      return `Remove variable ${mutation.name} (${scopeLabel(mutation.scope)})`;
    case 'addPath':
      return `Add to PATH (${mutation.strategy === 'prepend' ? 'prepend' : 'append'}): ${mutation.entries.join('; ')} (${scopeLabel(mutation.scope)})`;
    case 'removePath':
      return `Remove from PATH: ${mutation.entries.join('; ')} (${scopeLabel(mutation.scope)})`;
    case 'dedupePath':
      return `Remove duplicate PATH entries (${scopeLabel(mutation.scope)})`;
  }
}

export function shortPath(path?: string | null, max = 46): string {
  if (!path) return '';
  if (path.length <= max) return path;
  return `…${path.slice(path.length - max + 1)}`;
}

export function shortId(id: string, length = 8): string {
  return id.length > length ? id.slice(0, length) : id;
}

// ---- Theme ---------------------------------------------------------------

export function applyTheme(theme: Theme): void {
  if (typeof document === 'undefined') return;
  const root = document.documentElement;
  const prefersDark =
    typeof window !== 'undefined' && typeof window.matchMedia === 'function'
      ? window.matchMedia('(prefers-color-scheme: dark)').matches
      : true;
  const dark = theme === 'dark' || (theme === 'system' && prefersDark);
  root.classList.toggle('dark', dark);
  root.style.colorScheme = dark ? 'dark' : 'light';
}
