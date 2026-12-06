<script lang="ts">
  import Icon from './Icon.svelte';
  import { route } from '../lib/router.svelte';
  import { prefs } from '../lib/prefs.svelte';
  import { session, lib } from '../lib/session.svelte';
  import { player } from '../lib/player.svelte';

  const main = [
    { href: '#/', path: '/', icon: 'home', label: 'Home' },
    { href: '#/browse', path: '/browse', icon: 'compass', label: 'Browse' },
    { href: '#/trending', path: '/trending', icon: 'flame', label: 'Trending' },
    { href: '#/playlists', path: '/playlists', icon: 'playlist', label: 'Playlists' },
  ];
  const library = $derived([
    { href: '#/history', path: '/history', icon: 'history', label: 'History' },
    { href: '#/favorites', path: '/favorites', icon: 'heart', label: 'Favorites', n: lib.fav.size },
    { href: '#/watch-later', path: '/watch-later', icon: 'clock', label: 'Watch later', n: lib.wl.size },
    { href: '#/queue', path: '/queue', icon: 'list', label: 'Up next', n: player.queue.length },
    ...(session.account ? [{ href: '#/subscriptions', path: '/subscriptions', icon: 'users', label: 'Subscriptions' }] : []),
  ]);

  const active = (p: string) => (p === '/' ? route.current.path === '/' : route.current.path.startsWith(p));
</script>

<nav class="sidebar" class:collapsed={prefs.sidebarCollapsed}>
  <div class="brand" data-tauri-drag-region>
    <img src="/logo.png" alt="" />
    {#if !prefs.sidebarCollapsed}<span>PMV<b>Heaven</b></span>{/if}
  </div>
  <div class="links">
    {#each main as l}
      <a href={l.href} class:active={active(l.path)} title={l.label}><Icon name={l.icon} /><span>{l.label}</span></a>
    {/each}
    <div class="sep">{#if !prefs.sidebarCollapsed}Library{/if}</div>
    {#each library as l}
      <a href={l.href} class:active={active(l.path)} title={l.label}>
        <Icon name={l.icon} /><span>{l.label}</span>
        {#if 'n' in l && l.n}<em>{l.n}</em>{/if}
      </a>
    {/each}
  </div>
  <div class="foot">
    <a href="#/settings" class:active={active('/settings')} title="Settings"><Icon name="settings" /><span>Settings</span></a>
    <button class="collapse" title={prefs.sidebarCollapsed ? 'Expand sidebar' : 'Collapse sidebar'} onclick={() => (prefs.sidebarCollapsed = !prefs.sidebarCollapsed)}>
      <Icon name={prefs.sidebarCollapsed ? 'expand' : 'collapse'} size={16} />
    </button>
  </div>
</nav>

<style>
  .sidebar { width: var(--sidebar-w); flex-shrink: 0; display: flex; flex-direction: column; background: var(--bg); border-right: 1px solid var(--line); transition: width 0.18s var(--ease); overflow: hidden; }
  .sidebar.collapsed { width: 64px; }
  .brand { height: var(--titlebar-h); display: flex; align-items: center; gap: 0.55rem; padding: 0 0.95rem; font-weight: 600; letter-spacing: 0.01em; white-space: nowrap; user-select: none; }
  .brand img { width: 24px; height: 24px; border-radius: 6px; pointer-events: none; }
  .brand b { color: var(--accent); font-weight: 700; }
  .links { flex: 1; overflow-y: auto; padding: 0.6rem 0.55rem; display: flex; flex-direction: column; gap: 2px; }
  a, .collapse { display: flex; align-items: center; gap: 0.8rem; height: 38px; padding: 0 0.8rem; border-radius: 9px; color: var(--text-2); white-space: nowrap; font-weight: 520; position: relative; }
  a:hover { background: var(--surface); color: var(--text); }
  a.active { background: var(--surface-2); color: var(--text); }
  a.active::before { content: ''; position: absolute; left: -0.55rem; top: 9px; bottom: 9px; width: 3px; border-radius: 0 3px 3px 0; background: var(--accent); }
  a :global(svg) { flex-shrink: 0; }
  em { margin-left: auto; font-style: normal; font-size: 11.5px; color: var(--muted); }
  .collapsed span, .collapsed em { display: none; }
  .sep { margin: 0.9rem 0.8rem 0.35rem; font-size: 11px; text-transform: uppercase; letter-spacing: 0.08em; color: var(--muted); min-height: 1px; border-top: 1px solid transparent; }
  .collapsed .sep { border-top-color: var(--line); margin: 0.6rem 0.4rem; }
  .foot { padding: 0.55rem; border-top: 1px solid var(--line); display: flex; flex-direction: column; gap: 2px; }
  .collapse { border: 0; background: none; cursor: pointer; color: var(--muted); }
  .collapse:hover { color: var(--text); background: var(--surface); }
</style>
