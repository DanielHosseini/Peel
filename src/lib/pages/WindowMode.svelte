<script lang="ts">
  // Shown once by itself when League is in Fullscreen, and later from the title bar.
  import { prefersReducedMotion } from "svelte/motion";
  import { fly } from "$lib/motion";
  import { cubicOut } from "svelte/easing";
  import { call, peel } from "$lib/peel.svelte";
  let { step = $bindable("how"), close }: { step?: "" | "how" | "busy" | "done"; close: () => void } = $props();
  let trouble = $state(""), front = $state(prefersReducedMotion.current), play = $state(!prefersReducedMotion.current), tilt = $state([0, 0]);
  const done = $derived(step === "done"), top = $derived(front || done);
  // Shows both in turn, until you choose one yourself.
  $effect(() => { if (!play || done) return; const t = setInterval(() => (front = !front), 2600); return () => clearInterval(t); });
  function show(f: boolean) { play = false; front = f; }
  function lean(e: PointerEvent) {
    if (prefersReducedMotion.current) return;
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    tilt = [(e.clientX - r.left) / r.width - 0.5, (e.clientY - r.top) / r.height - 0.5];
  }
  async function go() {
    trouble = ""; step = "busy";
    try { await call("go_borderless"); step = "done"; } catch (e) { trouble = String(e); step = "how"; }
  }
</script>

<svelte:window onkeydown={(e) => { if (e.key === "Escape") close(); }} />

<section aria-labelledby="mode">
  <div class="in">
    {#key done}
      <div class="say" in:fly={{ y: 16, duration: 420, easing: cubicOut }}>
        <h2 id="mode" class="big">{done ? "You’re all set" : "Switch League to Borderless"}</h2>
        <p>{done ? "Your next game opens with Peel right on top of it." : "League is in Fullscreen, so you can’t see Peel over your game. Borderless looks the same and shows your advice on top."}</p>
        <div class="do">
          {#if done}<button type="button" class="main" onclick={close}>Done</button>
          {:else}
            <button type="button" class="main" disabled={step === "busy"} onclick={go}>{step === "busy" ? "Switching" : "Switch to Borderless"}</button>
            <button type="button" class="plain" onclick={close}>Not now</button>
          {/if}
        </div>
        {#if trouble}<p class="trouble" role="alert">{trouble}</p>{/if}
        {#if !done}<p class="soft">This changes only League’s window mode. You can also do it yourself: press <kbd>Esc</kbd> in a game and open Video.</p>{/if}
      </div>
    {/key}

    <div class="show">
      <!-- The game is a screen that stands there, and the advice is either missing from it or in front of it. Nothing shows through in Fullscreen, so nothing may here. -->
      <div class="stage" class:top class:done aria-hidden="true" onpointermove={lean} onpointerleave={() => (tilt = [0, 0])}>
        <div class="world" style:--x={tilt[0]} style:--y={tilt[1]}>
          <i class="floor"></i>
          <div class="game"><img src="/settings/items.webp" alt="" width="800" height="400" /></div>
          {#if peel.statics}
            <div class="bit items"><em>No item advice</em><ul class="card">{#each [[3143, "Jinx’s crits hit you softer"], [3110, "Slows Jinx’s attacks"]] as [i, why] (i)}<li><img src={peel.itemIcon(i as number)} alt="" /><p><strong>{peel.item(i as number)}</strong><span>{why}</span></p></li>{/each}</ul></div>
          {/if}
          <div class="bit soon"><em>No timers</em><p class="card"><strong>Dragon</strong> in <b>12s</b></p></div>
          <div class="bit level"><em>No ability tips</em><p class="card">Level <b>Q</b></p></div>
        </div>
      </div>
      {#if !done}
        <div class="pick" role="group" aria-label="Compare the two">
          <button type="button" aria-pressed={!top} onclick={() => show(false)}><strong>Fullscreen</strong><span>You only see the game</span></button>
          <button type="button" aria-pressed={top} onclick={() => show(true)}><strong>Borderless</strong><span>You see your advice too</span></button>
        </div>
      {/if}
    </div>
  </div>
</section>

<style>
  section { grid-row: 2 / 4; min-height: 0; overflow: clip auto; display: grid; }
  .in { display: grid; grid-template-columns: minmax(0, 5fr) minmax(0, 7fr); align-items: center; gap: var(--s6); width: 100%; max-width: 1240px; margin: auto; padding: var(--s5) var(--s6); }
  .say { display: grid; gap: var(--s4); justify-items: start; }
  .big { line-height: 1.05; text-wrap: balance; }
  .say p { max-width: 44ch; color: var(--soft); font-size: 1rem; }
  .say .soft { font-size: var(--small); }
  .say .trouble { color: var(--them); font-size: var(--small); }
  .do { display: flex; gap: var(--s2); margin-top: var(--s1); }
  .main { height: 40px; padding: 0 var(--s5); border-radius: 8px; background: var(--ink); color: var(--bg); font-weight: 650; transition: background-color var(--fast), transform var(--fast); }
  .main:hover { background: var(--soft); }
  .main:active { transform: scale(0.98); }
  .main:disabled { opacity: 0.55; cursor: progress; }
  .do .plain { height: 40px; }
  kbd { padding: 1px 6px; border-radius: 6px; background: var(--raised); color: var(--ink); font: inherit; font-weight: 600; }

  .show { display: grid; gap: var(--s4); min-width: 0; }
  .stage { container-type: inline-size; aspect-ratio: 1.3; display: grid; place-items: center; }
  /* Everything inside is sized from the stage's width, so it stays one picture at any window size. */
  .world { position: relative; width: 92cqw; aspect-ratio: 2; font-size: 3.1cqw; line-height: 1.25; transform-style: preserve-3d; animation: open 1100ms var(--ease) backwards;
    transform: perspective(170cqw) rotateX(calc(var(--y) * -8deg)) rotateY(calc(-36deg + var(--x) * 16deg)); transition: transform 900ms var(--ease); }
  @keyframes open { from { transform: perspective(170cqw) rotateX(0deg) rotateY(0deg) scale(0.92); opacity: 0; } }
  /* Its light on the floor, so it stands instead of floats. */
  .floor { position: absolute; inset: auto -6% -9em; height: 18em; background: radial-gradient(closest-side, var(--us), var(--clear)); opacity: 0; transform: translateY(1.2em) rotateX(90deg); transition: opacity 700ms var(--ease); }
  .top .floor { opacity: 0.38; }
  .done .floor { opacity: 0; }
  .game { position: absolute; inset: 0; border-radius: 1em; }
  .game img { width: 100%; height: 100%; object-fit: cover; border-radius: inherit; filter: brightness(0.7); transition: filter 700ms var(--ease); }
  .game::before, .game::after { content: ""; position: absolute; inset: 0; border-radius: inherit; box-shadow: 0 0 0 2px var(--line); }
  .game::after { box-shadow: 0 0 0 2px var(--us), 0 0 5em -1em var(--us); opacity: 0; transition: opacity 500ms var(--ease); }
  .top .game img { filter: none; }
  .top .game::after { opacity: 1; }
  .done .game::after { box-shadow: 0 0 0 3px var(--good), 0 0 6em -1em var(--good); }

  /* In Fullscreen only the empty place is there, with what you miss. */
  .bit { position: absolute; transform-style: preserve-3d; }
  .bit em { position: absolute; inset: 0; display: grid; place-items: center; border: 2px dashed var(--tier-c); border-radius: 0.7rem; background: var(--scrim); color: var(--tier-c); font-size: 1.1em; font-style: normal; font-weight: 600; white-space: nowrap; transform: translateZ(1px); transition: opacity 400ms var(--ease) 200ms; }
  .top .bit em { opacity: 0; transition-delay: var(--late, 0ms); }
  .card { margin: 0; border-radius: 0.7em; background: var(--solid); box-shadow: 0 0 0 1px var(--line); opacity: 0; transform: translateZ(2px); transition: transform 900ms var(--ease) var(--late, 0ms), opacity 400ms var(--ease) var(--late, 0ms); }
  .top .card { opacity: 1; transform: translateZ(var(--up)); }
  .items { --up: 6em; left: 4%; top: 8%; }
  .items .card { display: grid; gap: 0.5em; padding: 0.7em 0.9em 0.7em 0.7em; list-style: none; }
  .soon { --up: 5.6em; --late: 90ms; right: 6%; top: 8%; }
  .soon .card { padding: 0.5em 0.9em; font-size: 1.15em; }
  .level { --up: 6.4em; --late: 180ms; left: 50%; bottom: 8%; }
  .level em { inset: 0 -0.7em; }
  .level .card { padding: 0.3em 0.9em; font-size: 1.4em; font-weight: 600; }
  .bit b { color: var(--us); }
  li { display: flex; align-items: center; gap: 0.6em; white-space: nowrap; }
  li img { width: 2.3em; height: 2.3em; border-radius: 0.35em; }
  li p { display: grid; }
  li span { color: var(--soft); font-size: 0.9em; }
  strong { font-weight: 650; }
  /* It worked: the screen turns to you, with everything on it. */
  .done .world { transform: perspective(170cqw) rotateX(calc(var(--y) * -10deg)) rotateY(calc(var(--x) * 10deg)) scale(1.02); }
  .done .card { transform: translateZ(1.2em); }

  .pick { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: var(--s2); }
  .pick button { display: grid; padding: var(--s2) var(--s3); border-radius: 10px; color: var(--soft); font-size: var(--small); transition: background-color var(--slow) var(--ease), color var(--slow) var(--ease); }
  .pick button:hover { color: var(--ink); }
  .pick strong { font-size: var(--body); }
  .pick [aria-pressed="true"] { background: var(--panel); }
  .pick [aria-pressed="true"] strong { color: var(--ink); }
</style>
