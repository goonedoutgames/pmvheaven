<script lang="ts">
  import ChipInput from './ChipInput.svelte';
  import Icon from './Icon.svelte';
  import { SORTS, UPLOADED, QUALITIES, ASPECTS, CHIPS, DURATIONS, chipState, cycleChip, list, setList, activeCount } from '../lib/filters';
  import { session } from '../lib/session.svelte';
  import { ratingStyle, ratingHue } from '../lib/format';
  import { api } from '../lib/api';
  import { toast, fail } from '../lib/toast.svelte';

  let { params, onchange, showSort = true }: { params: URLSearchParams; onchange: (p: URLSearchParams) => void; showSort?: boolean } = $props();
  let open = $state(true);

  function edit(fn: (p: URLSearchParams) => void) {
    const p = new URLSearchParams(params);
    fn(p);
    onchange(p);
  }
  const set = (k: string, v: string) => edit((p) => (v ? p.set(k, v) : p.delete(k)));
  const toggleIn = (k: string, v: string) =>
    edit((p) => {
      const cur = list(p, k);
      setList(p, k, cur.includes(v) ? cur.filter((x) => x !== v) : [...cur, v]);
    });
  const n = $derived(activeCount(params));

  // The slider moves a local draft and only commits on release, so dragging
  // doesn't refetch the grid at every step.
  let ratingDraft = $state(0);
  $effect(() => {
    ratingDraft = Number(params.get('minRating')) || 0;
  });
  const durKey = $derived(`${params.get('durMin') ?? ''}-${params.get('durMax') ?? ''}`);

  let naming = $state(false);
  let presetName = $state('');
  async function savePreset(e: Event) {
    e.preventDefault();
    const name = presetName;
    naming = false;
    presetName = '';
    if (!name?.trim()) return;
    const key = name.trim().toLowerCase().replace(/[^a-z0-9]+/g, '-');
    try {
      await api.markSet('preset', key, true, null, { name: name.trim(), query: params.toString() });
      toast(`Saved preset “${name.trim()}”`, 'ok');
    } catch (e) {
      fail(e);
    }
  }
</script>

<div class="fp">
  <div class="top">
    {#if showSort}
      <div class="row wrap">
        {#each SORTS as [k, l]}
          <button class="chip" class:on={(params.get('sort') || '-releaseDate') === k} onclick={() => set('sort', k === '-releaseDate' ? '' : k)}>{l}</button>
        {/each}
      </div>
    {/if}
    <span class="spacer"></span>
    <button class="btn sm" class:on={open} onclick={() => (open = !open)}><Icon name="filter" size={14} /> Filters {#if n}<span class="badge">{n}</span>{/if}</button>
    {#if n}<button class="btn sm ghost" onclick={() => onchange(new URLSearchParams(params.get('sort') ? { sort: params.get('sort')! } : {}))}>Reset</button>{/if}
    {#if naming}
      <form class="row" onsubmit={savePreset}>
        <!-- svelte-ignore a11y_autofocus -->
        <input class="input" style="height:28px;width:180px" placeholder="Preset name" bind:value={presetName} autofocus onkeydown={(e) => e.key === 'Escape' && (naming = false)} />
        <button class="btn sm primary">Save</button>
      </form>
    {:else}
      <button class="btn sm ghost" title="Save these filters as a synced preset" onclick={() => (naming = true)}><Icon name="bookmark" size={14} /> Save preset</button>
    {/if}
  </div>

  {#if open}
    <div class="body">
      <div class="field wide">
        <span>Tags</span>
        <ChipInput values={list(params, 'tags')} onchange={(v) => edit((p) => setList(p, 'tags', v))} placeholder="Include tags…" />
        <div class="row" style="gap:0.8rem;margin-top:4px;font-size:12.5px">
          <label class="check"><input type="checkbox" checked={params.get('tagMode') === 'AND'} onchange={(e) => set('tagMode', e.currentTarget.checked ? 'AND' : '')} /> Match all</label>
          <label class="check"><input type="checkbox" checked={params.get('expandTags') === 'true'} disabled={params.get('tagMode') === 'AND'} onchange={(e) => set('expandTags', e.currentTarget.checked ? 'true' : '')} /> Similar tags</label>
        </div>
      </div>
      <div class="field wide">
        <span>Exclude tags</span>
        <ChipInput exclude values={list(params, 'excludeTags')} onchange={(v) => edit((p) => setList(p, 'excludeTags', v))} placeholder="Exclude tags…" />
      </div>
      <div class="field">
        <span>Models</span>
        <ChipInput source="stars" values={list(params, 'stars')} onchange={(v) => edit((p) => setList(p, 'stars', v))} placeholder="Add model…" />
      </div>
      <div class="field">
        <span>Music</span>
        <ChipInput source="artists" single values={params.get('music') ? [params.get('music')!] : []} onchange={(v) => set('music', v[0] ?? '')} placeholder="Artist or Artist - Song" />
      </div>
      <div class="field">
        <span>Creator</span>
        <ChipInput source="creators" single values={params.get('creator') ? [params.get('creator')!] : []} onchange={(v) => set('creator', v[0] ?? '')} placeholder="Content creator…" />
      </div>
      <div class="field">
        <span>Uploader</span>
        <ChipInput source="none" single values={params.get('uploader') ? [params.get('uploader')!] : []} onchange={(v) => set('uploader', v[0] ?? '')} placeholder="Uploader username…" />
      </div>

      <div class="field">
        <span>Uploaded</span>
        <select class="input" value={params.get('uploaded') ?? ''} onchange={(e) => set('uploaded', e.currentTarget.value)}>
          {#each UPLOADED as [k, l]}<option value={k}>{l}</option>{/each}
        </select>
      </div>
      <div class="field">
        <span>Duration</span>
        <select class="input" value={durKey} onchange={(e) => edit((p) => { const [a, b] = e.currentTarget.value.split('-'); a ? p.set('durMin', a) : p.delete('durMin'); b ? p.set('durMax', b) : p.delete('durMax'); })}>
          {#each DURATIONS as [a, b, l]}<option value="{a}-{b}">{l}</option>{/each}
        </select>
      </div>
      <div class="field">
        <span>Min rating <b class="rv" class:any={!ratingDraft} style={ratingDraft ? ratingStyle(ratingDraft, 1000) : ''}>{ratingDraft ? `${ratingDraft}%+` : 'Any'}</b></span>
        <input
          class="slider"
          type="range"
          min="0"
          max="99"
          step="1"
          bind:value={ratingDraft}
          style:--fill="{(ratingDraft / 99) * 100}%"
          style:--tint={ratingDraft ? `oklch(0.78 0.13 ${ratingHue(ratingDraft)})` : 'var(--line)'}
          onchange={() => set('minRating', ratingDraft ? String(ratingDraft) : '')}
          ondblclick={() => ((ratingDraft = 0), set('minRating', ''))}
          aria-label="Minimum rating"
          title="Drag to set; double-click to clear. Arrow keys step by 1%."
        />
      </div>
      <div class="field">
        <span>Min views</span>
        <select class="input" value={params.get('minViews') ?? ''} onchange={(e) => set('minViews', e.currentTarget.value)}>
          <option value="">Any</option>
          {#each [1000, 10000, 50000, 100000, 500000] as r}<option value={String(r)}>{r.toLocaleString()}+</option>{/each}
        </select>
      </div>

      <div class="field">
        <span>Quality</span>
        <div class="row wrap">
          {#each QUALITIES as q}<button class="chip" class:on={list(params, 'quality').includes(q)} onclick={() => toggleIn('quality', q)}>{q}</button>{/each}
        </div>
      </div>
      <div class="field">
        <span>Aspect</span>
        <div class="row wrap">
          {#each ASPECTS as a}<button class="chip" class:on={list(params, 'aspect').includes(a)} onclick={() => toggleIn('aspect', a)}>{a}</button>{/each}
        </div>
      </div>
      <div class="field wide2">
        <span>Content <em class="muted">(click: include → exclude → off)</em></span>
        <div class="row wrap">
          {#each CHIPS.filter((c) => !c.auth || session.account) as c}
            {@const s = chipState(params, c)}
            <button class="chip" class:on={s === 1} class:ex={s === 2} onclick={() => edit((p) => cycleChip(p, c))}>{c.label}</button>
          {/each}
        </div>
      </div>
    </div>
  {/if}
</div>

<style>
  .fp { margin-bottom: 1.1rem; }
  .top { display: flex; align-items: center; gap: 0.5rem; flex-wrap: wrap; }
  .body { margin-top: 0.8rem; display: grid; grid-template-columns: repeat(auto-fill, minmax(230px, 1fr)); gap: 0.85rem 1rem; padding: 1rem 1.1rem; background: var(--surface); border: 1px solid var(--line); border-radius: var(--radius-lg); }
  .field { display: flex; flex-direction: column; gap: 0.35rem; min-width: 0; }
  .field > span { font-size: 12px; font-weight: 650; color: var(--text-2); text-transform: uppercase; letter-spacing: 0.05em; }
  .field em { text-transform: none; letter-spacing: 0; font-style: normal; font-weight: 500; }
  .wide { grid-column: span 2; }
  .rv { float: right; text-transform: none; letter-spacing: 0; font-variant-numeric: tabular-nums; color: oklch(0.85 var(--rc) var(--rh)); }
  .rv.any { color: var(--muted); font-weight: 500; }
  .slider { -webkit-appearance: none; appearance: none; width: 100%; height: 34px; background: transparent; cursor: pointer; margin: 0; }
  .slider::-webkit-slider-runnable-track { height: 6px; border-radius: 99px; background: linear-gradient(90deg, var(--tint) var(--fill), var(--surface-2) var(--fill)); border: 1px solid var(--line); }
  .slider::-webkit-slider-thumb { -webkit-appearance: none; appearance: none; width: 18px; height: 18px; margin-top: -7px; border-radius: 50%; background: var(--text); border: 3px solid var(--tint); box-shadow: 0 1px 6px rgba(0, 0, 0, 0.45); transition: transform 0.12s; }
  .slider:hover::-webkit-slider-thumb, .slider:focus-visible::-webkit-slider-thumb { transform: scale(1.15); }
  .slider::-moz-range-track { height: 6px; border-radius: 99px; background: var(--surface-2); }
  .slider::-moz-range-progress { height: 6px; border-radius: 99px; background: var(--tint); }
  .slider::-moz-range-thumb { width: 14px; height: 14px; border-radius: 50%; background: var(--text); border: 3px solid var(--tint); }
  .wide2 { grid-column: 1 / -1; }
  @media (max-width: 1100px) { .wide { grid-column: span 1; } }
</style>
