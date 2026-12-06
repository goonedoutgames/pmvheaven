import { api } from './api';
import type { Account, AppInfo, Video } from './types';
import { fail } from './toast.svelte';

export const session = $state<{ info: AppInfo | null; account: Account | null; ready: boolean }>({
  info: null,
  account: null,
  ready: false,
});

/** Synced personal state, kept in memory for instant badges. */
export const lib = $state<{
  progress: Record<string, [number, number]>;
  fav: Set<string>;
  wl: Set<string>;
  hidden: Set<string>;
  blocked: Set<string>;
  subs: Set<string>;
  liked: Record<string, 'like' | 'dislike' | undefined>;
}>({ progress: {}, fav: new Set(), wl: new Set(), hidden: new Set(), blocked: new Set(), subs: new Set(), liked: {} });

export async function boot() {
  try {
    session.info = await api.appInfo();
    session.account = session.info.account;
  } catch (e) {
    fail(e);
  }
  session.ready = true;
  await refreshLibrary();
  if (session.account) {
    api.refreshAccount().then((a) => (session.account = a)).catch(() => {});
    refreshSubs();
  }
}

export async function refreshLibrary() {
  const [progress, fav, wl, hidden, blocked] = await Promise.all([
    api.progressMap(),
    api.markKeys('fav'),
    api.markKeys('wl'),
    api.markKeys('hide'),
    api.markKeys('block'),
  ]).catch((e) => (fail(e), [{}, [], [], [], []] as const));
  lib.progress = progress as Record<string, [number, number]>;
  lib.fav = new Set(fav);
  lib.wl = new Set(wl);
  lib.hidden = new Set(hidden);
  lib.blocked = new Set(blocked);
}

export async function refreshSubs() {
  if (!session.account) return (lib.subs = new Set());
  try {
    const r = await api.call<{ subscriptions?: string[] }>('GET', '/users/subscription-ids');
    lib.subs = new Set(r.subscriptions ?? []);
  } catch {
    /* optional */
  }
}

export async function toggleMark(kind: 'fav' | 'wl' | 'hide', video: Video) {
  const field = kind === 'hide' ? 'hidden' : kind;
  const set = lib[field];
  const on = !set.has(video.id);
  const next = new Set(set);
  on ? next.add(video.id) : next.delete(video.id);
  lib[field] = next;
  try {
    await api.markSet(kind, video.id, on, video);
  } catch (e) {
    lib[field] = set;
    fail(e);
  }
  return on;
}

export async function toggleBlock(uploader: string) {
  const on = !lib.blocked.has(uploader);
  const next = new Set(lib.blocked);
  on ? next.add(uploader) : next.delete(uploader);
  lib.blocked = next;
  await api.markSet('block', uploader, on).catch(fail);
  return on;
}

export const signedIn = () => !!session.account;
