<script lang="ts">
  import VideoGrid from '../components/VideoGrid.svelte';
  import Icon from '../components/Icon.svelte';
  import { api } from '../lib/api';
  import { route, go } from '../lib/router.svelte';
  import { enqueue } from '../lib/player.svelte';
  import type { Video } from '../lib/types';

  const periods = [['1h', 'Last hour'], ['24h', 'Today'], ['7d', 'This week'], ['30d', 'This month']];
  const period = $derived(route.current.params.get('period') || '24h');
  let items = $state<Video[]>([]);
</script>

<div class="page">
  <div class="page-head">
    <h1>Trending</h1>
    <div class="row">
      {#each periods as [k, l]}
        <button class="chip" class:on={period === k} onclick={() => go('/trending', { period: k }, true)}>{l}</button>
      {/each}
    </div>
    <span class="spacer"></span>
    <button class="btn" disabled={!items.length} onclick={() => enqueue(items)}><Icon name="plus" size={15} /> Queue all</button>
  </div>
  <VideoGrid key={period} bind:items load={async (p) => (p === 1 ? api.trending(period, 60) : { items: [], page: p, total: 0, totalPages: 1, hasNext: false })} />
</div>
