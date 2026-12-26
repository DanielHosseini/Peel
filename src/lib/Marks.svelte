<script lang="ts">
  // Which champion is best, over League's own window while you choose in ARAM. That window is always 1280 x 720, only drawn larger or smaller,
  // so every place here is given in its own pixels. They come from the client's style sheet.
  import { fade, fly } from "./motion";
  import { cubicOut } from "svelte/easing";
  import { pct, peel, share, type Select } from "./peel.svelte";
  let { sel }: { sel: Select } = $props();
  const best = $derived(sel.best), text = $derived(sel.best?.text), n = $derived(sel.shown.length), offered = $derived(sel.offered);
  const of = (c: number) => sel.bench.find((p) => p.champ === c);
  /** From the middle of the window. With three cards League puts the last one in the middle, and with more they'd get narrower. */
  const apart = $derived(n > 3 ? 639 / n : 216);
  const card = (i: number) => (n === 3 ? [-1, 1, 0][i] : i - (n - 1) / 2) * apart;
  const slot = (i: number) => i * 58.67 - 263.5;
  /** League turns the cards over first, and three of them only then move to their places. */
  let turned = $state(false);
  $effect(() => { if (offered) { const t = setTimeout(() => (turned = true), 2600); return () => { clearTimeout(t); turned = false; }; } });
  /** The sentence goes after ten seconds, because League's rune editor opens in the same place. A new one shows again, and the best one stays marked. */
  let read = $state("");
  $effect(() => { const now = text; if (now && now !== read) { const t = setTimeout(() => (read = now), 10_000); return () => clearTimeout(t); } });
</script>

{#snippet letter(grade?: string)}{#if grade?.trim()}<b class="letter t{"SABCD".indexOf(grade)}">{grade}</b>{/if}{/snippet}

<div class="client">
  {#each sel.shown.slice(0, 10) as c, i (i)}
    {@const p = of(c)}
    {#if !p || (offered && !turned)}
      <!-- No numbers for this one yet, or it is still face down. -->
    {:else if offered}
      <div class="card" class:best={c === best?.champ} style:--x={card(i)} style:--w={apart - 8} in:fade={{ duration: 260 }}>
        {#if c === best?.champ}<b class="flag">Best pick</b>{/if}
        <p>{@render letter(p.grade)}<span><strong>{pct(p.rate)} win rate</strong>{p.why}</span></p>
      </div>
    {:else}
      <div class="slot" class:best={c === best?.champ} style:--x={slot(i)} in:fade={{ duration: 200 }}><p>{@render letter(p.grade)}{share(p.rate)}</p></div>
    {/if}
  {/each}
  {#if best && !offered && best.text !== read}
    {#key best.text}<div class="says" in:fly={{ y: -8, duration: 320, easing: cubicOut }} out:fade={{ duration: 200 }}><img src={peel.face(best.champ)} alt="" /><p><strong>{best.text}</strong>{best.why}</p></div>{/key}
  {/if}
</div>

<style>
  .client { --u: calc(100vh / 720); font-size: calc(12 * var(--u)); line-height: 1.25; color: var(--soft); font-variant-numeric: tabular-nums; }
  .client > div { position: fixed; left: calc(50vw + var(--x, 0) * var(--u)); translate: -50% 0; }
  p { margin: 0; }
  strong { display: block; color: var(--ink); font-weight: 700; }
  .letter { flex: none; display: grid; place-content: center; border-radius: 0.3em; color: var(--bg); font-weight: 800; line-height: 1; }
  /* The cards are 200 x 300 and start at 181. One grows a little when you point at it. */
  .card { top: calc(150 * var(--u)); width: calc(var(--w) * var(--u)); height: calc(350 * var(--u)); }
  .card p { position: absolute; top: 100%; width: 100%; display: flex; align-items: center; gap: 0.7em; min-height: 5.2em; padding: 0.6em 0.7em; border-radius: 0.7em; background: var(--solid); }
  .card span { text-wrap: balance; }
  .card strong { font-size: 1.2em; }
  .card .letter { width: 1.8em; height: 1.8em; font-size: 1.6em; }
  .card.best p { box-shadow: 0 0 0 calc(2.5 * var(--u)) var(--us); }
  .flag { position: absolute; left: 50%; translate: -50% 0; padding: 0.3em 0.9em; border-radius: 0.5em; background: var(--us); color: var(--bg); font-size: 1.2em; font-weight: 750; line-height: 1.2; white-space: nowrap; }
  /* On the bench every champion is 50 x 50, 11 from the top. */
  .slot { top: calc(11 * var(--u)); width: calc(50 * var(--u)); height: calc(50 * var(--u)); }
  .slot p { position: absolute; inset: auto 0 0; display: flex; justify-content: center; align-items: center; gap: 0.3em; height: 1.4em; background: var(--solid); color: var(--ink); font-size: 0.95em; font-weight: 700; line-height: 1; }
  .slot .letter { width: 1.25em; height: 1.25em; font-size: 0.9em; }
  .slot.best { box-shadow: 0 0 0 calc(2.5 * var(--u)) var(--us); }
  .slot.best p { background: var(--us); color: var(--bg); }
  /* Just below the time. */
  .says { top: calc(108 * var(--u)); display: flex; align-items: center; gap: 0.75em; padding: 0.5em 1em 0.5em 0.5em; border-radius: 0.7em; background: var(--solid); white-space: nowrap; }
  .says img { width: 2.8em; height: 2.8em; border-radius: 0.45em; }
  .says strong { font-size: 1.15em; }
</style>
