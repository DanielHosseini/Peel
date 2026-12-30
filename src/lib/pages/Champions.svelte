<script lang="ts" module>
  let mode = $state("all"), find = $state(""), by = $state<"games" | "rate" | "kda" | "damage" | "points">("games");
</script>
<script lang="ts">
  import { fly } from "$lib/motion";
  import { cubicOut } from "svelte/easing";
  import { peel, inModes, sum, fits, mastery, gold } from "$lib/peel.svelte";
  import Lineup from "./Lineup.svelte";
  import Search from "./Search.svelte";
  import Switcher from "$lib/Switcher.svelte";
  let { show }: { show: (champ: number, spot?: string, part?: string) => void } = $props();
  const all = $derived(peel.mine?.games ?? []);
  const options = $derived(inModes(all)), now = $derived(options.some((o) => o[0] === mode) ? mode : "all");
  const games = $derived(now === "all" ? all : all.filter((g) => g.mode === now));
  const cols = [["games", "Games"], ["rate", "Won"], ["kda", "KDA"], ["damage", "Damage a minute"], ["points", "Mastery"]] as const;
  const rows = $derived([...new Set(games.map((g) => g.champ))].filter((c) => peel.name(c)).map((champ) => ({ champ, points: peel.mine?.points[champ] ?? 0, ...sum(games.filter((g) => g.champ === champ && !g.remake)) }))
    .filter((r) => r.games > 0).sort((a, b) => b[by] - a[by] || b.games - a.games));
  // One lucky game is not a 100% champion: sorted by wins, the ones with few games go after the rest.
  const shown = $derived((by === "rate" || by === "kda" ? [...rows.filter((r) => r.games >= 5), ...rows.filter((r) => r.games < 5)] : rows).filter((r) => fits(peel.name(r.champ), find)));
  const since = $derived(all.length ? new Date(all.at(-1)!.at).toLocaleDateString("en-GB", { day: "numeric", month: "long", year: "numeric" }) : "");
</script>

{#if !all.length}
  {#if peel.other}<Lineup title="No games on this account yet" line="Sign in to it in League once and Peel reads them." />
  {:else if peel.state.phase === "offline"}<Lineup title="Who do you really win on?" line="Open League once and Peel reads your past games. After that your champions are always here." />
  {:else if peel.mine?.whole}<Lineup title="Your first game starts it all" line="Play one with any champion and you’ll see here how it goes." />
  {:else}<Lineup busy title="Reading your games" line="This takes a moment the first time." />{/if}
{:else}
<section class="page">
    <div class="in first" in:fly={{ y: 16, duration: 320, easing: cubicOut }}>
      <div class="bar"><h2>My champions</h2>{#if options.length > 2}<Switcher label="Mode" {options} bind:value={() => now, (v) => (mode = v)} />{/if}<Search bind:value={find} /></div>
      {#if !peel.statics}
        <div class="ghosts">{#each [0, 1, 2, 3, 4] as i (i)}<span class="ghost" style:height="56px"></span>{/each}</div>
      {:else}
        <p class="soft">From {all.length} games since {since}.{peel.mine?.whole || peel.other || peel.state.phase === "offline" ? "" : " Peel is still reading older ones."}</p>
        <table>
          <thead><tr><th scope="col">Champion</th>{#each cols as [k, name] (k)}<th scope="col" aria-sort={by === k ? "descending" : undefined}><button class:on={by === k} onclick={() => (by = k)}>{name}</button></th>{/each}</tr></thead>
          <tbody>
            {#each shown as r (r.champ)}
              <tr>
                <th scope="row"><button onclick={() => show(r.champ, ["aram", "mayhem"].includes(now) ? now : "", "you")}><img src={peel.face(r.champ)} alt="" width="40" height="40" loading="lazy" />{peel.name(r.champ)}</button></th>
                <td class="num">{r.games}</td>
                <td class="num rate"><i style:transform="scaleX({r.rate})"></i><span class:few={r.games < 5}>{Math.round(r.rate * 100)}%</span></td>
                <td class="num">{r.kda.toFixed(1)}</td>
                <td class="num">{gold(Math.round(r.damage))}</td>
                <td class="num">{r.points ? mastery(r.points) : ""}</td>
              </tr>
            {/each}
          </tbody>
        </table>
        {#if !shown.length}<p class="soft">{find ? `You have no games on a champion called “${find}”.` : "No games in this mode yet."}</p>{/if}
      {/if}
    </div>
</section>
{/if}

<style>
  .page { grid-row: 2 / 4; min-height: 0; overflow-y: auto; }
  .in { position: relative; display: grid; gap: var(--s3); padding: 0 var(--gutter) var(--s5); }
  .first { padding-top: var(--s4); }
  .bar { display: flex; flex-wrap: wrap; align-items: center; gap: var(--s2) var(--s4); min-height: 36px; }
  .bar h2 { margin-right: auto; }
  table { width: 100%; border-collapse: separate; border-spacing: 0 4px; }
  th, td { padding: 0 var(--s4); text-align: right; font-weight: 450; }
  th:first-child { padding: 0; text-align: left; }
  thead th { color: var(--soft); font-size: var(--small); }
  thead button { height: 32px; font-weight: 600; transition: color var(--fast); }
  thead button:hover, .on { color: var(--ink); }
  tbody tr { position: relative; background: var(--panel); transition: background-color var(--fast); }
  tbody tr:hover { background: var(--raised); }
  tbody th { border-radius: 10px 0 0 10px; }
  tbody td:last-child { border-radius: 0 10px 10px 0; }
  tbody button { display: flex; align-items: center; gap: var(--s3); width: 100%; padding: var(--s2); font-weight: 650; }
  /* The whole line opens the champion, not only its name. */
  tbody button::after { content: ""; position: absolute; inset: 0; border-radius: 10px; }
  tbody button:focus-visible { outline: none; }
  tbody button:focus-visible::after { outline: 2px solid var(--ink); outline-offset: -2px; }
  tbody img { border-radius: 8px; }
  .rate { position: relative; width: 22%; font-weight: 650; }
  .rate i { position: absolute; inset: 14px var(--s2) 14px var(--s4); transform-origin: right; border-radius: 4px; background: var(--us); opacity: 0.3; }
  .rate span { position: relative; }
  .few { color: var(--soft); }
  .ghosts { display: grid; gap: 4px; }
</style>
