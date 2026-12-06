<script lang="ts">
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import Icon from './Icon.svelte';
  import { go, route } from '../lib/router.svelte';
  import { session } from '../lib/session.svelte';
  import { syncState } from '../lib/syncstate.svelte';

  const win = getCurrentWindow();
  let q = $state(route.current.params.get('q') ?? '');
  let input: HTMLInputElement;

  $effect(() => {
    if (route.current.path === '/search') q = route.current.params.get('q') ?? '';
  });

  function submit(e: Event) {
    e.preventDefault();
    const text = q.trim();
    if (text) go('/search', { q: text });
  }

  function onKey(e: KeyboardEvent) {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
      e.preventDefault();
      input?.focus();
      input?.select();
    }
  }
</script>

<svelte:window onkeydown={onKey} />

<header class="titlebar" data-tauri-drag-region>
  <div class="nav-btns">
    <button class="icon-btn sm" title="Back (Alt+←)" onclick={() => history.back()}><Icon name="collapse" size={16} /></button>
    <button class="icon-btn sm" title="Forward (Alt+→)" onclick={() => history.forward()}><Icon name="expand" size={16} /></button>
  </div>
  <form class="search" onsubmit={submit}>
    <Icon name="search" size={16} />
    <input bind:this={input} bind:value={q} placeholder="Search videos, music, creators…" spellcheck="false" />
    <span class="kbd">Ctrl K</span>
  </form>
  <div class="drag" data-tauri-drag-region></div>
  {#if syncState.provider}
    <a class="sync-pill" href="#/settings?tab=sync" title={syncState.error ?? 'Library sync'}>
      <span class="dot" class:err={!!syncState.error} class:busy={syncState.running}></span>
      <Icon name="cloud" size={15} />
    </a>
  {/if}
  {#if session.account}
    <a class="avatar" href="#/settings" title={session.account.username}>
      {#if session.account.avatarUrl}<img src={session.account.avatarUrl} alt="" />{:else}{session.account.username.slice(0, 1).toUpperCase()}{/if}
    </a>
  {:else if session.ready}
    <a class="btn sm" href="#/login">Sign in</a>
  {/if}
  <div class="win">
    <button title="Minimize" onclick={() => win.minimize()}><svg width="10" height="10" viewBox="0 0 10 10"><path d="M1 5h8" stroke="currentColor" stroke-width="1.2" /></svg></button>
    <button title="Maximize" onclick={() => win.toggleMaximize()}><svg width="10" height="10" viewBox="0 0 10 10"><rect x="1.5" y="1.5" width="7" height="7" fill="none" stroke="currentColor" stroke-width="1.2" /></svg></button>
    <button class="close" title="Close" onclick={() => win.close()}><img src="/sexy_close.svg" alt="" width="16" height="16" /></button>
  </div>
</header>

<style>
  .titlebar { height: var(--titlebar-h); display: flex; align-items: center; gap: 0.6rem; padding-left: 0.5rem; background: var(--bg); border-bottom: 1px solid var(--line); user-select: none; position: relative; z-index: 30; }
  .nav-btns { display: flex; gap: 2px; }
  .search { display: flex; align-items: center; gap: 0.5rem; height: 28px; width: min(520px, 42vw); padding: 0 0.6rem; border-radius: 8px; background: var(--surface); border: 1px solid var(--line); color: var(--muted); }
  .search:focus-within { border-color: rgba(232, 164, 138, 0.5); color: var(--text-2); }
  .search input { flex: 1; border: 0; outline: 0; background: none; color: var(--text); font: inherit; min-width: 0; }
  .drag { flex: 1; align-self: stretch; }
  .avatar { width: 26px; height: 26px; border-radius: 50%; overflow: hidden; display: grid; place-items: center; background: var(--plum); font-weight: 700; font-size: 12px; }
  .avatar img { width: 100%; height: 100%; object-fit: cover; }
  .sync-pill { position: relative; color: var(--muted); display: grid; place-items: center; width: 28px; height: 28px; border-radius: 8px; }
  .sync-pill:hover { background: var(--surface); color: var(--text); }
  .dot { position: absolute; right: 4px; bottom: 5px; width: 6px; height: 6px; border-radius: 50%; background: var(--ok); }
  .dot.err { background: var(--danger); }
  .dot.busy { background: var(--accent); animation: pulse 1s infinite alternate; }
  @keyframes pulse { to { opacity: 0.3; } }
  .win { display: flex; align-self: stretch; }
  .win button { width: 46px; border: 0; background: none; cursor: pointer; color: var(--text-2); display: grid; place-items: center; }
  .win button:hover { background: var(--surface-2); color: var(--text); }
  .win .close:hover { background: #7a1d3a; }
  /* The artwork is drawn in black; invert it for the dark title bar. */
  .win .close img { opacity: 0.85; filter: invert(1); }
  .win .close:hover img { opacity: 1; }
</style>
