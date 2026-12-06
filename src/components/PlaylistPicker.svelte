<script lang="ts">
  import Icon from './Icon.svelte';
  import { picker, togglePlaylist, createPlaylist, loadMine } from '../lib/playlists.svelte';
  import { fail } from '../lib/toast.svelte';

  let name = $state('');
  let isPublic = $state(false);
  let busy = $state(false);
  const v = $derived(picker.video);
  const close = () => (picker.video = null);

  async function create(e: Event) {
    e.preventDefault();
    if (!name.trim() || !v) return;
    busy = true;
    try {
      await createPlaylist(name.trim(), isPublic, v);
      name = '';
      picker.lists = await loadMine();
    } catch (err) {
      fail(err);
    } finally {
      busy = false;
    }
  }
</script>

{#if v}
  <div class="backdrop" role="presentation" onclick={(e) => e.target === e.currentTarget && close()}>
    <div class="modal" role="dialog" aria-modal="true">
      <h3>Save to playlist</h3>
      <p class="muted clamp-2" style="margin:0 0 0.8rem">{v.title}</p>
      {#if picker.loading}
        <div class="spinner"></div>
      {:else}
        <div class="lists">
          {#each picker.lists as p (p._id)}
            {@const has = (p.videos ?? []).some((id) => String(id) === v.id)}
            <button class="pl" class:on={has} onclick={() => togglePlaylist(p, v)}>
              <span class="box">{#if has}<Icon name="check" size={14} />{/if}</span>
              <span class="name">{p.name}</span>
              <span class="muted">{p.isPublic ? 'Public' : 'Private'} · {(p.videos ?? []).length}</span>
            </button>
          {:else}
            <p class="muted">No playlists yet.</p>
          {/each}
        </div>
      {/if}
      <form class="row" style="margin-top:0.9rem" onsubmit={create}>
        <input class="input" style="flex:1" placeholder="New playlist name" bind:value={name} />
        <label class="check" style="font-size:13px"><input type="checkbox" bind:checked={isPublic} /> Public</label>
        <button class="btn primary" disabled={busy || !name.trim()}>Create</button>
      </form>
      <div class="modal-actions"><button class="btn" onclick={close}>Done</button></div>
    </div>
  </div>
{/if}

<style>
  .lists { max-height: 300px; overflow-y: auto; display: flex; flex-direction: column; gap: 2px; }
  .pl { display: flex; align-items: center; gap: 0.6rem; padding: 0.5rem 0.55rem; border: 0; background: none; border-radius: 8px; cursor: pointer; text-align: left; }
  .pl:hover { background: var(--surface-2); }
  .box { width: 18px; height: 18px; border-radius: 5px; border: 1.5px solid var(--line-2); display: grid; place-items: center; color: var(--accent-ink); }
  .pl.on .box { background: var(--accent); border-color: var(--accent); }
  .name { flex: 1; font-weight: 550; }
</style>
