<script lang="ts">
  import { slide } from "./motion";
  import { cubicOut } from "svelte/easing";
  import { peel, tiers, guess, type AugmentTip } from "./peel.svelte";
  import Switcher from "./Switcher.svelte";
  let { list, champ }: { list: AugmentTip[]; champ: number } = $props();
  const kinds: [string, string][] = [["silver", "Silver"], ["gold", "Gold"], ["prismatic", "Prismatic"]];
  let kind = $state("silver"), all = $state(false), at = $state<AugmentTip | null>(null);
  // A few cards have no picture yet. They get their first letter instead.
  let bare = $state<Record<string, boolean>>({});
  const rows = $derived((all ? ["S", "A", "B", "C", "D"] : ["S", "A"]).map((g) => ({ g, cards: list.filter((a) => a.rarity === kind && a.grade === g) })));
</script>

<div class="top">
  <h2>Augments for {peel.name(champ)}</h2>
  <Switcher label="Kind of augment" options={kinds} bind:value={() => kind, (v) => { kind = v; at = null; }} />
  <button class="all" aria-expanded={all} onclick={() => (all = !all)}>{all ? "Only the best" : "Show B, C and D"}</button>
</div>
<div class="rows" role="group" onpointerleave={() => (at = null)}>
  {#each rows as r (r.g)}
    <section transition:slide={{ duration: 260, easing: cubicOut }}>
      <b class="t{"SABCD".indexOf(r.g)}" title={tiers[r.g]}>{r.g}</b>
      <ul>
        {#each r.cards as a (a.id)}
          <li class:lit={at?.id === a.id} onpointerenter={() => (at = a)}>{#if bare[a.icon]}<span class="bare" aria-hidden="true">{a.name[0]}</span>{:else}<img src={peel.augmentIcon(a.icon)} alt={r.g === "S" ? "" : a.name} width="32" height="32" loading="lazy" onerror={() => (bare[a.icon] = true)} />{/if}{#if r.g === "S"}<span class="name">{a.name}</span>{/if}</li>
        {:else}<li class="none soft">None</li>{/each}
      </ul>
    </section>
  {/each}
</div>
<p class="soft">{#if at}<strong>{at.name}</strong> {tiers[at.grade]}. {guess(at)}{:else}Point at an augment to see its name.{/if}</p>

<style>
  .top { display: flex; flex-wrap: wrap; align-items: center; gap: var(--s2) var(--s4); }
  button { height: 28px; padding: 0 var(--s3); border-radius: 7px; color: var(--soft); font-size: var(--small); font-weight: 600; transition: background-color var(--fast), color var(--fast); }
  button:hover { color: var(--ink); }
  .all { margin-left: auto; }
  .rows { display: grid; gap: 4px; }
  section { display: grid; grid-template-columns: 44px minmax(0, 1fr); border-radius: 10px; background: var(--panel); overflow: clip; }
  b { display: grid; place-content: center; color: var(--bg); font-size: 1.375rem; font-weight: 800; }
  ul { display: flex; flex-wrap: wrap; align-items: center; min-height: 44px; margin: 0; padding: 4px; list-style: none; }
  li { display: flex; align-items: center; padding: 2px; border-radius: 8px; }
  .name { padding: 0 var(--s3) 0 var(--s1); font-size: var(--small); font-weight: 600; white-space: nowrap; }
  .bare { width: 32px; height: 32px; display: grid; place-content: center; border-radius: 6px; background: var(--line); color: var(--soft); font-weight: 700; }
  li img { border-radius: 6px; }
  .lit { background: var(--line); }
  .none { padding: 0 var(--s2); }
  strong { margin-right: var(--s1); color: var(--ink); font-weight: 650; }
</style>
