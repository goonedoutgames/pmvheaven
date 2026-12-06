import { invoke } from '@tauri-apps/api/core';
import type {
  Account, AppInfo, HistoryItem, LibraryStats, MarkItem, Page, Query, SyncInfo, SyncReport, Video, VideoDetail,
} from './types';

/** Short-lived in-memory cache for GETs so back/forward navigation is instant. */
const cache = new Map<string, { at: number; value: Promise<unknown> }>();
function cached<T>(key: string, ttlMs: number, fn: () => Promise<T>): Promise<T> {
  const hit = cache.get(key);
  if (hit && Date.now() - hit.at < ttlMs) return hit.value as Promise<T>;
  const value = fn().catch((e) => {
    cache.delete(key);
    throw e;
  });
  cache.set(key, { at: Date.now(), value });
  if (cache.size > 300) cache.delete(cache.keys().next().value!);
  return value;
}
export const clearApiCache = () => cache.clear();

const q = (o: Record<string, string | number | boolean | undefined | null>): Query =>
  Object.entries(o)
    .filter(([, v]) => v !== undefined && v !== null && v !== '')
    .map(([k, v]) => [k, String(v)]);

export const api = {
  appInfo: () => invoke<AppInfo>('app_info'),

  signIn: (email: string, password: string, remember: boolean) => invoke<Account>('auth_sign_in', { email, password, remember }),
  signOut: () => invoke<void>('auth_sign_out'),
  refreshAccount: () => invoke<Account | null>('auth_refresh'),
  accountSync: () => invoke<{ historyImported: number; favoritesImported: number; watchLaterImported: number; pushedToSite: number }>('account_sync'),

  videos: (query: Query) => cached('v:' + JSON.stringify(query), 60_000, () => invoke<Page<Video>>('videos_list', { query })),
  search: (query: Query) => cached('s:' + JSON.stringify(query), 60_000, () => invoke<Page<Video>>('videos_search', { query })),
  videosFrom: (path: string, query: Query = [], auth = false, ttl = 120_000) =>
    cached(`f:${path}:${auth}:${JSON.stringify(query)}`, ttl, () => invoke<Page<Video>>('videos_from', { path, query, auth })),
  video: (id: string) => invoke<VideoDetail>('video_get', { id }),
  bulk: (ids: string[]) => invoke<Video[]>('videos_bulk', { ids }),
  trending: (period = '24h', limit = 40) => api.videosFrom('/videos/trending', q({ period, limit })),
  related: (id: string) => api.videosFrom(`/videos/${id}/recommendations-es`, [], false, 600_000),
  random: (limit = 24) => invoke<Page<Video>>('videos_from', { path: '/videos/random', query: q({ limit }), auth: false }),

  /** Allow-listed passthrough to any PMVHaven endpoint. */
  call: <T = any>(method: string, path: string, query?: Record<string, any>, body?: unknown, timeoutMs?: number) =>
    invoke<T>('api', { method, path, query: query ? q(query) : null, body: body ?? null, timeoutMs: timeoutMs ?? null }),
  get: <T = any>(path: string, query?: Record<string, any>, ttl = 60_000) =>
    cached(`g:${path}:${JSON.stringify(query ?? {})}`, ttl, () => api.call<T>('GET', path, query)),
  rate: (id: string, action: 'like' | 'unlike' | 'dislike' | 'undislike') => invoke<any>('video_rate', { id, action }),

  playStarted: (video: Video) => invoke<void>('play_started', { video }),
  playProgress: (id: string, position: number, duration: number, commit: boolean) =>
    invoke<void>('play_progress', { id, position, duration, commit }),
  resumePosition: (id: string) => invoke<[number, number] | null>('resume_position', { id }),

  history: (limit: number, offset: number, qtext?: string) => invoke<HistoryItem[]>('history_list', { limit, offset, q: qtext ?? null }),
  historyRemove: (ids: string[]) => invoke<void>('history_remove', { ids }),
  historyClear: (alsoSite: boolean) => invoke<void>('history_clear', { alsoSite }),
  progressMap: () => invoke<Record<string, [number, number]>>('progress_map'),
  marks: (kind: string) => invoke<MarkItem[]>('marks_list', { kind }),
  markKeys: (kind: string) => invoke<string[]>('mark_keys', { kind }),
  markSet: (kind: string, key: string, on: boolean, video?: Video | null, data?: unknown) =>
    invoke<void>('mark_set', { kind, key, on, video: video ?? null, data: data ?? null }),
  stats: () => invoke<LibraryStats>('library_stats'),

  syncInfo: () => invoke<SyncInfo>('sync_info'),
  syncNow: () => invoke<SyncReport | null>('sync_now'),
  syncConnect: (provider: string, localPath?: string) => invoke<SyncInfo>('sync_connect', { provider, localPath: localPath ?? null }),
  syncSetKeys: (dropboxAppKey: string, googleClientId: string, googleClientSecret: string | null) =>
    invoke<void>('sync_set_keys', { dropboxAppKey, googleClientId, googleClientSecret }),

  v2Session: () => invoke<{ queue: Video[]; current: Video | null; at: number }>('v2_session'),
  importV2: (path?: string) => invoke<{ history: number; favorites: number; watchLater: number }>('import_v2', { path: path ?? null }),
  exportLibrary: (path: string) => invoke<number>('export_library', { path }),
  importLibrary: (path: string) => invoke<number>('import_library', { path }),
  resetLocal: () => invoke<void>('reset_local'),
  openExternal: (url: string) => invoke<void>('open_external', { url }),
  checkUpdate: () => invoke<{ latest: string; url: string; newer: boolean } | null>('check_update'),
};

export { q as toQuery };
