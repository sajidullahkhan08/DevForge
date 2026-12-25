import { fireEvent, screen, waitFor } from '@testing-library/react';
import { beforeEach, describe, expect, it } from 'vitest';

import { QueuePage } from './QueuePage';
import { callsFor, mockCommands, renderWithProviders } from '@/test/helpers';
import {
  makeProgressEvent,
  makeQueueItem,
  makeSnapshot,
} from '@/test/fixtures';
import { useQueueProgressStore } from '@/store/appStore';

const pending = makeQueueItem({ id: 'item-pending', packageId: 'ripgrep', position: 0, state: 'pending' });
const running = makeQueueItem({
  id: 'item-running',
  packageId: 'fd',
  position: 1,
  state: 'running',
  attempts: 1,
});
const failed = makeQueueItem({
  id: 'item-failed',
  packageId: 'bat',
  position: 2,
  state: 'failed',
  error: 'Checksum mismatch: expected abc, got def',
  attempts: 1,
});
const done = makeQueueItem({ id: 'item-done', packageId: 'uv', position: 3, state: 'completed' });

beforeEach(() => {
  useQueueProgressStore.setState({ events: {} });
});

describe('QueuePage', () => {
  it('renders queue items, progress events and controls', async () => {
    mockCommands({
      queue_snapshot: () =>
        makeSnapshot({
          items: [done, failed, running, pending],
          paused: false,
          runningItemId: 'item-running',
        }),
      queue_pause: () => null,
      queue_retry: () => null,
      queue_remove: () => null,
      queue_reorder: () => null,
      queue_retry_all_failed: () => 1,
      queue_clear_finished: () => 2,
    });
    useQueueProgressStore.setState({
      events: {
        'item-running': makeProgressEvent({ itemId: 'item-running', packageId: 'fd' }),
      },
    });

    renderWithProviders(<QueuePage />);

    expect(await screen.findByText('ripgrep')).toBeInTheDocument();
    expect(screen.getByText('fd')).toBeInTheDocument();
    expect(screen.getByText('bat')).toBeInTheDocument();
    expect(screen.getByText('uv')).toBeInTheDocument();
    // Progress from the event store for the running item.
    expect(screen.getByText('Downloading archive')).toBeInTheDocument();
    expect(screen.getByText('40%')).toBeInTheDocument();
    expect(screen.getByRole('progressbar')).toHaveAttribute('aria-valuenow', '40');
    // Error details for the failed item.
    expect(screen.getByText(/Checksum mismatch/)).toBeInTheDocument();
    // Summary counts.
    expect(screen.getByText(/1 pending · 1 running · 1 completed · 1 failed/)).toBeInTheDocument();

    // Order should be by position even though the snapshot was shuffled.
    const names = screen.getAllByRole('listitem').map((item) => item.textContent ?? '');
    expect(names[0]).toContain('ripgrep');
    expect(names[1]).toContain('fd');
    expect(names[2]).toContain('bat');
    expect(names[3]).toContain('uv');

    fireEvent.click(screen.getByRole('button', { name: /^Pause$/i }));
    await waitFor(() => expect(callsFor('queue_pause')).toHaveLength(1));

    fireEvent.click(screen.getByRole('button', { name: /^Retry$/i }));
    await waitFor(() =>
      expect(callsFor('queue_retry')[0]).toEqual({ itemId: 'item-failed' }),
    );

    fireEvent.click(screen.getByRole('button', { name: /^Move down$/i }));
    await waitFor(() =>
      expect(callsFor('queue_reorder')[0]).toEqual({ itemId: 'item-pending', direction: 'down' }),
    );

    fireEvent.click(screen.getByRole('button', { name: /^Cancel install$/i }));
    await waitFor(() =>
      expect(callsFor('queue_cancel')[0]).toEqual({ itemId: 'item-running' }),
    );

    fireEvent.click(screen.getByRole('button', { name: /^Retry failed \(1\)$/i }));
    await waitFor(() => expect(callsFor('queue_retry_all_failed')).toHaveLength(1));

    fireEvent.click(screen.getByRole('button', { name: /^Clear finished \(2\)$/i }));
    await waitFor(() => expect(callsFor('queue_clear_finished')).toHaveLength(1));
  });

  it('shows pause banner and resume action when the queue is paused', async () => {
    mockCommands({
      queue_snapshot: () =>
        makeSnapshot({ items: [pending], paused: true, runningItemId: null }),
      queue_resume: () => null,
    });
    renderWithProviders(<QueuePage />);

    expect(await screen.findByText(/The queue is paused/)).toBeInTheDocument();
    expect(screen.getByText('Paused')).toBeInTheDocument();
    fireEvent.click(screen.getByRole('button', { name: /^Resume$/i }));
    await waitFor(() => expect(callsFor('queue_resume')).toHaveLength(1));
  });

  it('shows an empty state when the queue has no items', async () => {
    mockCommands({ queue_snapshot: () => makeSnapshot() });
    renderWithProviders(<QueuePage />);
    expect(await screen.findByText('The queue is empty')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: /Discover packages/i })).toBeInTheDocument();
  });

  it('disables reorder arrows at the edges and removes pending items', async () => {
    mockCommands({
      queue_snapshot: () => makeSnapshot({ items: [pending] }),
      queue_remove: () => null,
    });
    renderWithProviders(<QueuePage />);

    await screen.findByText('ripgrep');
    const moveUp = screen.getByRole('button', { name: /^Move up$/i });
    expect(moveUp).toBeDisabled();
    const moveDown = screen.getByRole('button', { name: /^Move down$/i });
    expect(moveDown).toBeDisabled();

    fireEvent.click(screen.getByRole('button', { name: /^Remove from queue$/i }));
    await waitFor(() =>
      expect(callsFor('queue_remove')[0]).toEqual({ itemId: 'item-pending' }),
    );
  });
});
