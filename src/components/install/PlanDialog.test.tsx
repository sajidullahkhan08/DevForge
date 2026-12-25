import { fireEvent, screen, waitFor } from '@testing-library/react';
import { useLocation } from 'react-router-dom';
import { beforeEach, describe, expect, it } from 'vitest';

import { PlanDialog } from './PlanDialog';
import { callsFor, mockCommands, renderWithProviders } from '@/test/helpers';
import { makePlan, makeQueueItem, makeStep } from '@/test/fixtures';
import { useAppStore } from '@/store/appStore';

function LocationProbe() {
  const location = useLocation();
  return <div data-testid="location">{location.pathname}</div>;
}

function openPlan(plan: ReturnType<typeof makePlan>, title = 'ripgrep') {
  useAppStore.setState({ pendingPlan: plan, pendingPlanTitle: title });
  renderWithProviders(
    <>
      <PlanDialog />
      <LocationProbe />
    </>,
  );
}

beforeEach(() => {
  useAppStore.setState({ pendingPlan: null, pendingPlanTitle: null, sidebarCollapsed: false });
});

describe('PlanDialog', () => {
  it('reviews a plan and queues the executable steps', async () => {
    mockCommands({
      install_execute: () => [makeQueueItem()],
    });
    const plan = makePlan();
    openPlan(plan);

    const dialog = screen.getByRole('dialog');
    expect(dialog).toHaveTextContent('Review plan — ripgrep');
    expect(dialog).toHaveTextContent('ripgrep');
    expect(dialog).toHaveTextContent('v16.0.0');
    expect(dialog).toHaveTextContent('Environment changes');
    expect(dialog).toHaveTextContent('Verification checks');

    fireEvent.click(screen.getByRole('button', { name: /Add 1 to queue/i }));

    await waitFor(() => expect(callsFor('install_execute')).toHaveLength(1));
    expect(callsFor('install_execute')[0]?.plan).toMatchObject({ id: 'plan-1' });
    await waitFor(() => expect(screen.getByTestId('location')).toHaveTextContent('/queue'));
    expect(useAppStore.getState().pendingPlan).toBeNull();
  });

  it('skips steps that are already up to date when counting executable work', async () => {
    mockCommands({ install_execute: () => [makeQueueItem()] });
    openPlan(
      makePlan({
        steps: [
          makeStep({ order: 1, packageId: 'ripgrep', name: 'ripgrep', action: 'skip' }),
          makeStep({
            order: 2,
            packageId: 'fd',
            name: 'fd',
            action: 'install',
            isDependency: true,
            dependencyKind: 'required',
            requiresAdmin: true,
            requiresRestart: true,
            warnings: ['Download size is not published by upstream'],
          }),
        ],
        warnings: ['Plan level warning'],
        requiresAdmin: true,
      }),
    );

    const dialog = screen.getByRole('dialog');
    expect(dialog).toHaveTextContent('Up to date');
    expect(dialog).toHaveTextContent('Dependency');
    expect(dialog).toHaveTextContent('Needs administrator');
    expect(dialog).toHaveTextContent('Restart required');
    expect(dialog).toHaveTextContent('Plan level warning');
    expect(dialog).toHaveTextContent('Download size is not published by upstream');
    expect(screen.getByRole('button', { name: /Add 1 to queue/i })).toBeEnabled();
  });

  it('blocks execution when the plan has errors', () => {
    mockCommands({});
    openPlan(
      makePlan({
        steps: [makeStep()],
        errors: ["package 'nope' was not found"],
      }),
    );

    const dialog = screen.getByRole('dialog');
    expect(dialog).toHaveTextContent('This plan cannot be executed');
    expect(dialog).toHaveTextContent("package 'nope' was not found");
    expect(screen.getByRole('button', { name: /Add 1 to queue/i })).toBeDisabled();
  });

  it('shows an informational state when everything is already installed', () => {
    mockCommands({});
    openPlan(makePlan({ steps: [makeStep({ action: 'skip' })] }));

    const dialog = screen.getByRole('dialog');
    expect(dialog).toHaveTextContent('Everything is already installed');
    expect(screen.queryByRole('button', { name: /Add \d+ to queue/i })).not.toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: 'Close' }));
    expect(useAppStore.getState().pendingPlan).toBeNull();
  });
});
