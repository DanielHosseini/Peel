<script lang="ts">
  // Everyone in the lane on one line, from hard to easy. They start on the even line and go to where the win rate puts them.
  import { fade, fly } from "$lib/motion";
  import { cubicOut } from "svelte/easing";
  import { prefersReducedMotion } from "svelte/motion";
  import { peel, call, pct, lanes, arrows, type Matchup, type Other, type Sheet } from "$lib/peel.svelte";
  let { sheet: s, show }: { sheet: Sheet; show: (champ: number, spot?: string) => void } = $props();
  const size = 40, apart = size + 3;
  let wide = $state(0), at = $state(0), chosen = $state(0), told = $state.raw<{ foe: number; m: Matchup } | null>(null), field = $state<HTMLElement>(), advice = $state<HTMLElement>();
  const list = $derived(s.against), name = $derived(peel.name(s.champ));
  /** The opponent whose advice is shown. It starts with the one that came along with the numbers. */
  const foe = $derived(chosen || s.foe), one = $derived(list.find((o) => o.champ === foe)), matchup = $derived(foe === s.foe ? s.matchup : told?.foe === foe ? told.m : null);
  $effect(() => { const f = foe; if (f && f !== s.foe) call<Matchup | null>("get_matchup", { champ: s.champ, spot: s.spot, foe: f }).then((m) => { if (m && f === foe) told = { foe: f, m }; }); });
  const low = $derived(Math.min(0.49, ...list.map((o) => o.rate)) - 0.003), high = $derived(Math.max(0.51, ...list.map((o) => o.rate)) + 0.003);
  const x = $derived((r: number) => size / 2 + ((r - low) / (high - low)) * (wide - size));
  /** Each face as close to the middle line as it fits without touching another. `y` is 0 on that line. */
  const spots = $derived.by(() => {
    const out: { o: Other; x: number; y: number }[] = [];
    if (!wide) return out;
    for (const o of list) {
      const px = x(o.rate), near = out.filter((p) => px - p.x < apart);
      const ways = [0, ...near.flatMap((p) => { const d = Math.sqrt(apart ** 2 - (px - p.x) ** 2); return [p.y - d, p.y + d]; })].sort((a, b) => Math.abs(a) - Math.abs(b));
      out.push({ o, x: px, y: ways.find((y) => near.every((p) => Math.hypot(px - p.x, y - p.y) > apart - 0.01)) ?? 0 });
    }
    return out;
  });
  const up = $derived(Math.max(60, ...spots.map((p) => -p.y)) + size / 2 + 4), tall = $derived(up + Math.max(60, ...spots.map((p) => p.y)) + size / 2 + 4);
  const ticks = $derived(Array.from({ length: 40 }, (_, i) => 0.3 + i / 100).filter((t) => t > low + 0.002 && t < high - 0.002));
  const over = $derived(spots.find((p) => p.o.champ === at));
  const mates = $derived(Object.keys(lanes).map((l) => ({ l, all: s.with.filter((o) => o.role === l) })).filter((g) => g.all.length));
  /** What the win rate alone can say, for when there is no tip. */
  const plain = (feel: number) => [`This is a hard one for ${name}. Play it safe and lean on your team.`, "It’s a little harder than even, so don’t force a fight.", "This one can go either way.", `It’s a little better than even for ${name}.`, `${name} does well here, so you can look for fights.`][feel + 2];
  /** The advice is below the faces, and out of sight in a low window. */
  function choose(c: number) { chosen = c; advice?.scrollIntoView({ block: "nearest", behavior: prefersReducedMotion.current ? "auto" : "smooth" }); }
  function key(e: KeyboardEvent) {
    const to = arrows(e, list.findIndex((o) => o.champ === (at || foe)), list.length - 1);
    if (to !== undefined) field?.querySelector<HTMLElement>(`[data-champ="${list[to].champ}"]`)?.focus();
  }
</script>

{#if list.length}
  <div class="ends"><h3>Hard for {name}</h3><h3>Easy for {name}</h3></div>
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions (every face in it is a button of its own) -->
  <div class="field" bind:this={field} bind:clientWidth={wide} style:height="{tall + 28}px" role="group" aria-label="Opponents from hard to easy. Use the arrow keys to go through them." onpointerleave={() => (at = 0)} onkeydown={key}>
    {#each ticks as t (t)}<span class="tick" class:even={Math.abs(t - 0.5) < 0.001} style:transform="translateX({x(t)}px)" style:height="{tall + 4}px"><small class="soft num">{Math.abs(t - 0.5) < 0.001 ? "Even" : `${Math.round(t * 100)}%`}</small></span>{/each}
    {#each spots as p, i (p.o.champ)}
      <button type="button" data-champ={p.o.champ} class:hard={p.o.feel < 0} class:easy={p.o.feel > 0} class:on={foe === p.o.champ} tabindex={(one ? foe : list[0].champ) === p.o.champ ? 0 : -1} aria-pressed={foe === p.o.champ} aria-label="{peel.name(p.o.champ)}, {name} wins {pct(p.o.rate)}"
        style:--x="{p.x - size / 2}px" style:--y="{up + p.y - size / 2}px" style:--from="{x(0.5) - size / 2}px" style:--mid="{up - size / 2}px" style:--i={Math.abs(i - list.findIndex((o) => o.rate >= 0.5))}
        onpointerenter={() => (at = p.o.champ)} onfocus={() => (at = p.o.champ)} onblur={() => (at = 0)} onclick={() => choose(p.o.champ)}><img src={peel.face(p.o.champ)} alt="" width={size} height={size} /></button>
    {/each}
    {#if over}<div class="bubble" class:flip={over.x > wide - 180} style:left="{over.x}px" style:top="{up + over.y}px"><strong>{peel.name(at)}</strong><span class="num">{name} wins {pct(over.o.rate)}</span><span class="soft num">{over.o.games.toLocaleString("en")} games</span></div>{/if}
  </div>
  {#if one}
    <!-- Always as tall, so that going through opponents moves nothing below. -->
    <div class="foe" bind:this={advice}>
      {#key foe}
        <img src={peel.face(foe)} alt="" width="72" height="72" in:fly={{ x: -12, duration: 320, easing: cubicOut }} />
        <div class="say" in:fade={{ duration: 220 }}>
          <h3>Against {peel.name(foe)}</h3>
          {#if !matchup || matchup.waiting}<p class="wait" role="status">Loading the tip for this matchup…</p>
          {:else}<p>{matchup.tip || plain(one.feel)}</p>{/if}
        </div>
        {#if matchup?.runes}<div class="rune" in:fade={{ duration: 220 }}><img src={peel.runeIcon(matchup.runes.page.perks[0])} alt="" width="48" height="48" /><span><strong>{peel.rune(matchup.runes.page.perks[0])}</strong><span class="soft num">{pct(matchup.runes.wins / matchup.runes.games)} in {matchup.runes.games.toLocaleString("en")} games</span></span></div>{/if}
      {/key}
      <button type="button" class="plain" onclick={() => show(foe, s.spot)}>Open {peel.name(foe)}</button>
    </div>
  {/if}
{:else if s.waiting}<span class="ghost" style:height="260px"></span>
{:else}<p class="soft">{s.failed ? "Can’t load the opponents right now. Peel keeps trying." : "There are too few games in this lane to compare opponents."}</p>{/if}

{#if mates.length}
  <section>
    <h3>Wins most with</h3>
    <div class="mates">
      {#each mates as g, n (g.l)}
        <div>
          <h4><img src="/lanes/{g.l.toLowerCase()}.svg" alt="" width="18" height="18" />{lanes[g.l]}</h4>
          <ul>{#each g.all as o, i (o.champ)}<li in:fly={{ y: 10, delay: 60 * (n + i), duration: 340, easing: cubicOut }}><button type="button" onclick={() => show(o.champ, g.l)} title="{o.games.toLocaleString("en")} games together"><img src={peel.face(o.champ)} alt="" width="36" height="36" loading="lazy" /><strong>{peel.name(o.champ)}</strong><span class="num">{pct(o.rate)}</span></button></li>{/each}</ul>
        </div>
      {/each}
    </div>
  </section>
{/if}

<style>
  .ends { display: flex; justify-content: space-between; margin-bottom: var(--s3); }
  .field { position: relative; }
  .tick { position: absolute; top: 0; left: 0; width: 1px; background: var(--panel); }
  .even { background: var(--soft); }
  .tick small { position: absolute; top: 100%; left: 0; transform: translateX(-50%); padding-top: 4px; white-space: nowrap; }
  .even small { color: var(--ink); font-weight: 650; }
  .field button { position: absolute; top: 0; left: 0; border-radius: 50%; transform: translate(var(--x), var(--y)); animation: out 760ms var(--ease) calc(var(--i) * 9ms) backwards; }
  @keyframes out { from { transform: translate(var(--from), var(--mid)) scale(0.3); opacity: 0; } }
  .field button img { border-radius: 50%; box-shadow: 0 0 0 2px var(--ring, var(--line)); transition: transform var(--fast) var(--ease); }
  .hard { --ring: var(--them); } .easy { --ring: var(--good); }
  .field button:hover, .field button:focus-visible { z-index: 2; }
  .field button:hover img, .field button:focus-visible img { transform: scale(1.25); }
  .field .on img { box-shadow: 0 0 0 2px var(--bg), 0 0 0 5px var(--ink); }
  .bubble { margin: -24px 0 0 32px; }
  .flip { transform: translateX(calc(-100% - 64px)); }
  .foe { display: flex; align-items: center; gap: var(--s4); min-height: 104px; margin-top: var(--s4); scroll-margin: var(--s4); padding: var(--s4); border-radius: 12px; background: var(--panel); }
  .foe > img { flex: none; border-radius: 10px; }
  .say { flex: 1; display: grid; gap: var(--s1); min-width: 0; max-width: 72ch; }
  .say p { color: var(--soft); }
  .rune { display: flex; align-items: center; gap: var(--s2); }
  .rune > span { display: grid; white-space: nowrap; }
  .foe .plain { margin-left: auto; }
  .foe .plain:hover { background: var(--line); }
  strong { font-weight: 650; }
  section { margin-top: var(--s6); }
  .mates { display: grid; grid-template-columns: repeat(auto-fit, minmax(200px, 1fr)); gap: var(--s5); margin-top: var(--s3); }
  h4 { display: flex; align-items: center; gap: var(--s2); margin: 0 0 var(--s2); color: var(--soft); font-size: var(--small); font-weight: 600; }
  ul { display: grid; gap: 2px; margin: 0 calc(var(--s2) * -1); padding: 0; list-style: none; }
  ul button { display: flex; align-items: center; gap: var(--s3); width: 100%; padding: 4px var(--s2); border-radius: 8px; transition: background-color var(--fast); }
  ul button:hover { background: var(--panel); }
  ul img { border-radius: 8px; }
  ul strong { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
</style>
