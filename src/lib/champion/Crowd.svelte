<script lang="ts">
  // Everyone in the same list as a dot: further right is played more, higher up wins more. You can open any of them.
  import { peel, call, gold, pct, lanes, arrows, type Board, type Placed } from "$lib/peel.svelte";
  let { champ, spot, show }: { champ: number; spot: string; show: (champ: number, spot?: string) => void } = $props();
  const left = 48, right = 28, top = 16, tall = 260;
  let board = $state.raw<Board | null>(null), wide = $state(0), at = $state.raw<Placed | null>(null);
  $effect(() => { peel.placed; const s = spot; call<Board>("get_tiers", { mode: lanes[s] ? "solo" : s }).then((b) => { if (s === spot) board = b; }); });
  const list = $derived((board?.champs ?? []).filter((p) => p.rate > 0 && (!lanes[spot] || p.role === spot))), me = $derived(list.find((p) => p.champ === champ));
  // Mayhem has no number of games. Then it is the place in the list that goes from left to right.
  const played = $derived(list.some((p) => p.games)), nth = $derived(new Map(list.map((p, i) => [p, i])));
  const most = $derived(Math.max(1, ...list.map((p) => p.games))), least = $derived(Math.min(most / 2, ...list.map((p) => p.games)) * 0.8), low = $derived(Math.min(0.49, ...list.map((p) => p.rate)) - 0.004), high = $derived(Math.max(0.51, ...list.map((p) => p.rate)) + 0.004);
  // Most champions are played rarely. The root gives them room.
  const over = $derived((v: number) => left + ((Math.sqrt(v) - Math.sqrt(least)) / (Math.sqrt(most) - Math.sqrt(least))) * (wide - left - right));
  const x = $derived((p: Placed) => (played ? over(p.games) : wide - right - (nth.get(p)! / Math.max(1, list.length - 1)) * (wide - left - right))), y = $derived((r: number) => top + tall - ((r - low) / (high - low)) * tall);
  const every = $derived(high - low > 0.1 ? 0.04 : 0.02), rows = $derived(Array.from({ length: 21 }, (_, i) => 0.5 + (i - 10) * every).filter((t) => t > low && t < high));
  const cols = $derived([1, 2, 5, 10, 20, 50, 100, 200, 500, 1000, 2000].map((n) => n * 1000).filter((n) => n >= least && n <= most).slice(-4));
  function point(e: PointerEvent) {
    const b = (e.currentTarget as HTMLElement).getBoundingClientRect(), px = e.clientX - b.left, py = e.clientY - b.top;
    let best: Placed | null = null, gap = 26;
    for (const p of list) { const d = Math.hypot(x(p) - px, y(p.rate) - py); if (d < gap) { gap = d; best = p; } }
    at = best;
  }
  function key(e: KeyboardEvent) {
    if (e.key === "Enter" && at) { show(at.champ, spot); return; }
    const row = [...list].sort((a, b) => x(a) - x(b));
    at = row[arrows(e, row.indexOf(at ?? me ?? row[0]), row.length - 1) ?? -1] ?? at;
  }
</script>

<section>
  <h3>Next to {lanes[spot] ? `everyone else in ${lanes[spot].toLowerCase()}` : "every other champion"}</h3>
  <p class="soft">{played ? "The further right, the more it’s played. The higher up, the more it wins." : "The further right, the higher in the list. The higher up, the more it wins."} Click a dot to open that champion.</p>
  <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions, a11y_click_events_have_key_events (the arrow keys and Enter do what pointing and clicking do) -->
  <div class="plot" class:hand={!!at} bind:clientWidth={wide} style:height="{top + tall + 28}px" role="group" tabindex="0" aria-label="{list.length} champions by how often they are played and won. Use the arrow keys to go through them." onpointermove={point} onpointerleave={() => (at = null)} onblur={() => (at = null)} onclick={() => { if (at) show(at.champ, spot); }} onkeydown={key}>
    {#if wide && list.length}
      <svg width={wide} height={top + tall + 28} aria-hidden="true">
        {#each rows as r (r)}<line class:even={Math.abs(r - 0.5) < 0.001} x1={left} x2={wide - right} y1={y(r)} y2={y(r)} /><text x={left - 10} y={y(r) + 4} text-anchor="end">{Math.round(r * 100)}%</text>{/each}
        {#if played}{#each cols as c (c)}<text x={over(c)} y={top + tall + 22} text-anchor="middle">{c / 1000}k games</text>{/each}{/if}
        {#each list as p (p.champ)}<circle style:--d="{Math.abs(x(p) - (me ? x(me) : 0)) * 0.7}ms" cx={x(p)} cy={y(p.rate)} r="5" />{/each}
      </svg>
      {#if me}<img class="me" src={peel.face(champ)} alt="" width="44" height="44" style:left="{x(me) - 22}px" style:top="{y(me.rate) - 22}px" />{/if}
      {#if at && at !== me}<img class="other" src={peel.face(at.champ)} alt="" width="32" height="32" style:left="{x(at) - 16}px" style:top="{y(at.rate) - 16}px" />{/if}
      <!-- Always there, or a screen reader would not notice what comes into it. -->
      <div aria-live="polite">{#if at}<div class="bubble" class:flip={x(at) > wide - 180} style:left="{x(at)}px" style:top="{y(at.rate) - 24}px"><strong>{peel.name(at.champ)}</strong><span class="num">Won {pct(at.rate)}</span><span class="soft num">{played ? `${gold(at.games)} games` : `Number ${nth.get(at)! + 1}`}</span></div>{/if}</div>
    {/if}
  </div>
</section>

<style>
  .plot { position: relative; margin-top: var(--s3); border-radius: 8px; }
  .hand { cursor: pointer; }
  svg { position: absolute; inset: 0; }
  text { fill: var(--soft); font-size: var(--small); font-variant-numeric: tabular-nums; }
  line { stroke: var(--panel); }
  .even { stroke: var(--soft); }
  /* They appear from this champion outwards. */
  circle { fill: var(--soft); opacity: 0.55; transform-box: fill-box; transform-origin: center; animation: dot 420ms var(--ease) var(--d) backwards; }
  @keyframes dot { from { transform: scale(0); opacity: 0; } }
  img { position: absolute; border-radius: 50%; pointer-events: none; }
  .me { box-shadow: 0 0 0 3px var(--bg), 0 0 0 5px var(--us); z-index: 1; }
  .other { box-shadow: 0 0 0 2px var(--ink); z-index: 2; }
  .bubble { margin-left: 32px; }
  .flip { transform: translateX(calc(-100% - 64px)); }
</style>
