<script lang="ts">
  import Shelf from '../components/Shelf.svelte';
  import { api } from '../lib/api';
  import { session } from '../lib/session.svelte';
  import { href } from '../lib/router.svelte';
  import type { Video } from '../lib/types';

  let cont = $state<Video[] | null>(null);
  let tags = $state<{ name: string; usageCount: number }[]>([]);
  let presets = $state<{ key: string; data: any }[]>([]);

  api.history(60, 0).then((h) => {
    cont = h.filter((i) => i.duration > 0 && i.position > 10 && i.position / i.duration < 0.92).slice(0, 16).map((i) => i.video);
  });
  api.get<{ data: { name: string; usageCount: number }[] }>('/tags/popular', { limit: 32 }, 3600_000).then((r) => (tags = r.data ?? [])).catch(() => {});
  api.marks('preset').then((m) => (presets = m.map((x) => ({ key: x.key, data: x.data }))));

  const week = new Date(Date.now() - 7 * 86400_000).toISOString();
  const items = (p: Promise<{ items: Video[] }>) => p.then((r) => r.items);
</script>

<div class="page">
  {#if presets.length}
    <div class="row wrap" style="margin-bottom:1.2rem">
      <span class="muted" style="font-size:13px">Your presets</span>
      {#each presets as p}
        <a class="chip" href={'#/browse?' + (p.data?.query ?? '')}>{p.data?.name ?? p.key}</a>
      {/each}
    </div>
  {/if}

  {#if cont && cont.length}
    <Shelf title="Continue watching" more="#/history" items={cont} />
  {/if}

  {#if session.account}
    <Shelf title="From your subscriptions" more="#/browse?subscribedOnly=true" load={() => items(api.videos([['page', '1'], ['limit', '16'], ['sort', '-releaseDate'], ['subscribedOnly', 'true']]))} />
    <Shelf title="Recommended for you" more="#/browse?personalizedOnly=true" load={() => items(api.videos([['page', '1'], ['limit', '16'], ['personalizedOnly', 'true'], ['excludeWatched', 'true']]))} />
  {/if}

  <Shelf title="Trending now" more="#/trending" load={() => items(api.trending('24h', 16))} />
  <Shelf title="New uploads" more="#/browse" load={() => items(api.videos([['page', '1'], ['limit', '16'], ['sort', '-releaseDate']]))} />
  <Shelf
    title="Top rated this week"
    more={href('/browse', { sort: '-bayesianRating', uploaded: '7d' })}
    load={() => items(api.videos([['page', '1'], ['limit', '16'], ['sort', '-bayesianRating'], ['uploadDateFrom', week]]))}
  />

  {#if tags.length}
    <section class="section">
      <div class="section-head"><h2>Popular tags</h2></div>
      <div class="row wrap">
        {#each tags as t}
          <a class="chip" href={href('/browse', { tags: t.name })}>{t.name} <span class="muted">{t.usageCount.toLocaleString()}</span></a>
        {/each}
      </div>
    </section>
  {/if}
</div>
