<script lang="ts">
  import { toasts, dismiss } from '../lib/toast.svelte';
</script>

<div class="toasts">
  {#each toasts as t (t.id)}
    <div class="toast {t.kind}">
      <span>{t.text}</span>
      {#if t.action}<button class="btn sm" onclick={() => (t.action!.run(), dismiss(t.id))}>{t.action.label}</button>{/if}
      <button class="icon-btn sm" aria-label="Dismiss" onclick={() => dismiss(t.id)}>×</button>
    </div>
  {/each}
</div>

<style>
  .toasts { position: fixed; left: 50%; bottom: 22px; transform: translateX(-50%); display: flex; flex-direction: column; gap: 8px; z-index: 200; pointer-events: none; }
  .toast { pointer-events: auto; display: flex; align-items: center; gap: 0.6rem; padding: 0.45rem 0.45rem 0.45rem 0.9rem; border-radius: 11px; background: var(--surface-3); border: 1px solid var(--line-2); box-shadow: 0 12px 30px rgba(0, 0, 0, 0.45); max-width: min(560px, 90vw); animation: pop 0.15s var(--ease); }
  .toast.error { border-color: rgba(255, 107, 129, 0.5); }
  .toast.ok { border-color: rgba(232, 164, 138, 0.4); }
  .toast span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
</style>
