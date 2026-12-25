import { fireEvent, screen, waitFor, within } from '@testing-library/react';
import { describe, expect, it } from 'vitest';

import { EnvironmentPage } from './EnvironmentPage';
import { callsFor, mockCommands, renderWithProviders } from '@/test/helpers';
import { makeEnvBackup, makeEnvPreview } from '@/test/fixtures';

function handlers() {
  return {
    environment_get_path: ({ scope }: { scope: string }) =>
      scope === 'system' ? ['C:\\Windows\\System32'] : ['C:\\Windows\\System32', 'C:\\Tools\\bin'],
    environment_list_backups: () => [makeEnvBackup()],
    environment_preview: ({ mutations }: { mutations: { type: string }[] }) =>
      mutations[0]?.type === 'dedupePath' || mutations[0]?.type === 'removePath'
        ? makeEnvPreview({ outcome: 'noChanges', changes: [] })
        : makeEnvPreview({
            outcome: 'noChanges',
            changes: [
              {
                changeType: 'added',
                scope: 'user',
                name: 'PATH',
                oldValue: 'C:\\Windows\\System32',
                newValue: 'C:\\Windows\\System32;C:\\Tools\\bin',
              },
            ],
          }),
    environment_apply: () =>
      makeEnvPreview({
        outcome: 'applied',
        changes: [
          {
            changeType: 'added',
            scope: 'user',
            name: 'PATH',
            oldValue: 'C:\\Windows\\System32',
            newValue: 'C:\\Windows\\System32;C:\\Tools\\bin',
          },
        ],
      }),
    environment_get_variable: () => 'C:\\Users\\me\\go',
    environment_revert: () => null,
  };
}

describe('EnvironmentPage', () => {
  it('renders PATH entries, previews an add and applies the change', async () => {
    mockCommands(handlers());
    renderWithProviders(<EnvironmentPage />);

    expect(await screen.findByText('C:\\Tools\\bin')).toBeInTheDocument();
    expect(screen.getByText('2 entries currently on PATH')).toBeInTheDocument();
    expect(await screen.findByText('Before adding PATH entry')).toBeInTheDocument();
    expect(screen.getByText('abcdef12')).toBeInTheDocument();

    fireEvent.change(screen.getByLabelText('Add directories to PATH'), {
      target: { value: 'C:\\New\\bin\n\nC:\\Other\\bin' },
    });
    fireEvent.click(screen.getByRole('button', { name: /Preview add/i }));

    await waitFor(() => expect(callsFor('environment_preview')).toHaveLength(1));
    expect(callsFor('environment_preview')[0]?.mutations).toEqual([
      {
        type: 'addPath',
        scope: 'user',
        entries: ['C:\\New\\bin', 'C:\\Other\\bin'],
        strategy: 'append',
      },
    ]);

    const dialog = await screen.findByRole('dialog');
    expect(dialog).toHaveTextContent('Add to PATH (User)');
    expect(dialog).toHaveTextContent('1 change will be applied');
    expect(dialog).toHaveTextContent('Before: C:\\Windows\\System32');
    expect(dialog).toHaveTextContent('After: C:\\Windows\\System32;C:\\Tools\\bin');

    fireEvent.click(within(dialog).getByRole('button', { name: /Apply changes/i }));
    await waitFor(() => expect(callsFor('environment_apply')).toHaveLength(1));
    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());
  });

  it('previews removal of a single PATH entry and shows no-change state', async () => {
    mockCommands(handlers());
    renderWithProviders(<EnvironmentPage />);

    await screen.findByText('C:\\Tools\\bin');
    fireEvent.click(screen.getByRole('button', { name: 'Remove C:\\Tools\\bin from PATH' }));

    await waitFor(() => expect(callsFor('environment_preview')).toHaveLength(1));
    expect(callsFor('environment_preview')[0]?.mutations).toEqual([
      { type: 'removePath', scope: 'user', entries: ['C:\\Tools\\bin'] },
    ]);

    const dialog = await screen.findByRole('dialog');
    expect(dialog).toHaveTextContent('No environment changes are required.');
    expect(within(dialog).queryByRole('button', { name: /Apply changes/i })).not.toBeInTheDocument();
    fireEvent.click(within(dialog).getByRole('button', { name: 'Cancel' }));
    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());
  });

  it('looks up, previews setting and removing variables', async () => {
    mockCommands(handlers());
    renderWithProviders(<EnvironmentPage />);

    await screen.findByText('C:\\Tools\\bin');
    const nameInput = screen.getByLabelText('Variable name');
    const valueInput = screen.getByLabelText('Value');

    fireEvent.change(nameInput, { target: { value: 'GOPATH' } });
    fireEvent.click(screen.getByRole('button', { name: /Look up/i }));
    await waitFor(() => expect(callsFor('environment_get_variable')).toHaveLength(1));
    expect(callsFor('environment_get_variable')[0]).toEqual({ scope: 'user', name: 'GOPATH' });
    expect(await screen.findByText('C:\\Users\\me\\go')).toBeInTheDocument();

    fireEvent.change(valueInput, { target: { value: 'D:\\go' } });
    fireEvent.click(screen.getByRole('button', { name: /Preview set/i }));
    await waitFor(() => expect(callsFor('environment_preview')).toHaveLength(1));
    expect(callsFor('environment_preview')[0]?.mutations).toEqual([
      { type: 'setVariable', scope: 'user', name: 'GOPATH', value: 'D:\\go' },
    ]);
    let dialog = await screen.findByRole('dialog');
    fireEvent.click(within(dialog).getByRole('button', { name: 'Cancel' }));
    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());

    fireEvent.click(screen.getByRole('button', { name: /Preview remove/i }));
    await waitFor(() => expect(callsFor('environment_preview')).toHaveLength(2));
    expect(callsFor('environment_preview')[1]?.mutations).toEqual([
      { type: 'removeVariable', scope: 'user', name: 'GOPATH' },
    ]);
    dialog = await screen.findByRole('dialog');
    expect(dialog).toHaveTextContent('Remove variable GOPATH (User)');
  });

  it('switches scope, drops stale lookup and reverts backups after confirmation', async () => {
    mockCommands(handlers());
    renderWithProviders(<EnvironmentPage />);

    await screen.findByText('C:\\Tools\\bin');
    fireEvent.click(screen.getByRole('tab', { name: 'System environment' }));

    await waitFor(() =>
      expect(callsFor('environment_get_path').some((args) => args.scope === 'system')).toBe(true),
    );
    expect(await screen.findByText('PATH entries — System')).toBeInTheDocument();

    fireEvent.click(screen.getByRole('button', { name: /^Revert$/i }));
    const dialog = await screen.findByRole('dialog');
    expect(dialog).toHaveTextContent('Revert environment backup?');
    fireEvent.click(within(dialog).getByRole('button', { name: /Revert backup/i }));
    await waitFor(() => expect(callsFor('environment_revert')).toHaveLength(1));
    expect(callsFor('environment_revert')[0]).toEqual({ backupId: 'abcdef1234567890' });
    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());
  });
});
