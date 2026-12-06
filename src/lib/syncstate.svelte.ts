import { api } from './api';
import { refreshLibrary } from './session.svelte';
import type { SyncInfo } from './types';

export const syncState = $state({ provider: '' as string, running: false, error: null as string | null, info: null as SyncInfo | null, lastAt: 0 });

export async function pollSync() {
  try {
    const info = await api.syncInfo();
    const finished = info.status.last?.finishedAt ?? 0;
    const gotNew = finished > syncState.lastAt && (info.status.last?.newEvents ?? 0) > 0;
    syncState.info = info;
    syncState.provider = info.config.provider;
    syncState.running = info.status.running;
    syncState.error = info.status.error;
    syncState.lastAt = finished;
    if (gotNew) refreshLibrary();
  } catch {
    /* ignore */
  }
}

setInterval(pollSync, 15_000);
