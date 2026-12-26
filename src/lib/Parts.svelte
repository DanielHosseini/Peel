<script lang="ts">
  // Your part of what the team did. The line in the middle is an even share.
  import { partNames } from "./peel.svelte";
  let { parts }: { parts: number[] } = $props();
  // Vision is only counted on Summoner's Rift.
  const rows = $derived(parts.map((p, i) => ({ name: partNames[i], by: p - 1, bad: partNames[i] === "Deaths" && p > 1 })).filter((_, i) => i < 6 || parts[i] > 0));
</script>

<ul>
  {#each rows as r (r.name)}
    <li>
      <span>{r.name}</span>
      <span class="track" aria-hidden="true"><i class:bad={r.bad} class:less={r.by < 0} style:transform="scaleX({Math.min(1, Math.abs(r.by))})"></i></span>
      <span class="num">{Math.abs(r.by) < 0.005 ? "Even" : `${r.by > 0 ? "+" : "−"}${Math.round(Math.abs(r.by) * 100)}%`}</span>
    </li>
  {/each}
</ul>
<p class="soft">Compared with an even share of your team’s total.</p>

<style>
  ul { display: grid; gap: var(--s2); margin: 0 0 var(--s2); padding: 0; list-style: none; font-size: var(--small); }
  li { display: grid; grid-template-columns: 6.6rem minmax(0, 1fr) 3rem; gap: var(--s2); align-items: center; }
  .num { text-align: right; font-weight: 650; }
  .track { position: relative; height: 14px; border-radius: 4px; background: linear-gradient(var(--soft), var(--soft)) center / 1px 100% no-repeat, var(--raised); }
  i { position: absolute; inset: 2px 0 2px calc(50% + 1px); border-radius: 0 4px 4px 0; background: var(--us); transform-origin: left; }
  .less { inset: 2px calc(50% + 1px) 2px 0; border-radius: 4px 0 0 4px; transform-origin: right; }
  .bad { background: var(--them); }
</style>
