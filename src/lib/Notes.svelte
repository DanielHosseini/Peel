<script lang="ts">
  // What went well, or what to work on. Each with the numbers behind it.
  import { peel, type Note } from "./peel.svelte";
  let { list, good = false }: { list: Note[]; good?: boolean } = $props();
</script>

<ul>
  {#each list as n (n.head)}
    <li><svg class:good width="18" height="18" viewBox="0 0 18 18" aria-hidden="true"><path d={good ? "m4 9.5 3.4 3.5L14 5.5" : "M9 14.5v-11M4.5 8 9 3.5 13.5 8"} fill="none" stroke="currentColor" stroke-width="2.25" stroke-linecap="round" stroke-linejoin="round" /></svg><div><strong>{peel.say(n.head)}</strong><p class="soft">{peel.say(n.why)}</p></div></li>
  {/each}
</ul>

<style>
  ul { display: grid; gap: var(--s3); margin: 0; padding: 0; list-style: none; }
  li { display: grid; grid-template-columns: 18px minmax(0, 1fr); gap: var(--s3); }
  svg { margin-top: 1px; color: var(--tier-c); }
  .good { color: var(--good); }
  strong { font-weight: 650; }
  p { max-width: 60ch; }
</style>
