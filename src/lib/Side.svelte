<script lang="ts">
  // One team on the loading screen, in the app and over the game: what its damage is made of, how much to expect, its average rank, and what that means for you.
  // The ring is empty in the middle except for one word, because the numbers stand next to it.
  import { scale } from "$lib/motion";
  import { cubicOut } from "svelte/easing";
  import Count from "$lib/Count.svelte";
  import { crest, type Side } from "$lib/peel.svelte";
  let { side }: { side: Side } = $props();
  const names = ["Physical", "Magic", "True"], colours = ["var(--ad)", "var(--ap)", "var(--pure)"];
  /** Where each part of the ring begins, out of 100. */
  const parts = $derived(side.kinds.map((k, i) => ({ part: k * 100, from: side.kinds.slice(0, i).reduce((a, x) => a + x, 0) * 100 })));
  const word = $derived(side.kinds[0] >= 0.6 ? "AD" : side.kinds[1] >= 0.6 ? "AP" : "Mixed");
</script>

<section class="side" aria-label={side.ours ? "Your team" : "Enemy team"}>
  <div class="in">
    <div class="ring" in:scale={{ start: 0.7, duration: 520, easing: cubicOut }}>
      <svg viewBox="0 0 40 40" aria-hidden="true">
        <!-- 1.6 of 100 stays free between two parts. -->
        {#each parts as p, i (i)}{#if p.part > 1.6}<circle cx="20" cy="20" r="16.5" pathLength="100" stroke={colours[i]} stroke-dasharray="{p.part - 1.6} 100" stroke-dashoffset={-p.from - 0.8} />{/if}{/each}
      </svg>
      <b>{word}</b>
    </div>
    <dl class="kinds">{#each names as n, i (n)}<div><dt><i style:background={colours[i]}></i>{n}</dt><dd><Count to={side.kinds[i] * 100} />%</dd></div>{/each}</dl>
    <dl class="more">
      <div title="How much damage these champions usually do. Most teams are between 4 and 7."><dt>Damage</dt><dd><span class="bar" class:them={!side.ours}>{#each { length: 10 }, i (i)}<i class:on={i < side.damage}></i>{/each}</span>{side.damage} of 10</dd></div>
      <!-- For a single player it would only repeat the card. -->
      {#if side.of > 1}<div><dt>Average rank</dt><dd>{#if side.ranked}<img src={crest(side)} alt="" />{/if}{side.rank}{#if side.ranked && side.ranked < side.of}<small>{side.ranked} ranked</small>{/if}</dd></div>{/if}
    </dl>
    <p>{side.tip}</p>
  </div>
</section>

<style>
  .side { container-type: inline-size; }
  .in { display: grid; grid-template-columns: auto auto auto minmax(0, 1fr); align-items: center; gap: 0.5rem 1.6rem; }
  .ring { position: relative; width: 5rem; height: 5rem; }
  svg { width: 100%; height: 100%; transform: rotate(-90deg); }
  circle { fill: none; stroke-width: 5; }
  .ring b { position: absolute; inset: 0; display: grid; place-content: center; font-size: 0.95rem; font-weight: 700; }
  dl { margin: 0; display: grid; gap: 0.15rem; font-size: 0.85rem; line-height: 1.45; }
  dl div { display: flex; align-items: center; gap: 0.6rem; white-space: nowrap; }
  dt { color: var(--soft); display: flex; align-items: center; gap: 0.45rem; }
  dd { margin: 0; font-weight: 600; font-variant-numeric: tabular-nums; }
  .kinds { justify-self: start; }
  .kinds div { justify-content: space-between; gap: 1rem; }
  .kinds i { width: 0.6rem; height: 0.6rem; border-radius: 50%; }
  .more { gap: 0.5rem; }
  .more dt { width: 6.2rem; }
  .more dd { display: flex; align-items: center; gap: 0.5rem; height: 1.5rem; }
  .more img { width: 1.7rem; height: 1.7rem; margin-left: -0.15rem; object-fit: contain; }
  small { color: var(--soft); font-size: 0.78rem; font-weight: 450; }
  .bar { display: flex; gap: 0.12rem; }
  .bar i { width: 0.7rem; height: 0.7rem; border-radius: 0.15rem; background: var(--line); }
  .bar .on { background: var(--us); } .them .on { background: var(--them); }
  p { font-size: 0.9rem; font-weight: 600; line-height: 1.3; }
  /* With fewer players or in a small window there is less room: first the sentence goes below, then the labels stand above their values, and then the second column goes below too. */
  @container (max-width: 40rem) { .in { grid-template-columns: auto auto minmax(0, 1fr); column-gap: 1.1rem; } p { grid-column: 1 / -1; } }
  @container (min-width: 26rem) and (max-width: 34rem) { .more { gap: 0.2rem; } .more div { flex-direction: column; align-items: start; gap: 0; } .more dt { width: auto; } }
  @container (max-width: 26rem) { .in { grid-template-columns: auto minmax(0, 1fr); column-gap: 0.8rem; } .more { grid-column: 1 / -1; } }
  @container (max-width: 16rem) { .kinds div { gap: 0.5rem; } .bar { display: none; } }
</style>
