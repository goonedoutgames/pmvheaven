/**
 * Browse filters. The route's query string *is* the filter state (so back /
 * forward, bookmarks and saved presets all just work); `toApiQuery` expands
 * the few UI-level shorthands into PMVHaven `/api/videos` parameters.
 */
import type { Query } from './types';

export const SORTS = [
  ['-releaseDate', 'Newest'],
  ['-bayesianRating', 'Top rated'],
  ['-views', 'Most viewed'],
  ['-likes', 'Most liked'],
  ['releaseDate', 'Oldest'],
  ['views', 'Least viewed'],
] as const;

export const UPLOADED = [
  ['', 'Any time'],
  ['today', 'Today'],
  ['7d', 'Past week'],
  ['30d', 'Past month'],
  ['365d', 'Past year'],
] as const;

export const QUALITIES = ['SD', 'HD', 'FHD', 'QHD', '4K'] as const;
export const ASPECTS = ['16:9', '9:16', '4:3', '1:1'] as const;

/** Tri-state chips: param prefix pairs (include / exclude). */
export const CHIPS: { key: string; label: string; inc: string; exc: string | null; auth?: boolean }[] = [
  { key: 'gay', label: 'Gay', inc: 'includeGay', exc: 'excludeGay' },
  { key: 'trans', label: 'Trans', inc: 'includeTrans', exc: 'excludeTrans' },
  { key: 'voice', label: 'Voice-over', inc: 'includeVoiceOver', exc: 'excludeVoiceOver' },
  { key: 'remix', label: 'Remix', inc: 'includeRemix', exc: 'excludeRemix' },
  { key: 'extreme', label: 'Extreme', inc: 'includeExtreme', exc: 'excludeExtreme' },
  { key: 'promo', label: 'Promo', inc: 'includePromotional', exc: 'excludePromotional' },
  { key: 'sfw', label: 'Non-nude', inc: 'nonNudeOnly', exc: 'includeExplicit' },
  { key: 'funscript', label: 'Funscript', inc: 'funscriptOnly', exc: 'excludeFunscript' },
  { key: 'watched', label: 'Watched', inc: 'watchedOnly', exc: 'excludeWatched', auth: true },
  { key: 'subs', label: 'Subscriptions', inc: 'subscribedOnly', exc: null, auth: true },
  { key: 'favs', label: 'Favorites', inc: 'favoritesOnly', exc: null, auth: true },
];

export const DURATIONS = [
  ['', '', 'Any'],
  ['', '3', '< 3 min'],
  ['3', '6', '3–6 min'],
  ['6', '15', '6–15 min'],
  ['15', '', '15+ min'],
] as const;

/** UI-level keys stored in the route (everything else is passed through). */
const UI_KEYS = new Set(['uploaded', 'quality', 'music', 'durMin', 'durMax', 'q', 'view']);

export function chipState(p: URLSearchParams, chip: (typeof CHIPS)[number]): 0 | 1 | 2 {
  if (p.get(chip.inc) === 'true') return 1;
  if (chip.exc && p.get(chip.exc) === 'true') return 2;
  return 0;
}

export function cycleChip(p: URLSearchParams, chip: (typeof CHIPS)[number]) {
  const s = chipState(p, chip);
  p.delete(chip.inc);
  if (chip.exc) p.delete(chip.exc);
  const nextS = chip.exc ? (s + 1) % 3 : s === 0 ? 1 : 0;
  if (nextS === 1) p.set(chip.inc, 'true');
  if (nextS === 2 && chip.exc) p.set(chip.exc, 'true');
}

export const list = (p: URLSearchParams, k: string) => (p.get(k) || '').split(',').map((s) => s.trim()).filter(Boolean);

export function setList(p: URLSearchParams, k: string, items: string[]) {
  const v = [...new Set(items.map((s) => s.trim()).filter(Boolean))].join(',');
  v ? p.set(k, v) : p.delete(k);
}

function uploadedFrom(preset: string): string | null {
  const now = new Date();
  const days: Record<string, number> = { '7d': 7, '30d': 30, '365d': 365 };
  if (preset === 'today') {
    now.setHours(0, 0, 0, 0);
    return now.toISOString();
  }
  if (days[preset]) return new Date(Date.now() - days[preset] * 86400_000).toISOString();
  return null;
}

function qualityRange(qs: string[]): [number | null, number | null] {
  if (!qs.length) return [null, null];
  const ranges: Record<string, [number, number]> = { SD: [0, 719], HD: [720, 1079], FHD: [1080, 1439], QHD: [1440, 2159], '4K': [2160, 100000] };
  const sel = qs.map((q) => ranges[q]).filter(Boolean);
  const lo = Math.min(...sel.map((r) => r[0]));
  const hi = Math.max(...sel.map((r) => r[1]));
  return [lo > 0 ? lo : null, hi < 100000 ? hi : null];
}

export function toApiQuery(p: URLSearchParams, page: number, limit = 36): Query {
  const out: Query = [['page', String(page)], ['limit', String(limit)]];
  if (!p.get('sort')) out.push(['sort', '-releaseDate']);
  for (const [k, v] of p) if (!UI_KEYS.has(k) && v) out.push([k, v]);
  if (!p.get('tagMode')) out.push(['tagMode', 'OR']);
  const from = uploadedFrom(p.get('uploaded') || '');
  if (from) out.push(['uploadDateFrom', from]);
  const [lo, hi] = qualityRange(list(p, 'quality'));
  if (lo) out.push(['minHeight', String(lo)]);
  if (hi) out.push(['maxHeight', String(hi)]);
  const dmin = Number(p.get('durMin') || 0);
  const dmax = Number(p.get('durMax') || 0);
  if (dmin) out.push(['durationMin', String(dmin * 60)]);
  if (dmax) out.push(['durationMax', String(dmax * 60)]);
  const music = (p.get('music') || '').trim();
  if (music) {
    const [artist, song] = music.split(' - ').map((s) => s.trim());
    if (artist) out.push(['musicArtist', artist]);
    if (song) out.push(['musicSong', song]);
  }
  return out;
}

/** Count of active (non-sort) filters for the badge. */
export function activeCount(p: URLSearchParams): number {
  let n = 0;
  for (const [k, v] of p) if (v && !['sort', 'q', 'view', 'tagMode', 'expandTags'].includes(k)) n++;
  return n;
}

export function needsAuth(p: URLSearchParams) {
  return CHIPS.some((c) => c.auth && chipState(p, c) !== 0) || p.get('personalizedOnly') === 'true';
}
