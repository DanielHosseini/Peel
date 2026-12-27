<script lang="ts">
  import { fade, fly } from "./motion";
  import { cubicOut } from "svelte/easing";
  import { peel, call, gold, share, type Report } from "./peel.svelte";
  import Back from "./Back.svelte";
  import Gold from "./Gold.svelte";
  import KillMap from "./KillMap.svelte";
  import Notes from "./Notes.svelte";
  import Parts from "./Parts.svelte";
  let { report: r, note, back, show }: { report: Report; note: string; back?: () => void; /** opens a champion */ show: (champ: number, spot?: string) => void } = $props();
  const me = $derived(r.players.find((p) => p.me)!);
  const top = $derived(Math.max(1, ...r.players.map((p) => p.damage)));
  const form = $derived(r.form === null ? "" : Math.abs(r.form) < 0.05 ? "about your usual" : `${share(Math.abs(r.form))} ${r.form > 0 ? "above" : "below"} your usual`);
  /** The minute you point at in the gold chart. The map shows where people fell in it. */
  let at = $state(-1);
  const span = $derived<[number, number] | null>(at < 0 || !r.story ? null : [at ? r.story.gold[at - 1][0] : -1, at === r.story.gold.length - 1 ? Infinity : r.story.gold[at][0]]);
  const judged = $derived(!r.remake && me.damage > 0);
  // The names come from League, as Peel never saves them. `id` and `online` stand apart, because the state is a new object with every event, and each one would ask League again.
  let called = $state.raw<{ id: number; names: [champ: number, name: string][] }>({ id: 0, names: [] });
  const id = $derived(r.id), online = $derived(peel.state.phase !== "offline");
  // Another account that was in the same game gets another order, and no name is better than a wrong one.
  $effect(() => { const game = id; if (online) call<typeof called.names>("get_names", { id: game }).then((names) => { if (game === id && r.players.every((p, i) => p.champ === names[i]?.[0])) called = { id: game, names }; }); });
  const players = $derived(r.players.map((p, i) => ({ ...p, name: called.id === id ? called.names[i][1] : "" })));
  const mine = $derived(r.augments.map((a) => peel.augment(a)).filter((a) => !!a));
</script>

<section>
  <!-- Clipped, or sliding in from below makes the page taller for a moment and a scrollbar flashes by. -->
  <div class="all">
  <img class="back" src={peel.splash(me.champ)} alt="" in:fade={{ duration: 900 }} />
  <div class="top" in:fly={{ y: 20, duration: 520, easing: cubicOut }}>
    <h2 class="big" class:lost={!r.won && !r.remake}>{r.remake ? "Remake" : r.won ? "Victory" : "Defeat"}</h2>
    <p class="soft">{peel.name(me.champ)}, {r.minutes} {r.minutes === 1 ? "minute" : "minutes"}. {r.remake ? "It ended too early to count. " : ""}{note}</p>
    <dl class="facts">
      <div><dd class="num">{me.kda.join(" / ")}</dd><dt>Part of {share(r.kill_share)} of kills</dt></div>
      <div><dd class="num">{gold(me.damage)}</dd><dt>Damage, {share(r.damage_share)} of your team</dt></div>
      <div><dd class="num">{gold(Math.round(me.damage / Math.max(1, r.minutes)))}</dd><dt>Damage a minute{form ? `, ${form}` : ""}</dt></div>
    </dl>
    {#if mine.length}<ul class="cards" aria-label="Your augments">{#each mine as a, i (i)}<li><img src={peel.augmentIcon(a[1])} alt="" width="28" height="28" />{a[0]}</li>{/each}</ul>{/if}
  </div>

  <div class="body" in:fly={{ y: 24, duration: 520, delay: 120, easing: cubicOut }}>
  {#if judged}
    <div class="three">
      <div><h3>What went well</h3>{#if r.good.length}<Notes list={r.good} good />{:else}<p class="soft">Nothing stood out this time.</p>{/if}</div>
      <div><h3>What to work on</h3>{#if r.work.length}<Notes list={r.work} />{:else}<p class="soft">Nothing stood out{r.won ? ". Keep playing like this." : " in how you played."}</p>{/if}</div>
      {#if r.players.filter((p) => p.ours).length > 1}<div><h3>You next to your team</h3><Parts parts={r.seen.parts} /></div>{/if}
    </div>
  {/if}
  {#if r.story}
    <div class="story"><div><Gold story={r.story} bind:at /></div><div><KillMap story={r.story} {span} /></div></div>
  {/if}
  <div class="teams">
    {#each [true, false] as ours (ours)}
      <table class:them={!ours}>
        <thead><tr><th>{ours ? "Your team" : "Enemies"}</th><th>Score</th><th>Damage</th><th>Taken</th><th>Gold</th></tr></thead>
        <tbody>
          {#each players.filter((p) => p.ours === ours) as p, i (i)}
            <tr class:me={p.me}>
              <th scope="row"><button type="button" onclick={() => show(p.champ, !r.story || r.story.map === "rift" ? "" : r.augments.length ? "mayhem" : "aram")}><img src={peel.face(p.champ)} alt="" width="28" height="28" /><span class="who">{#if p.name}<span title={p.name}>{p.name}</span>{/if}<span class:soft={p.name}>{peel.name(p.champ)}</span></span></button></th>
              <td class="num">{p.kda.join(" / ")}</td>
              <td class="num bar"><i style:transform="scaleX({p.damage / top})"></i><span>{gold(p.damage)}</span></td>
              <td class="num">{gold(p.taken)}</td><td class="num">{gold(p.gold)}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    {/each}
  </div>
  </div>
  {#if back}<div class="way"><Back onclick={back} /></div>{:else}<button class="close" onclick={() => call("close_report")}>Close</button>{/if}
  </div>
</section>

<style>
  section { grid-row: 2 / 4; min-height: 0; overflow-y: auto; }
  .all { position: relative; min-height: 100%; overflow: clip; }
  .back { position: absolute; inset: 0; width: 100%; height: 240px; object-fit: cover; object-position: 50% 18%; opacity: 0.6; }
  .top { position: relative; display: grid; gap: var(--s2); align-content: end; min-height: 232px; padding: 60px var(--gutter) var(--s4); background: linear-gradient(var(--clear), var(--bg) 92%); }
  .lost { color: var(--them); }
  ul { display: flex; flex-wrap: wrap; gap: var(--s2) var(--s5); margin: 0; padding: 0; list-style: none; }
  .cards { font-size: var(--small); color: var(--soft); }
  .cards li { display: flex; align-items: center; gap: var(--s2); }
  .body { position: relative; display: grid; gap: var(--s6); padding: var(--s3) var(--gutter) var(--s6); background: var(--bg); }
  .body h3 { margin: 0 0 var(--s3); }
  .three { display: grid; grid-template-columns: repeat(auto-fit, minmax(260px, 1fr)); gap: var(--s5) var(--s6); }
  .story { display: grid; grid-template-columns: minmax(0, 1fr) minmax(260px, 340px); gap: var(--s6); }
  .teams { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: var(--s5); align-items: start; }
  table { width: 100%; border-collapse: collapse; font-size: var(--small); }
  th, td { padding: 4px var(--s2); text-align: right; font-weight: 450; white-space: nowrap; }
  thead th { color: var(--soft); }
  th:first-child { width: 40%; text-align: left; }
  /* High enough for two lines from the start, so the rows stay where they are when the names come. */
  tbody th button { display: flex; align-items: center; gap: var(--s2); width: 100%; height: 38px; font-weight: inherit; }
  tbody th button:hover { text-decoration: underline; text-underline-offset: 3px; }
  tbody img { border-radius: 6px; }
  .who { display: grid; min-width: 0; line-height: 1.3; }
  .who span { overflow: hidden; text-overflow: ellipsis; }
  .who .soft { font-weight: 450; }
  .me { background: var(--raised); }
  .me th, .me td { font-weight: 650; }
  .bar { position: relative; width: 24%; }
  .bar i { position: absolute; inset: 7px 0; transform-origin: right; border-radius: 4px; background: var(--us); opacity: 0.35; }
  .them .bar i { background: var(--them); }
  .bar span { position: relative; }
  .way { position: absolute; top: var(--s4); left: var(--gutter); }
  .close { position: absolute; top: var(--s4); right: var(--s4); height: 40px; padding: 0 var(--s4); border-radius: 8px; background: var(--scrim); font-weight: 600; }
  .close:hover { background: var(--raised); }
</style>
