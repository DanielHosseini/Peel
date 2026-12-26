<script lang="ts">
  // Short games or long ones: bars grow up from even when it wins more, and down when it loses more.
  import { pct, type Sheet } from "$lib/peel.svelte";
  let { list, name }: { list: Sheet["lengths"]; name: string } = $props();
  // The line of 50% sits where both the best and the worst bar fit. Three points fill the height at least, or tiny differences would look big.
  const over = $derived(Math.max(0, ...list.map((l) => l[2] - 0.5))), under = $derived(Math.max(0, ...list.map((l) => 0.5 - l[2]))), scale = $derived(132 / Math.max(0.03, over + under)), zero = $derived(24 + (over >= under ? 132 - under * scale : over * scale));
  const said = ([from, to]: number[]) => (!from ? `Under ${to}` : !to ? `Over ${from}` : `${from} to ${to}`);
  const when = (l: number[]) => (l[0] && l[1] ? `at ${said(l)}` : said(l).toLowerCase());
  const best = $derived(list.reduce((b, l) => (l[2] > b[2] ? l : b))), worst = $derived(list.reduce((b, l) => (l[2] < b[2] ? l : b)));
</script>

<section>
  <h3>Short games or long ones</h3>
  <p class="soft">{best[2] - worst[2] < 0.01 ? `${name} wins about as often early as late.` : `It wins most ${when(best)} minutes and least ${when(worst)}.`}</p>
  <ul>
    {#each list as l, i (l[0])}
      {@const part = (l[2] - 0.5) * scale}
      <li class:best={l === best}>
        <div class="bar" style:--zero="{zero}px">
          <i class:down={part < 0} style:height="{Math.abs(part)}px" style:--i={i}></i>
          <span class="num" style:transform="translateY({part < 0 ? -part + 2 : -part - 22}px)">{pct(l[2])}</span>
        </div>
        <span class="soft num">{said(l)}</span>
      </li>
    {/each}
  </ul>
  <p class="soft unit">Game length in minutes. The line is at 50%.</p>
</section>

<style>
  section { min-width: 0; }
  ul { display: grid; grid-auto-flow: column; grid-auto-columns: minmax(0, 1fr); gap: var(--s2); margin: var(--s4) 0 0; padding: 0; list-style: none; }
  li { display: grid; justify-items: center; gap: var(--s1); text-align: center; }
  .bar { position: relative; width: 100%; height: 180px; }
  .bar::before { content: ""; position: absolute; inset: var(--zero) calc(var(--s2) * -0.5) auto; height: 1px; background: var(--soft); }
  i { position: absolute; left: 50%; bottom: calc(180px - var(--zero)); width: min(36px, 70%); margin-left: calc(min(36px, 70%) / -2); border-radius: 4px 4px 0 0; background: var(--good); opacity: 0.6; transform-origin: bottom; animation: rise 700ms var(--ease) calc(var(--i) * 70ms) backwards; }
  .down { top: calc(var(--zero) + 1px); bottom: auto; border-radius: 0 0 4px 4px; background: var(--them); transform-origin: top; }
  .best i { opacity: 1; }
  @keyframes rise { from { transform: scaleY(0); } }
  .bar span { position: absolute; top: var(--zero); left: 0; right: 0; font-size: var(--small); font-weight: 600; }
  .best .bar span { font-weight: 750; }
  .unit { margin-top: var(--s2); }
</style>
