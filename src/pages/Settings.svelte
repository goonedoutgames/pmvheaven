<script lang="ts">
  import Icon from '../components/Icon.svelte';
  import { open as openDialog, save as saveDialog } from '@tauri-apps/plugin-dialog';
  import { api, clearApiCache } from '../lib/api';
  import { prefs } from '../lib/prefs.svelte';
  import { session, refreshLibrary, lib, toggleBlock } from '../lib/session.svelte';
  import { syncState, pollSync } from '../lib/syncstate.svelte';
  import { route, go } from '../lib/router.svelte';
  import { toast, fail, errText } from '../lib/toast.svelte';
  import { ago } from '../lib/format';
  import type { LibraryStats } from '../lib/types';

  const tabs = [
    ['account', 'Account'],
    ['playback', 'Playback'],
    ['browsing', 'Browsing'],
    ['sync', 'Sync'],
    ['data', 'Data'],
    ['about', 'About'],
  ] as const;
  const tab = $derived(route.current.params.get('tab') || 'account');

  let stats = $state<LibraryStats | null>(null);
  let busy = $state<string | null>(null);
  let confirmReset = $state(false);
  let dbxKey = $state('');
  let gId = $state('');
  let gSecret = $state('');

  const refreshStats = () => api.stats().then((s) => (stats = s)).catch(() => {});
  refreshStats();
  pollSync().then(() => {
    dbxKey = syncState.info?.config.dropboxAppKey ?? '';
    gId = syncState.info?.config.googleClientId ?? '';
  });

  async function run(label: string, fn: () => Promise<unknown>) {
    busy = label;
    try {
      await fn();
    } catch (e) {
      fail(e);
    } finally {
      busy = null;
      pollSync();
      refreshStats();
    }
  }

  const signOut = () =>
    run('signout', async () => {
      await api.signOut();
      session.account = null;
      clearApiCache();
      toast('Signed out');
    });

  const accountSync = () =>
    run('acct', async () => {
      const r = await api.accountSync();
      await refreshLibrary();
      toast(`Imported ${r.historyImported} history, ${r.favoritesImported} favorites, ${r.watchLaterImported} watch later · pushed ${r.pushedToSite}`, 'ok');
    });

  const connect = (provider: string) =>
    run('connect-' + provider, async () => {
      let localPath: string | undefined;
      if (provider === 'local') {
        const dir = await openDialog({ directory: true, title: 'Choose a folder your sync app keeps in sync (Dropbox, Drive, OneDrive, Syncthing…)' });
        if (!dir || Array.isArray(dir)) return;
        localPath = dir;
      }
      if (provider === 'dropbox' || provider === 'gdrive') toast('Finish linking in your browser…');
      await api.syncConnect(provider, localPath);
      await refreshLibrary();
      toast(provider ? 'Sync linked' : 'Sync turned off', 'ok');
    });

  const syncNow = () =>
    run('sync', async () => {
      const r = await api.syncNow();
      await refreshLibrary();
      if (r) toast(`Synced: +${r.newEvents} changes in, ${r.pushedEvents} out`, 'ok');
    });

  const saveKeys = () =>
    run('keys', async () => {
      await api.syncSetKeys(dbxKey, gId, gSecret || null);
      gSecret = '';
      toast('Saved', 'ok');
    });

  const exportLib = () =>
    run('export', async () => {
      const path = await saveDialog({ defaultPath: `pmvheaven-library-${new Date().toISOString().slice(0, 10)}.jsonl`, filters: [{ name: 'Library', extensions: ['jsonl'] }] });
      if (!path) return;
      const n = await api.exportLibrary(path);
      toast(`Exported ${n} entries`, 'ok');
    });

  const importLib = () =>
    run('import', async () => {
      const path = await openDialog({ filters: [{ name: 'Library', extensions: ['jsonl'] }] });
      if (!path || Array.isArray(path)) return;
      const n = await api.importLibrary(path);
      await refreshLibrary();
      toast(`Imported ${n} new entries`, 'ok');
    });

  const importV2 = () =>
    run('v2', async () => {
      let path: string | undefined;
      if (!session.info?.v2DbFound) {
        const p = await openDialog({ filters: [{ name: 'PMVHeaven v2 database', extensions: ['db'] }] });
        if (!p || Array.isArray(p)) return;
        path = p;
      }
      const r = await api.importV2(path);
      await refreshLibrary();
      toast(`Imported ${r.history} history, ${r.favorites} favorites, ${r.watchLater} watch later`, 'ok');
    });

  const reset = () =>
    run('reset', async () => {
      confirmReset = false;
      await api.resetLocal();
      if (syncState.provider) await api.syncNow();
      await refreshLibrary();
      toast(syncState.provider ? 'Local cache rebuilt from your sync folder' : 'Local data cleared', 'ok');
    });

  const status = $derived(syncState.info?.status);
</script>

<div class="page settings">
  <div class="page-head"><h1>Settings</h1></div>
  <div class="layout">
    <nav>
      {#each tabs as [k, l]}
        <button class:on={tab === k} onclick={() => go('/settings', { tab: k }, true)}>{l}</button>
      {/each}
    </nav>

    <div class="panes">
      {#if tab === 'account'}
        <section class="card-box">
          <h2>PMVHaven account</h2>
          {#if session.account}
            <div class="row" style="gap:0.9rem">
              {#if session.account.avatarUrl}<img class="av" src={session.account.avatarUrl} alt="" />{/if}
              <div><b>{session.account.username}</b><div class="muted">{session.account.email ?? ''}</div></div>
              <span class="spacer"></span>
              <button class="btn" disabled={busy === 'acct'} onclick={accountSync}><Icon name="refresh" size={15} /> {busy === 'acct' ? 'Syncing…' : 'Sync with account'}</button>
              <button class="btn danger" onclick={signOut}><Icon name="logout" size={15} /> Sign out</button>
            </div>
            <p class="muted">History, favorites and watch later are merged both ways with pmvhaven.com automatically (on sign-in and every 30 minutes).</p>
          {:else}
            <p class="muted">Not signed in. Browsing, playback, queue, history and cloud sync all work without an account.</p>
            <a class="btn primary" href="#/login">Sign in</a>
          {/if}
        </section>
      {:else if tab === 'playback'}
        <section class="card-box">
          <h2>Playback</h2>
          <label class="check"><input type="checkbox" bind:checked={prefs.resume} /> Resume videos where I left off</label>
          <label class="check"><input type="checkbox" bind:checked={prefs.autoplayNext} /> Autoplay the next video in the queue</label>
          <label class="check"><input type="checkbox" bind:checked={prefs.autoplayRelated} /> When the queue runs out, keep playing related videos</label>
          <label class="check"><input type="checkbox" bind:checked={prefs.confirmPlayReplace} /> Ask before replacing a playing video</label>
          <label class="field">Default quality
            <select class="input" value={String(prefs.quality)} onchange={(e) => (prefs.quality = e.currentTarget.value === 'auto' ? 'auto' : Number(e.currentTarget.value))}>
              <option value="auto">Auto (adaptive)</option>
              {#each [2160, 1440, 1080, 720, 480] as h}<option value={String(h)}>{h}p</option>{/each}
            </select>
          </label>
          <h3>Keyboard</h3>
          <div class="keys">
            {#each [['Space / K', 'Play / pause'], ['← / →', 'Seek 5s'], ['J / L', 'Seek 10s'], ['↑ / ↓', 'Volume'], ['M', 'Mute'], ['F', 'Fullscreen'], ['T', 'Theater'], ['I', 'Details of playing video'], ['N / P', 'Next / previous'], ['0–9', 'Jump to %'], [', / .', 'Frame step (paused)'], ['< / >', 'Speed'], ['Ctrl K', 'Search']] as [k, d]}
              <span class="kbd">{k}</span><span>{d}</span>
            {/each}
          </div>
        </section>
      {:else if tab === 'browsing'}
        <section class="card-box">
          <h2>Browsing</h2>
          <label class="field">Card size
            <select class="input" bind:value={prefs.cardSize}>
              <option value="compact">Compact</option><option value="comfortable">Comfortable</option><option value="large">Large</option>
            </select>
          </label>
          <label class="check"><input type="checkbox" bind:checked={prefs.hoverPreviews} /> Hover video previews</label>
          <label class="check"><input type="checkbox" bind:checked={prefs.pausePreviewsWhilePlaying} disabled={!prefs.hoverPreviews} /> No hover previews while a video is playing</label>
          <label class="field">Preview delay · {prefs.previewDelayMs} ms
            <input type="range" min="0" max="1200" step="50" bind:value={prefs.previewDelayMs} />
          </label>
          <label class="field">Preview volume · {Math.round(prefs.previewVolume * 100)}%
            <input type="range" min="0" max="1" step="0.05" bind:value={prefs.previewVolume} />
          </label>
          <label class="check"><input type="checkbox" bind:checked={prefs.hideWatched} /> Hide videos I've already watched from grids</label>
          <label class="check"><input type="checkbox" bind:checked={prefs.blurThumbs} /> Blur thumbnails until hovered (privacy)</label>
          <h3>Blocked uploaders</h3>
          {#if lib.blocked.size}
            <div class="row wrap">{#each [...lib.blocked] as u}<button class="chip on" onclick={() => toggleBlock(u)}>{u} ×</button>{/each}</div>
          {:else}<p class="muted">None. Block someone from a video's ⋯ menu.</p>{/if}
          <p class="muted">Hidden videos: {lib.hidden.size}</p>
        </section>
      {:else if tab === 'sync'}
        <section class="card-box">
          <h2>Library sync</h2>
          <p class="muted">
            Your history, favorites, watch later, hidden videos, blocks and filter presets are stored as small append-only files in a folder <b>you</b> control.
            Each device writes only its own files and merges everyone else's, so devices never overwrite each other. The local database is just a cache and can be rebuilt from the folder at any time.
          </p>
          {#if syncState.provider}
            <div class="status">
              <Icon name="cloud" size={20} />
              <div>
                <b>{syncState.provider === 'local' ? 'Folder' : syncState.provider === 'dropbox' ? 'Dropbox' : 'Google Drive'}</b>
                <div class="muted">{syncState.info?.config.label ?? syncState.info?.config.localPath ?? ''}</div>
                {#if status?.error}<div class="err">{status.error}</div>
                {:else if status?.last}<div class="muted">Last synced {ago(status.last.finishedAt)} · {status.last.newEvents} in / {status.last.pushedEvents} out</div>{/if}
              </div>
              <span class="spacer"></span>
              <button class="btn" disabled={!!busy || syncState.running} onclick={syncNow}><Icon name="refresh" size={15} /> {busy === 'sync' || syncState.running ? 'Syncing…' : 'Sync now'}</button>
              <button class="btn ghost danger" disabled={!!busy} onclick={() => connect('')}>Unlink</button>
            </div>
          {/if}
          <div class="providers">
            <button class="prov" disabled={!!busy} onclick={() => connect('local')}>
              <b>Any synced folder</b><span class="muted">Pick a folder kept in sync by Dropbox, Google Drive, OneDrive, iCloud, Syncthing, a NAS…</span>
            </button>
            <button class="prov" disabled={!!busy || !syncState.info?.dropboxReady} onclick={() => connect('dropbox')}>
              <b>Dropbox</b><span class="muted">{syncState.info?.dropboxReady ? 'Link your account (uses an app folder: Apps/PMVHeaven)' : 'Needs a Dropbox app key (Advanced below)'}</span>
            </button>
            <button class="prov" disabled={!!busy || !syncState.info?.googleReady} onclick={() => connect('gdrive')}>
              <b>Google Drive</b><span class="muted">{syncState.info?.googleReady ? 'Link your account (app can only see its own “PMVHeaven Sync” folder)' : 'Needs a Google OAuth client (Advanced below)'}</span>
            </button>
          </div>
          {#if busy?.startsWith('connect-')}<p class="muted"><span class="spinner" style="display:inline-block;width:14px;height:14px;vertical-align:-2px"></span> Waiting for you to finish linking in the browser…</p>{/if}
          <details>
            <summary>Advanced: use your own Dropbox / Google app</summary>
            <p class="muted">Redirect URI to register: <code>{syncState.info?.redirectUri}</code>. Dropbox: create a “Scoped access · App folder” app with files.content.read/write. Google: create a “Desktop app” OAuth client with the Drive API enabled.</p>
            <label class="field">Dropbox app key <input class="input" bind:value={dbxKey} /></label>
            <label class="field">Google client ID <input class="input" bind:value={gId} /></label>
            <label class="field">Google client secret <input class="input" type="password" bind:value={gSecret} placeholder="(unchanged)" /></label>
            <button class="btn" disabled={busy === 'keys'} onclick={saveKeys}>Save</button>
          </details>
        </section>
      {:else if tab === 'data'}
        <section class="card-box">
          <h2>Your data</h2>
          {#if stats}
            <div class="stats">
              <div><b>{stats.history.toLocaleString()}</b><span>history</span></div>
              <div><b>{stats.favorites.toLocaleString()}</b><span>favorites</span></div>
              <div><b>{stats.watchLater.toLocaleString()}</b><span>watch later</span></div>
              <div><b>{stats.events.toLocaleString()}</b><span>log entries</span></div>
            </div>
          {/if}
          <div class="row wrap">
            <button class="btn" disabled={!!busy} onclick={exportLib}><Icon name="download" size={15} /> Export library</button>
            <button class="btn" disabled={!!busy} onclick={importLib}><Icon name="upload" size={15} /> Import library file</button>
            <button class="btn" disabled={!!busy} onclick={importV2}><Icon name="history" size={15} /> Import from PMVHeaven v2{session.info?.v2DbFound ? '' : '…'}</button>
            <button class="btn danger" disabled={!!busy} onclick={() => (confirmReset = true)}><Icon name="trash" size={15} /> Reset local cache</button>
          </div>
          <p class="muted">Device: {session.info?.deviceName} ({session.info?.device}) · Data folder: <code>{session.info?.dataDir}</code></p>
        </section>
      {:else if tab === 'about'}
        <section class="card-box">
          <h2>PMVHeaven {session.info?.version}</h2>
          <p class="muted">Unofficial, ad-free desktop client for pmvhaven.com. Open source.</p>
          <div class="row">
            <button class="btn" onclick={() => api.openExternal('https://github.com/goonedoutgames/pmvheaven')}><Icon name="external" size={15} /> GitHub</button>
            <button class="btn" onclick={() => api.checkUpdate().then((u) => toast(u?.newer ? `Update available: ${u.latest}` : 'You are up to date', 'ok')).catch((e) => toast(errText(e), 'error'))}>Check for updates</button>
          </div>
        </section>
      {/if}
    </div>
  </div>
</div>

{#if confirmReset}
  <div class="backdrop" role="presentation" onclick={(e) => e.target === e.currentTarget && (confirmReset = false)}>
    <div class="modal">
      <h3>Reset local cache?</h3>
      <p class="muted">
        {#if syncState.provider}Everything is re-downloaded from your sync folder right after.{:else}<b style="color:var(--danger)">No sync folder is linked — this permanently deletes your local history, favorites and presets.</b> Export first if unsure.{/if}
      </p>
      <div class="modal-actions">
        <button class="btn ghost" onclick={() => (confirmReset = false)}>Cancel</button>
        <button class="btn primary" onclick={reset}>Reset</button>
      </div>
    </div>
  </div>
{/if}

<style>
  .layout { display: grid; grid-template-columns: 180px minmax(0, 760px); gap: 1.5rem; }
  nav { display: flex; flex-direction: column; gap: 2px; }
  nav button { text-align: left; padding: 0.5rem 0.8rem; border-radius: 9px; border: 0; background: none; cursor: pointer; color: var(--text-2); font-weight: 550; }
  nav button:hover { background: var(--surface); color: var(--text); }
  nav button.on { background: var(--surface-2); color: var(--text); }
  section { display: flex; flex-direction: column; gap: 0.8rem; }
  h2 { margin: 0; font-size: 1.1rem; }
  h3 { margin: 0.6rem 0 0; font-size: 0.95rem; }
  p { margin: 0; }
  .field { display: flex; flex-direction: column; gap: 0.35rem; font-size: 13px; font-weight: 600; color: var(--text-2); max-width: 420px; }
  .av { width: 44px; height: 44px; border-radius: 50%; object-fit: cover; }
  .keys { display: grid; grid-template-columns: max-content 1fr; gap: 0.4rem 0.9rem; align-items: center; font-size: 13px; }
  .keys .kbd { justify-self: start; }
  .status { display: flex; align-items: center; gap: 0.8rem; padding: 0.8rem 0.9rem; border-radius: 12px; background: var(--bg-2); border: 1px solid var(--line); }
  .err { color: var(--danger); font-size: 13px; }
  .providers { display: grid; gap: 0.5rem; }
  .prov { display: flex; flex-direction: column; gap: 0.2rem; text-align: left; padding: 0.75rem 0.9rem; border-radius: 12px; border: 1px solid var(--line-2); background: var(--bg-2); cursor: pointer; }
  .prov:hover:not(:disabled) { border-color: rgba(232, 164, 138, 0.5); }
  .prov:disabled { opacity: 0.55; cursor: default; }
  .prov span { font-size: 12.5px; }
  details { border-top: 1px solid var(--line); padding-top: 0.8rem; display: flex; flex-direction: column; gap: 0.6rem; }
  details[open] > *:not(summary) { margin-top: 0.6rem; }
  summary { cursor: pointer; color: var(--text-2); }
  code { font-family: var(--mono); font-size: 12px; background: var(--bg-2); padding: 1px 5px; border-radius: 5px; word-break: break-all; }
  .stats { display: grid; grid-template-columns: repeat(4, 1fr); gap: 0.6rem; }
  .stats div { display: flex; flex-direction: column; padding: 0.7rem 0.8rem; border-radius: 10px; background: var(--bg-2); }
  .stats b { font-size: 1.3rem; }
  .stats span { color: var(--muted); font-size: 12px; }
  @media (max-width: 900px) { .layout { grid-template-columns: 1fr; } nav { flex-direction: row; flex-wrap: wrap; } }
</style>
