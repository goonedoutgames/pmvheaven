/** Tiny hash router. `#/path?query` — survives reloads, no server needed. */
export interface Route {
  path: string;
  parts: string[];
  params: URLSearchParams;
}

function parse(): Route {
  const raw = location.hash.replace(/^#/, '') || '/';
  const [path, qs = ''] = raw.split('?');
  return { path, parts: path.split('/').filter(Boolean).map(decodeURIComponent), params: new URLSearchParams(qs) };
}

export const route = $state<{ current: Route }>({ current: parse() });

const scrollMemory = new Map<string, number>();
let lastKey = location.hash;

window.addEventListener('hashchange', () => {
  const main = document.getElementById('main-scroll');
  if (main) scrollMemory.set(lastKey, main.scrollTop);
  lastKey = location.hash;
  route.current = parse();
});

/** Restore scroll for back/forward; top for fresh navigation. */
export function restoreScroll(el: HTMLElement) {
  const y = scrollMemory.get(location.hash) ?? 0;
  requestAnimationFrame(() => (el.scrollTop = y));
}

export function href(path: string, params?: Record<string, string | number | boolean | undefined | null> | URLSearchParams): string {
  let qs = '';
  if (params instanceof URLSearchParams) qs = params.toString();
  else if (params) {
    const p = new URLSearchParams();
    for (const [k, v] of Object.entries(params)) if (v !== undefined && v !== null && v !== '' && v !== false) p.set(k, String(v));
    qs = p.toString();
  }
  return '#' + path + (qs ? '?' + qs : '');
}

export function go(path: string, params?: Parameters<typeof href>[1], replace = false) {
  const h = href(path, params);
  if (replace) history.replaceState(null, '', h), (route.current = parse());
  else location.hash = h.slice(1);
}

export const back = () => history.back();
