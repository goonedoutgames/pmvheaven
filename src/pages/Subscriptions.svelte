<script lang="ts">
  import VideoGrid from '../components/VideoGrid.svelte';
  import { api } from '../lib/api';
  import { session } from '../lib/session.svelte';
  import { href } from '../lib/router.svelte';
  import type { Video } from '../lib/types';

  let channels = $state<any[]>([]);
  let items = $state<Video[]>([]);
  $effect(() => {
    const id = session.account?.id;
    if (id) api.get<any>(`/users/${id}/subscriptions`, { limit: 200 }).then((r) => (channels = r?.data ?? r?.subscriptions ?? [])).catch(() => {});
  });
</script>

<div class="page">
  <div class="page-head"><h1>Subscriptions</h1></div>
  {#if !session.account}
    <div class="empty"><h3>Sign in to follow uploaders</h3><a class="btn primary" href="#/login">Sign in</a></div>
  {:else}
    {#if channels.length}
      <div class="row wrap" style="margin-bottom:1.2rem">
        {#each channels as c}
          {@const name = c.username ?? c.user?.username}
          {#if name}
            <a class="chip" href={href('/u/' + name)}>
              {#if c.avatarUrl ?? c.user?.avatarUrl}<img src={c.avatarUrl ?? c.user?.avatarUrl} alt="" style="width:18px;height:18px;border-radius:50%;object-fit:cover" />{/if}
              {name}
            </a>
          {/if}
        {/each}
      </div>
    {/if}
    <VideoGrid key="subs" bind:items load={(p) => api.videos([['page', String(p)], ['limit', '36'], ['sort', '-releaseDate'], ['subscribedOnly', 'true']])} emptyText="New uploads from people you subscribe to show up here." />
  {/if}
</div>
