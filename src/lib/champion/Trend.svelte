<script lang="ts">
  // The last patches as one line. Another number bends the same line into its new shape.
  import { Tween, prefersReducedMotion } from "svelte/motion";
  import { cubicOut } from "svelte/easing";
  import { pct, arrows, type Sheet } from "$lib/peel.svelte";
  import Switcher from "$lib/Switcher.svelte";
  let { list }: { list: Sheet["trend"] } = $props();
  type Kind = "rate" | "picked" | "banned";
  const id = $props.id(), left = 48, right = 64, top = 16, tall = 196;
  let kind = $state<string>("rate"), wide = $state(0), at = $state(-1);
  const all = $derived(list.map((p) => p[kind as Kind]));
  // A win rate lives near 50%, so its scale doesn't start at 0. It always covers 3 points at least, or tiny changes would look like mountains.
  const span = $derived.by(() => { const lo = Math.min(...all), hi = Math.max(...all), mid = (lo + hi) / 2, half = Math.max(0.015, (hi - lo) * 0.7); return kind === "rate" ? [mid - half, mid + half] : [0, Math.max(0.01, hi * 1.2)]; });
  const y = $derived((v: number) => top + tall - ((v - span[0]) / (span[1] - span[0])) * tall), x = $derived((i: number) => left + (i / (list.length - 1)) * Math.max(0, wide - left - right));
  const step = $derived([0.005, 0.01, 0.02, 0.05, 0.1, 0.2].find((n) => (span[1] - span[0]) / n <= 4) ?? 0.25);
  const ticks = $derived(Array.from({ length: 6 }, (_, i) => (Math.ceil(span[0] / step) + i) * step).filter((t) => t <= span[1] + 1e-9));
  const ys = new Tween<number[]>([], { easing: cubicOut });
  // `drawn` and not the length of `ys`: reading what it sets would start it again on every frame.
  let drawn = 0;
  $effect(() => { const to = all.map(y); ys.set(to, { duration: prefersReducedMotion.current || drawn !== to.length ? 0 : 520 }); drawn = to.length; });
  const line = $derived(ys.current.map((v, i) => `${i ? "L" : "M"}${x(i).toFixed(1)} ${v.toFixed(1)}`).join(""));
  const last = $derived(list.length - 1), change = $derived(all[last] - all[0]);
  const what = $derived(({ rate: "Win rate", picked: "Pick rate", banned: "Ban rate" } as Record<string, string>)[kind]);
  const tale = $derived(Math.abs(change) < 0.005 ? `About the same as in patch ${list[0].name}.` : `${change > 0 ? "Up" : "Down"} ${(Math.abs(change) * 100).toFixed(1)} points since patch ${list[0].name}.`);
  function point(e: PointerEvent) { const px = e.clientX - (e.currentTarget as HTMLElement).getBoundingClientRect().left; at = Math.min(last, Math.max(0, Math.round(((px - left) / Math.max(1, wide - left - right)) * last))); }
  const key = (e: KeyboardEvent) => { at = arrows(e, at, last) ?? at; };
</script>

<section>
  <div class="head"><div><h3>{what}, patch by patch</h3><p class="soft num">{tale}</p></div><Switcher label="What to show" options={[["rate", "Won"], ["picked", "Picked"], ["banned", "Banned"]]} bind:value={kind} /></div>
  <div class="plot" bind:clientWidth={wide} style:height="{top + tall + 28}px" role="slider" tabindex="0" aria-label="{what} by patch" aria-valuemin={0} aria-valuemax={last} aria-valuenow={at < 0 ? last : at} aria-valuetext="Patch {list[at < 0 ? last : at].name}, {pct(all[at < 0 ? last : at])}"
    onpointermove={point} onpointerleave={() => (at = -1)} onfocus={(e) => { if (at < 0 && e.currentTarget.matches(":focus-visible")) at = last; }} onblur={() => (at = -1)} onkeydown={key}>
    {#if wide}
      <svg width={wide} height={top + tall + 28} aria-hidden="true">
        <defs><clipPath id="{id}-in"><rect class="wipe" x="0" y="0" width={wide} height={top + tall + 4} /></clipPath></defs>
        {#each ticks as t (t)}<line class="grid" x1={left} x2={wide - right} y1={y(t)} y2={y(t)} /><text x={left - 10} y={y(t) + 4} text-anchor="end">{(t * 100).toFixed(step < 0.01 ? 1 : 0)}%</text>{/each}
        {#if line}<g clip-path="url(#{id}-in)">{#if !span[0]}<path class="area" d="{line}L{x(last)} {top + tall}L{x(0)} {top + tall}Z" />{/if}<path class="line" d={line} />{#each ys.current as v, i (i)}<circle class="dot" cx={x(i)} cy={v} r="3" />{/each}</g>{/if}
        {#each list as p, i (p.name)}<text x={x(i)} y={top + tall + 22} text-anchor="middle" class:lit={at === i}>{p.name}</text>{/each}
        {#if at >= 0 && ys.current[at] !== undefined}<line class="cross" x1={x(at)} x2={x(at)} y1={top} y2={top + tall} /><circle class="now" cx={x(at)} cy={ys.current[at]} r="6" />{/if}
      </svg>
      {#if at < 0 && line}<strong class="last num" style:left="{x(last)}px" style:top="{y(all[last])}px">{pct(all[last])}</strong>{/if}
      {#if at >= 0}<div class="bubble" class:flip={at > last / 2} style:left="{x(at)}px" style:top="{top}px"><strong class="num">{pct(all[at])}</strong><span class="soft">Patch {list[at].name}</span></div>{/if}
    {/if}
  </div>
</section>

<style>
  section { min-width: 0; }
  .head { display: flex; flex-wrap: wrap; justify-content: space-between; align-items: start; gap: var(--s2) var(--s4); margin-bottom: var(--s2); }
  .plot { position: relative; border-radius: 8px; }
  svg { position: absolute; inset: 0; }
  text { fill: var(--soft); font-size: var(--small); font-variant-numeric: tabular-nums; }
  .lit { fill: var(--ink); }
  .grid { stroke: var(--line); }
  .line { fill: none; stroke: var(--us); stroke-width: 2.5; stroke-linejoin: round; stroke-linecap: round; }
  .area { fill: var(--us); opacity: 0.12; }
  .dot { fill: var(--us); }
  .now { fill: var(--us); stroke: var(--bg); stroke-width: 2; }
  .cross { stroke: var(--soft); }
  .wipe { transform-origin: left; animation: wipe 900ms var(--ease) backwards; }
  @keyframes wipe { from { transform: scaleX(0); } }
  .last { position: absolute; margin: -12px 0 0 var(--s3); font-weight: 700; animation: end 300ms 700ms backwards; }
  @keyframes end { from { opacity: 0; } }
  .bubble { margin-left: var(--s3); }
  .flip { transform: translateX(calc(-100% - var(--s5))); }
</style>
