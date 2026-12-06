<script lang="ts">
  import { api } from '../lib/api';
  import { session, refreshLibrary, refreshSubs } from '../lib/session.svelte';
  import { prefs } from '../lib/prefs.svelte';
  import { go } from '../lib/router.svelte';
  import { errText, toast } from '../lib/toast.svelte';

  let email = $state('');
  let password = $state('');
  let busy = $state(false);
  let error = $state<string | null>(null);

  async function submit(e: Event) {
    e.preventDefault();
    busy = true;
    error = null;
    try {
      session.account = await api.signIn(email, password, prefs.rememberPassword);
      password = '';
      toast(`Signed in as ${session.account.username}`, 'ok');
      refreshSubs();
      setTimeout(refreshLibrary, 4000); // account import runs in the background
      go('/');
    } catch (err) {
      error = errText(err);
    } finally {
      busy = false;
    }
  }
</script>

<div class="wrap">
  <form class="card-box" onsubmit={submit}>
    <img src="/logo.png" alt="" class="logo" />
    <h1>Sign in to PMVHaven</h1>
    <p class="muted">Unlocks likes, subscriptions, playlists, comments, and two-way sync of your favorites, watch later and history with pmvhaven.com.</p>
    <label>Email<input class="input" type="email" autocomplete="username" bind:value={email} required /></label>
    <label>Password<input class="input" type="password" autocomplete="current-password" bind:value={password} required /></label>
    <label class="check"><input type="checkbox" bind:checked={prefs.rememberPassword} /> Stay signed in (re-login automatically when the session expires)</label>
    {#if error}<p class="err">{error}</p>{/if}
    <button class="btn primary" disabled={busy}>{busy ? 'Signing in…' : 'Sign in'}</button>
    <p class="muted small">Credentials go only to pmvhaven.com. The session is stored encrypted on this device and is never written to your sync folder.</p>
  </form>
</div>

<style>
  .wrap { display: grid; place-items: center; min-height: 100%; padding: 2rem; }
  form { width: min(420px, 100%); display: flex; flex-direction: column; gap: 0.85rem; padding: 1.8rem; }
  .logo { width: 56px; height: 56px; border-radius: 14px; }
  h1 { margin: 0; font-size: 1.35rem; }
  p { margin: 0; }
  label { display: flex; flex-direction: column; gap: 0.35rem; font-size: 13px; font-weight: 600; color: var(--text-2); }
  label.check { flex-direction: row; font-weight: 500; }
  .err { color: var(--danger); }
  .small { font-size: 12px; }
</style>
