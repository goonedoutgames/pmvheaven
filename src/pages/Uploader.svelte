<script lang="ts">
  import VideoGrid from '../components/VideoGrid.svelte';
  import Icon from '../components/Icon.svelte';
  import { api } from '../lib/api';
  import { route, go } from '../lib/router.svelte';
  import { SORTS } from '../lib/filters';
  import { lib, session, toggleBlock, refreshSubs } from '../lib/session.svelte';
  import { enqueue } from '../lib/player.svelte';
  import { fail } from '../lib/toast.svelte';
  import type { Video } from '../lib/types';

  let { name }: { name: string } = $props();
  let user = $state<any>(null);
  let subs = $state<number | null>(null);
  let items = $state<Video[]>([]);
  let total = $state(0);
  const sort = $derived(route.current.params.get('sort') || '-releaseDate');
  const subscribed = $derived(!!user?._id && lib.subs.has(user._id));

  $effect(() => {
    const uname = name;
    api.get<any>(`/users/by-username/${encodeURIComponent(uname)}`, undefined, 600_000)
      .then((r) => {
        user = r?.data ?? r;
        if (user?._id) api.get<any>(`/users/${user._id}/subscriber-count`).then((c) => (subs = c?.count ?? null)).catch(() => {});
      })
      .catch(() => {});
  });

  async function subscribe() {
    try {
      await api.call('PUT', `/users/${user._id}/subscribe`, undefined, { action: subscribed ? 'unsubscribe' : 'subscribe' });
      const next = new Set(lib.subs);
      subscribed ? next.delete(user._id) : next.add(user._id);
      lib.subs = next;
      subs = (subs ?? 0) + (subscribed ? -1 : 1);
      refreshSubs();
    } catch (e) {
      fail(e);
    }
  }
</script>

<div class="page">
  {#if user?.bannerUrl}<div class="banner" style:background-image="url({user.bannerUrl})"></div>{/if}
  <div class="page-head">
    {#if user?.avatarUrl}<img class="av" src={user.avatarUrl} alt="" />{:else}<span class="av">{name.slice(0, 1)}</span>{/if}
    <div>
      <h1>{name}</h1>
      <div class="muted" style="font-size:13px">
        {#if total}{total.toLocaleString()} videos{/if}{#if subs !== null} · {subs.toLocaleString()} subscribers{/if}
      </div>
    </div>
    {#if session.account && user?._id}
      <button class="btn" class:primary={!subscribed} onclick={subscribe}>{subscribed ? 'Subscribed' : 'Subscribe'}</button>
    {/if}
    <button class="btn ghost" onclick={() => toggleBlock(name)}><Icon name="ban" size={15} /> {lib.blocked.has(name) ? 'Unblock' : 'Block'}</button>
    <span class="spacer"></span>
    <button class="btn" disabled={!items.length} onclick={() => enqueue(items)}><Icon name="plus" size={15} /> Queue loaded</button>
  </div>
  {#if user?.bio}<p class="muted" style="margin-top:-0.4rem;white-space:pre-wrap">{user.bio}</p>{/if}
  <div class="row wrap" style="margin-bottom:1rem">
    {#each SORTS.slice(0, 4) as [k, l]}
      <button class="chip" class:on={sort === k} onclick={() => go('/u/' + name, { sort: k }, true)}>{l}</button>
    {/each}
  </div>
  {#if lib.blocked.has(name)}
    <div class="empty"><h3>You've blocked {name}</h3><p>Their videos are hidden everywhere.</p></div>
  {:else}
    <VideoGrid key={name + sort} bind:items bind:total load={(page) => api.videos([['page', String(page)], ['limit', '36'], ['sort', sort], ['uploader', name]])} />
  {/if}
</div>

<style>
  .banner { height: 160px; border-radius: var(--radius-lg); background-size: cover; background-position: center; margin-bottom: 1rem; }
  .av { width: 56px; height: 56px; border-radius: 50%; object-fit: cover; background: var(--plum); display: grid; place-items: center; font-size: 22px; font-weight: 700; text-transform: uppercase; }
</style>
