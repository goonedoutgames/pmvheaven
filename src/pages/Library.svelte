<script lang="ts">
  import { untrack } from 'svelte';
  import VideoCard from '../components/VideoCard.svelte';
  import Icon from '../components/Icon.svelte';
  import { api } from '../lib/api';
  import { lib } from '../lib/session.svelte';
  import { enqueue, playNow } from '../lib/player.svelte';
  import type { Video } from '../lib/types';

  let { kind }: { kind: 'fav' | 'wl' } = $props();
  const title = $derived(kind === 'fav' ? 'Favorites' : 'Watch later');
  let items = $state<Video[]>([]);
  let loaded = $state(false);
  let q = $state('');

  async function load() {
    const marks = await api.marks(kind);
    const missing = marks.filter((m) => !m.video || !m.video.thumbnailUrl).map((m) => m.key);
    let fetched: Video[] = [];
    if (missing.length) fetched = await api.bulk(missing).catch(() => []);
    const byId = new Map(fetched.map((v) => [v.id, v]));
    items = marks.map((m) => byId.get(m.key) ?? m.video ?? ({ id: m.key, title: 'Unavailable video' } as Video));
    loaded = true;
  }
  $effect(() => {
    kind;
    untrack(() => {
      loaded = false;
      items = [];
      load();
    });
  });

  // Live-update when marks change elsewhere.
  const shown = $derived(
    items.filter((v) => (kind === 'fav' ? lib.fav : lib.wl).has(v.id) && (!q || v.title?.toLowerCase().includes(q.toLowerCase()) || v.uploader?.toLowerCase().includes(q.toLowerCase()))),
  );

  function shuffled<T>(a: T[]) {
    const b = [...a];
    for (let i = b.length - 1; i > 0; i--) {
      const j = Math.floor(Math.random() * (i + 1));
      [b[i], b[j]] = [b[j], b[i]];
    }
    return b;
  }
  function playAll(shuffle = false) {
    const list = shuffle ? shuffled(shown) : shown;
    if (!list.length) return;
    playNow(list[0]);
    enqueue(list.slice(1), { silent: true });
  }
</script>

<div class="page">
  <div class="page-head">
    <h1>{title}</h1>
    <span class="muted">{shown.length}</span>
    <input class="input" style="width:240px" placeholder="Filter…" bind:value={q} />
    <span class="spacer"></span>
    <button class="btn primary" disabled={!shown.length} onclick={() => playAll()}><Icon name="play" size={15} fill /> Play all</button>
    <button class="btn" disabled={!shown.length} onclick={() => playAll(true)}><Icon name="shuffle" size={15} /> Shuffle</button>
    <button class="btn" disabled={!shown.length} onclick={() => enqueue(shown)}><Icon name="plus" size={15} /> Queue all</button>
  </div>
  {#if !loaded}
    <div class="grid">{#each Array(12) as _}<div class="skel" style="aspect-ratio:16/9"></div>{/each}</div>
  {:else if !shown.length}
    <div class="empty">
      <h3>Nothing in {title.toLowerCase()} yet</h3>
      <p>Use the {kind === 'fav' ? 'heart' : 'clock'} on any video. Your list syncs across devices{kind === 'fav' ? ' and with pmvhaven.com when signed in' : ''}.</p>
    </div>
  {:else}
    <div class="grid">{#each shown as v (v.id)}<VideoCard video={v} />{/each}</div>
  {/if}
</div>
