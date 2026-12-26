<script lang="ts">
  import { fly } from "./motion";
  import { cubicOut } from "svelte/easing";
  import { call, peel, pct, type Pick, type Select } from "./peel.svelte";
  let { sel, title }: { sel: Select; title: string } = $props();
  /** Your ARAM cards or the bench, and otherwise the suggested picks. The best ones come first. */
  const list = $derived(sel.offered || sel.hasBench ? sel.bench : sel.picks);
  const mine = $derived(sel.offered ? 0 : sel.champ), best = $derived(sel.best?.champ);
  /** What a click on one of the champions does. */
  const hint = $derived(
    sel.offered ? (sel.free.length ? "Click a champion to pick it in League." : "You can pick one in a moment.")
    : !sel.hasBench ? (sel.free.length ? "Click a champion to select it in League, then lock in there." : "")
    : !sel.free.length ? "You can swap in a moment."
    : best === mine ? "Click another champion to swap anyway."
    : best && !sel.free.includes(best) ? "You can swap to it in a moment."
    : "Click a champion to swap.");
  /** Why a click on one didn't work, for a moment. */
  let failed = $state("");
  $effect(() => { if (failed) { const t = setTimeout(() => (failed = ""), 6000); return () => clearTimeout(t); } });
  /** When the champions last changed places. One that has only just moved under the mouse isn't the one you meant to click. */
  let moved = 0;
  const order = $derived(list.map((p) => p.champ).join());
  $effect.pre(() => { void order; moved = performance.now(); });
  const whose = (p: Pick) => (p.champ === mine ? " (yours)" : "");
  /** The one you clicked, until League has answered. */
  let asked = $state(0);
  async function take(champ: number) {
    if (asked || performance.now() - moved < 500) return;
    asked = champ; failed = "";
    try { await call("take_champion", { champ }); } catch (e) { failed = String(e); }
    asked = 0;
  }
  const press = (p: Pick) => ({ class: { best: p.champ === best, mine: p.champ === mine }, "aria-busy": p.champ === asked, disabled: !sel.free.includes(p.champ), onclick: () => take(p.champ) });
</script>

{#snippet letter(p: Pick)}{#if p.grade?.trim()}<b class="t{"SABCD".indexOf(p.grade)}" title="Tier {p.grade}">{p.grade}</b>{/if}{/snippet}

<!-- In the same line, so that nothing moves. -->
<h2>{title}<span class="soft" class:them={failed} role="status">{failed || `${sel.best?.why ?? ""} ${hint}`}</span></h2>
<ol>
  {#each list.slice(0, 3) as p, i (p.champ)}
    <li in:fly|global={{ y: 18, delay: i * 70, duration: 420, easing: cubicOut }}>
      <button {...press(p)}>
        {#if p.champ === best}<span class="flag">Best pick</span>{/if}
        <img src={peel.face(p.champ)} alt="" width="56" height="56" />
        <span class="text">
          <strong>{peel.name(p.champ)}{whose(p)}</strong>
          {#if p.why}<span class="soft">{p.why}</span>{/if}
        </span>
        <span class="end">{@render letter(p)}<span class="won" title={p.games ? `${p.games.toLocaleString("en")} games` : undefined}><span class="rate num">{pct(p.rate)}</span><span class="soft">win rate</span></span></span>
      </button>
    </li>
  {/each}
</ol>
{#if list.length > 3}
  <ul aria-label="The others, best first">
    {#each list.slice(3) as p (p.champ)}<li><button title={p.why || undefined} {...press(p)}><img src={peel.face(p.champ)} alt="" width="32" height="32" /><span>{peel.name(p.champ)}{whose(p)}</span>{@render letter(p)}<span class="soft num">{pct(p.rate)}</span></button></li>{/each}
  </ul>
{/if}

<style>
  .them { color: var(--them); }
  ol { display: grid; grid-template-columns: repeat(auto-fit, minmax(240px, 1fr)); gap: var(--s3); list-style: none; margin: 0; padding: 0; }
  ol:has(.flag) { margin-top: var(--s2); }
  button { transition: background-color var(--fast), opacity var(--fast), transform var(--fast); }
  button:disabled { cursor: default; }
  /* League doesn't let you take this one yet. */
  button:disabled:not(.mine) { opacity: 0.6; }
  button:enabled:hover { background: var(--line); }
  button:enabled:active { transform: scale(0.98); }
  button[aria-busy="true"] { animation: breathe 500ms ease-in-out infinite alternate; }
  ol button { position: relative; width: 100%; height: 100%; display: grid; grid-template-columns: 56px minmax(0, 1fr) auto; gap: var(--s3); align-items: center; min-height: 84px; padding: var(--s3); border-radius: 12px; background: var(--panel); }
  ol .best { background: var(--raised); box-shadow: inset 0 0 0 2px var(--us); }
  .flag { position: absolute; top: -10px; left: var(--s3); padding: 1px var(--s2); border-radius: 6px; background: var(--us); color: var(--bg); font-size: var(--small); font-weight: 700; }
  img { border-radius: 8px; }
  .text { display: grid; gap: 2px; min-width: 0; text-wrap: balance; }
  .end { display: flex; align-items: center; gap: var(--s2); }
  b { display: grid; place-content: center; width: 28px; height: 28px; border-radius: 7px; color: var(--bg); font-size: 1.0625rem; font-weight: 800; }
  .won { display: grid; justify-items: end; }
  .rate { font-size: var(--title); font-weight: 650; line-height: 1.2; }
  /* The pictures stay in line with the cards above, though each button is a little wider than what is in it. */
  ul { display: flex; flex-wrap: wrap; gap: var(--s1) var(--s2); list-style: none; margin: 0 calc(-1 * var(--s1)); padding: 0; }
  ul button { display: flex; align-items: center; gap: var(--s2); padding: var(--s1) var(--s2) var(--s1) var(--s1); border-radius: 10px; }
  ul b { width: 20px; height: 20px; border-radius: 5px; font-size: var(--small); }
</style>
