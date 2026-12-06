<script lang="ts">
  import { untrack } from 'svelte';
  import VideoCard from './VideoCard.svelte';
  import type { Page, Video } from '../lib/types';
  import { prefs } from '../lib/prefs.svelte';
  import { lib } from '../lib/session.svelte';
  import { errText } from '../lib/toast.svelte';

  let {
    load,
    key,
    items = $bindable([]),
    total = $bindable(0),
    emptyText = 'Nothing here yet.',
    applyHideWatched = true,
    cardExtra,
  }: {
    load: (page: number) => Promise<Page<Video>>;
    key: string;
    items?: Video[];
    total?: number;
    emptyText?: string;
    applyHideWatched?: boolean;
    cardExtra?: (v: Video) => { label: string; icon: string; run: () => void }[];
  } = $props();

  let page = 0;
  let hasNext = $state(true);
  let loading = $state(false);
  let error = $state<string | null>(null);
  let gen = 0;
  let sentinel: HTMLDivElement | undefined = $state();

  const visible = $derived(
    items.filter(
      (v) =>
        !lib.hidden.has(v.id) &&
        !lib.blocked.has(v.uploader) &&
        !(applyHideWatched && prefs.hideWatched && lib.progress[v.id]),
    ),
  );

  async function more() {
    if (loading || !hasNext) return;
    loading = true;
    error = null;
    const my = gen;
    try {
      const p = await load(page + 1);
      if (my !== gen) return;
      page = p.page || page + 1;
      const seen = new Set(items.map((v) => v.id));
      items = [...items, ...p.items.filter((v) => !seen.has(v.id))];
      total = p.total;
      hasNext = p.hasNext && p.items.length > 0;
    } catch (e) {
      if (my === gen) error = errText(e);
    } finally {
      if (my === gen) loading = false;
    }
  }

  // Reset whenever the query key changes. Everything past reading `key` is
  // untracked: `more()` reads and writes loading/hasNext/items, and tracking
  // those would re-run this reset after every page load (an endless refetch).
  $effect(() => {
    key;
    untrack(() => {
      gen++;
      page = 0;
      items = [];
      total = 0;
      hasNext = true;
      loading = false;
      error = null;
      more();
    });
  });

  $effect(() => {
    if (!sentinel) return;
    const io = new IntersectionObserver((es) => es.some((e) => e.isIntersecting) && more(), { rootMargin: '900px 0px' });
    io.observe(sentinel);
    return () => io.disconnect();
  });

  // Keep filling when hiding filters leave the viewport short.
  $effect(() => {
    if (!loading && hasNext && visible.length < 12 && items.length > 0 && !error) untrack(more);
  });
</script>

<div class="grid {prefs.cardSize}">
  {#each visible as v (v.id)}
    <VideoCard video={v} extra={cardExtra?.(v) ?? []} />
  {/each}
  {#if loading}
    {#each Array(items.length ? 6 : 18) as _}
      <div><div class="skel" style="aspect-ratio:16/9"></div><div class="skel" style="height:14px;margin-top:10px;width:80%"></div><div class="skel" style="height:12px;margin-top:6px;width:50%"></div></div>
    {/each}
  {/if}
</div>

{#if error}
  <div class="empty">
    <h3>Couldn't load videos</h3>
    <p>{error}</p>
    <button class="btn" onclick={more}>Retry</button>
  </div>
{:else if !loading && visible.length === 0}
  <div class="empty"><p>{emptyText}</p></div>
{/if}
<div bind:this={sentinel} style="height:1px"></div>
