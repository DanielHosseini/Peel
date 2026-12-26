<script lang="ts">
  // What professional players finish on this champion, together and game by game.
  import { onMount } from "svelte";
  import { fly, scale } from "$lib/motion";
  import { cubicOut } from "svelte/easing";
  import { peel, call, share, type Pros } from "$lib/peel.svelte";
  let { champ }: { champ: number } = $props();
  let all = $state.raw<Pros | null>(null), trouble = $state(""), many = $state(10);
  async function load() { trouble = ""; try { all = await call<Pros>("get_pros", { champ }); } catch (e) { trouble = String(e); } }
  onMount(load);
  const said = (d: string) => new Date(`${d}T12:00:00`).toLocaleDateString("en-GB", { day: "numeric", month: "short", year: new Date(d).getFullYear() === new Date().getFullYear() ? undefined : "numeric" });
</script>

{#if trouble}<p class="soft" role="alert">{trouble}</p><button type="button" class="plain again" onclick={load}>Try again</button>
{:else if !all}<span class="ghost" style:height="104px"></span><div class="ghosts">{#each { length: 5 } as _, i (i)}<span class="ghost" style:height="56px"></span>{/each}</div>
{:else if !all.games.length}<p class="soft">Nobody has played {peel.name(champ)} in the big leagues yet.</p>
{:else}
  <div class="sum">
    <section>
      <h3>Items pros finish most</h3>
      <ul>{#each all.items as [i, n], k (i)}<li in:scale={{ start: 0.7, delay: 70 * k, duration: 340, easing: cubicOut }}><img src={peel.itemIcon(i)} alt={peel.item(i)} title={peel.item(i)} width="56" height="56" /><span class="soft num">{n} of {all.games.length}</span></li>{/each}</ul>
    </section>
    <section>
      <h3>Keystones</h3>
      <ul>{#each all.keystones as [r, n] (r)}<li><img class="round" src={peel.runeIcon(r)} alt={peel.rune(r)} title={peel.rune(r)} width="56" height="56" /><span class="soft num">{n} of {all.games.length}</span></li>{/each}</ul>
    </section>
    <dl class="facts num"><div><dd>{share(all.won / all.games.length)}</dd><dt>Won, {all.won} of the last {all.games.length}</dt></div></dl>
  </div>
  <table>
    <thead><tr><th scope="col">Player</th><th scope="col">Match</th><th scope="col">Result</th><th scope="col">Score</th><th scope="col">Build</th><th scope="col">Played</th></tr></thead>
    <tbody>
      {#each all.games.slice(0, many) as g, i (i)}
        <tr in:fly={{ y: 10, delay: Math.min(i, 9) * 35, duration: 320, easing: cubicOut }}>
          <th scope="row"><strong>{g.player}</strong><span class="soft">{g.team}</span></th>
          <td><span>Against {g.foe}</span><span class="soft">{g.event}</span></td>
          <td class={g.won ? "won" : "lost"}>{g.won ? "Won" : "Lost"}</td>
          <td class="num">{g.kda.join(" / ")}</td>
          <td><div class="items">{#if g.keystone}<img class="round" src={peel.runeIcon(g.keystone)} alt={peel.rune(g.keystone)} title={peel.rune(g.keystone)} width="32" height="32" loading="lazy" />{/if}{#each g.items as t (t)}<img src={peel.itemIcon(t)} alt={peel.item(t)} title={peel.item(t)} width="32" height="32" loading="lazy" />{/each}</div></td>
          <td class="soft num">{said(g.day)}</td>
        </tr>
      {/each}
    </tbody>
  </table>
  {#if all.games.length > many}<button type="button" class="plain again" onclick={() => (many += 20)}>Show older games</button>{/if}
  <p class="soft from">Only finished items are shown. These games are from Leaguepedia, under CC BY-SA 3.0.</p>
{/if}

<style>
  .sum { display: flex; flex-wrap: wrap; gap: var(--s4) var(--s6); margin-bottom: var(--s5); }
  ul { display: flex; gap: var(--s3); margin: var(--s3) 0 0; padding: 0; list-style: none; }
  li { display: grid; justify-items: center; gap: var(--s1); white-space: nowrap; }
  img { border-radius: 8px; }
  .round { border-radius: 50%; background: var(--panel); }
  .facts { margin-left: auto; align-self: center; }
  table { width: 100%; border-collapse: collapse; }
  th, td { padding: var(--s2) var(--s4) var(--s2) 0; text-align: left; font-weight: 450; white-space: nowrap; }
  th:last-child, td:last-child { padding-right: 0; text-align: right; }
  thead th { color: var(--soft); font-size: var(--small); font-weight: 600; }
  tbody tr { border-top: 1px solid var(--line); }
  tbody th span, tbody td > span { display: block; max-width: 260px; overflow: hidden; text-overflow: ellipsis; }
  @media (max-width: 1100px) { tbody td > span { max-width: 220px; } }
  strong { font-weight: 650; }
  .won { color: var(--good); font-weight: 650; } .lost { color: var(--them); font-weight: 650; }
  .items { display: flex; gap: var(--s1); }
  .items .round { margin-right: var(--s2); }
  .again { margin-top: var(--s4); }
  .from { margin-top: var(--s5); }
  .ghosts { display: grid; gap: var(--s2); margin-top: var(--s5); }
</style>
