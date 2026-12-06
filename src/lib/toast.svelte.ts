export interface Toast { id: number; text: string; kind: 'info' | 'error' | 'ok'; action?: { label: string; run: () => void } }

export const toasts = $state<Toast[]>([]);
let n = 0;

export function toast(text: string, kind: Toast['kind'] = 'info', action?: Toast['action'], ms = 3800) {
  const id = ++n;
  toasts.push({ id, text, kind, action });
  setTimeout(() => dismiss(id), ms);
}

export function dismiss(id: number) {
  const i = toasts.findIndex((t) => t.id === id);
  if (i >= 0) toasts.splice(i, 1);
}

export function errText(e: unknown): string {
  if (typeof e === 'string') return e;
  if (e instanceof Error) return e.message;
  return JSON.stringify(e);
}

export const fail = (e: unknown) => toast(errText(e), 'error');
