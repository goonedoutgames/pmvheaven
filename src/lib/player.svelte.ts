import { api } from './api';
import { prefs } from './prefs.svelte';
import { lib } from './session.svelte';
import { fail, toast } from './toast.svelte';
import type { Video, VideoDetail } from './types';

const KEY = 'pmvh.player.v3';

interface Persisted {
  queue: Video[];
  current: Video | null;
  at: number;
  played: Video[];
}

function load(): Persisted {
  try {
    const p = JSON.parse(localStorage.getItem(KEY) || '{}');
    return { queue: p.queue ?? [], current: p.current ?? null, at: p.at ?? 0, played: p.played ?? [] };
  } catch {
    return { queue: [], current: null, at: 0, played: [] };
  }
}

const init = load();

export const player = $state({
  current: init.current as Video | null,
  detail: null as VideoDetail | null,
  loading: false,
  error: null as string | null,
  queue: init.queue as Video[],
  /** Previously played (most recent last) for "previous". */
  played: init.played as Video[],
  /** Seconds to seek to once media is ready. */
  startAt: init.at,
  position: init.at,
  duration: 0,
  paused: true,
  fullscreen: false,
  /** False when restoring last session: load paused. */
  autoplay: true,
  /** Video awaiting the "already playing" choice. */
  pending: null as Video | null,
  /** Bumped to ask the <video> to toggle play. */
  cmd: { n: 0, op: '' as '' | 'toggle' | 'play' | 'pause' | 'seek', arg: 0 },
});

let saveT: ReturnType<typeof setTimeout> | undefined;
export function persist() {
  clearTimeout(saveT);
  saveT = setTimeout(() => {
    const p: Persisted = {
      queue: $state.snapshot(player.queue) as Video[],
      current: $state.snapshot(player.current) as Video | null,
      at: player.position,
      played: ($state.snapshot(player.played) as Video[]).slice(-50),
    };
    localStorage.setItem(KEY, JSON.stringify(p));
  }, 400);
}

export function send(op: typeof player.cmd.op, arg = 0) {
  player.cmd = { n: player.cmd.n + 1, op, arg };
}

async function loadDetail(v: Video, startAt?: number) {
  player.loading = true;
  player.error = null;
  player.detail = null;
  try {
    const d = await api.video(v.id);
    if (player.current?.id !== v.id) return; // superseded
    player.detail = d;
    player.current = { ...v, ...d };
    if (startAt === undefined) {
      let at = 0;
      if (prefs.resume) {
        const local = lib.progress[v.id];
        const pos = local?.[1] ?? (d.watchProgress > 0 ? d.watchProgress * d.durationSeconds : 0);
        const dur = d.durationSeconds || 1;
        if (pos > 5 && pos / dur < 0.95) at = pos;
      }
      player.startAt = at;
    }
  } catch (e) {
    if (player.current?.id === v.id) player.error = String(e);
  } finally {
    if (player.current?.id === v.id) player.loading = false;
  }
}

/** Start playing `v` immediately (replaces the current video). */
export function playNow(v: Video, opts: { startAt?: number; fromQueue?: boolean; restore?: boolean } = {}) {
  if (player.current?.id === v.id && player.detail) {
    send('play');
    return;
  }
  commitProgress();
  if (player.current) player.played.push(player.current);
  if (player.played.length > 100) player.played.splice(0, player.played.length - 100);
  // Playing an item any way removes it from Up Next.
  const qi = player.queue.findIndex((q) => q.id === v.id);
  if (qi >= 0) player.queue.splice(qi, 1);
  player.current = v;
  player.position = opts.startAt ?? 0;
  player.startAt = opts.startAt ?? 0;
  player.duration = v.durationSeconds || 0;
  player.autoplay = !opts.restore;
  persist();
  loadDetail(v, opts.startAt);
  if (opts.restore) return;
  api.playStarted(v).then(() => {
    const p = { ...lib.progress };
    p[v.id] = p[v.id] ?? [0, 0];
    lib.progress = p;
  }).catch(() => {});
}

/** Entry point for UI "play" actions: asks when something is already playing. */
export function requestPlay(v: Video) {
  if (player.current && player.current.id !== v.id && !player.paused && prefs.confirmPlayReplace) {
    player.pending = v;
    return;
  }
  playNow(v);
}

export function enqueue(videos: Video | Video[], opts: { next?: boolean; silent?: boolean } = {}) {
  const list = (Array.isArray(videos) ? videos : [videos]).filter((v) => v.id !== player.current?.id);
  if (!list.length) return;
  const ids = new Set(list.map((v) => v.id));
  player.queue = player.queue.filter((q) => !ids.has(q.id));
  if (opts.next) player.queue.unshift(...list);
  else player.queue.push(...list);
  persist();
  if (!player.current) {
    const first = player.queue.shift()!;
    playNow(first);
  } else if (!opts.silent) {
    toast(list.length === 1 ? `${opts.next ? 'Playing next' : 'Queued'}: ${list[0].title}` : `Queued ${list.length} videos`, 'ok');
  }
}

/** One-time merge of the v2 app's queue and last-playing video. */
export async function adoptV2Session() {
  const FLAG = 'pmvh.v2session.adopted';
  if (localStorage.getItem(FLAG)) return;
  try {
    const s = await api.v2Session();
    const have = new Set([...player.queue.map((v) => v.id), player.current?.id]);
    const add = s.queue.filter((v) => !have.has(v.id));
    if (add.length) player.queue.push(...add);
    if (!player.current && s.current) {
      player.current = s.current;
      player.startAt = player.position = s.at;
      const qi = player.queue.findIndex((q) => q.id === s.current!.id);
      if (qi >= 0) player.queue.splice(qi, 1);
    }
    persist();
    localStorage.setItem(FLAG, '1');
    if (add.length) toast(`Imported ${add.length} queued video${add.length === 1 ? '' : 's'} from v2`, 'ok');
  } catch {
    /* retried next launch */
  }
}

export const inQueue = (id: string) => player.queue.some((q) => q.id === id);

export function removeFromQueue(id: string) {
  player.queue = player.queue.filter((q) => q.id !== id);
  persist();
}

export function moveInQueue(from: number, to: number) {
  if (from === to || from < 0 || to < 0 || from >= player.queue.length || to >= player.queue.length) return;
  const [it] = player.queue.splice(from, 1);
  player.queue.splice(to, 0, it);
  persist();
}

export function shuffleQueue() {
  const q = [...player.queue];
  for (let i = q.length - 1; i > 0; i--) {
    const j = Math.floor(Math.random() * (i + 1));
    [q[i], q[j]] = [q[j], q[i]];
  }
  player.queue = q;
  persist();
}

export function clearQueue() {
  player.queue = [];
  persist();
}

export async function next(auto = false) {
  const n = player.queue.shift();
  if (n) return playNow(n, { fromQueue: true });
  if (auto && prefs.autoplayRelated && player.current) {
    try {
      const rel = await api.related(player.current.id);
      const recent = new Set([...player.played.slice(-30).map((v) => v.id), player.current.id]);
      const pick = rel.items.find((v) => !recent.has(v.id) && !lib.hidden.has(v.id) && !lib.blocked.has(v.uploader));
      if (pick) return playNow(pick);
    } catch (e) {
      fail(e);
    }
  }
  if (!auto) toast('Queue is empty');
}

export function prev() {
  if (player.position > 5) return send('seek', 0);
  const p = player.played.pop();
  if (!p) return send('seek', 0);
  commitProgress();
  if (player.current) player.queue.unshift(player.current);
  // Clear current so playNow doesn't push it onto the played stack.
  player.current = null;
  playNow(p);
}

export function closePlayer() {
  commitProgress();
  player.current = null;
  player.detail = null;
  player.paused = true;
  persist();
}

/** Write a synced progress event (pause/stop/switch). */
export function commitProgress() {
  const v = player.current;
  if (!v || player.position < 1 || !player.duration) return;
  api.playProgress(v.id, player.position, player.duration, true).catch(() => {});
  const p = { ...lib.progress };
  p[v.id] = [Math.min(1, player.position / player.duration), player.position];
  lib.progress = p;
}

let lastLocal = 0;
/** Called from timeupdate: cheap local save every ~10s. */
export function tickProgress(pos: number, dur: number) {
  player.position = pos;
  if (dur && isFinite(dur)) player.duration = dur;
  const now = Date.now();
  if (now - lastLocal > 10_000 && player.current) {
    lastLocal = now;
    api.playProgress(player.current.id, pos, player.duration, false).catch(() => {});
    persist();
  }
}

export const queueSeconds = () => player.queue.reduce((s, v) => s + (v.durationSeconds || 0), 0);

window.addEventListener('beforeunload', () => commitProgress());
