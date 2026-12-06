export function duration(secs: number): string {
  if (!secs || !isFinite(secs) || secs < 0) return '0:00';
  secs = Math.floor(secs);
  const h = Math.floor(secs / 3600);
  const m = Math.floor((secs % 3600) / 60);
  const s = secs % 60;
  return h > 0 ? `${h}:${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}` : `${m}:${String(s).padStart(2, '0')}`;
}

export function compact(n: number): string {
  if (!n) return '0';
  if (n >= 1e6) return (n / 1e6).toFixed(n >= 1e7 ? 0 : 1).replace(/\.0$/, '') + 'M';
  if (n >= 1e3) return (n / 1e3).toFixed(n >= 1e4 ? 0 : 1).replace(/\.0$/, '') + 'K';
  return String(n);
}

const rtf = new Intl.RelativeTimeFormat(undefined, { numeric: 'auto' });
export function ago(input: string | number): string {
  const t = typeof input === 'number' ? input : Date.parse(input);
  if (!t || isNaN(t)) return '';
  const diff = (t - Date.now()) / 1000;
  const units: [Intl.RelativeTimeFormatUnit, number][] = [
    ['year', 31536000], ['month', 2592000], ['week', 604800], ['day', 86400], ['hour', 3600], ['minute', 60],
  ];
  for (const [u, s] of units) if (Math.abs(diff) >= s) return rtf.format(Math.round(diff / s), u);
  return 'just now';
}

export function plural(n: number, word: string): string {
  return `${n.toLocaleString()} ${word}${n === 1 ? '' : 's'}`;
}

export function likeRatio(likes: number, dislikes: number): number | null {
  const t = likes + dislikes;
  return t > 0 ? Math.round((likes / t) * 100) : null;
}

/**
 * Inline CSS custom properties for a rating badge. Hue eases from coral (≤50%)
 * through amber to green (≥98%) with a smoothstep, because most videos sit at
 * 80–99% and a linear scale would paint them all the same green. Chroma grows
 * with vote count (log scale, full at ~100 votes) so thin samples read muted.
 */
export function ratingHue(pct: number): number {
  const t = Math.min(1, Math.max(0, (pct - 50) / 48));
  return 22 + t * t * (3 - 2 * t) * 123;
}

export function ratingStyle(pct: number, votes: number): string {
  const hue = ratingHue(pct);
  const conf = Math.min(1, Math.log10(votes + 1) / 2);
  const chroma = 0.035 + 0.115 * conf;
  return `--rh:${hue.toFixed(1)};--rc:${chroma.toFixed(3)}`;
}

/** Watched state from a progress tuple: fraction 0 means "seen, position unknown". */
export function watchState(progress: [number, number] | undefined): { done: boolean; pct: number } | null {
  if (!progress) return null;
  const f = progress[0];
  return { done: f <= 0 || f >= 0.9, pct: Math.round(f * 100) };
}
