<script lang="ts">
  import { untrack } from 'svelte';
  import { api } from '../lib/api';
  import { route, go, href } from '../lib/router.svelte';
  import { session } from '../lib/session.svelte';
  import { loadMine, createPlaylist, type Playlist } from '../lib/playlists.svelte';
  import { fail, errText } from '../lib/toast.svelte';

  const tab = $derived(route.current.params.get('tab') || (session.account ? 'mine' : 'discover'));
  // pmvhaven.com takes ~25s to sort public playlists by views, so it is opt-in.
  const SORTS = [
    { key: '-createdAt', label: 'Newest' },
    { key: '-views', label: 'Most viewed', slow: true },
    { key: 'name', label: 'A–Z' },
  ] as const;
  let q = $state('');
  const sort = $derived(route.current.params.get('sort') || '-createdAt');
  const slow = $derived(tab === 'discover' && !q.trim() && SORTS.some((s) => s.key === sort && 'slow' in s));
  let lists = $state<Playlist[]>([]);
  let loading = $state(false);
  let error = $state<string | null>(null);
  let gen = 0;
  let page = $state(1);
  let hasMore = $state(false);
  let newName = $state('');

  async function load(reset = true) {
    // A newer load (tab/sort switch) supersedes this one's results.
    const my = ++gen;
    loading = true;
    error = null;
    if (reset) {
      page = 1;
      lists = [];
    }
    try {
      let data: Playlist[];
      let more = false;
      if (tab === 'mine') {
        data = await loadMine();
      } else {
        let r: any;
        if (tab === 'followed') r = await api.call('GET', '/playlists/followed', { page, limit: 48 });
        else if (q.trim()) r = await api.call('GET', '/playlists/search', { q: q.trim(), page, limit: 48 });
        else r = await api.call('GET', '/playlists', { sort, page, limit: slow ? 24 : 48 }, undefined, slow ? 90_000 : undefined);
        data = (r?.data ?? r?.playlists ?? []).filter((p: any) => p.isPublic !== false || tab !== 'discover');
        more = !!(r?.meta?.hasMore ?? r?.pagination?.hasMore);
      }
      if (my !== gen) return;
      const seen = new Set(reset ? [] : lists.map((p) => p._id));
      lists = [...(reset ? [] : lists), ...data.filter((p) => !seen.has(p._id))];
      hasMore = more;
    } catch (e) {
      if (my === gen) error = errText(e);
    } finally {
      if (my === gen) loading = false;
    }
  }
  $effect(() => {
    tab;
    sort;
    untrack(() => load());
  });

  async function create(e: Event) {
    e.preventDefault();
    if (!newName.trim()) return;
    try {
      await createPlaylist(newName.trim(), false);
      newName = '';
      load();
    } catch (err) {
      fail(err);
    }
  }
</script>

<div class="page">
  <div class="page-head">
    <h1>Playlists</h1>
    <div class="row">
      {#if session.account}
        <button class="chip" class:on={tab === 'mine'} onclick={() => go('/playlists', { tab: 'mine' }, true)}>Mine</button>
        <button class="chip" class:on={tab === 'followed'} onclick={() => go('/playlists', { tab: 'followed' }, true)}>Followed</button>
      {/if}
      <button class="chip" class:on={tab === 'discover'} onclick={() => go('/playlists', { tab: 'discover' }, true)}>Discover</button>
    </div>
    <span class="spacer"></span>
    {#if tab === 'discover'}
      {#if !q.trim()}
        <div class="row">
          {#each SORTS as s}
            <button class="chip" class:on={sort === s.key} onclick={() => go('/playlists', { tab: 'discover', sort: s.key }, true)}>{s.label}</button>
          {/each}
        </div>
      {/if}
      <form onsubmit={(e) => (e.preventDefault(), load())}><input class="input" placeholder="Search playlists…" bind:value={q} oninput={() => !q.trim() && load()} /></form>
    {:else if tab === 'mine'}
      <form class="row" onsubmit={create}><input class="input" placeholder="New playlist" bind:value={newName} /><button class="btn primary" disabled={!newName.trim()}>Create</button></form>
    {/if}
  </div>
  {#if !session.account && tab !== 'discover'}
    <div class="empty"><h3>Sign in to see your playlists</h3><a class="btn primary" href="#/login">Sign in</a></div>
  {:else}
    <div class="grid">
      {#each lists as p (p._id)}
        <a class="pl" href={href('/playlist/' + p._id)}>
          <div class="cover">
            {#if p.thumbnailUrl}<img src={p.thumbnailUrl} alt="" loading="lazy" />
            {:else if p.videoThumbnails?.length}<img src={p.videoThumbnails[0]} alt="" loading="lazy" />{/if}
            <span class="n">{p.validVideoCount ?? p.videoCount ?? p.videos?.length ?? 0} videos</span>
          </div>
          <div class="t clamp-2">{p.name}</div>
          <div class="muted s">{p.ownerUsername ?? ''}{p.isPublic === false ? ' · Private' : ''}</div>
        </a>
      {:else}
        {#if error}
          <div class="empty" style="grid-column:1/-1"><h3>Couldn't load playlists</h3><p>{error}</p><button class="btn" onclick={() => load()}>Retry</button></div>
        {:else if loading}
          {#each Array(12) as _}<div><div class="skel" style="aspect-ratio:16/9"></div><div class="skel" style="height:14px;margin-top:10px;width:70%"></div></div>{/each}
          {#if slow}<p class="muted slow-note">Most viewed is slow on pmvhaven.com — this can take up to half a minute.</p>{/if}
        {:else}
          <div class="empty" style="grid-column:1/-1"><p>{tab === 'mine' ? "You haven't made any playlists yet." : 'No playlists.'}</p></div>
        {/if}
      {/each}
    </div>
    {#if hasMore && lists.length}<div style="text-align:center;margin-top:1rem"><button class="btn" disabled={loading} onclick={() => ((page += 1), load(false))}>{loading ? 'Loading…' : 'Load more'}</button></div>{/if}
  {/if}
</div>

<style>
  .pl { display: block; min-width: 0; }
  .cover { position: relative; aspect-ratio: 16/9; border-radius: var(--radius); overflow: hidden; background: linear-gradient(135deg, var(--surface-2), var(--plum)); box-shadow: 6px -6px 0 -2px var(--surface-2); }
  .cover img { width: 100%; height: 100%; object-fit: cover; }
  .n { position: absolute; right: 6px; bottom: 6px; padding: 1px 7px; border-radius: 6px; background: rgba(10, 6, 12, 0.85); font-size: 12px; font-weight: 650; }
  .t { margin-top: 0.55rem; font-weight: 600; }
  .pl:hover .t { color: var(--accent-2); }
  .s { font-size: 12.5px; }
  .slow-note { grid-column: 1 / -1; text-align: center; }
</style>
