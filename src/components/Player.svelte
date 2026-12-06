<script lang="ts">
  import Hls from 'hls.js';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import Icon from './Icon.svelte';
  import { player, tickProgress, commitProgress, next, prev, persist } from '../lib/player.svelte';
  import { prefs } from '../lib/prefs.svelte';
  import { session } from '../lib/session.svelte';
  import { duration as fmt } from '../lib/format';
  import { go } from '../lib/router.svelte';

  let { theater = $bindable(false) }: { theater?: boolean } = $props();

  let video: HTMLVideoElement;
  let wrap: HTMLDivElement;
  let hls: Hls | null = null;
  let boundKey = '';
  let triedFallback = false;

  let levels = $state<{ height: number; bitrate: number }[]>([]);
  let activeLevel = $state(-1);
  let source = $state<'hls' | 'file' | 'native' | ''>('');
  let buffered = $state(0);
  let waiting = $state(false);
  let showControls = $state(true);
  let menuOpen = $state<'' | 'quality' | 'speed'>('');
  let loop = $state(false);
  let hoverX = $state<number | null>(null);
  let seekBar: HTMLDivElement | undefined = $state();
  let dragging = $state(false);
  let osd = $state<string | null>(null);
  let errorMsg = $state<string | null>(null);
  let idleT: ReturnType<typeof setTimeout> | undefined;
  let osdT: ReturnType<typeof setTimeout> | undefined;

  const cur = $derived(player.current);
  const detail = $derived(player.detail);
  const thumbs = $derived(detail?.timelineThumbnails ?? []);
  const dur = $derived(player.duration || cur?.durationSeconds || 0);
  const hoverTime = $derived(hoverX !== null && seekBar ? (hoverX / seekBar.clientWidth) * dur : 0);
  const hoverThumb = $derived.by(() => {
    if (hoverX === null || !thumbs.length) return null;
    let best = thumbs[0];
    for (const t of thumbs) if (t.time <= hoverTime) best = t;
    return best.url;
  });
  const proxied = (u: string) => `${session.info?.proxyBase}?u=${encodeURIComponent(u)}`;

  function flash(text: string) {
    osd = text;
    clearTimeout(osdT);
    osdT = setTimeout(() => (osd = null), 700);
  }

  function destroyHls() {
    hls?.destroy();
    hls = null;
    levels = [];
    activeLevel = -1;
  }

  function attachFile(url: string) {
    destroyHls();
    source = 'file';
    video.src = url;
    video.load();
  }

  function attach() {
    const d = detail;
    if (!d || !session.info) return;
    const key = d.id;
    if (key === boundKey) return;
    boundKey = key;
    triedFallback = false;
    errorMsg = null;
    const startAt = player.startAt;
    const hlsUrl = d.hlsMasterPlaylistUrl;
    const fileUrl = d.videoUrl;
    video.pause();
    video.removeAttribute('src');

    const wantsFile = !hlsUrl && !!fileUrl;
    if (hlsUrl && Hls.isSupported() && !wantsFile) {
      destroyHls();
      source = 'hls';
      hls = new Hls({
        startPosition: startAt > 0 ? startAt : -1,
        capLevelToPlayerSize: false,
        maxBufferLength: 30,
        backBufferLength: 30,
        enableWorker: true,
      });
      hls.on(Hls.Events.MANIFEST_PARSED, (_e, data) => {
        levels = data.levels.map((l) => ({ height: l.height, bitrate: l.bitrate }));
        applyQuality();
        if (player.autoplay) video.play().catch(() => {});
      });
      hls.on(Hls.Events.LEVEL_SWITCHED, (_e, data) => (activeLevel = data.level));
      hls.on(Hls.Events.ERROR, (_e, data) => {
        if (!data.fatal) return;
        if (data.type === Hls.ErrorTypes.MEDIA_ERROR) {
          hls?.recoverMediaError();
        } else if (fileUrl && !triedFallback) {
          triedFallback = true;
          const at = video.currentTime || startAt;
          player.startAt = at;
          attachFile(fileUrl);
        } else {
          errorMsg = 'Playback failed (' + data.details + ')';
        }
      });
      hls.loadSource(proxied(hlsUrl));
      hls.attachMedia(video);
    } else if (hlsUrl && video.canPlayType('application/vnd.apple.mpegurl') && !wantsFile) {
      destroyHls();
      source = 'native';
      video.src = proxied(hlsUrl);
    } else if (fileUrl) {
      attachFile(fileUrl);
    } else {
      errorMsg = 'No playable source for this video';
    }
  }

  function applyQuality() {
    if (!hls || !levels.length) return;
    if (prefs.quality === 'auto') {
      hls.currentLevel = -1;
      return;
    }
    const want = prefs.quality as number;
    let idx = -1;
    let bestDiff = Infinity;
    levels.forEach((l, i) => {
      const diff = Math.abs(l.height - want);
      if (diff < bestDiff) (bestDiff = diff), (idx = i);
    });
    hls.currentLevel = idx;
  }

  function setQuality(q: 'auto' | number | 'original') {
    menuOpen = '';
    if (q === 'original') {
      if (detail?.videoUrl) {
        player.startAt = video.currentTime;
        attachFile(detail.videoUrl);
      }
      return;
    }
    prefs.quality = q;
    if (source === 'file' && detail?.hlsMasterPlaylistUrl) {
      player.startAt = video.currentTime;
      boundKey = '';
      attach();
    } else applyQuality();
  }

  // Bind when the loaded detail changes.
  $effect(() => {
    if (detail && video) attach();
  });
  // Clear when the player is closed.
  $effect(() => {
    if (!cur && video) {
      boundKey = '';
      destroyHls();
      video.removeAttribute('src');
      video.load();
    }
  });

  $effect(() => {
    if (!video) return;
    video.volume = prefs.volume;
    video.muted = prefs.muted;
    video.playbackRate = prefs.playbackRate;
  });

  // Commands from the store (prev/next buttons, keyboard, menus elsewhere).
  $effect(() => {
    const c = player.cmd;
    if (!c.n || !video) return;
    if (c.op === 'toggle') toggle();
    if (c.op === 'play') video.play().catch(() => {});
    if (c.op === 'pause') video.pause();
    if (c.op === 'seek') video.currentTime = c.arg;
  });

  function onLoadedMeta() {
    if (source !== 'hls' && player.startAt > 0 && player.startAt < video.duration - 3) video.currentTime = player.startAt;
    player.startAt = 0;
    player.duration = video.duration;
    if (video.videoWidth && video.videoHeight && cur) cur.aspectRatio = video.videoWidth / video.videoHeight;
    if (player.autoplay) video.play().catch(() => {});
  }

  function onTime() {
    if (!dragging) tickProgress(video.currentTime, video.duration);
    if (video.buffered.length) buffered = video.buffered.end(video.buffered.length - 1);
  }

  function onEnded() {
    commitProgress();
    if (loop) {
      video.currentTime = 0;
      video.play();
    } else if (prefs.autoplayNext) next(true);
  }

  function toggle() {
    if (!cur) return;
    video.paused ? video.play().catch(() => {}) : video.pause();
  }

  function seekBy(s: number) {
    video.currentTime = Math.max(0, Math.min(video.duration || 0, video.currentTime + s));
    flash(`${s > 0 ? '+' : ''}${s}s`);
  }

  function setVolume(v: number) {
    prefs.volume = Math.max(0, Math.min(1, v));
    prefs.muted = prefs.volume === 0;
    flash(`Volume ${Math.round(prefs.volume * 100)}%`);
  }

  async function setFullscreen(on: boolean) {
    player.fullscreen = on;
    try {
      await getCurrentWindow().setFullscreen(on);
    } catch {
      /* CSS fill still applies */
    }
  }

  function seekFromEvent(e: PointerEvent) {
    if (!seekBar) return;
    const r = seekBar.getBoundingClientRect();
    const x = Math.max(0, Math.min(r.width, e.clientX - r.left));
    hoverX = x;
    return (x / r.width) * dur;
  }

  function seekDown(e: PointerEvent) {
    dragging = true;
    seekBar!.setPointerCapture(e.pointerId);
    const t = seekFromEvent(e);
    if (t !== undefined) player.position = t;
  }
  function seekMove(e: PointerEvent) {
    const t = seekFromEvent(e);
    if (dragging && t !== undefined) player.position = t;
  }
  function seekUp(e: PointerEvent) {
    if (!dragging) return;
    dragging = false;
    const t = seekFromEvent(e);
    if (t !== undefined) video.currentTime = t;
  }

  function poke() {
    showControls = true;
    clearTimeout(idleT);
    idleT = setTimeout(() => {
      if (!video?.paused && !menuOpen) showControls = false;
    }, 2600);
  }

  function isTyping(e: KeyboardEvent) {
    const t = e.target as HTMLElement;
    return t && (t.tagName === 'INPUT' || t.tagName === 'TEXTAREA' || t.tagName === 'SELECT' || t.isContentEditable);
  }

  function onKey(e: KeyboardEvent) {
    if (!cur || isTyping(e) || e.ctrlKey || e.metaKey || e.altKey) return;
    const k = e.key.toLowerCase();
    switch (k) {
      case ' ':
      case 'k': toggle(); break;
      case 'arrowleft': seekBy(-5); break;
      case 'arrowright': seekBy(5); break;
      case 'j': seekBy(-10); break;
      case 'l': seekBy(10); break;
      case 'arrowup': setVolume(prefs.volume + 0.05); break;
      case 'arrowdown': setVolume(prefs.volume - 0.05); break;
      case 'm': prefs.muted = !prefs.muted; flash(prefs.muted ? 'Muted' : 'Unmuted'); break;
      case 'f': setFullscreen(!player.fullscreen); break;
      case 't': theater = !theater; break;
      case 'i': if (player.current) { if (player.fullscreen) setFullscreen(false); go('/watch/' + player.current.id); } break;
      case 'n': next(); break;
      case 'p': prev(); break;
      case 'escape': if (player.fullscreen) setFullscreen(false); else return; break;
      case ',': if (video.paused) video.currentTime -= 1 / 30; break;
      case '.': if (video.paused) video.currentTime += 1 / 30; break;
      case '<': prefs.playbackRate = Math.max(0.25, prefs.playbackRate - 0.25); flash(`${prefs.playbackRate}×`); break;
      case '>': prefs.playbackRate = Math.min(3, prefs.playbackRate + 0.25); flash(`${prefs.playbackRate}×`); break;
      default:
        if (/^[0-9]$/.test(k) && video.duration) {
          video.currentTime = (Number(k) / 10) * video.duration;
          break;
        }
        return;
    }
    e.preventDefault();
    poke();
  }

  // OS media keys / overlays.
  $effect(() => {
    if (!('mediaSession' in navigator) || !cur) return;
    navigator.mediaSession.metadata = new MediaMetadata({
      title: cur.title,
      artist: cur.uploader,
      artwork: cur.thumbnailUrl ? [{ src: cur.thumbnailUrl, sizes: '640x360', type: 'image/webp' }] : [],
    });
    const ms = navigator.mediaSession;
    ms.setActionHandler('play', () => video.play());
    ms.setActionHandler('pause', () => video.pause());
    ms.setActionHandler('nexttrack', () => next());
    ms.setActionHandler('previoustrack', () => prev());
    ms.setActionHandler('seekto', (d) => d.seekTime !== undefined && (video.currentTime = d.seekTime));
  });

  const qualityLabel = $derived(
    source === 'file'
      ? 'Original'
      : prefs.quality === 'auto'
        ? `Auto${activeLevel >= 0 && levels[activeLevel] ? ` · ${levels[activeLevel].height}p` : ''}`
        : `${prefs.quality}p`,
  );
  const sortedLevels = $derived([...new Set(levels.map((l) => l.height))].sort((a, b) => b - a));
</script>

<svelte:window onkeydown={onKey} />

<div
  class="player"
  class:fs={player.fullscreen}
  class:idle={!showControls && !player.paused}
  bind:this={wrap}
  onpointermove={poke}
  role="region"
  aria-label="Video player"
>
  <!-- svelte-ignore a11y_media_has_caption -->
  <video
    bind:this={video}
    playsinline
    preload="auto"
    poster={cur?.thumbnailUrl}
    onclick={toggle}
    ondblclick={() => setFullscreen(!player.fullscreen)}
    onplay={() => ((player.paused = false), (player.autoplay = true), poke())}
    onpause={() => ((player.paused = true), (showControls = true), commitProgress(), persist())}
    onloadedmetadata={onLoadedMeta}
    ontimeupdate={onTime}
    onprogress={onTime}
    onwaiting={() => (waiting = true)}
    onplaying={() => ((waiting = false), (errorMsg = null))}
    oncanplay={() => (waiting = false)}
    onended={onEnded}
    onerror={() => {
      if (source === 'file' && !triedFallback && detail?.hlsMasterPlaylistUrl) return;
      if (source === 'file') errorMsg = 'Could not play this video file';
    }}
  ></video>

  {#if player.loading || (waiting && !player.paused)}
    <div class="center"><div class="spinner big"></div></div>
  {/if}
  {#if errorMsg || player.error}
    <div class="center err">
      <p>{errorMsg ?? player.error}</p>
      <button class="btn sm" onclick={() => ((boundKey = ''), attach())}>Retry</button>
    </div>
  {/if}
  {#if osd}<div class="osd">{osd}</div>{/if}
  {#if player.paused && cur && !player.loading && !errorMsg}
    <button class="bigplay" aria-label="Play" onclick={toggle}><Icon name="play" size={30} fill /></button>
  {/if}

  <div class="controls" class:show={showControls || player.paused}>
    <div
      class="seek"
      bind:this={seekBar}
      onpointerdown={seekDown}
      onpointermove={seekMove}
      onpointerup={seekUp}
      onpointerleave={() => !dragging && (hoverX = null)}
      role="slider"
      tabindex="-1"
      aria-label="Seek"
      aria-valuenow={player.position}
    >
      <div class="rail">
        <i class="buf" style:width="{dur ? (buffered / dur) * 100 : 0}%"></i>
        <i class="done" style:width="{dur ? (player.position / dur) * 100 : 0}%"></i>
        <b class="knob" style:left="{dur ? (player.position / dur) * 100 : 0}%"></b>
      </div>
      {#if hoverX !== null}
        <div class="hover" style:left="{hoverX}px">
          {#if hoverThumb}<img src={hoverThumb} alt="" />{/if}
          <span>{fmt(hoverTime)}</span>
        </div>
      {/if}
    </div>
    <div class="bar">
      <button class="cbtn" title="Previous (P)" onclick={prev}><Icon name="prev" size={17} fill /></button>
      <button class="cbtn" title="Play/Pause (Space)" onclick={toggle}><Icon name={player.paused ? 'play' : 'pause'} size={19} fill /></button>
      <button class="cbtn" title="Next (N)" onclick={() => next()}><Icon name="next" size={17} fill /></button>
      <div class="vol">
        <button class="cbtn" title="Mute (M)" onclick={() => (prefs.muted = !prefs.muted)}><Icon name={prefs.muted || prefs.volume === 0 ? 'mute' : 'volume'} size={18} /></button>
        <input type="range" min="0" max="1" step="0.01" value={prefs.muted ? 0 : prefs.volume} oninput={(e) => ((prefs.volume = +e.currentTarget.value), (prefs.muted = false))} aria-label="Volume" />
      </div>
      <span class="time">{fmt(player.position)} / {fmt(dur)}</span>
      <span class="spacer"></span>
      <button class="cbtn" class:on={loop} title="Loop" onclick={() => (loop = !loop)}><Icon name="loop" size={17} /></button>
      <div class="pop-wrap">
        <button class="cbtn txt" title="Playback speed" onclick={(e) => (e.stopPropagation(), (menuOpen = menuOpen === 'speed' ? '' : 'speed'))}>{prefs.playbackRate}×</button>
        {#if menuOpen === 'speed'}
          <div class="pop">
            {#each [0.5, 0.75, 1, 1.25, 1.5, 2] as r}
              <button class:on={prefs.playbackRate === r} onclick={() => ((prefs.playbackRate = r), (menuOpen = ''))}>{r}×</button>
            {/each}
          </div>
        {/if}
      </div>
      <div class="pop-wrap">
        <button class="cbtn txt" title="Quality" onclick={(e) => (e.stopPropagation(), (menuOpen = menuOpen === 'quality' ? '' : 'quality'))}>{qualityLabel}</button>
        {#if menuOpen === 'quality'}
          <div class="pop">
            <button class:on={prefs.quality === 'auto' && source !== 'file'} onclick={() => setQuality('auto')}>Auto</button>
            {#each sortedLevels as h}
              <button class:on={prefs.quality === h && source !== 'file'} onclick={() => setQuality(h)}>{h}p</button>
            {/each}
            {#if detail?.videoUrl}<button class:on={source === 'file'} onclick={() => setQuality('original')}>Original file</button>{/if}
          </div>
        {/if}
      </div>
      {#if document.pictureInPictureEnabled}
        <button class="cbtn" title="Picture in picture" onclick={() => (document.pictureInPictureElement ? document.exitPictureInPicture() : video.requestPictureInPicture())}><Icon name="pip" size={17} /></button>
      {/if}
      {#if !player.fullscreen}
        <button class="cbtn" class:on={theater} title="Theater (T)" onclick={() => (theater = !theater)}><Icon name="theater" size={17} /></button>
      {/if}
      <button class="cbtn" title="Fullscreen (F)" onclick={() => setFullscreen(!player.fullscreen)}><Icon name={player.fullscreen ? 'exitFullscreen' : 'fullscreen'} size={17} /></button>
    </div>
  </div>
</div>

<svelte:document onclick={() => (menuOpen = '')} />

<style>
  .player { position: relative; width: 100%; height: 100%; background: #000; overflow: hidden; user-select: none; }
  .player.fs { position: fixed; inset: 0; z-index: 90; }
  .player.idle { cursor: none; }
  video { width: 100%; height: 100%; object-fit: contain; display: block; background: #000; }
  .center { position: absolute; inset: 0; display: grid; place-items: center; pointer-events: none; }
  .center.err { pointer-events: auto; align-content: center; gap: 0.6rem; background: rgba(0, 0, 0, 0.6); text-align: center; padding: 1rem; }
  .spinner.big { width: 44px; height: 44px; border-width: 3px; }
  .osd { position: absolute; top: 14px; left: 50%; transform: translateX(-50%); padding: 0.35rem 0.8rem; border-radius: 9px; background: rgba(10, 6, 12, 0.8); font-weight: 650; pointer-events: none; }
  .bigplay { position: absolute; left: 50%; top: 50%; transform: translate(-50%, -50%); width: 68px; height: 68px; border-radius: 50%; border: 0; display: grid; place-items: center; background: rgba(232, 164, 138, 0.92); color: var(--accent-ink); cursor: pointer; box-shadow: 0 10px 40px rgba(0, 0, 0, 0.5); padding-left: 4px; }
  .controls { position: absolute; left: 0; right: 0; bottom: 0; padding: 26px 10px 6px; background: linear-gradient(transparent, rgba(5, 2, 7, 0.88)); opacity: 0; transition: opacity 0.2s; }
  .controls.show { opacity: 1; }
  .seek { position: relative; height: 18px; display: flex; align-items: center; cursor: pointer; touch-action: none; }
  .rail { position: relative; width: 100%; height: 4px; border-radius: 4px; background: rgba(255, 255, 255, 0.2); transition: height 0.12s; }
  .seek:hover .rail { height: 6px; }
  .rail i { position: absolute; left: 0; top: 0; bottom: 0; border-radius: 4px; }
  .buf { background: rgba(255, 255, 255, 0.3); }
  .done { background: var(--accent); }
  .knob { position: absolute; top: 50%; width: 13px; height: 13px; border-radius: 50%; background: var(--accent-2); transform: translate(-50%, -50%) scale(0); transition: transform 0.12s; }
  .seek:hover .knob { transform: translate(-50%, -50%) scale(1); }
  .hover { position: absolute; bottom: 20px; transform: translateX(-50%); display: flex; flex-direction: column; align-items: center; gap: 4px; pointer-events: none; }
  .hover img { width: 168px; aspect-ratio: 16/9; object-fit: cover; border-radius: 7px; border: 2px solid rgba(255, 255, 255, 0.85); background: #000; }
  .hover span { padding: 1px 6px; border-radius: 5px; background: rgba(10, 6, 12, 0.9); font-size: 12px; font-variant-numeric: tabular-nums; }
  .bar { display: flex; align-items: center; gap: 2px; }
  .cbtn { height: 34px; min-width: 34px; padding: 0 6px; border: 0; border-radius: 8px; background: none; color: #fff; cursor: pointer; display: grid; place-items: center; }
  .cbtn:hover { background: rgba(255, 255, 255, 0.12); }
  .cbtn.on { color: var(--accent); }
  .cbtn.txt { font-size: 12.5px; font-weight: 650; }
  .vol { display: flex; align-items: center; }
  .vol input { width: 0; opacity: 0; transition: width 0.18s, opacity 0.18s; }
  .vol:hover input, .vol:focus-within input { width: 80px; opacity: 1; }
  .time { font-size: 12.5px; font-variant-numeric: tabular-nums; color: rgba(255, 255, 255, 0.85); margin-left: 6px; white-space: nowrap; }
  .pop-wrap { position: relative; }
  .pop { position: absolute; bottom: 40px; right: 0; min-width: 120px; padding: 4px; background: rgba(28, 20, 33, 0.97); border: 1px solid var(--line-2); border-radius: 10px; display: flex; flex-direction: column; z-index: 5; }
  .pop button { border: 0; background: none; padding: 0.4rem 0.7rem; border-radius: 7px; text-align: left; cursor: pointer; color: var(--text-2); }
  .pop button:hover { background: var(--surface-3); color: var(--text); }
  .pop button.on { color: var(--accent); font-weight: 650; }
</style>
