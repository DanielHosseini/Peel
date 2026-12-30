<script lang="ts">
  // Your own games on this champion.
  import { peel, gold, inModes, mastery, sum, type Report } from "$lib/peel.svelte";
  import Form from "$lib/Form.svelte";
  import Switcher from "$lib/Switcher.svelte";
  import Games from "$lib/pages/Games.svelte";
  let { champ, spot, open }: { champ: number; /** ARAM and Mayhem start with those games */ spot: string; open: (r: Report) => void } = $props();
  // svelte-ignore state_referenced_locally (another spot makes this part anew)
  let mode = $state(spot);
  const all = $derived((peel.mine?.games ?? []).filter((g) => g.champ === champ)), options = $derived(inModes(all)), points = $derived(peel.mine?.points[champ] ?? 0);
  const now = $derived(options.some((o) => o[0] === mode) ? mode : "all"), games = $derived(now === "all" ? all : all.filter((g) => g.mode === now));
  const real = $derived(games.filter((g) => !g.remake)), one = $derived(sum(real));
</script>

{#if !all.length}
  <h3>{peel.mine?.whole ? `You haven’t played ${peel.name(champ)} yet` : `No games on ${peel.name(champ)} so far`}</h3>
  <p class="soft">{points ? `Not lately, at least. You have ${mastery(points)} mastery on it. ` : ""}{peel.mine?.whole ? "Your games show up here by themselves." : `Peel hasn’t read all your games yet. It does that while ${peel.other ? "you’re signed in to this account" : "League is open"}.`}</p>
{:else}
  <div class="head">
    <dl class="facts num">
      {#if one.games}
        <div><dd>{Math.round(one.rate * 100)}%</dd><dt>Won, {one.wins} of {one.games}</dt></div>
        <div><dd>{one.score.map((x) => x.toFixed(1)).join(" / ")}</dd><dt>Kills, deaths and assists a game</dt></div>
        <div><dd>{gold(Math.round(one.damage))}</dd><dt>Damage a minute</dt></div>
        {#if !["aram", "mayhem", "arena"].includes(now) && one.cs >= 1}<div><dd>{one.cs.toFixed(1)}</dd><dt>Minions a minute</dt></div>{/if}
      {/if}
      {#if points}<div><dd>{mastery(points)}</dd><dt>Mastery</dt></div>{/if}
    </dl>
    {#if options.length > 2}<Switcher label="Mode" {options} bind:value={() => now, (v) => (mode = v)} />{/if}
  </div>
  <div class="two">
    <div>{#key `${now} ${peel.mine?.id}`}<Games {games} {open} />{/key}</div>
    {#if real.length >= 3}<aside><h3>Your last {Math.min(20, real.length)} on {peel.name(champ)}</h3><Form games={real.slice(0, 20)} /></aside>{/if}
  </div>
{/if}

<style>
  h3 { margin-bottom: var(--s3); }
  .head { display: flex; flex-wrap: wrap; align-items: start; justify-content: space-between; gap: var(--s4); margin-bottom: var(--s5); }
  .two { display: grid; grid-template-columns: minmax(0, 1fr) 280px; gap: var(--s6); align-items: start; }
  .two > :only-child { grid-column: 1 / -1; }
  @media (max-width: 1080px) { .two { grid-template-columns: minmax(0, 1fr); gap: var(--s5); } aside { order: -1; max-width: 420px; } }
</style>
