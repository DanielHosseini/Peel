<script lang="ts">
  // What each setting puts on the screen, drawn with the real pieces over a picture of the game. The numbers are examples.
  import Benchmark from "./Benchmark.svelte";
  import Trinket from "./Trinket.svelte";
  import { peel, spawnIcon } from "./peel.svelte";
  export type Kind = "items" | "skill" | "bench" | "augments" | "objectives" | "relics" | "inhibs" | "timers" | "trinket" | "players" | "details" | "runes" | "spells" | "itemSets" | "bestPick";
  let { kind }: { kind: Kind } = $props();
  const bench = [{ name: "Minions", mine: 142, theirs: 131, good: true }, { name: "Kills and assists", mine: 9, theirs: 11, good: false }, { name: "Item gold", mine: 7400, theirs: 6200, good: true }];
  // Three gold ones, as the game never mixes silver, gold and prismatic in one choice.
  const cards: [string, string, string][] = [["celestialbody", "Celestial Body", "S"], ["firebrand", "Firebrand", "A"], ["flashy", "Flashy", "D"]];
  const people: [number, string, number][][] = [[[53, "Gold II", 58], [103, "Gold IV", 49], [254, "Platinum IV", 61]], [[222, "Emerald IV", 64], [89, "Gold I", 52], [122, "Silver I", 41]]];
  const rows: [number, string, number, string, number, string, number][] = [[103, "gold", 49, "−3.6k", 64, "emerald", 222], [86, "platinum", 61, "+300", 41, "silver", 122]];
  const picks: [number, number, string][] = [[99, 49, "B"], [17, 54, "S"], [53, 47, "C"]];
  // Where these camps lie in the picture, in percent.
  const camps: [number, number, string][] = [[26.3, 20.3, "0:42"], [52.6, 71.7, "1:48"], [74.2, 13.9, "1:05"]];
  // And these inhibitors of the red team.
  const fallen: [number, number, string][] = [[64.7, 71.1, "3:24"], [86.3, 78.6, "0:47"]];
  const flashLeft = $derived(peel.settings.flash === "left");
</script>

{#snippet rate(x: number)}<span class:good={x >= 55} class:them={x <= 45}>{x}%</span>{/snippet}
<div class="pic" aria-hidden="true">
  <img class="back" src="/settings/{kind}.webp" alt="" width="800" height="400" />
  {#if peel.statics}
    <div class="on {kind}">
      {#if kind === "items"}
        <ul class="panel">{#each [3047, 3143, 3110] as i (i)}<li><img src={peel.itemIcon(i)} alt="" /></li>{/each}</ul>
      {:else if kind === "skill"}<p class="panel level">Level <b>Q</b></p>
      {:else if kind === "bench"}<div class="panel"><Benchmark rows={bench} rival={122} trend={[0, 40, -120, -260, -180, 90, 60, 380, 520, 460, 790, 1040]} /></div>
      {:else if kind === "objectives"}<p class="panel soon"><img src={spawnIcon("Baron")} alt="" /><span><strong>Baron</strong> in <b>12s</b></span></p>
      {:else if kind === "relics"}<b class="time">64</b><b class="time second">&lt;38</b>
      {:else if kind === "timers" || kind === "inhibs"}{#each kind === "timers" ? camps : fallen as [x, y, left] (left)}<b class="time" style:left="{x}%" style:top="{y}%">{left}</b>{/each}
      {:else if kind === "trinket"}<Trinket item={3340} />
      {:else if kind === "augments"}
        {#each cards as [icon, name, grade], i (icon)}<div class="card"><img src={peel.augmentIcon(`assets/ux/cherry/augments/icons/${icon}_large.png`)} alt="" /><span>{name}</span><b class="t{"SABCD".indexOf(grade)}" class:best={i === 0}>{grade}</b></div>{/each}
      {:else if kind === "bestPick"}
        {#each picks as [c, rate, grade] (c)}<div class="pick" class:top={rate > 50}>{#if rate > 50}<b class="flag">Best pick</b>{/if}<img class="art" src={peel.tall(c)} alt="" /><img class="frame" src="/settings/pick.webp" alt="" /><p><b class="t{"SABCD".indexOf(grade)}">{grade}</b><strong>{rate}%</strong></p></div>{/each}
      {:else if kind === "players"}
        <div class="meet">
          {#each people as side, s (s)}{#if s}<b class="vs">VS</b>{/if}<ul>{#each side as [c, rank, rate] (c)}<li style:background-image="url({peel.tall(c)})"><p><img src="/ranks/{rank.split(" ")[0].toLowerCase()}.webp" alt="" /><strong class:good={rate >= 55} class:them={rate <= 45}>{rate}%</strong><span>{rank}</span></p></li>{/each}</ul>{/each}
        </div>
      {:else if kind === "details"}
        <ul class="panel gold"><li class="why"><img src={peel.itemIcon(3143)} alt="" /><p><strong>{peel.item(3143)}</strong><span>Jinx’s crits hit you softer</span></p></li>{#each rows as [a, r, x, lead, y, q, b] (a)}<li><img src={peel.face(a)} alt="" /><img class="rank" src="/ranks/{r}.webp" alt="" />{@render rate(x)}<strong class={lead[0] === "+" ? "us" : "them"}>{lead}</strong>{@render rate(y)}<img class="rank" src="/ranks/{q}.webp" alt="" /><img src={peel.face(b)} alt="" /></li>{/each}</ul>
      {:else if kind === "runes"}
        <div class="panel page"><strong>Peel: {peel.rune(8439)}</strong><img class="key" src={peel.runeIcon(8439)} alt="" />{#each [8463, 8473, 8242, 8306, 8347] as r (r)}<img src={peel.runeIcon(r)} alt="" />{/each}</div>
      {:else if kind === "spells"}
        {#each flashLeft ? [4, 14] : [14, 4] as s, i (i)}<div class="key"><img src={peel.spellIcon(s)} alt="" /><b>{i ? "F" : "D"}</b></div>{/each}
      {:else}
        <div class="panel shop"><strong>Peel: Tank Blitzcrank</strong>
          {#each [["Starting Items", [3865, 2003, 3340]], ["Core Final Build", [3190, 3047, 3050, 3110, 3075]]] as [head, items] (head)}<span>{head}</span><p>{#each items as number[] as i (i)}<img src={peel.itemIcon(i)} alt="" />{/each}</p>{/each}
        </div>
      {/if}
    </div>
  {/if}
</div>

<style>
  /* Everything inside is sized from the picture's width, so it stays one picture at any window size. */
  .pic { position: relative; aspect-ratio: 2; overflow: clip; container-type: inline-size; background: var(--raised); }
  .back { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: cover; }
  .on { position: absolute; inset: 0; font-size: 4cqw; line-height: 1.25; padding: 1em; display: grid; place-content: center; gap: 0.6em; }
  .panel { border-radius: 0.7em; background: var(--solid); padding: 0.7em 0.8em; }
  ul { margin: 0; padding: 0; list-style: none; display: grid; gap: 0.5em; }
  li { display: flex; align-items: center; gap: 0.6em; }
  .on img { border-radius: 0.35em; width: 2.3em; height: 2.3em; }
  p { display: grid; }
  strong { font-weight: 650; }
  span { color: var(--soft); }
  .good { color: var(--good); } .them { color: var(--them); } .us { color: var(--us); }
  .items { place-content: center start; }
  /* Smaller than the rest, as it has to leave some of the picture. */
  .bench { place-content: center end; }
  .trinket { place-content: start end; padding: 0.4em 1.6em; font-size: 4.6cqw; }
  .shop span, .why span { font-size: 0.9em; }
  .skill { place-content: end center; }
  .level { display: block; font-size: 1.5em; font-weight: 600; padding: 0.35em 0.9em; }
  .level b { color: var(--us); font-size: 1.3em; }
  .objectives { place-content: center end; }
  .soon { display: flex; align-items: center; gap: 0.5em; padding: 0.25em 0.8em 0.25em 0.3em; font-size: 1.15em; }
  .soon span { color: var(--ink); }
  .soon b { color: var(--us); }
  /* On the relics that were taken. */
  .time { position: absolute; left: 71.9%; top: 63.9%; translate: -50% -50%; padding: 0.05em 0.45em; border-radius: 0.35em; background: var(--solid); font-size: 1.05em; font-variant-numeric: tabular-nums; }
  .second { left: 80.3%; top: 49.9%; }
  .augments, .spells { grid-auto-flow: column; }
  .augments { grid-auto-columns: 6.4em; gap: 0.9em; padding-top: 1.8em; }
  /* The game's own card, with the letter where the overlay puts it. */
  .card { position: relative; display: grid; justify-items: center; align-content: start; gap: 0.5em; height: 9.6em; padding: 1.2em 0.7em 0; background: url("/settings/card.webp") center / 100% 100%; text-align: center; line-height: 1.15; }
  .on .card img { width: 3.4em; height: 3.4em; }
  .card span { font-size: 0.85em; font-weight: 600; color: var(--ink); }
  .card b { position: absolute; top: -0.85em; width: 1.7em; height: 1.7em; display: grid; place-content: center; border-radius: 0.35em; color: var(--bg); font-size: 1.25em; font-weight: 800; line-height: 1; }
  .card .best { box-shadow: 0 0 0 0.1em var(--bg), 0 0 0 0.24em var(--ink); }
  /* League's own card. Its frame is drawn wider than the card, as it has a glow around it. */
  .bestPick { grid-auto-flow: column; grid-auto-columns: 5.4em; gap: 1em; padding-top: 1.6em; }
  .pick { position: relative; }
  .on .pick .art { width: 100%; height: 8.1em; object-fit: cover; object-position: 50% 12%; }
  .on .pick .frame { position: absolute; left: -50%; top: -2.7em; width: 200%; height: 13.5em; border-radius: 0; }
  .pick p { position: absolute; inset: 7.1em 0 auto; display: flex; justify-content: center; align-items: center; gap: 0.4em; padding: 0.25em; border-radius: 0.45em; background: var(--solid); }
  .pick p b { width: 1.4em; height: 1.4em; display: grid; place-content: center; border-radius: 0.3em; color: var(--bg); font-weight: 800; line-height: 1; }
  .top p { box-shadow: 0 0 0 0.14em var(--us); }
  .flag { position: absolute; z-index: 1; left: 50%; top: -0.75em; translate: -50% 0; padding: 0.05em 0.5em; border-radius: 0.35em; background: var(--us); color: var(--bg); font-weight: 750; white-space: nowrap; }
  .players { font-size: 3.5cqw; }
  .meet { display: grid; grid-template-columns: auto auto auto; align-items: center; background: var(--bg); border-radius: 0.7em; overflow: clip; font-variant-numeric: tabular-nums; }
  .meet ul { grid-auto-flow: column; gap: 0.1em; }
  .meet li { width: 3.8em; height: 11em; align-items: end; background: 50% 0 / cover; }
  .meet p { width: 100%; padding: 2em 0.4em 0.5em; background: linear-gradient(to top, var(--bg) 45%, var(--clear)); }
  .meet p img { width: 1.9em; height: 1.9em; }
  .meet strong { font-size: 1.25em; }
  .meet span { font-size: 0.6em; white-space: nowrap; }
  .meet .vs { padding: 0 0.35em; }
  .vs { font-size: 1.5em; font-weight: 800; font-stretch: 125%; letter-spacing: -0.04em; }
  .details { place-content: end start; }
  .gold { font-variant-numeric: tabular-nums; }
  .gold li:not(.why) { display: grid; grid-template-columns: 2.3em 1.6em 2.3em 3em 2.3em 1.6em 2.3em; gap: 0.25em; text-align: center; }
  .on .gold .rank { width: 1.6em; height: 1.6em; object-fit: contain; }
  .page { display: flex; flex-wrap: wrap; align-items: center; gap: 0.35em; }
  .page strong { width: 100%; }
  .on .page img { width: 1.8em; height: 1.8em; } .on .page .key { width: 3em; height: 3em; }
  .spells { gap: 0.8em; }
  .spells .key { position: relative; }
  .spells .key img { width: 4.6em; height: 4.6em; border-radius: 0.6em; box-shadow: 0 0 0 0.18em var(--solid); }
  .spells .key b { position: absolute; right: -0.3em; bottom: -0.3em; min-width: 1.6em; padding: 0.1em 0.3em; border-radius: 0.35em; background: var(--solid); text-align: center; }
  .shop { display: grid; gap: 0.25em; }
  .shop p { display: flex; gap: 0.3em; }
  .on .shop img { width: 1.9em; height: 1.9em; }
</style>
