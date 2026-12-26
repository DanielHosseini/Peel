<script lang="ts">
  // Who was ahead in gold, minute by minute, with the kills and objectives of both teams below it.
  import { peel, gold, clock, spawnIcon, arrows, type Story } from "./peel.svelte";
  import Switcher from "./Switcher.svelte";
  /** `at` is the minute you point at, as a place in `story.gold`, or -1. */
  let { story, at = $bindable(-1) }: { story: Story; at?: number } = $props();
  const id = $props.id(), left = 52, top = 10, tall = 190, lane = 46;
  let who = $state("team"), wide = $state(700);
  const col = $derived(who === "team" ? 1 : 2), rival = $derived(story.foe ? peel.name(story.foe) : "their average player");
  const end = $derived(Math.max(1, story.gold.at(-1)![0]));
  const x = $derived((s: number) => left + (s / end) * (wide - left - 8));
  const most = $derived(Math.max(500, ...story.gold.map((g) => Math.abs(g[col]))));
  // One or two round steps on each side.
  const step = $derived([250, 500, 1000, 2000, 2500, 5000, 10000, 20000, 50000].find((s) => most / s <= 2.5) ?? 100000);
  const lines = $derived([-2, -1, 0, 1, 2].map((n) => n * step).filter((v) => Math.abs(v) <= most * 1.05));
  const y = $derived((v: number) => top + tall / 2 - (v / (most * 1.05)) * (tall / 2));
  const line = $derived(story.gold.map((g, i) => `${i ? "L" : "M"}${x(g[0]).toFixed(1)} ${y(g[col]).toFixed(1)}`).join(""));
  const area = $derived(`${line}L${x(end)} ${y(0)}L${x(0)} ${y(0)}Z`);
  const every = $derived([1, 2, 5, 10, 15].find((m) => end / 60 / m <= 8) ?? 20);
  const ticks = $derived(Array.from({ length: Math.floor(end / 60 / every) + 1 }, (_, i) => i * every * 60));
  /** What happened in the minute that ends at each point. */
  const minutes = $derived(story.gold.map((g, i) => {
    const from = i ? story.gold[i - 1][0] : -1, last = i === story.gold.length - 1, inside = (t: number) => t > from && (t <= g[0] || last);
    const side = (ours: boolean) => ({ kills: story.kills.filter((k) => k.ours === ours && inside(k.at)).length, marks: [...new Set(story.marks.filter((m) => m.ours === ours && inside(m.at)).map((m) => m.what))] });
    return { mid: x((Math.max(0, from) + g[0]) / 2), us: side(true), them: side(false) };
  }));
  const icon = (what: string, ours: boolean) => (["Turret", "Inhibitor"].includes(what) ? `https://raw.communitydragon.org/latest/plugins/rcp-fe-lol-match-history/global/default/${what === "Turret" ? "tower" : "inhibitor"}-${ours ? 200 : 100}.png` : spawnIcon(what));
  const ahead = $derived((v: number) => (Math.abs(v) < 50 ? "Even on gold" : `${gold(Math.abs(v))} gold ${v > 0 ? "ahead" : "behind"}`));
  const said = $derived((i: number) => { const m = minutes[i]; return `${clock(story.gold[i][0])}, ${ahead(story.gold[i][col])}, kills ${m.us.kills} to ${m.them.kills}`; });
  function point(e: PointerEvent) {
    const s = ((e.clientX - (e.currentTarget as HTMLElement).getBoundingClientRect().left - left) / (wide - left - 8)) * end;
    at = story.gold.reduce((b, g, i) => (Math.abs(g[0] - s) < Math.abs(story.gold[b][0] - s) ? i : b), 0);
  }
  function key(e: KeyboardEvent) {
    at = arrows(e, at, story.gold.length - 1) ?? at;
  }
</script>

<div class="head">
  <div><h3>Gold lead</h3><p class="soft">{who === "team" ? story.tale : `You, against ${rival}.`}</p></div>
  <Switcher label="Whose gold" options={[["team", "Your team"], ["you", "You"]]} bind:value={who} />
</div>
<div class="plot" bind:clientWidth={wide} style:height="{top + tall + 24 + lane * 2}px" role="slider" tabindex="0" aria-label="Gold lead by minute" aria-valuemin={0} aria-valuemax={story.gold.length - 1} aria-valuenow={Math.max(0, at)} aria-valuetext={said(Math.max(0, at))}
  onpointermove={point} onpointerleave={() => (at = -1)} onfocus={(e) => { if (at < 0 && e.currentTarget.matches(":focus-visible")) at = 0; }} onblur={() => (at = -1)} onkeydown={key}>
  <svg width={wide} height={top + tall + 24 + lane * 2} aria-hidden="true">
    <defs><clipPath id="{id}-up"><rect x="0" y="0" width={wide} height={y(0)} /></clipPath><clipPath id="{id}-down"><rect x="0" y={y(0)} width={wide} height={tall} /></clipPath></defs>
    {#each lines as v (v)}<line class="grid" class:zero={!v} x1={left} x2={wide - 8} y1={y(v)} y2={y(v)} /><text x={left - 10} y={y(v) + 4} text-anchor="end">{v ? (Math.abs(v) >= 1000 ? `${Math.abs(v) / 1000}k` : Math.abs(v)) : "0"}</text>{/each}
    {#each ["up", "down"] as half (half)}<g class={half} clip-path="url(#{id}-{half})"><path class="area" d={area} /><path class="line" d={line} /></g>{/each}
    {#each ticks as t (t)}<text x={x(t)} y={top + tall + 17} text-anchor={!t ? "start" : x(t) > wide - 28 ? "end" : "middle"}>{clock(t)}</text>{/each}
    {#each [true, false] as ours (ours)}
      {@const base = top + tall + 24 + (ours ? 0 : lane)}
      <rect class="lane" x={left} y={base + 2} width={Math.max(0, wide - left - 8)} height={lane - 4} rx="6" />
      <text x={left - 10} y={base + lane / 2 + 4} text-anchor="end">{ours ? "Yours" : "Theirs"}</text>
      {#each minutes as m, i (i)}
        {@const s = ours ? m.us : m.them}
        {#if s.kills}<circle class={ours ? "us" : "them"} cx={m.mid} cy={base + lane - 14} r={Math.min(9, 2 + Math.sqrt(s.kills) * 2.2)} />{/if}
        {#each s.marks as w, n (w)}<image href={icon(w, ours)} x={m.mid - 8 + n * 10} y={base + 4} width="16" height="16" />{/each}
      {/each}
    {/each}
    {#if at >= 0}<line class="cross" x1={x(story.gold[at][0])} x2={x(story.gold[at][0])} y1={top} y2={top + tall + 24 + lane * 2} /><circle class="dot {story.gold[at][col] < 0 ? 'them' : 'us'}" cx={x(story.gold[at][0])} cy={y(story.gold[at][col])} r="5" />{/if}
  </svg>
  {#if at >= 0}
    {@const m = minutes[at]}
    <div class="bubble" class:flip={x(story.gold[at][0]) > wide - 200} style:left="{x(story.gold[at][0])}px">
      <strong>{ahead(story.gold[at][col])}</strong><span class="soft num">{clock(story.gold[at][0])}</span>
      <span>Kills <b class="num">{m.us.kills}</b> to <b class="num">{m.them.kills}</b></span>
      {#if m.us.marks.length}<span>You took: {m.us.marks.join(", ")}</span>{/if}{#if m.them.marks.length}<span>They took: {m.them.marks.join(", ")}</span>{/if}
    </div>
  {/if}
</div>
<p class="soft">The dots are kills in each minute. A bigger dot means more of them.</p>

<style>
  .head { display: flex; flex-wrap: wrap; justify-content: space-between; align-items: start; gap: var(--s2) var(--s4); margin-bottom: var(--s2); }
  .head > div:first-child { min-width: 0; }
  .plot { position: relative; margin-bottom: var(--s2); border-radius: 8px; touch-action: pan-y; }
  svg { position: absolute; inset: 0; }
  text { fill: var(--soft); font-size: var(--small); font-variant-numeric: tabular-nums; }
  .grid { stroke: var(--line); }
  .zero { stroke: var(--soft); }
  .line { fill: none; stroke-width: 2; stroke-linejoin: round; stroke-linecap: round; }
  .area { opacity: 0.16; }
  .up .line { stroke: var(--us); } .up .area { fill: var(--us); }
  .down .line { stroke: var(--them); } .down .area { fill: var(--them); }
  .lane { fill: var(--panel); }
  .us { fill: var(--us); } .them { fill: var(--them); }
  .cross { stroke: var(--soft); }
  .dot { stroke: var(--bg); stroke-width: 2; }
  .bubble { top: 0; margin-left: var(--s3); }
  .flip { transform: translateX(calc(-100% - var(--s5))); }
</style>
