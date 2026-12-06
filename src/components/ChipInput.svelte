<script lang="ts">
  import { api } from '../lib/api';

  type Source = 'general' | 'stars' | 'creators' | 'artists' | 'none';
  let {
    values,
    onchange,
    source = 'general',
    placeholder = 'Add…',
    single = false,
    exclude = false,
  }: { values: string[]; onchange: (v: string[]) => void; source?: Source; placeholder?: string; single?: boolean; exclude?: boolean } = $props();

  let text = $state('');
  let sugg = $state<{ name: string; count?: number }[]>([]);
  let open = $state(false);
  let sel = $state(0);
  let t: ReturnType<typeof setTimeout> | undefined;

  function fetchSugg(q: string) {
    clearTimeout(t);
    if (!q.trim() || source === 'none') return (sugg = []);
    t = setTimeout(async () => {
      try {
        let r: any;
        if (source === 'creators') r = await api.get('/creators/autocomplete', { q, limit: 8 }, 300_000);
        else if (source === 'artists') r = await api.get('/music/artists/autocomplete', { q, limit: 8 }, 300_000);
        else r = await api.get('/tags/autocomplete', { q, type: source, limit: 8 }, 300_000);
        sugg = (r?.data ?? []).map((d: any) => ({ name: d.name, count: d.usageCount }));
        sel = 0;
      } catch {
        sugg = [];
      }
    }, 160);
  }

  function add(v: string) {
    v = v.trim();
    if (!v) return;
    if (single) onchange([v]);
    else if (!values.some((x) => x.toLowerCase() === v.toLowerCase())) onchange([...values, v]);
    text = '';
    sugg = [];
  }

  function key(e: KeyboardEvent) {
    if (e.key === 'Enter' || e.key === ',') {
      e.preventDefault();
      add(open && sugg[sel] ? sugg[sel].name : text);
    } else if (e.key === 'Backspace' && !text && values.length) {
      onchange(values.slice(0, -1));
    } else if (e.key === 'ArrowDown') {
      e.preventDefault();
      sel = Math.min(sel + 1, sugg.length - 1);
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      sel = Math.max(sel - 1, 0);
    } else if (e.key === 'Escape') {
      open = false;
    }
  }
</script>

<div class="ci" class:exclude>
  {#each values as v}
    <span class="chip on" class:ex={exclude}>{v}<button class="x" aria-label="Remove {v}" onclick={() => onchange(values.filter((x) => x !== v))}>×</button></span>
  {/each}
  <input
    bind:value={text}
    {placeholder}
    oninput={() => ((open = true), fetchSugg(text))}
    onkeydown={key}
    onfocus={() => (open = true)}
    onblur={() => setTimeout(() => ((open = false), text.trim() && single && add(text)), 150)}
    spellcheck="false"
  />
  {#if open && sugg.length}
    <div class="sugg">
      {#each sugg as s, i}
        <button class:sel={i === sel} onmousedown={(e) => (e.preventDefault(), add(s.name))}>
          <span>{s.name}</span>{#if s.count}<span class="muted">{s.count.toLocaleString()}</span>{/if}
        </button>
      {/each}
    </div>
  {/if}
</div>

<style>
  .ci { position: relative; display: flex; flex-wrap: wrap; gap: 4px; align-items: center; min-height: 34px; padding: 3px 6px; border-radius: 9px; border: 1px solid var(--line-2); background: var(--bg-2); }
  .ci:focus-within { border-color: rgba(232, 164, 138, 0.55); }
  .ci .chip { height: 24px; padding: 0 0.3rem 0 0.6rem; }
  .x { border: 0; background: none; cursor: pointer; color: inherit; font-size: 15px; line-height: 1; padding: 0 0.2rem; }
  input { flex: 1; min-width: 90px; border: 0; outline: 0; background: none; color: var(--text); font: inherit; height: 26px; }
  .sugg { position: absolute; left: 0; right: 0; top: calc(100% + 4px); z-index: 20; padding: 4px; background: var(--surface-2); border: 1px solid var(--line-2); border-radius: 10px; box-shadow: 0 14px 30px rgba(0, 0, 0, 0.45); }
  .sugg button { display: flex; justify-content: space-between; width: 100%; gap: 1rem; padding: 0.4rem 0.55rem; border: 0; border-radius: 7px; background: none; cursor: pointer; text-align: left; color: var(--text-2); }
  .sugg button.sel, .sugg button:hover { background: var(--surface-3); color: var(--text); }
</style>
