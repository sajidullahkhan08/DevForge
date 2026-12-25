import { fireEvent, screen, waitFor, within } from '@testing-library/react';
import { describe, expect, it } from 'vitest';

import { HistoryPage } from './HistoryPage';
import { callsFor, mockCommands, renderWithProviders } from '@/test/helpers';
import type { Activity } from '@/lib/types';

const entries: Activity[] = [
  {
    id: 'a1',
    type: 'install',
    level: 'success',
    title: 'Installed ripgrep 16.0.0',
    message: 'Archive install verified',
    packageId: 'ripgrep',
    createdAt: '2026-01-15T09:00:00.000Z',
  },
  {
    id: 'a2',
    type: 'error',
    level: 'error',
    title: 'Failed to install bat',
    message: 'Checksum mismatch',
    packageId: 'bat',
    createdAt: '2026-01-15T08:00:00.000Z',
  },
];

describe('HistoryPage', () => {
  it('lists activity entries and filters by type and search', async () => {
    mockCommands({
      history_list: ({ filter }) => {
        if (filter?.type === 'error') return entries.filter((entry) => entry.type === 'error');
        if (filter?.search) return entries.filter((entry) => entry.title.includes(filter.search));
        return entries;
      },
    });
    renderWithProviders(<HistoryPage />);

    expect(await screen.findByText('Installed ripgrep 16.0.0')).toBeInTheDocument();
    expect(screen.getByText('Failed to install bat')).toBeInTheDocument();
    expect(screen.getByText('2 entries')).toBeInTheDocument();

    fireEvent.change(screen.getByLabelText('Filter by type'), { target: { value: 'error' } });
    await waitFor(() =>
      expect(callsFor('history_list').some((args) => args.filter?.type === 'error')).toBe(true),
    );
    expect(await screen.findByText('1 entry matching filters')).toBeInTheDocument();
    expect(screen.queryByText('Installed ripgrep 16.0.0')).not.toBeInTheDocument();

    fireEvent.change(screen.getByLabelText('Filter by type'), { target: { value: 'all' } });
    fireEvent.change(screen.getByLabelText('Search activity'), { target: { value: 'ripgrep' } });
    await waitFor(
      () => expect(callsFor('history_list').some((args) => args.filter?.search === 'ripgrep')).toBe(true),
      { timeout: 2000 },
    );
  });

  it('clears history after confirmation', async () => {
    mockCommands({
      history_list: () => entries,
      history_clear: () => 2,
    });
    renderWithProviders(<HistoryPage />);

    await screen.findByText('Installed ripgrep 16.0.0');
    fireEvent.click(screen.getByRole('button', { name: /Clear history/i }));
    const dialog = await screen.findByRole('dialog');
    expect(dialog).toHaveTextContent('Clear all history?');
    fireEvent.click(within(dialog).getByRole('button', { name: /Clear history/i }));

    await waitFor(() => expect(callsFor('history_clear')).toHaveLength(1));
    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());
  });

  it('shows an empty state with no activity', async () => {
    mockCommands({ history_list: () => [] });
    renderWithProviders(<HistoryPage />);
    expect(await screen.findByText('No activity yet')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: /Clear history/i })).toBeDisabled();
  });
});
