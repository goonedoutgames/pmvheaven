import type { Video } from './types';

export const menu = $state<{ open: boolean; x: number; y: number; video: Video | null; extra: { label: string; icon: string; run: () => void }[] }>({
  open: false, x: 0, y: 0, video: null, extra: [],
});

export function openMenu(e: MouseEvent, video: Video, extra: typeof menu.extra = []) {
  e.preventDefault();
  e.stopPropagation();
  menu.video = video;
  menu.extra = extra;
  menu.x = Math.min(e.clientX, window.innerWidth - 230);
  menu.y = Math.min(e.clientY, window.innerHeight - 380);
  menu.open = true;
}
