<script lang="ts">
  // Everything about one champion: how strong it is, what to build, who beats it and what its abilities look like. One part at a time.
  import { fly } from "$lib/motion";
  import { cubicOut } from "svelte/easing";
  import { peel, pct, gold, spotName, arrows, type Report, type Sheet } from "$lib/peel.svelte";
  import Back from "$lib/Back.svelte";
  import Count from "$lib/Count.svelte";
  import Switcher from "$lib/Switcher.svelte";
  import Build from "$lib/champion/Build.svelte";
  import Matchups from "$lib/champion/Matchups.svelte";
  import Pros from "$lib/champion/Pros.svelte";
  import Yours from "$lib/champion/Yours.svelte";
  import Skills from "$lib/champion/Skills.svelte";
  import Strength from "$lib/champion/Strength.svelte";
  /** `spot` is a lane, "aram", "mayhem" or nothing for the usual one. `show` opens another champion, `open` one of your games. */
  let { champ, spot = $bindable(""), tab = $bindable("build"), from, back, show, open }: { champ: number; spot: string; tab: string; from: string; back: () => void; show: (champ: number, spot?: string) => void; open: (r: Report) => void } = $props();
  let late = $state.raw<Sheet | null>(null);
  const sheet = $derived(late ?? peel.known.get(`${champ}${spot}`) ?? null);
  // Answers can come back in another order than they were asked for.
  let asked = 0;
  $effect(() => { peel.sheets; const n = ++asked; peel.sheet(champ, spot).then((s) => { if (s && n === asked) late = s; }); });
  const at = $derived(sheet?.spots.find((s) => s.id === sheet.spot)), rift = $derived(!["aram", "mayhem"].includes(sheet?.spot ?? spot));
  const tabs = $derived<[string, string][]>([["build", "Build"], ...(rift ? [["matchups", "Matchups"] as [string, string]] : []), ["skills", "Skills"], ["strength", "Strength"], ...(rift ? [["pros", "Pro games"] as [string, string]] : []), ["you", "Your games"]]);
  const now = $derived(tabs.some((t) => t[0] === tab) ? tab : "build");
  const title = $derived(sheet?.title ? `${sheet.title[0].toUpperCase()}${sheet.title.slice(1)}. ${sheet.line}` : "");
  /** Some lists know their numbers in whole percents only. */
  const part = (to: number) => (x: number) => `${(x * 100).toFixed(Math.abs(to * 100 - Math.round(to * 100)) < 0.01 ? 0 : 1)}%`;
  const nth = (n: number) => `${n}${["th", "st", "nd", "rd"][n % 100 > 10 && n % 100 < 14 ? 0 : n % 10] ?? "th"}`;
  let page = $state<HTMLElement>(), hero = $state<HTMLElement>(), wide = $state(0), refs = $state<Record<string, HTMLElement>>({}), mark = $state({ x: 0, w: 0 });
  $effect(() => { tabs; wide; const e = refs[now]; if (e) mark = { x: e.offsetLeft, w: e.offsetWidth }; });
  function turn(k: string) {
    tab = k;
    // Far down in one part, the next one still starts at its top.
    if (page && hero) page.scrollTop = Math.min(page.scrollTop, hero.offsetHeight);
  }
  function key(e: KeyboardEvent) {
    const to = arrows(e, tabs.findIndex((t) => t[0] === now), tabs.length - 1);
    if (to !== undefined) { turn(tabs[to][0]); refs[tabs[to][0]]?.focus(); }
  }
</script>

<section class="page" bind:this={page}>
  <div class="hero" bind:this={hero}>
    <img class="art" src={peel.splash(champ)} alt="" />
    <div class="over">
      <Back to={from} onclick={back} />
      <div class="who">
        <div class="name"><h2 class="big">{peel.name(champ)}</h2>{#if at && at.grade !== " "}<b class="t{"SABCD".indexOf(at.grade)}" title="Tier {at.grade}">{at.grade}</b>{/if}</div>
        <p class="soft">{title}</p>
      </div>
      {#if at}
        <dl class="facts num">
          <div><dd><Count to={at.rate} say={pct} /></dd><dt>Won</dt></div>
          {#if at.games}<div><dd><Count to={at.games} say={(x) => gold(Math.round(x))} /></dd><dt>Games</dt></div>{/if}
          {#if at.picked}<div><dd><Count to={at.picked} say={part(at.picked)} /></dd><dt>Picked</dt></div>{/if}
          {#if at.banned}<div><dd><Count to={at.banned} say={part(at.banned)} /></dd><dt>Banned</dt></div>{/if}
          <div><dd>{nth(at.place)}</dd><dt>Of {at.of}{rift ? ` in ${spotName(at.id).toLowerCase()}` : ""}</dt></div>
        </dl>
      {/if}
    </div>
  </div>
  <div class="bar" bind:clientWidth={wide}>
    <div class="tabs" role="tablist" tabindex="-1" aria-label="About {peel.name(champ)}" onkeydown={key}>
      {#each tabs as [k, name] (k)}<button type="button" role="tab" bind:this={refs[k]} aria-selected={now === k} tabindex={now === k ? 0 : -1} onclick={() => turn(k)}>{name}</button>{/each}
      <i style:transform="translateX({mark.x}px) scaleX({mark.w / 100})"></i>
    </div>
    {#if sheet && sheet.spots.length > 1}<Switcher label="Where you play it" options={sheet.spots.map((s) => [s.id, spotName(s.id)])} bind:value={() => sheet.spot, (v) => (spot = v)} />{/if}
  </div>
  {#if sheet}
    {#key `${sheet.spot} ${now}`}
      <div class="in" role="tabpanel" aria-label={tabs.find((t) => t[0] === now)?.[1]} in:fly={{ y: 16, duration: 320, easing: cubicOut }}>
        {#if !sheet.spots.length && !sheet.waiting && ["build", "matchups", "strength"].includes(now)}<p class="soft">There are no stats on {peel.name(champ)} yet.</p>
        {:else if now === "build"}<Build {sheet} />
        {:else if now === "matchups"}<Matchups {sheet} {show} />
        {:else if now === "skills"}<Skills {sheet} />
        {:else if now === "strength"}<Strength {sheet} {show} />
        {:else if now === "pros"}<Pros {champ} />
        {:else}<Yours {champ} spot={sheet.spot} {open} />{/if}
      </div>
    {/key}
  {:else}<div class="in"><span class="ghost" style:height="320px"></span></div>{/if}
</section>

<style>
  .page { grid-row: 2 / 4; min-height: 0; overflow-y: auto; scrollbar-gutter: stable; }
  .hero { position: relative; overflow: clip; }
  .art { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: cover; object-position: 50% 20%; view-transition-name: champ-art; }
  .over { position: relative; display: grid; grid-template-columns: minmax(0, 1fr) auto; gap: var(--s4) var(--s6); align-items: end; min-height: 224px; padding: var(--s4) var(--gutter) var(--s4); background: linear-gradient(var(--clear), var(--scrim) 62%, var(--bg)); view-transition-name: champ-over; }
  .over > :global(button) { grid-column: 1 / -1; align-self: start; justify-self: start; }
  .who { display: grid; gap: var(--s1); min-width: 0; }
  .name { display: flex; align-items: center; gap: var(--s3); }
  .name h2 { line-height: 1.05; overflow-wrap: break-word; min-width: 0; view-transition-name: champ-name; }
  .who p, .facts dt { color: var(--ink); opacity: 0.82; }
  b { display: grid; place-content: center; flex: none; width: 36px; height: 36px; border-radius: 8px; color: var(--bg); font-size: 1.375rem; font-weight: 800; }
  .facts { gap: var(--s5); flex-wrap: nowrap; }
  .facts dd { font-size: 1.5rem; }
  .facts dt { white-space: nowrap; }
  /* Stays in view, so the other parts are never further than one click. */
  .bar { position: sticky; top: 0; z-index: 5; display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 0 var(--s4); min-height: 48px; padding: 0 var(--gutter); background: var(--bg); box-shadow: inset 0 -1px var(--line); view-transition-name: champ-bar; }
  .bar > :global(.switch) { margin-block: 6px; }
  .tabs { position: relative; display: flex; align-self: stretch; margin-left: calc(var(--s3) * -1); }
  .tabs button { height: 48px; padding: 0 var(--s3); color: var(--soft); font-weight: 600; white-space: nowrap; transition: color var(--fast); }
  .tabs button:hover, .tabs [aria-selected="true"] { color: var(--ink); }
  .tabs button:focus-visible { outline-offset: -4px; }
  /* 100 wide and then scaled: a line of 1 is rounded up on a screen with Windows scaling, and would come out too long. */
  .tabs i { position: absolute; left: 0; bottom: 0; width: 100px; height: 2px; background: var(--ink); transform-origin: left; transition: transform 320ms var(--ease); }
  .in { padding: var(--s5) var(--gutter) var(--s6); }
  @media (max-width: 1080px) { .facts { gap: var(--s4); } .facts dd { font-size: var(--title); } .tabs button { padding: 0 var(--s2); } .tabs { margin-left: calc(var(--s2) * -1); } }
</style>
