<script lang="ts">
  import { peel, gold, clock, type Bench } from "./peel.svelte";
  /** `rival` is your lane opponent, or 0 for the average of their team. `trend` is your lead in item gold up to now, and `wait` the seconds until there is something to compare. */
  let { rows, rival, trend, wait = 0 }: { rows: Bench[]; rival: number; trend: number[]; wait?: number } = $props();
  const id = $props.id();
  const item = $derived(rows.find((r) => r.name === "Item gold")), rest = $derived(rows.filter((r) => r !== item));
  const lead = $derived(item ? item.mine - item.theirs : 0);
  // The line ends at the number beside it. Small swings stay small, as 300 gold is not much.
  const all = $derived([...trend, lead]), most = $derived(Math.max(300, ...all.map(Math.abs)));
  const y = $derived((v: number) => 20 - (v / most) * 18);
  const line = $derived(all.map((v, i) => `${i ? "L" : "M"}${((i / (all.length - 1)) * 100).toFixed(1)} ${y(v).toFixed(1)}`).join(""));
</script>

{#if !rows.length}
<p class="wait"><strong>Live benchmark</strong><span>Starts in <b>{clock(wait)}</b></span></p>
{:else}
<div class="bench">
  <div class="top">
    <strong class:us={lead > 0} class:them={lead < 0}>{lead ? `${gold(Math.abs(lead))} ${lead > 0 ? "ahead" : "behind"}` : "Even"}</strong>
    {#if all.length > 4}
      <svg viewBox="0 0 100 40" preserveAspectRatio="none" aria-hidden="true">
        <defs><clipPath id="{id}-up"><rect width="100" height="20" /></clipPath><clipPath id="{id}-down"><rect y="20" width="100" height="20" /></clipPath></defs>
        {#each ["up", "down"] as half (half)}<g class={half} clip-path="url(#{id}-{half})"><path class="area" d="{line}L100 20L0 20Z" /><path class="line" d={line} /></g>{/each}
        <line x1="0" x2="100" y1="20" y2="20" />
      </svg>
    {/if}
  </div>
  <p>Item gold against {rival ? peel.name(rival) : "their average"}</p>
  {#each rest as b (b.name)}
    <div class="row"><span>{b.name}</span><b class:us={b.good && b.mine !== b.theirs} class:them={!b.good}>{b.mine}</b><i>{b.theirs}</i></div>
  {/each}
</div>
{/if}

<style>
  /* In em, because the overlay, the window and the picture in Settings each have their own size. As wide as the text needs, so that nothing sticks out of the box. */
  .bench { width: max-content; min-width: 11.5em; font-variant-numeric: tabular-nums; line-height: 1.3; }
  .wait { display: flex; justify-content: space-between; align-items: baseline; gap: 0.8em; width: max-content; margin: 0; line-height: 1.2; font-size: 0.9em; white-space: nowrap; font-variant-numeric: tabular-nums; }
  .wait strong { font-weight: 650; }
  .wait span { color: var(--soft); }
  .wait b { color: var(--ink); }
  .top { display: flex; align-items: center; justify-content: space-between; gap: 0.6em; }
  .top strong { font-size: 1.15em; font-weight: 700; letter-spacing: -0.015em; line-height: 1.15; white-space: nowrap; }
  .bench p { margin: 0 0 0.35em; color: var(--soft); font-size: 0.75em; }
  .us { color: var(--us); } .them { color: var(--them); }
  svg { flex: none; width: 4.4em; height: 1.5em; overflow: visible; }
  svg line { stroke: var(--line); vector-effect: non-scaling-stroke; }
  .line { fill: none; stroke-width: 0.12em; stroke-linejoin: round; vector-effect: non-scaling-stroke; }
  .area { opacity: 0.2; }
  .up .line { stroke: var(--us); } .up .area { fill: var(--us); }
  .down .line { stroke: var(--them); } .down .area { fill: var(--them); }
  .row { display: grid; grid-template-columns: 1fr 2.2em 2.2em; font-size: 0.85em; }
  .row span, .row i { color: var(--soft); font-style: normal; }
  .row b, .row i { text-align: right; }
  .row b { font-weight: 700; }
</style>
