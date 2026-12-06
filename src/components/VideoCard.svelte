<script lang="ts">
  import Icon from './Icon.svelte';
  import type { Video } from '../lib/types';
  import { duration, compact, ago, likeRatio, ratingStyle, watchState } from '../lib/format';
  import { prefs } from '../lib/prefs.svelte';
  import { lib } from '../lib/session.svelte';
  import { player, requestPlay, enqueue, inQueue, removeFromQueue } from '../lib/player.svelte';
  import { openMenu } from '../lib/menu.svelte';
  import { href } from '../lib/router.svelte';

  let { video, extra = [] }: { video: Video; extra?: { label: string; icon: string; run: () => void }[] } = $props();

  let hovering = $state(false);
  let showPreview = $state(false);
  let previewEl: HTMLVideoElement | undefined = $state();
  let timer: ReturnType<typeof setTimeout> | undefined;

  const progress = $derived(lib.progress[video.id]);
  const seen = $derived(watchState(progress));
  const isCurrent = $derived(player.current?.id === video.id);
  const queued = $derived(inQueue(video.id));
  const votes = $derived((video.likes || 0) + (video.dislikes || 0));
  const ratio = $derived(likeRatio(video.likes, video.dislikes) ?? (video.rating > 0 ? Math.round(video.rating) : null));
  const previewsAllowed = $derived(prefs.hoverPreviews && !!video.previewUrl && !(prefs.pausePreviewsWhilePlaying && !player.paused));

  function enter() {
    hovering = true;
    if (!previewsAllowed) return;
    timer = setTimeout(() => (showPreview = true), prefs.previewDelayMs);
  }
  function leave() {
    hovering = false;
    clearTimeout(timer);
    showPreview = false;
  }
  $effect(() => {
    if (previewEl) {
      previewEl.volume = prefs.previewVolume;
      previewEl.muted = prefs.previewVolume <= 0;
    }
  });

  function play(e: MouseEvent) {
    e.preventDefault();
    requestPlay(video);
  }
  function playNext(e: MouseEvent) {
    e.preventDefault();
    e.stopPropagation();
    enqueue(video, { next: true });
  }
  function toggleQueue(e: MouseEvent) {
    e.preventDefault();
    e.stopPropagation();
    if (queued) removeFromQueue(video.id);
    else enqueue(video);
  }
</script>

<article
  class="card"
  class:current={isCurrent}
  onmouseenter={enter}
  onmouseleave={leave}
  oncontextmenu={(e) => openMenu(e, video, extra)}
>
  <a class="thumb" href={href('/watch/' + video.id)} onclick={play} ondblclick={(e) => e.preventDefault()} draggable="false">
    <img
      src={video.thumbnailSm || video.thumbnailUrl}
      alt=""
      loading="lazy"
      decoding="async"
      class:blur={prefs.blurThumbs && !hovering}
    />
    {#if showPreview && video.previewUrl}
      <!-- svelte-ignore a11y_media_has_caption -->
      <video bind:this={previewEl} src={video.previewUrl} autoplay loop playsinline muted preload="auto"></video>
    {/if}
    <span class="dur">{duration(video.durationSeconds)}</span>
    {#if video.height >= 2160}<span class="q">4K</span>{:else if video.height >= 1440}<span class="q">QHD</span>{/if}
    <span class="badges">
      {#if isCurrent}<span class="b now"><Icon name="play" size={11} fill /> Playing</span>{/if}
      {#if ratio !== null}
        <span class="b rating" style={ratingStyle(ratio, votes)} title="{ratio}% liked · {compact(video.likes)} likes, {compact(video.dislikes)} dislikes">
          <Icon name="thumbUp" size={11} />{ratio}%
        </span>
      {/if}
      {#if seen && !isCurrent}
        {#if seen.done}
          <span class="b seen done" title="Watched"><Icon name="check" size={11} /> Watched</span>
        {:else}
          <span class="b seen" style:--wp="{seen.pct}%" title="Watched {seen.pct}%">{seen.pct}%</span>
        {/if}
      {/if}
    </span>
    {#if seen && !seen.done}
      <span class="prog" style:--wp="{seen.pct}%"><i style:width="{Math.max(4, seen.pct)}%"></i></span>
    {/if}
    <span class="actions">
      {#if !isCurrent}
        <button class="act" title="Play next" onclick={playNext}><Icon name="queueNext" size={16} /></button>
        <button class="act" class:on={queued} title={queued ? 'In queue — click to remove' : 'Add to end of queue'} onclick={toggleQueue}>
          <Icon name={queued ? 'check' : 'plus'} size={16} />
        </button>
      {/if}
      <button class="act" title="More" onclick={(e) => openMenu(e, video, extra)}><Icon name="more" size={16} /></button>
    </span>
  </a>
  <div class="meta">
    <a class="title clamp-2" href={href('/watch/' + video.id)} title={video.title}>{video.title}</a>
    <div class="sub">
      {#if video.uploader}<a class="up" href={href('/u/' + video.uploader)}>{video.uploader}</a>{/if}
      <span class="muted">{compact(video.views)} views{#if video.uploadDate} · {ago(video.uploadDate)}{/if}</span>
    </div>
  </div>
</article>

<style>
  .card { min-width: 0; content-visibility: auto; contain-intrinsic-size: 260px 240px; }
  .thumb { position: relative; display: block; aspect-ratio: 16 / 9; border-radius: var(--radius); overflow: hidden; background: var(--surface); outline: 2px solid transparent; outline-offset: 2px; transition: outline-color 0.15s; }
  .card.current .thumb { outline-color: var(--accent); }
  .thumb img, .thumb video { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: cover; }
  .thumb img { transition: transform 0.35s var(--ease), filter 0.2s; }
  .thumb img.blur { filter: blur(14px) saturate(0.7); }
  .card:hover .thumb img { transform: scale(1.03); }
  .dur, .q { position: absolute; bottom: 6px; padding: 1px 6px; border-radius: 6px; background: rgba(10, 6, 12, 0.82); font-size: 12px; font-weight: 650; font-variant-numeric: tabular-nums; }
  .dur { right: 6px; }
  .q { left: 6px; color: var(--accent-2); font-size: 10.5px; letter-spacing: 0.04em; }

  /* Thumbnail badges: one row, top-left, glassy so they sit on any frame. */
  .badges { position: absolute; top: 6px; left: 6px; right: 6px; display: flex; flex-wrap: wrap; gap: 4px; pointer-events: none; }
  .b { display: inline-flex; align-items: center; gap: 3px; height: 20px; padding: 0 6px; border-radius: 6px; font-size: 11.5px; font-weight: 700; font-variant-numeric: tabular-nums; line-height: 1; white-space: nowrap; background: rgba(10, 6, 12, 0.72); border: 1px solid rgba(255, 255, 255, 0.1); backdrop-filter: blur(6px); box-shadow: 0 1px 6px rgba(0, 0, 0, 0.35); }
  .b.now { color: var(--accent-2); border-color: color-mix(in oklch, var(--accent) 50%, transparent); }
  .b.rating {
    color: oklch(0.87 var(--rc) var(--rh));
    background: oklch(0.2 calc(var(--rc) * 0.45) var(--rh) / 0.78);
    border-color: oklch(0.72 var(--rc) var(--rh) / 0.45);
  }
  /* Partial progress drifts from rose-gold toward green as it nears done. */
  .b.seen { --tone: color-mix(in oklch, var(--accent) calc(100% - var(--wp)), var(--ok)); color: var(--tone); border-color: color-mix(in oklch, var(--tone) 45%, transparent); }
  .b.seen.done { --tone: var(--ok); background: color-mix(in oklch, var(--ok) 16%, rgba(10, 6, 12, 0.78)); }
  .card:has(.b.seen.done) .thumb img:not(.blur) { filter: saturate(0.82) brightness(0.9); }
  .card:has(.b.seen.done):hover .thumb img:not(.blur) { filter: none; }

  .prog { position: absolute; left: 0; right: 0; bottom: 0; height: 3px; background: rgba(255, 255, 255, 0.18); }
  .prog i { display: block; height: 100%; background: color-mix(in oklch, var(--accent) calc(100% - var(--wp)), var(--ok)); }
  .actions { position: absolute; top: 6px; right: 6px; display: flex; gap: 4px; opacity: 0; transform: translateY(-3px); transition: opacity 0.15s, transform 0.15s; }
  .card:hover .actions { opacity: 1; transform: none; }
  .card:hover .badges { right: 112px; }
  .act { width: 30px; height: 30px; border-radius: 8px; border: 0; display: grid; place-items: center; background: rgba(10, 6, 12, 0.78); color: #fff; cursor: pointer; backdrop-filter: blur(6px); }
  .act:hover { background: var(--accent); color: var(--accent-ink); }
  .act.on { color: var(--accent); }
  .meta { padding: 0.55rem 0.1rem 0; }
  .title { font-weight: 600; font-size: 14px; line-height: 1.3; }
  .title:hover { color: var(--accent-2); }
  .sub { display: flex; align-items: center; gap: 0.45rem; margin-top: 0.25rem; font-size: 12.5px; flex-wrap: wrap; }
  .up { color: var(--text-2); font-weight: 550; }
  .up:hover { color: var(--accent); }
</style>
