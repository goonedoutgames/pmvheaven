<script lang="ts">
  import { untrack } from 'svelte';
  import VideoCard from './VideoCard.svelte';
  import Icon from './Icon.svelte';
  import type { Video } from '../lib/types';
  import { lib } from '../lib/session.svelte';
  import { enqueue } from '../lib/player.svelte';
  import { errText } from '../lib/toast.svelte';

  let { title, more, load, items: given = null }: { title: string; more?: string; load?: () => Promise<Video[]>; items?: Video[] | null } = $props();

  let fetched = $state<Video[] | null>(null);
  let error = $state<string | null>(null);
  const items = $derived((given ?? fetched ?? []).filter((v) => !lib.hidden.has(v.id) && !lib.blocked.has(v.uploader)));

  $effect(() => {
    if (given || !load) return;
    untrack(load).then((v) => (fetched = v)).catch((e) => (error = errText(e)));
  });
</script>

{#if error || (fetched !== null && items.length === 0 && !given)}
  <!-- hide empty / failed shelves -->
{:else}
  <section class="section">
    <div class="section-head">
      <h2>{title}</h2>
      {#if items.length}
        <button class="btn ghost sm" title="Queue all" onclick={() => enqueue(items)}><Icon name="plus" size={14} /> Queue all</button>
      {/if}
      <span class="spacer"></span>
      {#if more}<a href={more}>See all →</a>{/if}
    </div>
    <div class="hscroll">
      {#if items.length}
        {#each items as v (v.id)}<VideoCard video={v} />{/each}
      {:else}
        {#each Array(6) as _}<div class="skel" style="aspect-ratio:16/9"></div>{/each}
      {/if}
    </div>
  </section>
{/if}
