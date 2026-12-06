<script lang="ts">
  import { untrack } from 'svelte';
  import Icon from '../components/Icon.svelte';
  import VideoCard from '../components/VideoCard.svelte';
  import { api } from '../lib/api';
  import { player, playNow, enqueue } from '../lib/player.svelte';
  import { lib, session, toggleMark, refreshSubs } from '../lib/session.svelte';
  import { openPicker } from '../lib/playlists.svelte';
  import { compact, ago, duration, likeRatio } from '../lib/format';
  import { href } from '../lib/router.svelte';
  import { fail, errText } from '../lib/toast.svelte';
  import type { Video, VideoDetail } from '../lib/types';

  let { id }: { id: string } = $props();

  let d = $state<VideoDetail | null>(null);
  let error = $state<string | null>(null);
  let related = $state<Video[]>([]);
  let comments = $state<any[]>([]);
  let commentPage = $state(1);
  let commentTotal = $state(0);
  let newComment = $state('');
  let posting = $state(false);
  let showDesc = $state(false);

  const isCurrent = $derived(player.current?.id === id);
  const subscribed = $derived(!!d?.uploaderId && lib.subs.has(d.uploaderId));
  const ratio = $derived(d ? likeRatio(d.likes, d.dislikes) : null);

  $effect(() => {
    const vid = id;
    untrack(() => {
      // Reuse the player's detail when this is the playing video.
      if (player.detail?.id === vid) d = player.detail;
      api.video(vid).then((v) => (d = v)).catch((e) => (error = errText(e)));
      api.related(vid).then((r) => (related = r.items)).catch(() => {});
      loadComments(1);
    });
  });

  async function loadComments(page: number) {
    try {
      const r = await api.get<any>(`/videos/${id}/comments`, { page, limit: 20 }, 10_000);
      const list = r?.data ?? r?.comments ?? [];
      comments = page === 1 ? list : [...comments, ...list];
      commentPage = page;
      commentTotal = r?.pagination?.total ?? comments.length;
    } catch {
      /* comments are optional */
    }
  }

  async function post(e: Event) {
    e.preventDefault();
    if (!newComment.trim()) return;
    posting = true;
    try {
      const r = await api.call<any>('PUT', `/videos/${id}/comments`, undefined, { text: newComment.trim() });
      if (r?.data) comments = [r.data, ...comments];
      newComment = '';
    } catch (err) {
      fail(err);
    } finally {
      posting = false;
    }
  }

  async function subscribe() {
    if (!d?.uploaderId) return;
    try {
      await api.call('PUT', `/users/${d.uploaderId}/subscribe`, undefined, { action: subscribed ? 'unsubscribe' : 'subscribe' });
      const next = new Set(lib.subs);
      subscribed ? next.delete(d.uploaderId) : next.add(d.uploaderId);
      lib.subs = next;
      refreshSubs();
    } catch (e) {
      fail(e);
    }
  }

  const author = (c: any) => c.username || c.user?.username || c.author?.username || c.userId?.username || 'user';
  const avatar = (c: any) => c.avatarUrl || c.user?.avatarUrl || c.author?.avatarUrl || c.userId?.avatarUrl;
</script>

<div class="page watch">
  {#if error && !d}
    <div class="empty"><h3>Couldn't load this video</h3><p>{error}</p></div>
  {:else if !d}
    <div class="skel" style="height:240px;max-width:900px"></div>
  {:else}
    <div class="top">
      {#if !isCurrent}
        <button class="poster" onclick={() => playNow(d!)}>
          <img src={d.thumbnailUrl} alt="" />
          <span class="pp"><Icon name="play" size={34} fill /></span>
          <span class="dur">{duration(d.durationSeconds)}</span>
          {#if lib.progress[d.id]}<span class="prog"><i style:width="{lib.progress[d.id][0] * 100}%"></i></span>{/if}
        </button>
      {/if}
      <div class="head">
        <h1>{d.title}</h1>
        <div class="stats muted">
          <span>{compact(d.views)} views</span>
          <span>{ago(d.uploadDate)}</span>
          {#if ratio !== null}<span>{ratio}% liked ({compact(d.likes)})</span>{/if}
          <span>{duration(d.durationSeconds)}</span>
          {#if d.height}<span>{d.width}×{d.height}</span>{/if}
          {#if d.favorites}<span>{compact(d.favorites)} favorites</span>{/if}
        </div>

        <div class="uploader">
          <a href={href('/u/' + d.uploader)} class="row">
            {#if d.uploaderAvatarUrl}<img class="av" src={d.uploaderAvatarUrl} alt="" />{:else}<span class="av">{d.uploader.slice(0, 1)}</span>{/if}
            <b>{d.uploader}</b>
          </a>
          {#if session.account && d.uploaderId}
            <button class="btn sm" class:primary={!subscribed} onclick={subscribe}>{subscribed ? 'Subscribed' : 'Subscribe'}</button>
          {/if}
        </div>

        <div class="row wrap acts">
          {#if isCurrent}
            <span class="chip static on"><Icon name="play" size={12} fill /> Now playing</span>
          {:else}
            <button class="btn primary" onclick={() => playNow(d!)}><Icon name="play" size={15} fill /> Play</button>
          {/if}
          <button class="btn" onclick={() => enqueue(d!, { next: true })}><Icon name="queueNext" size={15} /> Play next</button>
          <button class="btn" onclick={() => enqueue(d!)}><Icon name="plus" size={15} /> Queue</button>
          <button class="btn" class:on={lib.fav.has(d.id)} onclick={() => toggleMark('fav', d!)}><Icon name="heart" size={15} fill={lib.fav.has(d.id)} /> Favorite</button>
          <button class="btn" class:on={lib.wl.has(d.id)} onclick={() => toggleMark('wl', d!)}><Icon name="clock" size={15} /> Later</button>
          {#if session.account}<button class="btn" onclick={() => openPicker(d!)}><Icon name="playlist" size={15} /> Save</button>{/if}
          <button class="btn ghost" title="Open on pmvhaven.com" onclick={() => api.openExternal(`https://pmvhaven.com/video/${d!.id}`)}><Icon name="external" size={15} /></button>
        </div>
      </div>
    </div>

    <div class="meta card-box">
      {#if d.tags.length}
        <div class="mrow"><span class="lbl"><Icon name="tag" size={14} /> Tags</span>
          <div class="row wrap">{#each d.tags as t}<a class="chip" href={href('/browse', { tags: t })}>{t}</a>{/each}</div></div>
      {/if}
      {#if d.stars.length}
        <div class="mrow"><span class="lbl"><Icon name="star" size={14} /> Models</span>
          <div class="row wrap">{#each d.stars as s}<a class="chip" href={href('/browse', { stars: s })}>{s}</a>{/each}</div></div>
      {/if}
      {#if d.music.length}
        <div class="mrow"><span class="lbl"><Icon name="music" size={14} /> Music</span>
          <div class="row wrap">
            {#each d.music as m}
              <a class="chip" href={href('/browse', { music: m.song ? `${m.artist} - ${m.song}` : m.artist })}>{m.artist}{m.song ? ` – ${m.song}` : ''}</a>
            {/each}
          </div></div>
      {/if}
      {#if d.creators.length}
        <div class="mrow"><span class="lbl"><Icon name="user" size={14} /> Creator</span>
          <div class="row wrap">{#each d.creators as c}<a class="chip" href={href('/browse', { creator: c })}>{c}</a>{/each}</div></div>
      {/if}
      {#if d.description}
        <p class="desc" class:open={showDesc}>{d.description}</p>
        {#if d.description.length > 280}<button class="btn sm ghost" onclick={() => (showDesc = !showDesc)}>{showDesc ? 'Less' : 'More'}</button>{/if}
      {/if}
    </div>

    <div class="cols">
      <section class="related">
        <div class="section-head">
          <h2>Related</h2>
          {#if related.length}<button class="btn ghost sm" onclick={() => enqueue(related)}><Icon name="plus" size={14} /> Queue all</button>{/if}
        </div>
        <div class="grid">
          {#each related.filter((v) => v.id !== id && !lib.hidden.has(v.id)) as v (v.id)}<VideoCard video={v} />{/each}
        </div>
      </section>

      <section class="comments">
        <div class="section-head"><h2>Comments</h2><span class="muted">{commentTotal}</span></div>
        {#if session.account}
          <form class="row" onsubmit={post} style="margin-bottom:1rem">
            <input class="input" style="flex:1" placeholder="Add a comment…" bind:value={newComment} />
            <button class="btn primary" disabled={posting || !newComment.trim()}>Post</button>
          </form>
        {/if}
        {#each comments as c (c._id ?? c.id ?? Math.random())}
          <div class="cm">
            {#if avatar(c)}<img class="av sm" src={avatar(c)} alt="" />{:else}<span class="av sm">{author(c).slice(0, 1)}</span>{/if}
            <div>
              <div class="row"><b>{author(c)}</b><span class="muted" style="font-size:12px">{ago(c.createdAt)}</span></div>
              <p>{c.text ?? c.content}</p>
            </div>
          </div>
        {:else}
          <p class="muted">No comments yet.</p>
        {/each}
        {#if comments.length < commentTotal}<button class="btn sm" onclick={() => loadComments(commentPage + 1)}>Load more</button>{/if}
      </section>
    </div>
  {/if}
</div>

<style>
  .top { display: flex; gap: 1.4rem; margin-bottom: 1.2rem; flex-wrap: wrap; }
  .poster { position: relative; width: min(520px, 100%); aspect-ratio: 16/9; border-radius: var(--radius-lg); overflow: hidden; border: 0; padding: 0; cursor: pointer; background: var(--surface); flex-shrink: 0; }
  .poster img { width: 100%; height: 100%; object-fit: cover; }
  .pp { position: absolute; left: 50%; top: 50%; transform: translate(-50%, -50%); width: 70px; height: 70px; border-radius: 50%; display: grid; place-items: center; background: rgba(232, 164, 138, 0.92); color: var(--accent-ink); padding-left: 4px; transition: transform 0.15s; }
  .poster:hover .pp { transform: translate(-50%, -50%) scale(1.08); }
  .dur { position: absolute; right: 8px; bottom: 8px; padding: 1px 7px; border-radius: 6px; background: rgba(10, 6, 12, 0.85); font-weight: 650; font-size: 12.5px; }
  .prog { position: absolute; left: 0; right: 0; bottom: 0; height: 4px; background: rgba(255, 255, 255, 0.2); }
  .prog i { display: block; height: 100%; background: var(--accent); }
  .head { flex: 1; min-width: 300px; }
  h1 { margin: 0 0 0.4rem; font-size: 1.45rem; line-height: 1.25; }
  .stats { display: flex; gap: 0.9rem; flex-wrap: wrap; font-size: 13px; }
  .uploader { display: flex; align-items: center; gap: 0.8rem; margin: 1rem 0; }
  .uploader a:hover b { color: var(--accent); }
  .av { width: 36px; height: 36px; border-radius: 50%; object-fit: cover; background: var(--plum); display: grid; place-items: center; font-weight: 700; text-transform: uppercase; flex-shrink: 0; }
  .av.sm { width: 30px; height: 30px; font-size: 12px; }
  .acts { gap: 0.4rem; }
  .meta { margin-bottom: 1.6rem; display: flex; flex-direction: column; gap: 0.7rem; }
  .mrow { display: flex; gap: 0.8rem; align-items: flex-start; }
  .lbl { display: flex; align-items: center; gap: 0.35rem; width: 92px; flex-shrink: 0; color: var(--muted); font-size: 12.5px; padding-top: 5px; }
  .desc { margin: 0; white-space: pre-wrap; color: var(--text-2); max-height: 4.4em; overflow: hidden; }
  .desc.open { max-height: none; }
  .cols { display: grid; grid-template-columns: minmax(0, 1fr) minmax(280px, 380px); gap: 2rem; }
  @media (max-width: 1250px) { .cols { grid-template-columns: 1fr; } }
  .related .grid { --card-min: 220px; }
  .cm { display: flex; gap: 0.7rem; margin-bottom: 0.95rem; }
  .cm p { margin: 0.15rem 0 0; color: var(--text-2); white-space: pre-wrap; word-break: break-word; }
</style>
