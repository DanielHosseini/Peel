<script lang="ts">
  // Where everyone died. Blue is someone on their team, red someone on yours.
  import { peel, clock, type Story } from "./peel.svelte";
  import Switcher from "./Switcher.svelte";
  /** Only the kills between these seconds stay bright, for the minute you point at in the gold chart. */
  let { story, span }: { story: Story; span: [number, number] | null } = $props();
  let who = $state("you"), near = $state(-1), box = $state(320), broken = $state(false);
  const shown = $derived(who === "you" ? story.kills.filter((k) => k.part) : story.kills);
  const mine = $derived([story.kills.filter((k) => k.part === "kill" || k.part === "assist").length, story.kills.filter((k) => k.part === "death").length]);
  const all = $derived([story.kills.filter((k) => k.ours).length, story.kills.filter((k) => !k.ours).length]);
  const said = $derived((k: Story["kills"][number]) => { const dead = peel.name(k.victim), by = peel.name(k.killer); return k.part === "kill" ? `You killed ${dead}` : k.part === "assist" ? `You helped kill ${dead}` : k.part === "death" ? (by ? `${by} killed you` : "You died to a turret or minions") : by ? `${by} killed ${dead}` : `${dead} died`; });
  $effect(() => { who; near = -1; });
  function point(e: PointerEvent) {
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect(), far = (k: Story["kills"][number]) => Math.hypot(k.x * r.width - (e.clientX - r.left), k.y * r.height - (e.clientY - r.top));
    const best = shown.reduce((b, k, i) => (b < 0 || far(k) < far(shown[b]) ? i : b), -1);
    near = best >= 0 && far(shown[best]) < 24 ? best : -1;
  }
</script>

<div class="head"><h3>Where it happened</h3><Switcher label="Whose kills" options={[["you", "You"], ["all", "Everyone"]]} bind:value={who} /></div>
<div class="map" bind:clientWidth={box} role="img" aria-label={who === "you" ? `Map of the ${mine[0]} kills you were part of and your ${mine[1]} deaths` : `Map of all kills, ${all[0]} by your team and ${all[1]} by theirs`} onpointermove={point} onpointerleave={() => (near = -1)}>
  {#if !broken}<img src={peel.mapPicture(story.map)} alt="" draggable="false" onerror={() => (broken = true)} />{/if}
  {#each shown as k, i (i)}<i class:them={!k.ours} class:dim={span && (k.at <= span[0] || k.at > span[1])} class:near={i === near} style:left="{k.x * 100}%" style:top="{k.y * 100}%"></i>{/each}
  {#if near >= 0 && shown[near]}{@const k = shown[near]}<div class="bubble" class:flip={k.x * box > box / 2} class:under={k.y < 0.25} style:left="{k.x * 100}%" style:top="{k.y * 100}%"><strong>{said(k)}</strong><span class="soft num">{clock(k.at)}</span></div>{/if}
</div>
<p class="soft key"><span><i></i>{who === "you" ? `Kills you were part of, ${mine[0]}` : `Your team’s kills, ${all[0]}`}</span><span><i class="them"></i>{who === "you" ? `Your deaths, ${mine[1]}` : `Their kills, ${all[1]}`}</span></p>

<style>
  .head { display: flex; justify-content: space-between; align-items: center; gap: var(--s3); margin-bottom: var(--s3); }
  .map { position: relative; aspect-ratio: 1; border-radius: 12px; background: var(--panel); }
  img { width: 100%; height: 100%; border-radius: 12px; opacity: 0.45; filter: saturate(0.6); }
  i { position: absolute; width: 14px; height: 14px; margin: -7px; border: 2px solid var(--bg); border-radius: 50%; background: var(--us); transition: opacity var(--fast), transform var(--fast); }
  .them { background: var(--them); }
  .dim { opacity: 0.15; }
  .near { transform: scale(1.35); z-index: 1; }
  .bubble { gap: 0; margin: -3.4rem 0 0 var(--s2); padding: var(--s1) var(--s3); }
  .flip { transform: translateX(calc(-100% - var(--s4))); }
  .under { margin-top: var(--s3); }
  .key { display: flex; flex-wrap: wrap; gap: var(--s1) var(--s4); margin-top: var(--s2); }
  .key span { display: flex; align-items: center; gap: var(--s2); }
  .key i { position: static; width: 10px; height: 10px; margin: 0; border: 0; }
</style>
