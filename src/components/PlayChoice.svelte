<script lang="ts">
  import { player, playNow, enqueue } from '../lib/player.svelte';
  import { prefs } from '../lib/prefs.svelte';

  const v = $derived(player.pending);
  const close = () => (player.pending = null);
  function choose(kind: 'now' | 'next' | 'queue') {
    const it = v;
    close();
    if (!it) return;
    if (kind === 'now') playNow(it);
    else enqueue(it, { next: kind === 'next' });
  }
  function onKey(e: KeyboardEvent) {
    if (!v) return;
    if (e.key === 'Escape') close();
    if (e.key === 'Enter') choose('now');
  }
</script>

<svelte:window onkeydown={onKey} />

{#if v}
  <div class="backdrop" role="presentation" onclick={(e) => e.target === e.currentTarget && close()}>
    <div class="modal" role="dialog" aria-modal="true">
      <h3>Something is already playing</h3>
      <p class="muted" style="margin:0">
        <b style="color:var(--text)">{player.current?.title}</b> is playing. What should happen with
        <b style="color:var(--text)">{v.title}</b>?
      </p>
      <label class="check" style="margin-top:1rem;font-size:13px;color:var(--muted)">
        <input type="checkbox" checked={!prefs.confirmPlayReplace} onchange={(e) => (prefs.confirmPlayReplace = !e.currentTarget.checked)} />
        Don't ask again (always play now)
      </label>
      <div class="modal-actions">
        <button class="btn ghost" onclick={close}>Cancel</button>
        <button class="btn" onclick={() => choose('queue')}>Add to queue</button>
        <button class="btn" onclick={() => choose('next')}>Play next</button>
        <button class="btn primary" onclick={() => choose('now')}>Play now</button>
      </div>
    </div>
  </div>
{/if}
