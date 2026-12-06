<script lang="ts">
  import Player from './Player.svelte';
  import Icon from './Icon.svelte';
  import QueueList from './QueueList.svelte';
  import { player, closePlayer } from '../lib/player.svelte';
  import { prefs } from '../lib/prefs.svelte';
  import { lib, session, toggleMark } from '../lib/session.svelte';
  import { openPicker } from '../lib/playlists.svelte';
  import { compact } from '../lib/format';
  import { href, go } from '../lib/router.svelte';
  import { api } from '../lib/api';
  import { fail } from '../lib/toast.svelte';

  const cur = $derived(player.current);
  const d = $derived(player.detail);
  let rail: HTMLElement | undefined = $state();
  let resizing = $state(false);

  let rating = $state<{ liked: boolean; disliked: boolean; likes: number; dislikes: number } | null>(null);
  $effect(() => {
    rating = d ? { liked: d.isLiked, disliked: d.isDisliked, likes: d.likes, dislikes: d.dislikes } : null;
  });

  async function rate(kind: 'like' | 'dislike') {
    if (!cur || !rating) return;
    if (!session.account) return fail('Sign in to rate videos');
    const on = kind === 'like' ? !rating.liked : !rating.disliked;
    const action = kind === 'like' ? (on ? 'like' : 'unlike') : on ? 'dislike' : 'undislike';
    try {
      const r = await api.rate(cur.id, action);
      const data = r?.data ?? {};
      rating = {
        liked: data.userHasLiked ?? (kind === 'like' ? on : false),
        disliked: data.userHasDisliked ?? (kind === 'dislike' ? on : false),
        likes: data.likes ?? rating.likes + (kind === 'like' ? (on ? 1 : -1) : 0),
        dislikes: data.dislikes ?? rating.dislikes + (kind === 'dislike' ? (on ? 1 : -1) : 0),
      };
    } catch (e) {
      fail(e);
    }
  }

  // Width resize from the left edge.
  function startResize(e: PointerEvent) {
    e.preventDefault();
    resizing = true;
    const startX = e.clientX;
    if (!rail) return;
    const el = rail;
    const startW = el.getBoundingClientRect().width;
    const move = (ev: PointerEvent) => {
      const w = Math.max(340, Math.min(window.innerWidth - 420, startW + (startX - ev.clientX)));
      el.style.width = w + 'px';
    };
    const up = () => {
      resizing = false;
      prefs.railWidth = Math.round(el.getBoundingClientRect().width);
      if (prefs.theater) prefs.theater = false;
      el.style.width = '';
      window.removeEventListener('pointermove', move);
      window.removeEventListener('pointerup', up);
    };
    window.addEventListener('pointermove', move);
    window.addEventListener('pointerup', up);
  }

  const stageAR = $derived(Math.max(0.5, Math.min(2.4, cur?.aspectRatio || 16 / 9)));
</script>

{#if cur}
  <aside
    class="rail"
    class:theater={prefs.theater}
    class:resizing
    bind:this={rail}
    style:--rail-w="{prefs.railWidth}px"
  >
    <div class="grip" onpointerdown={startResize} role="separator" aria-orientation="vertical" title="Drag to resize"></div>
    <div class="stage" style:aspect-ratio={prefs.theater ? undefined : String(stageAR)}>
      <Player bind:theater={prefs.theater} />
    </div>
    <div class="info">
      <div class="title-row">
        <a class="title clamp-2" href={href('/watch/' + cur.id)} title={cur.title}>{cur.title}</a>
        <button class="icon-btn sm" title="Close player" onclick={closePlayer}><Icon name="x" size={16} /></button>
      </div>
      <div class="by">
        {#if cur.uploader}<a href={href('/u/' + cur.uploader)}>{cur.uploader}</a>{/if}
        <span class="muted">{compact(cur.views)} views</span>
      </div>
      <div class="acts">
        <button class="btn sm" class:on={rating?.liked} onclick={() => rate('like')} title="Like"><Icon name="thumbUp" size={15} /> {compact(rating?.likes ?? cur.likes)}</button>
        <button class="btn sm" class:on={rating?.disliked} onclick={() => rate('dislike')} title="Dislike"><Icon name="thumbDown" size={15} /> {compact(rating?.dislikes ?? cur.dislikes)}</button>
        <button class="btn sm" class:on={lib.fav.has(cur.id)} onclick={() => toggleMark('fav', cur)} title="Favorite"><Icon name="heart" size={15} fill={lib.fav.has(cur.id)} /></button>
        <button class="btn sm" class:on={lib.wl.has(cur.id)} onclick={() => toggleMark('wl', cur)} title="Watch later"><Icon name="clock" size={15} /></button>
        {#if session.account}<button class="btn sm" onclick={() => openPicker(cur)} title="Save to playlist"><Icon name="playlist" size={15} /></button>{/if}
        <span class="spacer"></span>
        <button class="btn sm" onclick={() => go('/watch/' + cur.id)} title="Video details, comments and related (I)"><Icon name="info" size={15} /> Details</button>
      </div>
    </div>
    <QueueList />
  </aside>
{/if}

<style>
  .rail { position: relative; width: var(--rail-w); min-width: 340px; max-width: calc(100vw - 420px); flex-shrink: 0; display: flex; flex-direction: column; border-left: 1px solid var(--line); background: var(--bg-2); min-height: 0; }
  .rail.theater { width: 72%; }
  .rail.resizing { user-select: none; }
  .grip { position: absolute; left: -4px; top: 0; bottom: 0; width: 8px; cursor: ew-resize; z-index: 10; }
  .grip:hover, .resizing .grip { background: linear-gradient(90deg, transparent 3px, var(--accent) 3px, var(--accent) 5px, transparent 5px); }
  .stage { width: 100%; max-height: 62vh; background: #000; flex-shrink: 0; }
  .theater .stage { flex: 1; max-height: none; min-height: 0; }
  .info { padding: 0.75rem 0.9rem 0.6rem; border-bottom: 1px solid var(--line); flex-shrink: 0; }
  .title-row { display: flex; gap: 0.4rem; align-items: flex-start; }
  .title { flex: 1; font-weight: 650; font-size: 15px; line-height: 1.3; }
  .title:hover { color: var(--accent-2); }
  .by { display: flex; gap: 0.6rem; font-size: 13px; margin: 0.2rem 0 0.55rem; }
  .by a { color: var(--text-2); font-weight: 600; }
  .by a:hover { color: var(--accent); }
  .acts { display: flex; gap: 0.35rem; flex-wrap: wrap; }
  .theater :global(.queue) { display: none; }
</style>
