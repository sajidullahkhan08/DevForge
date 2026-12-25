import { fireEvent, screen, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it } from 'vitest';

import { PlanDialog } from '@/components/install/PlanDialog';
import { DashboardPage } from './DashboardPage';
import { callsFor, mockCommands, renderWithProviders } from '@/test/helpers';
import {
  makeDashboard,
  makeHealth,
  makeInstalledView,
  makePlan,
  makeStep,
} from '@/test/fixtures';
import { useAppStore } from '@/store/appStore';

beforeEach(() => {
  useAppStore.setState({ pendingPlan: null, pendingPlanTitle: null, sidebarCollapsed: false });
});

describe('DashboardPage', () => {
  it('shows stats, updates, recent installs, activity and system info', async () => {
    mockCommands({
      dashboard_summary: () =>
        makeDashboard({
          installedCount: 3,
          verifiedCount: 2,
          updatesAvailable: 1,
          queuePending: 1,
          queueRunning: 1,
          queueFailed: 1,
          updates: [
            { packageId: 'fd', name: 'fd', installedVersion: '9.0.0', latestVersion: '10.5.2' },
          ],
          recentInstalls: [makeInstalledView()],
          recentActivities: [
            {
              id: 'act-1',
              type: 'install',
              level: 'success',
              title: 'Installed ripgrep 16.0.0',
              message: 'Archive install verified',
              packageId: 'ripgrep',
              createdAt: '2026-01-15T09:55:00.000Z',
            },
            {
              id: 'act-2',
              type: 'error',
              level: 'error',
              title: 'Failed to install bat',
              message: null,
              packageId: 'bat',
              createdAt: '2026-01-15T09:50:00.000Z',
            },
          ],
          system: makeHealth(),
        }),
      install_plan: () =>
        makePlan({
          requests: [{ packageId: 'fd', version: null }],
          steps: [makeStep({ packageId: 'fd', name: 'fd', action: 'update', version: '10.5.2', alreadyInstalledVersion: '9.0.0' })],
        }),
    });

    renderWithProviders(
      <>
        <DashboardPage />
        <PlanDialog />
      </>,
    );

    expect(await screen.findByRole('heading', { name: 'Updates available' })).toBeInTheDocument();
    const summary = screen.getByRole('region', { name: 'Summary' });
    expect(summary).toHaveTextContent('Installed packages');
    expect(summary).toHaveTextContent('3');
    expect(summary).toHaveTextContent('2 / 3');
    expect(summary).toHaveTextContent('Verified installations');
    expect(screen.getByRole('heading', { name: 'Installed packages' })).toBeInTheDocument();
    expect(screen.getByText('Update all')).toBeInTheDocument();
    expect(screen.getByText('v9.0.0 → v10.5.2')).toBeInTheDocument();
    expect(screen.getByText('Installed ripgrep 16.0.0')).toBeInTheDocument();
    expect(screen.getByText('Failed to install bat')).toBeInTheDocument();
    expect(screen.getByText('Windows 11 Pro')).toBeInTheDocument();
    expect(screen.getByText('19 packages · 9 profiles')).toBeInTheDocument();
    expect(screen.getByText('Queue · 1 running · 1 pending · 1 failed')).toBeInTheDocument();

    // Review a single update.
    fireEvent.click(screen.getByRole('button', { name: /Review update/i }));
    await waitFor(() => expect(callsFor('install_plan')).toHaveLength(1));
    expect(callsFor('install_plan')[0]).toEqual({
      requests: [{ packageId: 'fd', version: null }],
    });
    expect(await screen.findByRole('dialog')).toHaveTextContent('Review plan — fd');

    // Closing the dialog keeps the page usable for "Update all".
    fireEvent.click(screen.getByRole('button', { name: 'Cancel' }));
    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());
    fireEvent.click(screen.getByRole('button', { name: /Update all/i }));
    await waitFor(() => expect(callsFor('install_plan')).toHaveLength(2));
  });

  it('shows empty states when nothing is installed or queued', async () => {
    mockCommands({ dashboard_summary: () => makeDashboard() });
    renderWithProviders(<DashboardPage />);

    expect(await screen.findByText('Everything is up to date')).toBeInTheDocument();
    expect(screen.getByText('No packages installed yet')).toBeInTheDocument();
    expect(screen.getByText('No activity yet')).toBeInTheDocument();
  });

  it('shows an error alert with retry when loading fails', async () => {
    let attempts = 0;
    mockCommands({
      dashboard_summary: () => {
        attempts += 1;
        if (attempts === 1) throw new Error('database is locked');
        return makeDashboard();
      },
    });
    renderWithProviders(<DashboardPage />);
    expect(await screen.findByText('Could not load the dashboard')).toBeInTheDocument();
    expect(screen.getByText(/database is locked/)).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: /Retry/i }));
    expect(await screen.findByText('Everything is up to date')).toBeInTheDocument();
  });
});
