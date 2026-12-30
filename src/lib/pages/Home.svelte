<script lang="ts" module>
  // Kept while you look at another page.
  let mode = $state("all");
</script>
<script lang="ts">
  import { fade, fly } from "$lib/motion";
  import { cubicOut } from "svelte/easing";
  import { peel, inModes, sum, type Report } from "$lib/peel.svelte";
  import Games from "./Games.svelte";
  import You from "./You.svelte";
  import Switcher from "$lib/Switcher.svelte";
  let { title, line, open, show }: { title: string; line: string; open: (r: Report) => void; show: (champ: number, spot?: string, part?: string) => void } = $props();
  const st = $derived(peel.state), all = $derived(peel.mine?.games ?? []);
  // The list steps aside while a match is found or loading: then only one thing matters.
  const list = $derived(all.length > 0 && !!peel.statics && ["offline", "idle", "queue", "after"].includes(st.phase));
  const options = $derived(inModes(all));
  const at = $derived(options.some((o) => o[0] === mode) ? mode : "all");
  const games = $derived(at === "all" ? all : all.filter((g) => g.mode === at));
  const last = $derived(sum(games.filter((g) => !g.remake).slice(0, 20)));
  // Not the id of the account that is signed in: that comes a moment after the start, and the title would slide in twice.
  const whose = $derived(peel.other ? peel.mine?.id : "");
  const back = $derived(st.phase === "after" && st.after && !peel.other ? st.after.champ : st.phase === "found" ? 53 : (list && games.find((g) => peel.name(g.champ))?.champ) || 432);
</script>

<section class:list>
  {#if peel.statics}{#key back}<img class="back" src={peel.splash(back)} alt="" in:fade={{ duration: 900 }} />{/key}{/if}
  {#key `${st.phase} ${whose}`}
    <div class="say" in:fly={{ y: 20, duration: 520, easing: cubicOut }}>
      <div>
        <p class="big">{title}</p>
        <p class="soft">{line}</p>
        {#if st.phase === "queue"}<div class="sweep" aria-hidden="true"><i></i></div>{/if}
      </div>
      {#if list && last.games}
        <dl class="facts">
          <div><dd class="num">{last.wins} of {last.games}</dd><dt>Won lately</dt></div>
          <div><dd class="num">{last.kda.toFixed(1)}</dd><dt>KDA</dt></div>
          {#if peel.mine?.rank}<div><dd>{peel.mine.rank}</dd><dt>Your rank</dt></div>{/if}
        </dl>
      {/if}
    </div>
  {/key}
  {#if list}
    <div class="games">
      <div class="bar"><h2>Your games</h2>{#if options.length > 2}<Switcher label="Mode" {options} bind:value={() => at, (v) => (mode = v)} />{/if}</div>
      <div class="two">{#key `${at} ${peel.mine?.id}`}<div><Games {games} {open} /></div><You {games} mode={at} visit={(c) => show(c, ["aram", "mayhem"].includes(at) ? at : "", "you")} />{/key}</div>
    </div>
  {/if}
</section>

<style>
  section { position: relative; grid-row: 2 / 4; display: grid; align-items: end; min-height: 0; }
  .list { display: block; overflow-y: auto; }
  .back { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: cover; object-position: 50% 20%; opacity: 0.55; }
  .list .back { height: 260px; }
  .say { position: relative; display: flex; flex-wrap: wrap; align-items: end; justify-content: space-between; gap: var(--s4) var(--s6); padding: 160px var(--s6) var(--s6); background: linear-gradient(var(--clear), var(--bg) 80%); }
  .say > div { display: grid; gap: var(--s2); }
  .list .say { min-height: 240px; padding: 88px var(--gutter) var(--s5); }
  .big { line-height: 1.05; }
  .say .soft { font-size: 1rem; }
  .sweep { width: 220px; height: 3px; margin-top: var(--s3); overflow: hidden; background: var(--line); }
  .sweep i { display: block; width: 40%; height: 100%; background: var(--us); animation: sweep 1.6s var(--ease) infinite; }
  @keyframes sweep { from { transform: translateX(-100%); } to { transform: translateX(250%); } }
  .games { position: relative; padding: 0 var(--gutter) var(--s5); background: var(--bg); }
  .bar { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: var(--s2) var(--s4); min-height: 36px; margin-bottom: var(--s4); }
  .two { display: grid; grid-template-columns: minmax(0, 1fr) 320px; gap: var(--s6); align-items: start; }
  /* In a small window how you play comes first, as below a long list nobody would find it. */
  @media (max-width: 1080px) { .two { grid-template-columns: minmax(0, 1fr); gap: var(--s5); } .two > :global(aside) { order: -1; } }
</style>
