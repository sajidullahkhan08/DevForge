import { fireEvent, screen, waitFor, within } from '@testing-library/react';
import { beforeEach, describe, expect, it } from 'vitest';

import { ProjectsPage } from './ProjectsPage';
import { callsFor, mockCommands, renderWithProviders } from '@/test/helpers';
import {
  makeInstalledView,
  makePackage,
  makePlan,
  makeProject,
  makeProjectActivation,
  makeProjectScan,
  makeSearchResponse,
  makeStep,
} from '@/test/fixtures';
import type { ProjectConfig } from '@/lib/types';
import { useAppStore } from '@/store/appStore';

const ripgrepPackage = makePackage();
const fdPackage = makePackage({
  id: 'fd',
  name: 'fd',
  description: 'Find entries in the filesystem',
  versions: [
    { version: '10.5.1', isDefault: false, releaseDate: null, sizeBytes: null, assets: [] },
    { version: '10.5.2', isDefault: true, releaseDate: null, sizeBytes: null, assets: [] },
  ],
});
const catalogue = makeSearchResponse([ripgrepPackage, fdPackage]);

beforeEach(() => {
  useAppStore.setState({ pendingPlan: null, pendingPlanTitle: null, sidebarCollapsed: false });
});

describe('ProjectsPage', () => {
  it('shows an empty state and opens the add project dialog', async () => {
    mockCommands({
      projects_list: () => [],
      discovery_search: () => makeSearchResponse([]),
      installed_list: () => [],
    });
    renderWithProviders(<ProjectsPage />);

    expect(await screen.findByText('No projects yet')).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: /Add project/i }));

    const dialog = await screen.findByRole('dialog');
    expect(within(dialog).getByRole('heading', { name: 'Add project' })).toBeInTheDocument();
    expect(within(dialog).getByLabelText('Project folder')).toBeInTheDocument();
  });

  it('renders pinned tools, previews both scripts, generates them and plans installation', async () => {
    const project = makeProject();
    const warning = 'ripgrep 16.0.0 is not installed yet at C:\\DevForge\\tools\\ripgrep\\16.0.0';
    const activation = makeProjectActivation({ warnings: [warning] });
    const plan = makePlan({
      requests: [{ packageId: 'ripgrep', version: '16.0.0' }],
      steps: [makeStep()],
    });
    mockCommands({
      projects_list: () => [project],
      discovery_search: () => catalogue,
      installed_list: () => [makeInstalledView()],
      project_activation_preview: () => activation,
      project_generate_scripts: () => activation,
      project_plan: () => plan,
    });
    renderWithProviders(<ProjectsPage />);

    expect(await screen.findByRole('heading', { name: 'demo-app' })).toBeInTheDocument();
    // Pinned row shows catalogue metadata and install state.
    expect(screen.getAllByText('ripgrep').length).toBeGreaterThan(0);
    expect(screen.getByText('v16.0.0')).toBeInTheDocument();
    expect(screen.getByText('Installed')).toBeInTheDocument();

    // Preview warnings and the PowerShell script body.
    expect(await screen.findByText(warning)).toBeInTheDocument();
    expect(screen.getByText('Pins that will not add PATH entries')).toBeInTheDocument();
    expect(
      screen.getByText(/DevForge Activation Script/),
    ).toBeInTheDocument();

    // Switch to the Bash preview.
    fireEvent.click(screen.getByRole('tab', { name: 'Bash' }));
    expect(await screen.findByText(/export PATH=/)).toBeInTheDocument();
    fireEvent.click(screen.getByRole('tab', { name: 'PowerShell' }));
    expect(await screen.findByText(/\$env:PATH/)).toBeInTheDocument();

    // Generate scripts writes both files and updates the preview.
    fireEvent.click(screen.getByRole('button', { name: /Generate scripts/i }));
    await waitFor(() => expect(callsFor('project_generate_scripts')).toHaveLength(1));
    expect(callsFor('project_generate_scripts')[0]).toEqual({ id: 'proj-1' });

    // Install pinned plans the pinned toolchain and opens the shared plan dialog.
    fireEvent.click(screen.getByRole('button', { name: /Install pinned/i }));
    await waitFor(() => expect(callsFor('project_plan')).toHaveLength(1));
    expect(callsFor('project_plan')[0]).toEqual({ id: 'proj-1' });
    await waitFor(() => expect(useAppStore.getState().pendingPlan).toEqual(plan));
    expect(useAppStore.getState().pendingPlanTitle).toBe('demo-app pinned tools');
  });

  it('pins and unpins catalogue versions', async () => {
    let project: ProjectConfig = makeProject();
    mockCommands({
      projects_list: () => [project],
      discovery_search: () => catalogue,
      installed_list: () => [],
      project_activation_preview: () =>
        makeProjectActivation({ warnings: ['some warning'] }),
      project_pin_version: ({ packageId, version }: { packageId: string; version: string }) => {
        project = {
          ...project,
          pinnedVersions: { ...project.pinnedVersions, [packageId]: version },
        };
        return project;
      },
      project_unpin_version: ({ packageId }: { packageId: string }) => {
        const next = { ...project.pinnedVersions };
        delete next[packageId];
        project = { ...project, pinnedVersions: next };
        return project;
      },
    });
    renderWithProviders(<ProjectsPage />);

    await screen.findByRole('heading', { name: 'demo-app' });
    expect(screen.getByText('Not installed')).toBeInTheDocument();

    // Selecting a package preselects its catalogue default version.
    fireEvent.change(screen.getByLabelText('Package to pin'), { target: { value: 'fd' } });
    const versionSelect = screen.getByLabelText('Version to pin') as HTMLSelectElement;
    expect(versionSelect.value).toBe('10.5.2');

    fireEvent.change(versionSelect, { target: { value: '10.5.1' } });
    fireEvent.click(screen.getByRole('button', { name: /Pin version/i }));

    await waitFor(() => expect(callsFor('project_pin_version')).toHaveLength(1));
    expect(callsFor('project_pin_version')[0]).toEqual({
      id: 'proj-1',
      packageId: 'fd',
      version: '10.5.1',
    });
    // The pin list refreshes with the new pin and the button becomes Update pin.
    expect((await screen.findAllByText('v10.5.1')).length).toBeGreaterThan(0);
    expect(await screen.findByRole('button', { name: /Update pin/i })).toBeInTheDocument();

    fireEvent.click(screen.getByRole('button', { name: 'Unpin fd' }));
    await waitFor(() => expect(callsFor('project_unpin_version')).toHaveLength(1));
    expect(callsFor('project_unpin_version')[0]).toEqual({ id: 'proj-1', packageId: 'fd' });
    await waitFor(() =>
      expect(screen.queryByRole('button', { name: 'Unpin fd' })).not.toBeInTheDocument(),
    );
  });

  it('scans a folder, applies selected suggestions and creates a project', async () => {
    let projects: ProjectConfig[] = [];
    mockCommands({
      projects_list: () => projects,
      discovery_search: () => catalogue,
      installed_list: () => [],
      project_scan: () => makeProjectScan(),
      project_create: ({ name, path }: { name: string; path: string }) => {
        const created = makeProject({
          id: 'proj-2',
          name,
          path,
          pinnedVersions: {},
          createdAt: '2026-02-01T09:00:00.000Z',
          updatedAt: '2026-02-01T09:00:00.000Z',
        });
        projects = [created];
        return created;
      },
      project_pin_version: ({
        id,
        packageId,
        version,
      }: {
        id: string;
        packageId: string;
        version: string;
      }) => {
        projects = projects.map((item) =>
          item.id === id
            ? { ...item, pinnedVersions: { ...item.pinnedVersions, [packageId]: version } }
            : item,
        );
        return projects[0];
      },
      project_activation_preview: () =>
        makeProjectActivation({ projectId: 'proj-2', warnings: [] }),
    });
    renderWithProviders(<ProjectsPage />);

    await screen.findByText('No projects yet');
    fireEvent.click(screen.getByRole('button', { name: /Add project/i }));
    const dialog = await screen.findByRole('dialog');

    fireEvent.change(within(dialog).getByLabelText('Project folder'), {
      target: { value: 'C:\\dev\\new-app' },
    });
    fireEvent.click(within(dialog).getByRole('button', { name: /Scan folder/i }));

    // Scan results populate the name and preselect matching pins.
    await waitFor(() => expect(callsFor('project_scan')).toHaveLength(1));
    expect(callsFor('project_scan')[0]).toEqual({ path: 'C:\\dev\\new-app' });
    expect(await within(dialog).findByText('Node.js')).toBeInTheDocument();
    expect((within(dialog).getByLabelText('Display name') as HTMLInputElement).value).toBe(
      'new-app',
    );
    expect(within(dialog).getAllByText('.nvmrc').length).toBeGreaterThan(0);
    const nodeCheckbox = within(dialog).getByRole('checkbox', {
      name: 'Pin Node.js',
    }) as HTMLInputElement;
    const rustCheckbox = within(dialog).getByRole('checkbox', {
      name: 'Pin Rust (rustup)',
    }) as HTMLInputElement;
    expect(nodeCheckbox.checked).toBe(true);
    expect(rustCheckbox.checked).toBe(true);

    // Deselect Rust before creating.
    fireEvent.click(rustCheckbox);
    expect(rustCheckbox.checked).toBe(false);

    fireEvent.click(within(dialog).getByRole('button', { name: /Create project/i }));
    await waitFor(() => expect(callsFor('project_create')).toHaveLength(1));
    expect(callsFor('project_create')[0]).toEqual({
      name: 'new-app',
      path: 'C:\\dev\\new-app',
    });
    await waitFor(() => expect(callsFor('project_pin_version')).toHaveLength(1));
    expect(callsFor('project_pin_version')[0]).toEqual({
      id: 'proj-2',
      packageId: 'nodejs',
      version: '26.15.1',
    });

    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());
    expect(await screen.findByRole('heading', { name: 'new-app' })).toBeInTheDocument();
  });

  it('confirms before removing a project record', async () => {
    let projects: ProjectConfig[] = [makeProject()];
    mockCommands({
      projects_list: () => projects,
      discovery_search: () => catalogue,
      installed_list: () => [],
      project_activation_preview: () => makeProjectActivation(),
      project_delete: ({ id }: { id: string }) => {
        projects = projects.filter((project) => project.id !== id);
        return null;
      },
    });
    renderWithProviders(<ProjectsPage />);

    await screen.findByRole('heading', { name: 'demo-app' });
    fireEvent.click(screen.getByRole('button', { name: /^Remove$/i }));
    const dialog = await screen.findByRole('dialog');
    expect(within(dialog).getByText(/Remove demo-app\?/)).toBeInTheDocument();
    fireEvent.click(within(dialog).getByRole('button', { name: /Remove project/i }));

    await waitFor(() => expect(callsFor('project_delete')).toHaveLength(1));
    expect(callsFor('project_delete')[0]).toEqual({ id: 'proj-1' });
    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());
    expect(await screen.findByText('No projects yet')).toBeInTheDocument();
  });
});
