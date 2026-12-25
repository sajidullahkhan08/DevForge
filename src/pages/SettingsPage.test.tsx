import { fireEvent, screen, waitFor, within } from '@testing-library/react';
import { describe, expect, it } from 'vitest';

import { SettingsPage } from './SettingsPage';
import { callsFor, mockCommands, renderWithProviders } from '@/test/helpers';
import { makeConfig, makeHealth } from '@/test/fixtures';
import { applyTheme } from '@/lib/utils';

describe('SettingsPage', () => {
  it('edits settings, saves a patch and resets to defaults', async () => {
    const config = makeConfig();
    mockCommands({
      settings_get: () => config,
      system_health: () => makeHealth(),
      settings_update: ({ patch }) => ({ ...config, ...patch }),
      settings_reset: () => makeConfig({ theme: 'system', installDir: 'C:\\DevForge\\tools' }),
    });

    renderWithProviders(<SettingsPage />);

    expect(await screen.findByText('Appearance')).toBeInTheDocument();
    expect(screen.getByText('All settings are saved.')).toBeInTheDocument();
    expect(await screen.findByText('Windows 11 Pro')).toBeInTheDocument();
    await waitFor(() => expect(screen.getByText('All settings are saved.')).toBeInTheDocument());

    // Edit the install directory and toggle auto-verify off.
    fireEvent.change(screen.getByLabelText('Managed install directory'), {
      target: { value: 'D:\\Tools' },
    });
    fireEvent.click(screen.getByRole('switch', { name: /Verify installations automatically/i }));
    expect(screen.getByText('You have unsaved changes.')).toBeInTheDocument();

    fireEvent.click(screen.getByRole('button', { name: /Save settings/i }));
    await waitFor(() => expect(callsFor('settings_update')).toHaveLength(1));
    const patch = callsFor('settings_update')[0]?.patch;
    expect(patch).toMatchObject({
      installDir: 'D:\\Tools',
      autoVerify: false,
      theme: 'dark',
      concurrentDownloads: 3,
      confirmInstall: true,
    });
    await waitFor(() => expect(screen.getByText('All settings are saved.')).toBeInTheDocument());

    // Theme change applies immediately to the document.
    fireEvent.change(screen.getByLabelText('Theme'), { target: { value: 'light' } });
    expect(document.documentElement.classList.contains('dark')).toBe(true);
    fireEvent.click(screen.getByRole('button', { name: /Save settings/i }));
    await waitFor(() => expect(callsFor('settings_update')).toHaveLength(2));
    await waitFor(() => expect(document.documentElement.classList.contains('dark')).toBe(false));
    applyTheme('dark');

    // Reset asks for confirmation first.
    fireEvent.click(screen.getByRole('button', { name: /Reset to defaults/i }));
    const dialog = await screen.findByRole('dialog');
    expect(dialog).toHaveTextContent('Reset all settings to defaults?');
    fireEvent.click(within(dialog).getByRole('button', { name: /Reset settings/i }));
    await waitFor(() => expect(callsFor('settings_reset')).toHaveLength(1));
    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());
    expect(screen.getByLabelText('Managed install directory')).toHaveValue('C:\\DevForge\\tools');
  });

  it('clamps concurrent downloads between 1 and 3', async () => {
    mockCommands({
      settings_get: () => makeConfig(),
      system_health: () => makeHealth(),
      settings_update: ({ patch }) => ({ ...makeConfig(), ...patch }),
    });
    renderWithProviders(<SettingsPage />);
    const input = await screen.findByLabelText('Concurrent downloads');
    fireEvent.change(input, { target: { value: '9' } });
    expect(input).toHaveValue(3);
    fireEvent.change(input, { target: { value: '0' } });
    expect(input).toHaveValue(1);
    fireEvent.change(input, { target: { value: '2' } });
    fireEvent.click(screen.getByRole('button', { name: /Save settings/i }));
    await waitFor(() =>
      expect(callsFor('settings_update')[0]?.patch).toMatchObject({ concurrentDownloads: 2 }),
    );
  });
});
