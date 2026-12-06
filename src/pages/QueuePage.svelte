<script lang="ts">
  import QueueList from '../components/QueueList.svelte';
  import Icon from '../components/Icon.svelte';
  import { player, queueSeconds } from '../lib/player.svelte';
  import { session } from '../lib/session.svelte';
  import { createPlaylist } from '../lib/playlists.svelte';
  import { duration } from '../lib/format';
  import { api } from '../lib/api';
  import { fail, toast } from '../lib/toast.svelte';

  let name = $state('');
  let saving = $state(false);

  async function saveAsPlaylist(e: Event) {
    e.preventDefault();
    if (!name.trim() || !player.queue.length) return;
    saving = true;
    try {
      const r = await createPlaylist(name.trim(), false);
      const id = r?.data?._id ?? r?._id;
      if (id) for (const v of player.queue) await api.call('PUT', `/playlists/${id}/add-video`, undefined, { videoId: v.id });
      toast(`Saved ${player.queue.length} videos to “${name.trim()}”`, 'ok');
      name = '';
    } catch (err) {
      fail(err);
    } finally {
      saving = false;
    }
  }
</script>

<div class="page" style="max-width:900px">
  <div class="page-head">
    <h1>Up next</h1>
    <span class="muted">{player.queue.length} videos · {duration(queueSeconds())}</span>
  </div>
  {#if session.account && player.queue.length}
    <form class="row" style="margin-bottom:1rem" onsubmit={saveAsPlaylist}>
      <input class="input" placeholder="Save queue as playlist…" bind:value={name} style="width:280px" />
      <button class="btn" disabled={saving || !name.trim()}><Icon name="playlist" size={15} /> {saving ? 'Saving…' : 'Save'}</button>
    </form>
  {/if}
  <div class="card-box" style="padding:0.3rem 0;height:calc(100vh - 230px);display:flex;flex-direction:column"><QueueList /></div>
</div>
