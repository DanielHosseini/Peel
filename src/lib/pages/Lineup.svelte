<script lang="ts">
  // What My champions shows before there are any: the stage they will stand on.
  import { fly } from "$lib/motion";
  import { cubicOut } from "svelte/easing";
  import { peel } from "$lib/peel.svelte";
  let { title, line, busy = false }: { title: string; line: string; busy?: boolean } = $props();
  const cast = [103, 157, 222, 64, 99, 412, 254];
</script>

<section>
  {#if peel.statics}
    <div class="stage" class:busy aria-hidden="true">
      {#each cast as c, i (c)}<div class="slice" style:--i={i} in:fly={{ y: 60, duration: 700, delay: 60 * i, easing: cubicOut }}><img src={peel.tall(c)} alt="" /></div>{/each}
    </div>
  {/if}
  <div class="say">
    <h2 class="big">{title}</h2>
    <p role="status">{line}</p>
  </div>
</section>

<style>
  section { position: relative; grid-row: 2 / 4; display: grid; align-items: end; min-height: 0; overflow: clip; }
  .stage { position: absolute; inset: 0 -40px; display: flex; gap: var(--s2); }
  /* The slant is one shape for all, so the gaps between them run in parallel. */
  .slice { flex: 1; min-width: 0; margin-inline: -16px; clip-path: polygon(44px 0, 100% 0, calc(100% - 44px) 100%, 0 100%); }
  .slice img { width: 100%; height: 100%; object-fit: cover; object-position: 50% 20%; opacity: 0.6; transition: opacity 420ms var(--ease); }
  .slice:hover img { opacity: 1; }
  /* While your games are read, a light walks along the line. */
  .busy img { filter: grayscale(1); opacity: 0.4; animation: walk 4.2s ease-in-out calc(var(--i) * 0.6s) infinite; }
  @keyframes walk { 0%, 30%, 100% { filter: grayscale(1); opacity: 0.4; } 12% { filter: none; opacity: 0.95; } }
  .say { position: relative; display: grid; gap: var(--s2); padding: 200px var(--gutter) var(--s6); background: linear-gradient(var(--clear), var(--bg) 72%); pointer-events: none; }
  h2 { line-height: 1.05; }
  p { max-width: 60ch; color: var(--soft); font-size: 1rem; }
  @media (prefers-reduced-motion: reduce) { .busy img { animation: none; } }
</style>
