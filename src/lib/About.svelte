<script lang="ts">
  import { fly } from "./motion";
  import { cubicOut } from "svelte/easing";
  import { peel, pct, gold, mastery, type About } from "./peel.svelte";
  let { about: a }: { about: About } = $props();
  // Two ways to play it, when both are common enough to compare.
  const styles = $derived(a.styles.filter((s) => s.games >= 500).slice(0, 2).map((s) => ({ name: s.name, rate: s.wins / s.games })).sort((x, y) => y.rate - x.rate));
  const gap = $derived(styles.length === 2 && styles[0].rate - styles[1].rate >= 0.02);
</script>

{#key a.champ}
  <dl in:fly={{ y: 10, duration: 320, easing: cubicOut }}>
    {#if a.rate}<div><dt>{peel.name(a.champ)}</dt><dd><b class="num">{pct(a.rate)}</b> <span class="soft">{a.grade?.trim() ? `Tier ${a.grade} in Mayhem, number ${a.rank} of ${a.of}` : `${gold(a.games)} games${a.rank ? `, ${a.rank} of ${a.of}` : ""}`}</span></dd></div>{/if}
    {#if gap}<div><dt>Best played as</dt><dd><b>{styles[0].name}</b> <span class="soft num">{pct(styles[0].rate)}, {styles[1].name.toLowerCase()} {pct(styles[1].rate)}{a.grade?.trim() ? " in normal ARAM" : ""}</span></dd></div>{/if}
    <div><dt>Your record</dt><dd>{#if a.mine}<b class="num">Won {a.mine[0]} of {a.mine[1]}</b>{:else}<b>No recent games</b>{/if} <span class="soft num">{a.points ? `${mastery(a.points)} mastery` : "No mastery"}</span></dd></div>
    {#if a.fit.length}<div class="fit"><dt>With your team</dt>{#each a.fit as f (f)}<dd>{f}</dd>{/each}</div>{/if}
  </dl>
{/key}

<style>
  dl { display: flex; flex-wrap: wrap; gap: var(--s2) var(--s6); margin: 0; }
  dt { color: var(--soft); font-size: var(--small); }
  dd { margin: 0; }
  b { font-size: 1.0625rem; font-weight: 650; }
  .fit { flex: 1 1 280px; }
</style>
