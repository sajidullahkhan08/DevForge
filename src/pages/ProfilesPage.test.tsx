import { fireEvent, screen, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it } from 'vitest';

import { PlanDialog } from '@/components/install/PlanDialog';
import { ProfilesPage } from './ProfilesPage';
import { callsFor, mockCommands, renderWithProviders } from '@/test/helpers';
import { makePackage, makePlan, makeStep } from '@/test/fixtures';
import type { ProfileDefinition } from '@/lib/types';
import { useAppStore } from '@/store/appStore';

const profiles: ProfileDefinition[] = [
  {
    id: 'web',
    name: 'Web Developer',
    description: 'Everything for modern web work',
    icon: null,
    packages: [
      { packageId: 'ripgrep', optional: false },
      { packageId: 'fd', optional: true },
    ],
    builtin: true,
    tags: ['web', 'node'],
  },
  {
    id: 'rust',
    name: 'Rust Developer',
    description: 'Rust toolchain',
    icon: null,
    packages: [{ packageId: 'ripgrep', optional: false }],
    builtin: true,
    tags: ['rust'],
  },
];

beforeEach(() => {
  useAppStore.setState({ pendingPlan: null, pendingPlanTitle: null, sidebarCollapsed: false });
});

describe('ProfilesPage', () => {
  it('lists profiles, resolves package names and plans selected packages', async () => {
    mockCommands({
      profiles_list: () => profiles,
      discovery_get_package: ({ id }: { id: string }) =>
        id === 'fd'
          ? makePackage({ id: 'fd', name: 'fd finder', description: 'Find files' })
          : makePackage(),
      install_plan: () =>
        makePlan({
          requests: [{ packageId: 'ripgrep', version: null }],
          steps: [makeStep()],
        }),
    });

    renderWithProviders(
      <>
        <ProfilesPage />
        <PlanDialog />
      </>,
    );

    expect(await screen.findByRole('heading', { name: 'Web Developer' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: /Rust Developer/i })).toBeInTheDocument();
    // Package names are resolved from the catalogue (optional packages are hidden for now).
    expect((await screen.findAllByText('ripgrep')).length).toBeGreaterThan(0);
    expect(screen.getByText('Required')).toBeInTheDocument();
    expect(screen.queryByText('Optional')).not.toBeInTheDocument();

    // Optional packages are excluded by default.
    fireEvent.click(screen.getByRole('button', { name: /Review install plan/i }));
    await waitFor(() => expect(callsFor('install_plan')).toHaveLength(1));
    expect(callsFor('install_plan')[0]).toEqual({
      requests: [{ packageId: 'ripgrep', version: null }],
    });
    expect(await screen.findByRole('dialog')).toHaveTextContent('Review plan — Web Developer');
    fireEvent.click(screen.getByRole('button', { name: 'Cancel' }));
    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());

    // Toggling optional packages includes them in the next plan.
    fireEvent.click(screen.getByRole('switch', { name: /Include optional packages/i }));
    expect(screen.getByText('Packages (2)')).toBeInTheDocument();
    expect(await screen.findByText('fd finder')).toBeInTheDocument();
    expect(screen.getByText('Optional')).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: /Review install plan/i }));
    await waitFor(() => expect(callsFor('install_plan')).toHaveLength(2));
    expect(callsFor('install_plan')[1]).toEqual({
      requests: [
        { packageId: 'ripgrep', version: null },
        { packageId: 'fd', version: null },
      ],
    });

    // Selecting another profile resets the optional toggle.
    fireEvent.click(screen.getByRole('button', { name: /Rust Developer/i }));
    expect((await screen.findAllByText('Rust toolchain')).length).toBeGreaterThan(0);
    expect(screen.getByText('Packages (1)')).toBeInTheDocument();
  });
});
