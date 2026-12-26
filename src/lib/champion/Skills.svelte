<script lang="ts">
  // One stage for everything that moves: Riot's clip of the ability you point at, or the video of a combo.
  import { fade } from "$lib/motion";
  import { prefersReducedMotion } from "svelte/motion";
  import { peel, clip, type Combo, type Sheet } from "$lib/peel.svelte";
  import Combos from "$lib/Combos.svelte";
  let { sheet: s }: { sheet: Sheet } = $props();
  const keys = ["P", "Q", "W", "E", "R"], tube = "https://www.youtube-nocookie.com";
  let at = $state(1), combo = $state.raw<Combo | null>(null), playing = $state(false), near = $state(false), frame = $state<HTMLIFrameElement>();
  const skill = $derived(s.kit[at]), scene = $derived(combo ? combo.video : keys[at]);
  // Moving across the list on the way to something else should not load every clip in between.
  let timer: ReturnType<typeof setTimeout>;
  function look(to: number | Combo) {
    clearTimeout(timer);
    timer = setTimeout(() => {
      const next = typeof to === "number" ? null : to;
      if (next ? next === combo || !next.video : !combo && at === to) return;
      combo = next; if (typeof to === "number") at = to;
    }, 110);
  }
  $effect(() => { scene; playing = near = false; const t = setTimeout(() => (near = true), 350); return () => clearTimeout(t); });
  $effect(() => () => clearTimeout(timer));
  /** YouTube says when its video really plays. Until then, and when it can't, its picture stays. */
  function heard(e: MessageEvent) {
    if (e.origin !== tube || e.source !== frame?.contentWindow) return;
    try { const m = JSON.parse(e.data), state = m.event === "onStateChange" ? m.info : m.info?.playerState; if (state === 1) playing = true; else if (state === 0 || m.event === "onError") playing = false; } catch { /* not for us */ }
  }
  /** These videos start with two seconds of titles. */
  const film = $derived(combo ? `${tube}/embed/${combo.video}?${new URLSearchParams({ start: "2", autoplay: "1", mute: "1", controls: "0", loop: "1", playlist: combo.video, playsinline: "1", rel: "0", disablekb: "1", iv_load_policy: "3", enablejsapi: "1", origin: location.origin })}` : "");
  const spoken = (t: string) => t.split("/").join(" / ");
</script>

<svelte:window onmessage={heard} />

<div class="all">
  <div class="left">
    <div class="stage">
      {#key scene}
        <div class="scene" in:fade={{ duration: 200 }}>
          {#if combo}
            <img src="https://i.ytimg.com/vi/{combo.video}/mqdefault.jpg" alt="" />
            {#if near && !prefersReducedMotion.current}<iframe bind:this={frame} class:here={playing} src={film} title="The combo, without sound" allow="autoplay" referrerpolicy="strict-origin-when-cross-origin" sandbox="allow-scripts allow-same-origin" tabindex="-1" onload={() => frame?.contentWindow?.postMessage(JSON.stringify({ event: "listening", id: 1, channel: "widget" }), tube)}></iframe>{/if}
          {:else}
            <!-- Without a clip there is still the champion. -->
            <img class="dim" src={peel.splash(s.champ)} alt="" />
            <img src={clip(s.champ, keys[at], "jpg")} alt="" onerror={(e) => ((e.currentTarget as HTMLElement).style.visibility = "hidden")} />
            <!-- svelte-ignore a11y_media_has_caption (the clips have no sound) -->
            <video class:here={playing} poster={clip(s.champ, keys[at], "jpg")} muted loop playsinline autoplay={!prefersReducedMotion.current} controls={prefersReducedMotion.current} onplaying={() => (playing = true)}>
              <source src={clip(s.champ, keys[at], "webm")} type="video/webm" /><source src={clip(s.champ, keys[at], "mp4")} type="video/mp4" />
            </video>
          {/if}
        </div>
      {/key}
    </div>
    <div class="words">
      {#if combo}<h3>{combo.kind || combo.name}</h3><p>Click the combo to watch it on YouTube with sound.</p>
      {:else if skill}
        <h3>{skill.name}</h3>
        <p>{skill.text}</p>
        {#if skill.cooldown || skill.cost}<p class="soft num">{#if skill.cooldown}Ready again after {spoken(skill.cooldown)} seconds.{/if} {#if skill.cost}Costs {spoken(skill.cost)}.{/if}</p>{/if}
      {/if}
    </div>
  </div>
  <div class="right">
    <section>
      <h3>Abilities</h3>
      <ul>
        {#each s.kit as k, i (i)}
          <li><button type="button" class:on={!combo && at === i} aria-pressed={!combo && at === i} onpointerenter={() => look(i)} onfocus={() => look(i)} onclick={() => { clearTimeout(timer); combo = null; at = i; }}><img src={peel.skillIcon(k, i)} alt="" width="44" height="44" /><strong>{k.name}</strong><span class="soft">{i ? keys[i] : "Passive"}</span></button></li>
        {/each}
      </ul>
    </section>
    {#if s.combos.length}<section><h3>Combos</h3><Combos list={s.combos} champ={s.champ} on={combo} point={look} /></section>
    {:else if s.waiting}<span class="ghost" style:height="96px"></span>{/if}
  </div>
</div>

<style>
  .all { display: grid; grid-template-columns: minmax(0, 1.55fr) minmax(300px, 1fr); gap: var(--s6); align-items: start; }
  .left { position: sticky; top: calc(48px + var(--s5)); min-width: 0; }
  .stage { position: relative; aspect-ratio: 16 / 9; border-radius: 12px; background: var(--panel); overflow: clip; }
  .scene, .scene > * { position: absolute; inset: 0; width: 100%; height: 100%; }
  .scene > * { border: 0; object-fit: cover; }
  .dim { opacity: 0.35; }
  video, iframe { opacity: 0; transition: opacity 260ms; }
  .here, video[controls] { opacity: 1; }
  iframe { pointer-events: none; }
  /* The same height for a long and a short text, or the page would jump. */
  .words { display: grid; gap: var(--s2); align-content: start; min-height: 132px; padding-top: var(--s4); }
  .words p { max-width: 68ch; }
  .right { display: grid; gap: var(--s5); min-width: 0; }
  section { display: grid; gap: var(--s2); }
  ul { display: grid; gap: 2px; margin: 0 calc(var(--s2) * -1); padding: 0; list-style: none; }
  button { display: flex; align-items: center; gap: var(--s3); width: 100%; padding: var(--s1) var(--s3) var(--s1) var(--s2); border-radius: 10px; transition: background-color var(--fast); }
  button:hover { background: var(--panel); }
  .on, .on:hover { background: var(--raised); }
  button img { border-radius: 8px; }
  strong { flex: 1; min-width: 0; font-weight: 650; }
  @media (max-width: 1080px) { .all { gap: var(--s5); grid-template-columns: minmax(0, 1.2fr) minmax(300px, 1fr); } }
</style>
