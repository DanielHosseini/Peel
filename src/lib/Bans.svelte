<script lang="ts">
  import { fade, flip, fly, scale } from "./motion";
  import { prefersReducedMotion } from "svelte/motion";
  import { cubicOut } from "svelte/easing";
  import { peel, lanes, pct, type Ban } from "./peel.svelte";
  let { lane, team }: { lane: Ban[]; team: Ban[] } = $props();
  const groups = $derived([{ of: "lane", list: lane }, { of: "team", list: team }].filter((g) => g.list.length));
  /** A champion that gets banned is crossed out before its card goes. Any other card just fades. */
  function leave(n: Element, champ: number) {
    if (prefersReducedMotion.current || !peel.state.select?.banned.includes(champ)) return fade(n, { duration: 160 });
    return { duration: 1000, css: (t: number, u: number) => `z-index: 2; --cut: ${Math.min(1, u * 3.5)}; opacity: ${Math.min(1, t * 3)}` };
  }
</script>

<div class="groups">
  {#each groups as g, k (g.of)}
    <section>
      <h2>Best bans for your {g.of}</h2>
      <ol>
        {#each g.list as b, i (b.champ)}
          <li animate:flip={{ duration: 420, easing: cubicOut }} in:fly|global={{ y: 16, delay: k * 120 + i * 70, duration: 460, easing: cubicOut }} out:leave={b.champ}>
            <img src={peel.tall(b.champ)} alt="" onload={(e) => e.currentTarget.classList.add("here")} />
            {#if b.grade !== " "}<b class="t{"SABCD".indexOf(b.grade)}" title="Tier {b.grade}" in:scale|global={{ start: 1.7, delay: k * 120 + i * 70 + 240, duration: 340, easing: cubicOut }}>{b.grade}</b>{/if}
            <span class="rate num" title="{b.games.toLocaleString("en")} games">{pct(b.rate)}</span>
            <div><strong>{peel.name(b.champ)}</strong>{#if g.of === "team"}<span>{lanes[b.role]}</span>{/if}<span class="soft">{b.why}</span></div>
            <i></i>
          </li>
        {/each}
      </ol>
    </section>
  {/each}
</div>

<style>
  .groups { display: flex; gap: var(--s5); }
  section { flex: 1; display: grid; gap: var(--s3); min-width: 0; }
  /* The height is fixed, or a card that comes in before the banned one is gone would push everything up for a moment. */
  ol { position: relative; height: 148px; display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: var(--s2); margin: 0; padding: 0; list-style: none; }
  li { position: relative; height: 148px; border-radius: 12px; background: var(--panel); overflow: clip; }
  img { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: cover; object-position: 50% 18%; opacity: 0; transition: opacity var(--slow) var(--ease); }
  img:global(.here) { opacity: calc(1 - 0.65 * var(--cut, 0)); }
  b { position: absolute; top: var(--s2); left: var(--s2); display: grid; place-content: center; width: 28px; height: 28px; border-radius: 7px; color: var(--bg); font-size: 1.0625rem; font-weight: 800; }
  .rate { position: absolute; top: var(--s2); right: var(--s2); padding: 3px var(--s2); border-radius: 7px; background: var(--scrim); font-weight: 650; }
  div:not(.groups) { position: absolute; inset: auto 0 0; display: grid; padding: 40px var(--s3) var(--s2); background: linear-gradient(var(--clear), var(--scrim) 55%); font-size: var(--small); line-height: 1.35; }
  strong { font-size: var(--body); font-weight: 650; }
  strong { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  /* The line through a banned champion. */
  i { position: absolute; top: calc(50% - 3px); left: -10%; width: 120%; height: 6px; background: var(--them); transform: rotate(-38deg) scaleX(var(--cut, 0)); }
</style>
