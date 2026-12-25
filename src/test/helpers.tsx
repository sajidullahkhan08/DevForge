import { QueryClientProvider } from '@tanstack/react-query';
import { render } from '@testing-library/react';
import { MemoryRouter } from 'react-router-dom';
import type { ReactElement, ReactNode } from 'react';
import { vi } from 'vitest';
import { invoke } from '@tauri-apps/api/core';

import { createQueryClient } from '@/App';

type InvokeArgs = Record<string, unknown> | undefined;
// Handlers often destructure a narrow, typed subset of the arguments.
// eslint-disable-next-line @typescript-eslint/no-explicit-any
type Handler = (args: any) => unknown;

const invokeMock = invoke as unknown as {
  mockImplementation: (fn: (cmd: string, args?: InvokeArgs) => Promise<unknown>) => void;
  mockClear: () => void;
};

/** Route every `invoke(cmd, args)` call to a handler from `handlers`. */
export function mockCommands(handlers: Record<string, Handler>): void {
  invokeMock.mockImplementation(async (cmd: string, args?: InvokeArgs) => {
    const handler = handlers[cmd];
    if (!handler) throw new Error(`Unhandled Tauri command: ${cmd}`);
    return handler(args ?? {});
  });
}

export function mockInvoke() {
  return invoke as unknown as ReturnType<typeof vi.fn>;
}

/** Calls recorded for a given command name. */
export function callsFor(cmd: string): Record<string, any>[] {
  const mock = invoke as unknown as { mock: { calls: [string, InvokeArgs][] } };
  return mock.mock.calls.filter(([name]) => name === cmd).map(([, args]) => args as Record<string, any>);
}

export function renderWithProviders(
  ui: ReactElement,
  options: { route?: string } = {},
): { queryClient: ReturnType<typeof createQueryClient> } {
  const queryClient = createQueryClient();
  queryClient.setDefaultOptions({
    queries: { retry: false, staleTime: 0, gcTime: Infinity, refetchOnWindowFocus: false },
    mutations: { retry: false },
  });
  const wrapper = ({ children }: { children: ReactNode }) => (
    <QueryClientProvider client={queryClient}>
      <MemoryRouter initialEntries={[options.route ?? '/']}>{children}</MemoryRouter>
    </QueryClientProvider>
  );
  render(ui, { wrapper });
  return { queryClient };
}
