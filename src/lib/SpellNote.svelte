<script lang="ts">
  // Peel has just switched your summoner spells. Shown for ten seconds in the app and over League's own window, right of its spell buttons.
  // The menu that opens above those buttons has to stay free, as that is where you change them.
  import { fade, fly } from "./motion";
  import { cubicOut } from "svelte/easing";
  import { peel, spellNames, type SpellNote } from "./peel.svelte";
  let { note }: { note: SpellNote } = $props();
  const names = $derived(note.spells.map((s) => spellNames[s]?.[0]).filter(Boolean));
  const said = $derived(note.moved ? `Peel moved Flash to the ${note.spells[0] === 4 ? "left" : "right"}` : `Peel set ${names.join(" and ")}`);
</script>

<div class="spell-note" in:fly={{ y: 10, duration: 320, easing: cubicOut }} out:fade={{ duration: 200 }}>
  {#each note.spells.filter((s) => spellNames[s]) as s (s)}<img src={peel.spellIcon(s)} alt="" />{/each}
  <p><strong>{said}</strong><span>Want others? Pick them in League and they’ll stay.</span></p>
</div>

<style>
  .spell-note { display: flex; align-items: center; gap: 0.4em; padding: 0.55em 0.9em 0.55em 0.55em; border-radius: 0.7em; background: var(--solid); box-shadow: 0 0 0 0.15em var(--us); color: var(--soft); line-height: 1.25; }
  img { flex: none; width: 2.7em; height: 2.7em; border-radius: 0.4em; }
  p { margin: 0 0 0 0.4em; }
  strong { color: var(--ink); font-size: 1.1em; font-weight: 700; white-space: nowrap; }
  /* Only the line above says how wide it gets. */
  span { display: block; contain: inline-size; text-wrap: balance; }
</style>
