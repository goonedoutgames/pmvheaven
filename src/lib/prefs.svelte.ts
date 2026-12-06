/** Device-local UI preferences (localStorage). Synced data lives in the event log instead. */
const KEY = 'pmvh.prefs.v3';

export interface Prefs {
  hoverPreviews: boolean;
  previewDelayMs: number;
  previewVolume: number;
  pausePreviewsWhilePlaying: boolean;
  volume: number;
  muted: boolean;
  playbackRate: number;
  quality: 'auto' | number;
  autoplayNext: boolean;
  autoplayRelated: boolean;
  resume: boolean;
  railWidth: number;
  queueHeight: number;
  theater: boolean;
  cardSize: 'compact' | 'comfortable' | 'large';
  hideWatched: boolean;
  blurThumbs: boolean;
  sidebarCollapsed: boolean;
  confirmPlayReplace: boolean;
  rememberPassword: boolean;
}

const defaults: Prefs = {
  hoverPreviews: true,
  previewDelayMs: 350,
  previewVolume: 0,
  pausePreviewsWhilePlaying: true,
  volume: 0.8,
  muted: false,
  playbackRate: 1,
  quality: 'auto',
  autoplayNext: true,
  autoplayRelated: false,
  resume: true,
  railWidth: 520,
  queueHeight: 320,
  theater: false,
  cardSize: 'comfortable',
  hideWatched: false,
  blurThumbs: false,
  sidebarCollapsed: false,
  confirmPlayReplace: true,
  rememberPassword: true,
};

function load(): Prefs {
  try {
    return { ...defaults, ...JSON.parse(localStorage.getItem(KEY) || '{}') };
  } catch {
    return { ...defaults };
  }
}

export const prefs = $state<Prefs>(load());

let t: ReturnType<typeof setTimeout> | undefined;
$effect.root(() => {
  $effect(() => {
    const snap = JSON.stringify(prefs);
    clearTimeout(t);
    t = setTimeout(() => localStorage.setItem(KEY, snap), 250);
  });
});
