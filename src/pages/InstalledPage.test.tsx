import { fireEvent, screen, waitFor, within } from '@testing-library/react';
import { beforeEach, describe, expect, it } from 'vitest';

import { PlanDialog } from '@/components/install/PlanDialog';
import { InstalledPage } from './InstalledPage';
import { callsFor, mockCommands, renderWithProviders } from '@/test/helpers';
import {
  makeInstalledView,
  makePlan,
  makeStep,
  makeVerificationRun,
} from '@/test/fixtures';
import { useAppStore } from '@/store/appStore';

const verified = makeInstalledView();

const outdated = makeInstalledView({
  installation: {
    ...makeInstalledView().installation,
    id: 'inst-2',
    packageId: 'fd',
    version: '9.0.0',
    installDir: 'C:\\DevForge\\tools\\fd\\9.0.0',
    method: 'winget',
    verificationStatus: 'unknown',
  },
  name: 'fd',
  description: 'Find entries in the filesystem',
  latestVersion: '10.5.2',
  updateAvailable: true,
});

beforeEach(() => {
  useAppStore.setState({ pendingPlan: null, pendingPlanTitle: null, sidebarCollapsed: false });
});

describe('InstalledPage', () => {
  it('renders installed packages with status badges and update indicators', async () => {
    mockCommands({ installed_list: () => [verified, outdated] });
    renderWithProviders(<InstalledPage />);

    expect(await screen.findByRole('heading', { name: 'ripgrep' })).toBeInTheDocument();
    expect(screen.getByRole('heading', { name: 'fd' })).toBeInTheDocument();
    expect(screen.getByText('2 active installations · 1 verified · 1 update available')).toBeInTheDocument();
    expect(screen.getByText('v10.5.2 available')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: /Review all updates/i })).toBeInTheDocument();
  });

  it('verifies a package and shows verification history', async () => {
    mockCommands({
      installed_list: () => [verified],
      install_verify: () => makeVerificationRun(),
      verification_history: () => [makeVerificationRun()],
    });
    renderWithProviders(<InstalledPage />);

    await screen.findByRole('heading', { name: 'ripgrep' });
    fireEvent.click(screen.getByRole('button', { name: /^Verify$/i }));

    await waitFor(() => expect(callsFor('install_verify')).toHaveLength(1));
    expect(callsFor('install_verify')[0]).toEqual({ packageId: 'ripgrep' });

    fireEvent.click(screen.getByRole('button', { name: /Verification history for ripgrep/i }));
    const dialog = await screen.findByRole('dialog');
    await waitFor(() => expect(within(dialog).getByText('Verified')).toBeInTheDocument());
    expect(dialog).toHaveTextContent('1/1 checks passed');
    expect(dialog).toHaveTextContent('rg --version');
    expect(dialog).toHaveTextContent('ripgrep 16.0.0');
  });

  it('confirms before uninstalling a package', async () => {
    mockCommands({
      installed_list: () => [verified],
      install_uninstall: () => null,
    });
    renderWithProviders(<InstalledPage />);

    await screen.findByRole('heading', { name: 'ripgrep' });
    fireEvent.click(screen.getByRole('button', { name: /^Uninstall$/i }));

    const dialog = await screen.findByRole('dialog');
    expect(dialog).toHaveTextContent('Uninstall ripgrep?');
    fireEvent.click(within(dialog).getByRole('button', { name: /^Uninstall$/i }));

    await waitFor(() => expect(callsFor('install_uninstall')).toHaveLength(1));
    expect(callsFor('install_uninstall')[0]).toEqual({ packageId: 'ripgrep' });
    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());
  });

  it('reviews updates through the plan dialog', async () => {
    mockCommands({
      installed_list: () => [outdated],
      install_plan: () =>
        makePlan({
          requests: [{ packageId: 'fd', version: null }],
          steps: [makeStep({ packageId: 'fd', name: 'fd', action: 'update', version: '10.5.2', alreadyInstalledVersion: '9.0.0' })],
        }),
    });
    renderWithProviders(
      <>
        <InstalledPage />
        <PlanDialog />
      </>,
    );

    await screen.findByRole('heading', { name: 'fd' });
    fireEvent.click(screen.getByRole('button', { name: /^Update$/i }));

    await waitFor(() => expect(callsFor('install_plan')).toHaveLength(1));
    expect(callsFor('install_plan')[0]).toEqual({
      requests: [{ packageId: 'fd', version: null }],
    });
    const dialog = await screen.findByRole('dialog');
    expect(dialog).toHaveTextContent('Currently installed: v9.0.0');
  });

  it('refreshes detection and shows an empty state when nothing is installed', async () => {
    let refreshed = false;
    mockCommands({
      installed_list: ({ refresh }) => {
        if (refresh) refreshed = true;
        return [];
      },
    });
    renderWithProviders(<InstalledPage />);

    expect(await screen.findByText('No packages installed yet')).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: /Refresh detection/i }));
    await waitFor(() => expect(callsFor('installed_list').some((args) => args.refresh === true)).toBe(true));
    expect(refreshed).toBe(true);
  });
});
