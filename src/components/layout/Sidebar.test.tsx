import { fireEvent, screen } from '@testing-library/react';
import { beforeEach, describe, expect, it } from 'vitest';

import { Sidebar } from './Sidebar';
import { mockCommands, renderWithProviders } from '@/test/helpers';
import { makeQueueItem, makeSnapshot } from '@/test/fixtures';
import { useAppStore, useQueueProgressStore } from '@/store/appStore';

beforeEach(() => {
  useAppStore.setState({ sidebarCollapsed: false, pendingPlan: null, pendingPlanTitle: null });
  useQueueProgressStore.setState({ events: {} });
});

describe('Sidebar', () => {
  it('renders navigation groups and marks the active route', async () => {
    mockCommands({
      queue_snapshot: () =>
        makeSnapshot({
          items: [
            makeQueueItem({ id: 'a', state: 'pending', position: 0 }),
            makeQueueItem({ id: 'b', state: 'running', position: 1, packageId: 'fd' }),
          ],
        }),
    });

    renderWithProviders(<Sidebar />, { route: '/queue' });

    const queueLink = screen.getByRole('link', { name: /Queue/ });
    expect(queueLink).toHaveAttribute('aria-current', 'page');

    for (const label of ['Dashboard', 'Discover', 'Installed', 'Profiles', 'Projects', 'Environment', 'History', 'Settings']) {
      expect(screen.getByRole('link', { name: new RegExp(label) })).toBeInTheDocument();
    }
    expect(screen.getByText('DevForge')).toBeInTheDocument();
    // Active count badge appears once the snapshot query resolves.
    expect(await screen.findByText('2')).toBeInTheDocument();
    expect(screen.getByRole('link', { name: /Queue/ })).toHaveTextContent('2');
  });

  it('shows failed count when nothing is active', async () => {
    mockCommands({
      queue_snapshot: () =>
        makeSnapshot({ items: [makeQueueItem({ id: 'f', state: 'failed', position: 0 })] }),
    });
    renderWithProviders(<Sidebar />, { route: '/' });
    expect(await screen.findByText('1')).toBeInTheDocument();
    expect(screen.getByRole('link', { name: /Dashboard/ })).toHaveAttribute('aria-current', 'page');
  });

  it('collapses and expands via the footer button', () => {
    mockCommands({ queue_snapshot: () => makeSnapshot() });
    renderWithProviders(<Sidebar />, { route: '/' });

    expect(screen.getByText('Collapse')).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: /Collapse sidebar/i }));
    expect(useAppStore.getState().sidebarCollapsed).toBe(true);
    expect(screen.getByRole('button', { name: /Expand sidebar/i })).toBeInTheDocument();
    // Labels are hidden while collapsed, but links remain accessible via title.
    expect(screen.queryByText('Discover')).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: /Expand sidebar/i }));
    expect(useAppStore.getState().sidebarCollapsed).toBe(false);
    expect(screen.getByText('Discover')).toBeInTheDocument();
  });
});
