<script lang="ts">
  // How well it does: over the last patches, in short and long games, and next to everyone else.
  import { peel, lanes, type Sheet } from "$lib/peel.svelte";
  import Crowd from "./Crowd.svelte";
  import Lengths from "./Lengths.svelte";
  import Trend from "./Trend.svelte";
  let { sheet: s, show }: { sheet: Sheet; show: (champ: number, spot?: string) => void } = $props();
</script>

{#if s.trend.length > 1}
  <div class="two"><Trend list={s.trend} />{#if s.lengths.length > 2}<Lengths list={s.lengths} name={peel.name(s.champ)} />{/if}</div>
{:else if s.waiting && lanes[s.spot]}<div class="two"><span class="ghost" style:height="280px"></span><span class="ghost" style:height="280px"></span></div>
{:else if s.failed}<p class="soft gone">Can’t load the win rate by patch right now. Peel keeps trying.</p>{/if}
<Crowd champ={s.champ} spot={s.spot} {show} />

<style>
  .gone { margin-bottom: var(--s5); }
  .two { display: grid; grid-template-columns: minmax(0, 1.6fr) minmax(0, 1fr); gap: var(--s6); margin-bottom: var(--s6); }
</style>
