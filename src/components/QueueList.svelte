<script lang="ts">
  import Icon from './Icon.svelte';
  import { player, playNow, removeFromQueue, moveInQueue, shuffleQueue, clearQueue, queueSeconds } from '../lib/player.svelte';
  import { prefs } from '../lib/prefs.svelte';
  import { duration } from '../lib/format';
  import { openMenu } from '../lib/menu.svelte';
  import { toast } from '../lib/toast.svelte';
  import { href, go } from '../lib/router.svelte';

  let dragFrom = $state<number | null>(null);
  let dragOver = $state<number | null>(null);

  function drop(i: number) {
    if (dragFrom !== null) moveInQueue(dragFrom, i);
    dragFrom = dragOver = null;
  }

  function clearAll() {
    const saved = [...player.queue];
    clearQueue();
    toast('Queue cleared', 'info', { label: 'Undo', run: () => (player.queue = saved) });
  }
</script>

<section class="queue">
  <header>
    <div>
      <b>Up next</b>
      <span class="muted">{player.queue.length} · {duration(queueSeconds())}</span>
    </div>
    <span class="spacer"></span>
    <button class="icon-btn sm" class:on={prefs.autoplayNext} title="Autoplay next in queue" onclick={() => (prefs.autoplayNext = !prefs.autoplayNext)}><Icon name="play" size={15} /></button>
    <button class="icon-btn sm" class:on={prefs.autoplayRelated} title="When the queue ends, keep playing related videos" onclick={() => (prefs.autoplayRelated = !prefs.autoplayRelated)}><Icon name="dice" size={15} /></button>
    <button class="icon-btn sm" title="Shuffle" disabled={player.queue.length < 2} onclick={shuffleQueue}><Icon name="shuffle" size={15} /></button>
    <button class="icon-btn sm" title="Clear queue" disabled={!player.queue.length} onclick={clearAll}><Icon name="trash" size={15} /></button>
  </header>
  <ol>
    {#each player.queue as v, i (v.id)}
      <li
        class:over={dragOver === i && dragFrom !== i}
        class:dragging={dragFrom === i}
        draggable="true"
        ondragstart={(e) => ((dragFrom = i), e.dataTransfer?.setData('text/plain', v.id))}
        ondragover={(e) => (e.preventDefault(), (dragOver = i))}
        ondrop={(e) => (e.preventDefault(), drop(i))}
        ondragend={() => (dragFrom = dragOver = null)}
        ondblclick={() => playNow(v)}
        oncontextmenu={(e) => openMenu(e, v)}
      >
        <span class="grip"><Icon name="grip" size={14} /></span>
        <button class="thumb" onclick={() => playNow(v)} title="Play now">
          <img src={v.thumbnailSm || v.thumbnailUrl} alt="" loading="lazy" />
          <span class="dur">{duration(v.durationSeconds)}</span>
          <span class="play"><Icon name="play" size={16} fill /></span>
        </button>
        <div class="txt">
          <a class="t clamp-2" href={href('/watch/' + v.id)} title="{v.title} — open details" draggable="false">{v.title}</a>
          {#if v.uploader}<a class="muted u" href={href('/u/' + v.uploader)} draggable="false">{v.uploader}</a>{/if}
        </div>
        <div class="ops">
          <button class="icon-btn sm" title="Details" onclick={() => go('/watch/' + v.id)}><Icon name="info" size={14} /></button>
          {#if i > 0}<button class="icon-btn sm" title="Move to top" onclick={() => moveInQueue(i, 0)}><Icon name="up" size={14} /></button>{/if}
          <button class="icon-btn sm" title="Remove" onclick={() => removeFromQueue(v.id)}><Icon name="x" size={14} /></button>
        </div>
      </li>
    {:else}
      <li class="empty-q">
        <p>Queue is empty.</p>
        <p class="muted">Hover a video and press <b>+</b>, or right-click → Add to queue. <span class="kbd">Shift</span>+click + plays next.</p>
      </li>
    {/each}
  </ol>
</section>

<style>
  .queue { flex: 1; min-height: 0; display: flex; flex-direction: column; }
  header { display: flex; align-items: center; gap: 2px; padding: 0.55rem 0.6rem 0.4rem 0.9rem; }
  header div { display: flex; gap: 0.5rem; align-items: baseline; font-size: 13.5px; }
  ol { list-style: none; margin: 0; padding: 0 0.4rem 1rem; overflow-y: auto; flex: 1; }
  li { display: flex; align-items: center; gap: 0.55rem; padding: 0.35rem 0.35rem; border-radius: 9px; border-top: 2px solid transparent; }
  li:hover { background: var(--surface); }
  li.over { border-top-color: var(--accent); }
  li.dragging { opacity: 0.4; }
  .grip { color: var(--muted); cursor: grab; display: grid; opacity: 0; }
  li:hover .grip { opacity: 1; }
  .thumb { position: relative; width: 112px; flex-shrink: 0; aspect-ratio: 16/9; border-radius: 7px; overflow: hidden; border: 0; padding: 0; background: var(--surface); cursor: pointer; }
  .thumb img { width: 100%; height: 100%; object-fit: cover; }
  .dur { position: absolute; right: 3px; bottom: 3px; padding: 0 4px; border-radius: 4px; background: rgba(10, 6, 12, 0.85); font-size: 11px; font-weight: 650; }
  .play { position: absolute; inset: 0; display: grid; place-items: center; background: rgba(10, 6, 12, 0.5); opacity: 0; color: #fff; }
  .thumb:hover .play { opacity: 1; }
  .txt { flex: 1; min-width: 0; }
  .t { font-size: 13px; font-weight: 600; line-height: 1.3; }
  .t:hover { color: var(--accent-2); }
  .u { display: block; font-size: 12px; margin-top: 2px; width: fit-content; }
  .u:hover { color: var(--accent); }
  .ops { display: flex; opacity: 0; }
  li:hover .ops { opacity: 1; }
  .empty-q { display: block; padding: 1.2rem 0.6rem; text-align: center; font-size: 13px; }
  .empty-q:hover { background: none; }
  .empty-q p { margin: 0.3rem 0; }
</style>
