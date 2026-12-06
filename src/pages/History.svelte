<script lang="ts">
  import Icon from '../components/Icon.svelte';
  import { api } from '../lib/api';
  import { refreshLibrary, session } from '../lib/session.svelte';
  import { requestPlay, enqueue } from '../lib/player.svelte';
  import { openMenu } from '../lib/menu.svelte';
  import { duration } from '../lib/format';
  import { href } from '../lib/router.svelte';
  import { toast, fail } from '../lib/toast.svelte';
  import type { HistoryItem } from '../lib/types';

  const PAGE = 120;
  let items = $state<HistoryItem[]>([]);
  let q = $state('');
  let done = $state(false);
  let loading = $state(false);
  let confirmClear = $state(false);
  let clearSite = $state(false);
  let syncing = $state(false);
  let t: ReturnType<typeof setTimeout> | undefined;

  async function load(reset = false) {
    if (loading) return;
    loading = true;
    try {
      const rows = await api.history(PAGE, reset ? 0 : items.length, q);
      items = reset ? rows : [...items, ...rows];
      done = rows.length < PAGE;
    } finally {
      loading = false;
    }
  }
  load(true);

  const groups = $derived.by(() => {
    const out: { label: string; items: HistoryItem[] }[] = [];
    const fmt = new Intl.DateTimeFormat(undefined, { weekday: 'long', month: 'short', day: 'numeric' });
    const today = new Date().toDateString();
    const yday = new Date(Date.now() - 86400_000).toDateString();
    for (const it of items) {
      const d = new Date(it.lastWatched);
      const ds = d.toDateString();
      const label = ds === today ? 'Today' : ds === yday ? 'Yesterday' : fmt.format(d);
      if (out.at(-1)?.label !== label) out.push({ label, items: [] });
      out.at(-1)!.items.push(it);
    }
    return out;
  });

  async function remove(it: HistoryItem) {
    items = items.filter((x) => x !== it);
    await api.historyRemove([it.video.id]).catch(fail);
    refreshLibrary();
  }

  async function clearAll() {
    confirmClear = false;
    try {
      await api.historyClear(clearSite);
      items = [];
      refreshLibrary();
      toast('History cleared', 'ok');
    } catch (e) {
      fail(e);
    }
  }

  async function syncAccount() {
    syncing = true;
    try {
      const r = await api.accountSync();
      toast(`Imported ${r.historyImported} history, ${r.favoritesImported} favorites, ${r.watchLaterImported} watch later`, 'ok');
      await refreshLibrary();
      load(true);
    } catch (e) {
      fail(e);
    } finally {
      syncing = false;
    }
  }

  function time(ts: number) {
    return new Date(ts).toLocaleTimeString(undefined, { hour: 'numeric', minute: '2-digit' });
  }
</script>

<div class="page">
  <div class="page-head">
    <h1>History</h1>
    <input class="input" style="width:260px" placeholder="Search history…" bind:value={q} oninput={() => (clearTimeout(t), (t = setTimeout(() => load(true), 200)))} />
    <span class="spacer"></span>
    {#if session.account}<button class="btn" disabled={syncing} onclick={syncAccount}><Icon name="refresh" size={15} /> {syncing ? 'Syncing…' : 'Pull from account'}</button>{/if}
    <button class="btn" disabled={!items.length} onclick={() => enqueue(items.slice(0, 50).map((i) => i.video))}><Icon name="plus" size={15} /> Queue 50</button>
    <button class="btn danger" disabled={!items.length} onclick={() => (confirmClear = true)}><Icon name="trash" size={15} /> Clear</button>
  </div>

  {#each groups as g}
    <h3 class="day">{g.label}</h3>
    <div class="list">
      {#each g.items as it (it.video.id)}
        {@const v = it.video}
        {@const frac = it.duration ? it.position / it.duration : 0}
        <div class="item" role="listitem" oncontextmenu={(e) => openMenu(e, v, [{ label: 'Remove from history', icon: 'trash', run: () => remove(it) }])}>
          <button class="thumb" onclick={() => requestPlay(v)}>
            {#if v.thumbnailSm || v.thumbnailUrl}<img src={v.thumbnailSm || v.thumbnailUrl} alt="" loading="lazy" />{/if}
            <span class="dur">{duration(v.durationSeconds || it.duration)}</span>
            {#if frac > 0}<span class="prog"><i style:width="{Math.min(100, frac * 100)}%"></i></span>{/if}
          </button>
          <div class="txt">
            <a class="t clamp-2" href={href('/watch/' + v.id)}>{v.title}</a>
            <div class="muted s">
              {#if v.uploader}<a href={href('/u/' + v.uploader)}>{v.uploader}</a> · {/if}{time(it.lastWatched)}
              {#if it.plays > 1} · watched {it.plays}×{/if}
              {#if frac > 0.92} · finished{:else if it.position > 5} · stopped at {duration(it.position)}{/if}
            </div>
          </div>
          <button class="icon-btn sm rm" title="Remove from history" onclick={() => remove(it)}><Icon name="x" size={15} /></button>
        </div>
      {/each}
    </div>
  {:else}
    {#if !loading}
      <div class="empty"><h3>{q ? 'No matches' : 'No history yet'}</h3><p>Videos you watch show up here and sync across your devices.</p></div>
    {/if}
  {/each}
  {#if !done && items.length}<div style="text-align:center"><button class="btn" onclick={() => load()}>Load more</button></div>{/if}
</div>

{#if confirmClear}
  <div class="backdrop" role="presentation" onclick={(e) => e.target === e.currentTarget && (confirmClear = false)}>
    <div class="modal">
      <h3>Clear watch history?</h3>
      <p class="muted">This clears history on every synced device. Favorites and watch later are kept.</p>
      {#if session.account}<label class="check"><input type="checkbox" bind:checked={clearSite} /> Also clear my pmvhaven.com history</label>{/if}
      <div class="modal-actions">
        <button class="btn ghost" onclick={() => (confirmClear = false)}>Cancel</button>
        <button class="btn primary" onclick={clearAll}>Clear history</button>
      </div>
    </div>
  </div>
{/if}

<style>
  .day { margin: 1.3rem 0 0.5rem; font-size: 13px; text-transform: uppercase; letter-spacing: 0.06em; color: var(--muted); }
  .list { display: flex; flex-direction: column; gap: 2px; max-width: 1100px; }
  .item { display: flex; align-items: center; gap: 0.9rem; padding: 0.4rem; border-radius: 10px; }
  .item:hover { background: var(--surface); }
  .thumb { position: relative; width: 168px; flex-shrink: 0; aspect-ratio: 16/9; border-radius: 8px; overflow: hidden; border: 0; padding: 0; background: var(--surface-2); cursor: pointer; }
  .thumb img { width: 100%; height: 100%; object-fit: cover; }
  .dur { position: absolute; right: 4px; bottom: 5px; padding: 0 5px; border-radius: 5px; background: rgba(10, 6, 12, 0.85); font-size: 11.5px; font-weight: 650; }
  .prog { position: absolute; left: 0; right: 0; bottom: 0; height: 3px; background: rgba(255, 255, 255, 0.2); }
  .prog i { display: block; height: 100%; background: var(--accent); }
  .txt { flex: 1; min-width: 0; }
  .t { font-weight: 600; }
  .t:hover { color: var(--accent-2); }
  .s { font-size: 12.5px; margin-top: 3px; }
  .s a:hover { color: var(--accent); }
  .rm { opacity: 0; }
  .item:hover .rm { opacity: 1; }
</style>
