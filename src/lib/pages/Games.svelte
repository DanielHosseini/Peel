<script lang="ts">
  import { onDestroy } from "svelte";
  import { peel, call, gold, modes, type Past, type Report } from "$lib/peel.svelte";
  let { games, open }: { games: Past[]; open: (r: Report) => void } = $props();
  let more = $state(30), busy = $state(0), trouble = $state<{ id: number; text: string } | null>(null);
  const day = (t: number) => new Date(t).toDateString();
  const said = (t: number) => {
    if (day(t) === day(Date.now())) return "Today";
    if (day(t) === day(Date.now() - 864e5)) return "Yesterday";
    return new Date(t).toLocaleDateString("en-GB", { weekday: "long", day: "numeric", month: "long", year: new Date(t).getFullYear() === new Date().getFullYear() ? undefined : "numeric" });
  };
  const days = $derived.by(() => {
    const out: { name: string; games: Past[] }[] = [];
    for (const g of games.slice(0, more)) { const name = said(g.at), last = out.at(-1); if (last?.name === name) last.games.push(g); else out.push({ name, games: [g] }); }
    return out;
  });
  // League can take its time. Once you moved on, a late answer must not pull you back.
  let here = true;
  onDestroy(() => (here = false));
  async function show(g: Past) {
    if (busy) return;
    // What was said about another game stays until there is something new to say.
    busy = g.id;
    const account = peel.mine?.id ?? "";
    try { const r = await call<Report>("get_game", { account, id: g.id }); trouble = null; if (r && here && peel.shows(account)) open(r); } catch (e) { trouble = { id: g.id, text: String(e) }; }
    busy = 0;
  }
</script>

{#each days as d (d.name)}
  <h3>{d.name}</h3>
  <ul>
    {#each d.games as g (g.id)}
      <li>
        <button aria-busy={busy === g.id} onclick={() => show(g)}>
          {#if peel.name(g.champ)}<img class="face" src={peel.face(g.champ)} alt="" width="44" height="44" loading="lazy" />{:else}<span class="face"></span>{/if}
          <span class="two"><strong>{peel.name(g.champ) || "Classic champion"}</strong><span class="soft">{modes[g.mode] ?? "Other"}</span></span>
          <span class="two"><strong class:won={g.won && !g.remake} class:lost={!g.won && !g.remake}>{g.remake ? "Remake" : g.won ? "Victory" : "Defeat"}</strong><span class="soft">{Math.round(g.secs / 60)} minutes</span></span>
          <span class="two"><strong class="num">{g.kda.join(" / ")}</strong><span class="soft">Score</span></span>
          <span class="two"><strong class="num">{gold(g.damage)}</strong><span class="soft">Damage</span></span>
          {#if trouble?.id === g.id}<span class="soft trouble" role="alert">{trouble.text}</span>{:else}<span class="items">{#each g.items as i, n (n)}<img src={peel.itemIcon(i)} alt={peel.item(i)} title={peel.item(i)} width="28" height="28" loading="lazy" onerror={(e) => ((e.currentTarget as HTMLImageElement).style.visibility = "hidden")} />{/each}</span>
          <span class="soft num when">{new Date(g.at).toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit" })}</span>{/if}
        </button>
      </li>
    {/each}
  </ul>
{/each}
{#if games.length > more}<button class="more" onclick={() => (more += 30)}>Show older games</button>{/if}

<style>
  h3 { margin: var(--s4) 0 var(--s2); font-size: var(--small); font-weight: 600; color: var(--soft); }
  h3:first-of-type { margin-top: 0; }
  ul { display: grid; gap: 4px; margin: 0; padding: 0; list-style: none; }
  li button { width: 100%; display: grid; grid-template-columns: 44px minmax(0, 1.5fr) minmax(0, 1fr) minmax(0, 1fr) minmax(0, 0.7fr) 188px 44px; gap: var(--s4); align-items: center; padding: var(--s2) var(--s4) var(--s2) var(--s2); border-radius: 10px; background: var(--panel); transition: background-color var(--fast); }
  li button:hover { background: var(--raised); }
  li button:active { background: var(--line); }
  /* Most games open at once, so only a slow one gets dimmed. */
  [aria-busy="true"] { opacity: 0.6; transition: opacity var(--fast) 150ms; }
  .face { width: 44px; height: 44px; border-radius: 8px; background: var(--line); }
  .two { display: grid; min-width: 0; }
  strong { font-weight: 650; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .won { color: var(--good); } .lost { color: var(--them); }
  .items { display: flex; gap: 4px; }
  .items img { border-radius: 6px; }
  .when { text-align: right; }
  /* In the place of the items, so that a click never moves the list. */
  .trouble { grid-column: 6 / -1; line-height: 1.35; }
  .more { justify-self: center; display: block; height: 40px; margin: var(--s4) auto 0; padding: 0 var(--s4); border-radius: 8px; background: var(--raised); font-weight: 600; transition: background-color var(--fast); }
  .more:hover { background: var(--line); }
</style>
