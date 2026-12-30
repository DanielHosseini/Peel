<script lang="ts">
  import { onMount } from "svelte";
  import { fly, scale } from "$lib/motion";
  import { cubicOut } from "svelte/easing";
  import Benchmark from "$lib/Benchmark.svelte";
  import Combos from "$lib/Combos.svelte";
  import Marks from "$lib/Marks.svelte";
  import Meet from "$lib/Meet.svelte";
  import SpellNote from "$lib/SpellNote.svelte";
  import Trinket from "$lib/Trinket.svelte";
  import { peel, clock, gold, standing, crest, form, tone, only, spawnIcon, type Row } from "$lib/peel.svelte";
  onMount(() => { peel.start(false); });
  const g = $derived(peel.state.game);
  const lobby = $derived(!g && peel.state.lobby && !peel.state.lobby.over ? peel.state.lobby : null);
  /** Choosing a champion in ARAM. This window then lies over League's own instead of the game. */
  const choosing = $derived(!g && !lobby && peel.state.phase === "select" && peel.settings.bestPick && peel.state.select?.shown.length ? peel.state.select : null);
  /** Peel has just switched your summoner spells. Over League's own window too, in every mode. */
  const note = $derived(!g && !lobby && peel.state.phase === "select" ? peel.state.select?.spellNote : null);
  // Without lanes, compare by rank: their richest with yours.
  const order = (r: Row[]) => (peel.state.mode === "rift" ? r : [...r].sort((a, b) => b.gold - a.gold));
  const me = $derived(g?.allies.find((a) => a.me)?.champ ?? 0);
  // The wide table would lie under the augment cards, so it waits while you choose one.
  const known = $derived(g?.offers.length ? [] : (peel.state.lobby?.people ?? []));
  // Details open while you are dead, because that is when you can shop and read.
  const open = $derived(!!g?.dead && peel.settings.details);
  const buys = $derived(g && peel.settings.items ? g.buys : []), next = $derived(peel.settings.skill && g ? g.next : null), skill = $derived(peel.settings.skill && g ? g.skill : null);
  const combo = $derived(open && !!me && !g?.offers.length && !!g?.combos.some((c) => c.keys.length));
  // The words come only when your trinket was away for a while, not each time something covers it for a moment.
  const usable = $derived(!!g?.trinket);
  let fresh = $state(false), gone = -Infinity;
  $effect(() => {
    if (!usable) return;
    fresh = performance.now() - gone > 5000;
    const t = setTimeout(() => (fresh = false), 10000);
    return () => { clearTimeout(t); gone = performance.now(); };
  });
</script>

{#snippet who(champ: number, ours: boolean)}
  {@const p = only(known.filter((p) => p.champ === champ && p.ours === ours && !p.bot))}
  <!-- There is no room to say how many games it was, so on the Rift it takes three on this champion. The app has the rest. -->
  {@const f = p && (!peel.rift || (p.on?.[1] ?? 0) >= 3) ? form(p) : null}
  <span class="info" class:right={!ours}><i>{#if p && crest(p)}<img src={crest(p)} alt={standing(p)} />{/if}</i>{#if f}<b class={tone(f)}>{Math.round(f.rate * 100)}%</b>{/if}</span>
{/snippet}

<!-- Hidden with the shortcut, everything stays in the page, so it comes back at once. -->
<div class="all" class:hidden={peel.state.hidden}>
{#if lobby}<Meet {lobby} away={peel.state.away} />{/if}
{#if choosing}<Marks sel={choosing} />{/if}
{#if note}<div class="note"><SpellNote {note} /></div>{/if}

{#if g}
  {#if buys.length || next || (open && (g.threat || peel.state.mode === "classic"))}
    <!-- The details have their own place, so they come in there instead of jumping to it. -->
    {#key open}<aside class:open in:fly={{ x: -80, duration: 480, easing: cubicOut }}>
      {#if open && g.threat}
        <div class="threat"><img src={peel.face(g.threat.champ)} alt="" /><p><strong>{peel.name(g.threat.champ)} {g.threat.ahead ? "is ahead" : g.enemies.length > 1 ? "is the threat" : "is your opponent"}</strong><span>{g.threat.line}</span></p></div>
      {/if}
      <ul>
        {#each buys as b (b.item)}
          <li in:scale={{ start: 0.85, duration: 300 }}><img src={peel.itemIcon(b.item)} alt={peel.item(b.item)} />{#if open}<p><strong>{peel.item(b.item)}</strong><span>{b.why}</span></p>{/if}</li>
        {/each}
      </ul>
      {#if next || combo}<div class="line">
        {#if next}<p class="next"><span>{skill ? "Level" : "Next"}</span><b>{next}</b></p>{/if}
        {#if combo}<Combos list={g.combos} champ={me} small />{/if}
      </div>{/if}
      {#if open}
        <div class="gold" class:people={known.length > 0}>
          {#each order(g.allies) as a, i (i)}
            {@const e = order(g.enemies)[i]}
            {#if e}{@const d = a.gold - e.gold}
              <div><img src={peel.face(a.champ)} alt="" />{#if known.length}{@render who(a.champ, true)}{/if}<b class:us={d > 0} class:them={d < 0}>{d > 0 ? "+" : d < 0 ? "−" : ""}{gold(Math.abs(d))}</b>{#if known.length}{@render who(e.champ, false)}{/if}<img src={peel.face(e.champ)} alt="" /></div>{/if}
          {/each}
        </div>
      {/if}
    </aside>{/key}
  {/if}

  {#if g.bench.length || g.benchIn}<div class="bench" in:fly={{ x: 40, duration: 420, easing: cubicOut }}><Benchmark rows={g.bench} rival={g.rival} trend={g.trend} wait={g.benchIn} /></div>{/if}

  {#if skill}{#key skill}<p class="skill" in:fly={{ y: 10, duration: 180, easing: cubicOut }}>Level <b>{skill}</b></p>{/key}{/if}

  {#each g.offers as o (o.tip.id)}
    <!-- On the top edge of the card. A question mark says that it's our own guess. -->
    <b class="offer t{"SABCD".indexOf(o.tip.grade)}" class:best={o.best} style:left="{o.x * 100}vw" style:top="{o.y * 100}vh" in:scale={{ start: 0.6, duration: 140, easing: cubicOut }}>{o.tip.grade}{#if o.tip.guess && o.tip.grade !== "?"}<i>?</i>{/if}</b>
  {/each}

  {#if g.spawns.length}
    <div class="soon" in:fly={{ x: 40, duration: 320, easing: cubicOut }}>{#each g.spawns as s (s.name)}<p><img src={spawnIcon(s.name)} alt="" /><span><strong>{s.name}</strong> in <b>{s.left}s</b></span></p>{/each}</div>
  {/if}
  {#each g.relics as r (`${r.x} ${r.y}`)}<span class="relic" style:left="{r.x * 100}vw" style:top="{r.y * 100}vh" style:font-size="max(11px, {r.size * 4.4}vh)">{r.most ? "<" : ""}{r.left}</span>{/each}
  {#each g.inhibs as i (`${i.x} ${i.y}`)}<span class="relic inhib" style:left="{i.x * 100}vw" style:top="{i.y * 100}vh" style:font-size="max(10px, {i.size * 4.4}vh)">{clock(i.left)}</span>{/each}
  {#if g.trinket && g.ward}{@const [x, y, size] = g.trinket}<div class="trinket" style:right="max(38vw, {(1 - x) * 100}vw - {size * 50}vh)" style:bottom="{(1 - y + size * 1.55) * 100}vh" in:fly={{ y: 12, duration: 320, easing: cubicOut }}><Trinket item={g.ward} text={fresh} /></div>{/if}
{/if}
</div>

<style>
  /* Sized from the screen height, so it looks the same at 1080p and 4K, but never too small to read. */
  :global(html) { font-size: max(1.48vh, 13px); background: transparent; }
  :global(body) { background: transparent; overflow: hidden; }
  .all { transition: opacity var(--fast), visibility var(--fast); }
  .hidden { opacity: 0; visibility: hidden; }
  /* In the pixels of League's window, which is always 1280 x 720. From 960 on and between the enemy team and the buttons in the corner, it is empty. The places are also in vision.rs. */
  .note { --u: calc(100vh / 720); position: fixed; left: calc(50vw + 318 * var(--u)); top: calc(604 * var(--u)); font-size: calc(12 * var(--u)); }
  p { display: grid; line-height: 1.25; }
  p span { color: var(--soft); font-size: 0.85rem; }
  .next { justify-items: center; width: 2rem; }
  .next b { color: var(--us); font-size: 1.2rem; line-height: 1.1; }
  /* Below League's list of party members. */
  aside { position: fixed; left: 0.8rem; top: 45vh; display: grid; gap: 0.4rem; padding: 0.4rem; border-radius: 0.65rem; background: var(--scrim); font-size: 0.85rem; }
  /* In the corner, and always the same narrow width. Longer reasons get a second line, and it grows upwards. */
  aside.open { top: auto; bottom: 0.8rem; width: 15rem; padding: 0.45rem; }
  .line { display: flex; align-items: start; gap: 0.6rem; font-size: 0.75rem; }
  .line :global(.soft) { font-size: 0.78rem; line-height: 1.2; }
  ul { list-style: none; margin: 0; padding: 0; display: grid; gap: 0.3rem; }
  ul:not(:has(li)) { display: none; }
  li, .threat { display: flex; gap: 0.55rem; align-items: center; }
  li img, .threat img { width: 2rem; height: 2rem; border-radius: 0.35rem; }
  aside p { line-height: 1.2; } aside p span { font-size: 0.78rem; }
  .gold { display: grid; gap: 0.2rem; font-variant-numeric: tabular-nums; font-size: 0.82rem; }
  .gold div { display: grid; grid-template-columns: 1.5rem 3.5rem 1.5rem; justify-content: center; gap: 0.3rem; align-items: center; text-align: center; }
  .gold.people div { grid-template-columns: 1.5rem 3.6rem 1fr 3.6rem 1.5rem; }
  .gold img { width: 1.5rem; height: 1.5rem; border-radius: 0.3rem; }
  /* The emblem keeps its place when someone has no rank, so the numbers stay below each other. */
  .info { display: flex; align-items: center; gap: 0.25rem; color: var(--soft); }
  .info.right { flex-direction: row-reverse; }
  .info i { flex: none; width: 1.2rem; height: 1.2rem; }
  .info img { width: 100%; height: 100%; border-radius: 0; object-fit: contain; }
  .us { color: var(--us); } .them { color: var(--them); }
  /* Below League's score, clock and ping. */
  .bench { position: fixed; right: 0.8rem; top: 5vh; padding: 0.5rem 0.65rem; border-radius: 0.65rem; background: var(--scrim); font-size: 0.95rem; }
  .skill { position: fixed; left: 50vw; bottom: 17vh; translate: -50% 0; display: block; padding: 0.4rem 1rem; border-radius: 0.6rem; background: var(--scrim); font-weight: 600; }
  .skill b { color: var(--us); font-size: 1.3rem; }
  /* It would lie on League's own button that hides the cards. The panel on the left says it too. */
  .skill:has(~ .offer) { display: none; }
  /* The dark ring keeps it apart from the bright edge of the card. */
  .offer { position: fixed; translate: -50% -50%; min-width: 2.3rem; height: 2.3rem; padding: 0 0.4rem; display: flex; justify-content: center; align-items: center; border-radius: 0.5rem; box-shadow: 0 0 0 0.2rem var(--bg); color: var(--bg); font-size: 1.6rem; font-weight: 800; line-height: 1; }
  .offer.best { min-width: 2.8rem; height: 2.8rem; font-size: 2rem; box-shadow: 0 0 0 0.2rem var(--bg), 0 0 0 0.4rem var(--ink); }
  .offer.t-1 { background: var(--line); color: var(--ink); }
  .offer i { margin-left: 0.1em; font-size: 0.65em; font-style: normal; }
  .good { color: var(--good); }
  /* Above the minimap and League's portraits. Everything from 45% down is read from the screen, so it has to end before that. */
  .soon { position: fixed; right: 0.8rem; bottom: 56vh; display: grid; gap: 0.3rem; padding: 0.35rem 1rem 0.35rem 0.5rem; border-radius: 0.8rem; background: var(--scrim); }
  .soon p { display: flex; align-items: center; gap: 0.6rem; }
  .soon img { width: 2.6rem; height: 2.6rem; }
  .soon span { color: var(--ink); font-size: 1.15rem; }
  .soon b { color: var(--us); font-variant-numeric: tabular-nums; }
  /* Right on the relic or the inhibitor. Peel reads a relic's cross through it, so keep it see-through, and never make it green. */
  .relic { position: fixed; translate: -50% -50%; padding: 0 0.25em; border-radius: 0.3em; background: color-mix(in srgb, var(--scrim) 60%, transparent); line-height: 1.2; font-weight: 750; font-variant-numeric: tabular-nums; }
  /* On a small screen the ones in the middle and on top are as far apart as their numbers are wide. */
  .inhib { padding: 0; }
  /* Above the item slots: the slot itself is read from the picture, and so is the minimap right of 62%. */
  .trinket { position: fixed; }
</style>
