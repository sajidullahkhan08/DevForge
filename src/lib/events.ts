// Bridge for backend-emitted events. Outside the Tauri webview (browser dev /
// tests) subscribing is a silent no-op.

import { listen } from '@tauri-apps/api/event';

import type { QueueEvent } from './types';

export function onQueueEvent(handler: (event: QueueEvent) => void): () => void {
  let unlisten: (() => void) | null = null;
  let disposed = false;
  try {
    const pending = listen<QueueEvent>('queue:event', (event) => handler(event.payload));
    pending
      .then((fn) => {
        if (disposed) fn();
        else unlisten = fn;
      })
      .catch(() => {
        // Not running inside Tauri.
      });
  } catch {
    // Not running inside Tauri.
  }
  return () => {
    disposed = true;
    if (unlisten) unlisten();
  };
}
