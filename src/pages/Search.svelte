<script lang="ts">
  import VideoGrid from '../components/VideoGrid.svelte';
  import Icon from '../components/Icon.svelte';
  import { api } from '../lib/api';
  import { route, href } from '../lib/router.svelte';
  import { enqueue } from '../lib/player.svelte';
  import type { Video } from '../lib/types';

  const q = $derived(route.current.params.get('q') ?? '');
  let items = $state<Video[]>([]);
  let total = $state(0);
  let users = $state<{ username: string; avatarUrl?: string }[]>([]);

  $effect(() => {
    const text = q;
    users = [];
    if (text.length > 1)
      api.get<any>('/users/search', { q: text, limit: 6 }).then((r) => (users = (r?.data ?? r?.users ?? []).slice(0, 6))).catch(() => {});
  });
</script>

<div class="page">
  <div class="page-head">
    <h1>“{q}”</h1>
    {#if total}<span class="muted">{total.toLocaleString()} results</span>{/if}
    <span class="spacer"></span>
    <a class="btn" href={href('/browse', { tags: q })}><Icon name="tag" size={15} /> Browse as tag</a>
    <a class="btn" href={href('/browse', { music: q })}><Icon name="music" size={15} /> As music</a>
    <button class="btn" disabled={!items.length} onclick={() => enqueue(items)}><Icon name="plus" size={15} /> Queue loaded</button>
  </div>
  {#if users.length}
    <div class="row wrap" style="margin-bottom:1.1rem">
      <span class="muted" style="font-size:13px">Uploaders</span>
      {#each users as u}
        <a class="chip" href={href('/u/' + u.username)}>
          {#if u.avatarUrl}<img src={u.avatarUrl} alt="" style="width:18px;height:18px;border-radius:50%;object-fit:cover" />{/if}{u.username}
        </a>
      {/each}
    </div>
  {/if}
  <VideoGrid key={q} bind:items bind:total load={(page) => api.search([['q', q], ['page', String(page)], ['limit', '36']])} emptyText="No results." />
</div>
