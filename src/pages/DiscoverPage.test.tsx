import { fireEvent, screen, waitFor, within } from '@testing-library/react';
import { beforeEach, describe, expect, it } from 'vitest';

import { PlanDialog } from '@/components/install/PlanDialog';
import { DiscoverPage } from './DiscoverPage';
import { callsFor, mockCommands, renderWithProviders } from '@/test/helpers';
import {
  makeConfig,
  makePackage,
  makePlan,
  makeQueueItem,
  makeSearchResponse,
  makeStep,
} from '@/test/fixtures';
import { useAppStore } from '@/store/appStore';

const ripgrep = makePackage();
const fd = makePackage({
  id: 'fd',
  name: 'fd',
  description: 'Program to find entries in your filesystem',
  aliases: ['fdfind'],
  tags: ['search', 'files'],
});

beforeEach(() => {
  useAppStore.setState({ pendingPlan: null, pendingPlanTitle: null, sidebarCollapsed: false });
});

describe('DiscoverPage', () => {
  it('lists search results, filters by category and queues a reviewed plan', async () => {
    mockCommands({
      discovery_search: ({ query }) =>
        query === 'nothing-here' ? makeSearchResponse([]) : makeSearchResponse([ripgrep, fd]),
      installed_list: () => [],
      settings_get: () => makeConfig(),
      install_plan: () =>
        makePlan({
          requests: [{ packageId: 'fd', version: null }],
          steps: [makeStep({ packageId: 'fd', name: 'fd', version: '16.0.0' })],
        }),
      install_execute: () => [makeQueueItem({ id: 'q1', packageId: 'fd' })],
    });

    renderWithProviders(
      <>
        <DiscoverPage />
        <PlanDialog />
      </>,
    );

    expect(await screen.findByRole('heading', { name: 'fd' })).toBeInTheDocument();
    expect(screen.getByRole('heading', { name: 'ripgrep' })).toBeInTheDocument();
    expect(screen.getByText('2 packages')).toBeInTheDocument();
    expect(callsFor('discovery_search')[0]).toEqual({ query: '', category: null });

    // Search input triggers a new query.
    fireEvent.change(screen.getByLabelText('Search packages'), { target: { value: 'ripgrep' } });
    await waitFor(() =>
      expect(
        callsFor('discovery_search').some((args) => args.query === 'ripgrep'),
      ).toBe(true),
    );

    // Category filter triggers a query with the category.
    fireEvent.change(screen.getByLabelText('Filter by category'), { target: { value: 'runtime' } });
    await waitFor(() =>
      expect(
        callsFor('discovery_search').some((args) => args.category === 'runtime'),
      ).toBe(true),
    );

    // Empty results render an empty state.
    fireEvent.change(screen.getByLabelText('Search packages'), {
      target: { value: 'nothing-here' },
    });
    expect(await screen.findByText('No packages found')).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: 'Clear filters' }));
    expect(await screen.findByRole('heading', { name: 'ripgrep' })).toBeInTheDocument();

    // Reviewing an install opens the plan dialog and executes it.
    const fdCard = screen.getByRole('heading', { name: 'fd' }).closest('div.rounded-xl');
    expect(fdCard).not.toBeNull();
    fireEvent.click(within(fdCard as HTMLElement).getByRole('button', { name: /Install/i }));

    await waitFor(() => expect(callsFor('install_plan')).toHaveLength(1));
    expect(callsFor('install_plan')[0]).toEqual({
      requests: [{ packageId: 'fd', version: null }],
    });
    expect(await screen.findByRole('dialog')).toHaveTextContent('Review plan — fd');

    fireEvent.click(screen.getByRole('button', { name: /Add 1 to queue/i }));
    await waitFor(() => expect(callsFor('install_execute')).toHaveLength(1));
    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());
  });

  it('opens package details with versions, verification and detection hints', async () => {
    mockCommands({
      discovery_search: () =>
        makeSearchResponse([
          makePackage({
            dependencies: [
              { packageId: 'fd', kind: 'required', versionConstraint: '>=9', reason: 'used for tests' },
            ],
            environment: {
              pathEntries: ['{install_dir}/bin'],
              variables: [],
            },
          }),
        ]),
      installed_list: () => [],
      settings_get: () => makeConfig(),
    });

    renderWithProviders(<DiscoverPage />);
    fireEvent.click(await screen.findByRole('button', { name: /Details for ripgrep/i }));

    const dialog = await screen.findByRole('dialog');
    expect(dialog).toHaveTextContent('Versions');
    expect(dialog).toHaveTextContent('v16.0.0');
    expect(dialog).toHaveTextContent('Dependencies');
    expect(dialog).toHaveTextContent('used for tests');
    expect(dialog).toHaveTextContent('PATH += {install_dir}/bin');
    expect(dialog).toHaveTextContent('Detection hints');
    expect(dialog).toHaveTextContent('rg --version');
    expect(dialog).toHaveTextContent('Verification');
    expect(dialog).toHaveTextContent('Review install plan');

    fireEvent.click(within(dialog).getByRole('button', { name: 'Close' }));
    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());
  });

  it('queues immediately when confirm-install is disabled', async () => {
    mockCommands({
      discovery_search: () => makeSearchResponse([ripgrep]),
      installed_list: () => [
        {
          installation: {
            id: 'i1',
            packageId: 'ripgrep',
            version: '15.0.0',
            method: 'archive',
            source: 'catalogue',
            installDir: null,
            detectedVersion: null,
            availableVersion: null,
            verificationStatus: 'verified',
            envStatus: 'applied',
            isActive: true,
            installedAt: '2026-01-01T00:00:00.000Z',
            updatedAt: '2026-01-01T00:00:00.000Z',
          },
          name: 'ripgrep',
          description: '',
          category: 'Developer Tool',
          latestVersion: '16.0.0',
          updateAvailable: true,
          detection: null,
        },
      ],
      settings_get: () => makeConfig({ confirmInstall: false }),
      install_package: () => ({
        plan: makePlan(),
        items: [makeQueueItem()],
      }),
    });

    renderWithProviders(<DiscoverPage />);
    expect(await screen.findByRole('heading', { name: 'ripgrep' })).toBeInTheDocument();
    // An installed package with an update shows an Update action.
    const updateButton = await screen.findByRole('button', { name: /Update/i });
    fireEvent.click(updateButton);

    await waitFor(() => expect(callsFor('install_package')).toHaveLength(1));
    expect(callsFor('install_package')[0]).toEqual({ packageId: 'ripgrep', version: null });
    expect(callsFor('install_plan')).toHaveLength(0);
  });

  it('refreshes the catalogue from the toolbar', async () => {
    mockCommands({
      discovery_search: () => makeSearchResponse([ripgrep]),
      installed_list: () => [],
      settings_get: () => makeConfig(),
      discovery_refresh: () => ({ packagesLoaded: 19, profilesLoaded: 9, durationMs: 12 }),
    });

    renderWithProviders(<DiscoverPage />);
    await screen.findByRole('heading', { name: 'ripgrep' });
    fireEvent.click(screen.getByRole('button', { name: /Refresh catalogue/i }));
    await waitFor(() => expect(callsFor('discovery_refresh')).toHaveLength(1));
  });
});
