<script lang="ts">
  import VideoGrid from '../components/VideoGrid.svelte';
  import Icon from '../components/Icon.svelte';
  import { api } from '../lib/api';
  import { session } from '../lib/session.svelte';
  import { enqueue, playNow } from '../lib/player.svelte';
  import { href } from '../lib/router.svelte';
  import { fail, toast } from '../lib/toast.svelte';
  import type { Video } from '../lib/types';

  let { id }: { id: string } = $props();
  let info = $state<any>(null);
  let items = $state<Video[]>([]);
  let total = $state(0);
  let following = $state(false);
  let busy = $state(false);

  $effect(() => {
    const pid = id;
    api.call<any>('GET', `/playlists/${pid}`, { page: 1, limit: 1 }).then((r) => (info = r?.data ?? null)).catch(fail);
  });
  const mine = $derived(!!info && !!session.account && (info.ownerId === session.account.id || info.owner === session.account.id || info.ownerUsername === session.account.username));

  async function loadAll(): Promise<Video[]> {
    const all: Video[] = [];
    for (let p = 1; p <= 40; p++) {
      const r = await api.videosFrom(`/playlists/${id}`, [['page', String(p)], ['limit', '100']]);
      all.push(...r.items);
      if (!r.hasNext) break;
    }
    return all;
  }

  async function playAll(shuffle = false) {
    busy = true;
    try {
      let list = await loadAll();
      if (shuffle) list = list.map((v) => [Math.random(), v] as const).sort((a, b) => a[0] - b[0]).map((x) => x[1]);
      if (!list.length) return;
      playNow(list[0]);
      enqueue(list.slice(1), { silent: true });
      toast(`Playing ${list.length} videos`, 'ok');
    } catch (e) {
      fail(e);
    } finally {
      busy = false;
    }
  }

  $effect(() => {
    if (session.account && info && !mine)
      api.call<any>('GET', `/playlists/${id}/follow`).then((r) => (following = !!r?.isFollowing)).catch(() => {});
  });

  async function follow() {
    try {
      const r = await api.call<any>(following ? 'DELETE' : 'POST', `/playlists/${id}/follow`);
      following = r?.isFollowing ?? !following;
    } catch (e) {
      fail(e);
    }
  }

  async function removeVideo(v: Video) {
    try {
      await api.call('PUT', `/playlists/${id}/remove-video`, undefined, { videoId: v.id });
      items = items.filter((x) => x.id !== v.id);
    } catch (e) {
      fail(e);
    }
  }
</script>

<div class="page">
  <div class="page-head">
    <div>
      <h1>{info?.name ?? 'Playlist'}</h1>
      <div class="muted" style="font-size:13px">
        {#if info?.ownerUsername}by <a href={href('/u/' + info.ownerUsername)}>{info.ownerUsername}</a> · {/if}{total || info?.validVideoCount || 0} videos
        {#if info?.isPublic === false} · Private{/if}
      </div>
    </div>
    <span class="spacer"></span>
    <button class="btn primary" disabled={busy} onclick={() => playAll()}><Icon name="play" size={15} fill /> Play all</button>
    <button class="btn" disabled={busy} onclick={() => playAll(true)}><Icon name="shuffle" size={15} /> Shuffle</button>
    {#if session.account && !mine}<button class="btn" class:on={following} onclick={follow}>{following ? 'Following' : 'Follow'}</button>{/if}
    <button class="btn ghost" title="Open on pmvhaven.com" onclick={() => api.openExternal(`https://pmvhaven.com/playlists/${id}`)}><Icon name="external" size={15} /></button>
  </div>
  {#if info?.description}<p class="muted" style="margin-top:-0.5rem">{info.description}</p>{/if}
  {#if mine}<p class="muted" style="font-size:12.5px">Tip: right-click a video → “Remove from playlist”.</p>{/if}
  <VideoGrid key={id} bind:items bind:total applyHideWatched={false} cardExtra={mine ? (v) => [{ label: 'Remove from playlist', icon: 'trash', run: () => removeVideo(v) }] : undefined} load={(p) => api.videosFrom(`/playlists/${id}`, [['page', String(p)], ['limit', '48']], session.account !== null, 30_000)} />
</div>
