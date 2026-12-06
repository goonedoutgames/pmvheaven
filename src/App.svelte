<script lang="ts">
  import TitleBar from './components/TitleBar.svelte';
  import Sidebar from './components/Sidebar.svelte';
  import PlayerRail from './components/PlayerRail.svelte';
  import ContextMenu from './components/ContextMenu.svelte';
  import PlayChoice from './components/PlayChoice.svelte';
  import PlaylistPicker from './components/PlaylistPicker.svelte';
  import Toasts from './components/Toasts.svelte';
  import Home from './pages/Home.svelte';
  import Browse from './pages/Browse.svelte';
  import Search from './pages/Search.svelte';
  import Trending from './pages/Trending.svelte';
  import Watch from './pages/Watch.svelte';
  import Uploader from './pages/Uploader.svelte';
  import History from './pages/History.svelte';
  import Library from './pages/Library.svelte';
  import QueuePage from './pages/QueuePage.svelte';
  import Playlists from './pages/Playlists.svelte';
  import PlaylistPage from './pages/Playlist.svelte';
  import Subscriptions from './pages/Subscriptions.svelte';
  import Settings from './pages/Settings.svelte';
  import Login from './pages/Login.svelte';
  import { route, restoreScroll } from './lib/router.svelte';
  import { boot, session } from './lib/session.svelte';
  import { pollSync } from './lib/syncstate.svelte';
  import { player, playNow, adoptV2Session } from './lib/player.svelte';
  import { api } from './lib/api';
  import { toast } from './lib/toast.svelte';

  let mainEl: HTMLElement;

  boot().then(async () => {
    pollSync();
    await adoptV2Session();
    // Restore a session that was playing at shutdown, paused.
    if (player.current) {
      const v = player.current;
      player.current = null;
      playNow(v, { startAt: player.startAt, restore: true });
    }
    api.checkUpdate().then((u) => u?.newer && toast(`PMVHeaven ${u.latest} is available`, 'info', { label: 'Get it', run: () => api.openExternal(u.url) }, 10000)).catch(() => {});
  });

  const page = $derived(route.current.parts[0] ?? '');
  $effect(() => {
    route.current;
    if (mainEl) restoreScroll(mainEl);
  });
</script>

<div class="app">
  <Sidebar />
  <div class="col">
    <TitleBar />
    <div class="body">
      <main id="main-scroll" bind:this={mainEl}>
        {#if !session.ready}
          <div class="empty"><div class="spinner"></div></div>
        {:else if page === ''}<Home />
        {:else if page === 'browse'}<Browse />
        {:else if page === 'search'}<Search />
        {:else if page === 'trending'}<Trending />
        {:else if page === 'watch'}{#key route.current.parts[1]}<Watch id={route.current.parts[1]} />{/key}
        {:else if page === 'u'}{#key route.current.parts[1]}<Uploader name={route.current.parts[1]} />{/key}
        {:else if page === 'history'}<History />
        {:else if page === 'favorites'}<Library kind="fav" />
        {:else if page === 'watch-later'}<Library kind="wl" />
        {:else if page === 'queue'}<QueuePage />
        {:else if page === 'playlists'}<Playlists />
        {:else if page === 'playlist'}{#key route.current.parts[1]}<PlaylistPage id={route.current.parts[1]} />{/key}
        {:else if page === 'subscriptions'}<Subscriptions />
        {:else if page === 'settings'}<Settings />
        {:else if page === 'login'}<Login />
        {:else}<div class="empty"><h3>Not found</h3><a class="btn" href="#/">Go home</a></div>
        {/if}
      </main>
      <PlayerRail />
    </div>
  </div>
</div>

<ContextMenu />
<PlayChoice />
<PlaylistPicker />
<Toasts />

<style>
  .app { display: flex; height: 100vh; }
  .col { flex: 1; min-width: 0; display: flex; flex-direction: column; }
  .body { flex: 1; min-height: 0; display: flex; }
  main { flex: 1; min-width: 0; overflow-y: auto; overflow-x: hidden; scroll-behavior: auto; }
</style>
