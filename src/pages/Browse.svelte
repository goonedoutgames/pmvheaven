<script lang="ts">
  import VideoGrid from '../components/VideoGrid.svelte';
  import FilterPanel from '../components/FilterPanel.svelte';
  import Icon from '../components/Icon.svelte';
  import { api } from '../lib/api';
  import { route, go } from '../lib/router.svelte';
  import { toApiQuery, needsAuth } from '../lib/filters';
  import { session } from '../lib/session.svelte';
  import { enqueue } from '../lib/player.svelte';
  import type { Video } from '../lib/types';

  const params = $derived(route.current.params);
  const key = $derived(params.toString());
  let items = $state<Video[]>([]);
  let total = $state(0);
  const locked = $derived(needsAuth(params) && !session.account);
</script>

<div class="page">
  <div class="page-head">
    <h1>Browse</h1>
    {#if total}<span class="muted">{total.toLocaleString()} videos</span>{/if}
    <span class="spacer"></span>
    <button class="btn" disabled={!items.length} onclick={() => enqueue(items)}><Icon name="plus" size={15} /> Queue loaded ({items.length})</button>
  </div>
  <FilterPanel {params} onchange={(p) => go('/browse', p, true)} />
  {#if locked}
    <div class="empty"><h3>Sign in to use account filters</h3><a class="btn primary" href="#/login">Sign in</a></div>
  {:else}
    <VideoGrid {key} bind:items bind:total load={(page) => api.videos(toApiQuery(params, page))} emptyText="No videos match these filters." />
  {/if}
</div>
