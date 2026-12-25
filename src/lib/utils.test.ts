import { describe, expect, it } from 'vitest';

import {
  applyTheme,
  categoryLabel,
  describeMutation,
  errorMessage,
  formatBytes,
  formatDuration,
  formatRelative,
  installStateLabel,
  methodLabel,
  queueStateLabel,
  scopeLabel,
  shortId,
  shortPath,
  verificationLabel,
} from './utils';

describe('utils formatting', () => {
  it('formats byte sizes with sensible units', () => {
    expect(formatBytes(null)).toBe('Unknown');
    expect(formatBytes(undefined)).toBe('Unknown');
    expect(formatBytes(0)).toBe('0 B');
    expect(formatBytes(512)).toBe('512 B');
    expect(formatBytes(1024)).toBe('1.0 KB');
    expect(formatBytes(1_500_000)).toBe('1.4 MB');
    expect(formatBytes(5 * 1024 ** 3, 2)).toBe('5.00 GB');
  });

  it('formats durations', () => {
    expect(formatDuration(null)).toBe('—');
    expect(formatDuration(250)).toBe('250 ms');
    expect(formatDuration(1500)).toBe('1.5 s');
    expect(formatDuration(65_000)).toBe('1m 5s');
  });

  it('formats relative times', () => {
    expect(formatRelative(null)).toBe('—');
    expect(formatRelative('not-a-date')).toBe('—');
    const tenMinutesAgo = new Date(Date.now() - 10 * 60 * 1000).toISOString();
    expect(formatRelative(tenMinutesAgo)).toBe('10m ago');
    const threeHoursAgo = new Date(Date.now() - 3 * 60 * 60 * 1000).toISOString();
    expect(formatRelative(threeHoursAgo)).toBe('3h ago');
    const justNow = new Date(Date.now() - 500).toISOString();
    expect(formatRelative(justNow)).toBe('just now');
  });

  it('extracts human-readable messages from errors', () => {
    expect(errorMessage('plain string')).toBe('plain string');
    expect(errorMessage({ kind: 'notFound', message: 'Not found: x' })).toBe('Not found: x');
    expect(errorMessage(new Error('boom'))).toBe('boom');
    expect(errorMessage({})).toBe('Something went wrong');
    expect(errorMessage(null)).toBe('Something went wrong');
  });

  it('shortens paths and ids', () => {
    expect(shortPath('C:\\short', 20)).toBe('C:\\short');
    expect(shortPath('C:\\a\\very\\long\\path', 10)).toBe('…long\\path');
    expect(shortPath(null)).toBe('');
    expect(shortId('abcdef1234567890')).toBe('abcdef12');
    expect(shortId('abc', 8)).toBe('abc');
  });
});

describe('utils labels', () => {
  it('maps categories, methods and scopes', () => {
    expect(categoryLabel('developerTool')).toBe('Developer Tool');
    expect(categoryLabel('buildTool')).toBe('Build Tool');
    expect(categoryLabel('custom')).toBe('Custom');
    expect(categoryLabel('')).toBe('Other');
    expect(methodLabel('winget')).toBe('WinGet');
    expect(methodLabel('archive')).toBe('Archive');
    expect(methodLabel('officialInstaller')).toBe('Official Installer');
    expect(methodLabel('projectRecipe')).toBe('Project Recipe');
    expect(methodLabel('auto')).toBe('Auto');
    expect(scopeLabel('user')).toBe('User');
    expect(scopeLabel('system')).toBe('System');
  });

  it('maps queue, verification and install states', () => {
    expect(queueStateLabel('pending')).toBe('Pending');
    expect(queueStateLabel('running')).toBe('Running');
    expect(queueStateLabel('completed')).toBe('Completed');
    expect(queueStateLabel('failed')).toBe('Failed');
    expect(queueStateLabel('cancelled')).toBe('Cancelled');
    expect(verificationLabel('verified')).toBe('Verified');
    expect(verificationLabel('partial')).toBe('Partial');
    expect(verificationLabel('failed')).toBe('Failed');
    expect(verificationLabel('unknown')).toBe('Unknown');
    expect(installStateLabel({ state: 'downloading', progress: 42.4 })).toBe('Downloading 42%');
    expect(installStateLabel({ state: 'preparing' })).toBe('Preparing');
    expect(installStateLabel({ state: 'completed' })).toBe('Completed');
  });

  it('describes environment mutations', () => {
    expect(
      describeMutation({ type: 'setVariable', scope: 'user', name: 'FOO', value: 'bar' }),
    ).toBe('Set FOO = bar (User)');
    expect(describeMutation({ type: 'removeVariable', scope: 'system', name: 'FOO' })).toBe(
      'Remove variable FOO (System)',
    );
    expect(
      describeMutation({ type: 'addPath', scope: 'user', entries: ['C:\\bin'], strategy: 'prepend' }),
    ).toBe('Add to PATH (prepend): C:\\bin (User)');
    expect(describeMutation({ type: 'removePath', scope: 'user', entries: ['C:\\bin'] })).toBe(
      'Remove from PATH: C:\\bin (User)',
    );
    expect(describeMutation({ type: 'dedupePath', scope: 'system' })).toBe(
      'Remove duplicate PATH entries (System)',
    );
  });

  it('applies theme classes to the document root', () => {
    applyTheme('dark');
    expect(document.documentElement.classList.contains('dark')).toBe(true);
    applyTheme('light');
    expect(document.documentElement.classList.contains('dark')).toBe(false);
    // matchMedia is mocked to report no dark preference in tests.
    applyTheme('system');
    expect(document.documentElement.classList.contains('dark')).toBe(false);
  });
});
