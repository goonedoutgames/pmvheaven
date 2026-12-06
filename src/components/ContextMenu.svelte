<script lang="ts">
  import Icon from './Icon.svelte';
  import { menu } from '../lib/menu.svelte';
  import { playNow, enqueue } from '../lib/player.svelte';
  import { lib, session, toggleMark, toggleBlock } from '../lib/session.svelte';
  import { openPicker } from '../lib/playlists.svelte';
  import { go } from '../lib/router.svelte';
  import { api } from '../lib/api';
  import { toast } from '../lib/toast.svelte';

  const v = $derived(menu.video);
  const close = () => (menu.open = false);
  const act = (fn: () => void) => () => {
    close();
    fn();
  };
</script>

<svelte:window onclick={close} onblur={close} onkeydown={(e) => e.key === 'Escape' && close()} onresize={close} />

{#if menu.open && v}
  <div class="menu" style:left="{menu.x}px" style:top="{menu.y}px" role="menu" tabindex="-1" onclick={(e) => e.stopPropagation()} onkeydown={() => {}}>
    <button onclick={act(() => playNow(v))}><Icon name="play" size={16} /> Play now</button>
    <button onclick={act(() => enqueue(v, { next: true }))}><Icon name="queueNext" size={16} /> Play next</button>
    <button onclick={act(() => enqueue(v))}><Icon name="plus" size={16} /> Add to queue</button>
    <button onclick={act(() => go('/watch/' + v.id))}><Icon name="external" size={16} /> Open details</button>
    <hr />
    <button onclick={act(() => toggleMark('fav', v))}><Icon name="heart" size={16} /> {lib.fav.has(v.id) ? 'Remove from favorites' : 'Favorite'}</button>
    <button onclick={act(() => toggleMark('wl', v))}><Icon name="clock" size={16} /> {lib.wl.has(v.id) ? 'Remove from watch later' : 'Watch later'}</button>
    {#if session.account}
      <button onclick={act(() => openPicker(v))}><Icon name="playlist" size={16} /> Save to playlist…</button>
    {/if}
    {#each menu.extra as x}
      <button onclick={act(x.run)}><Icon name={x.icon} size={16} /> {x.label}</button>
    {/each}
    <hr />
    <button onclick={act(async () => (await toggleMark('hide', v)) && toast('Video hidden', 'ok', { label: 'Undo', run: () => toggleMark('hide', v) }))}>
      <Icon name="eyeOff" size={16} /> Hide this video
    </button>
    {#if v.uploader}
      <button onclick={act(async () => (await toggleBlock(v.uploader)) && toast(`Hiding ${v.uploader}`, 'ok', { label: 'Undo', run: () => toggleBlock(v.uploader) }))}>
        <Icon name="ban" size={16} /> {lib.blocked.has(v.uploader) ? 'Unblock' : 'Block'} {v.uploader}
      </button>
    {/if}
    <button onclick={act(() => api.openExternal(`https://pmvhaven.com/video/${v.id}`))}><Icon name="external" size={16} /> Open on pmvhaven.com</button>
    <button onclick={act(() => navigator.clipboard.writeText(`https://pmvhaven.com/video/${v.id}`).then(() => toast('Link copied', 'ok')))}>
      <Icon name="bookmark" size={16} /> Copy link
    </button>
  </div>
{/if}
