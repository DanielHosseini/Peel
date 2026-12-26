<script lang="ts">
  // Your last games side by side: kills and assists go up, deaths go down.
  import { peel, type Past } from "./peel.svelte";
  /** Newest first, as everywhere. The chart reads from old to new. */
  let { games }: { games: Past[] } = $props();
  const row = $derived([...games].reverse()), up = $derived(Math.max(1, ...games.map((g) => g.kda[0] + g.kda[2]))), down = $derived(Math.max(1, ...games.map((g) => g.kda[1])));
  // One scale for both, so that a death is as tall as a kill.
  const unit = $derived(128 / (up + down));
  let at = $state(-1);
  const mean = (l: Past[]) => l.reduce((a, g) => a + g.kda[1], 0) / Math.max(1, l.length);
  const won = $derived(games.filter((g) => g.won)), lost = $derived(games.filter((g) => !g.won));
</script>

<div class="chart" role="img" aria-label="Kills, deaths and assists in your last {games.length} games, {won.length} of them won" onpointerleave={() => (at = -1)}>
  {#each row as g, i (g.id)}
    <div class="game" class:lost={!g.won} class:on={at === i} role="presentation" onpointerenter={() => (at = i)}>
      <span style:height="{up * unit}px"><i style:height="{(g.kda[0] + g.kda[2]) * unit}px"></i></span><b style:height="{g.kda[1] * unit}px"></b>
    </div>
  {/each}
  {#if at >= 0 && row[at]}{@const g = row[at]}<div class="bubble" class:flip={at > row.length / 2} style:left="{((at + 0.5) / row.length) * 100}%"><strong>{g.won ? "Victory" : "Defeat"} on {peel.name(g.champ) || "a Classic champion"}</strong><span class="num">{g.kda.join(" / ")}</span></div>{/if}
</div>
<p class="soft key"><span><i></i>Won</span><span class="lost"><i></i>Lost</span></p>
<p class="soft">Kills and assists go up, deaths go down.{won.length >= 3 && lost.length >= 3 ? ` You die ${mean(won).toFixed(1)} times when you win and ${mean(lost).toFixed(1)} when you lose.` : ""}</p>

<style>
  .chart { position: relative; display: flex; height: 136px; }
  .game { flex: 1 1 0; max-width: 32px; padding: 0 1px; }
  .game span { display: flex; align-items: end; border-bottom: 1px solid var(--soft); }
  i, b { display: block; width: 100%; background: var(--good); }
  .game i { border-radius: 4px 4px 0 0; }
  b { border-radius: 0 0 4px 4px; opacity: 0.5; }
  .lost i, .lost b { background: var(--them); }
  .on { background: var(--raised); }
  .key { display: flex; gap: var(--s4); margin: var(--s2) 0 var(--s1); }
  .key span { display: flex; align-items: center; gap: var(--s2); }
  .key i { width: 10px; height: 10px; border-radius: 3px; }
  .bubble { bottom: 100%; gap: 0; }
  .flip { transform: translateX(-100%); }
</style>
