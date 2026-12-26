<script lang="ts">
  import { slide } from "./motion";
  import { cubicOut } from "svelte/easing";
  import { peel } from "./peel.svelte";
  /** `text` is there for a moment after it comes back. After that the picture is enough. */
  let { item, text = true }: { item: number; text?: boolean } = $props();
</script>

<p><img src={peel.itemIcon(item)} alt={text ? "" : "Trinket ready"} />{#if text}<span transition:slide={{ axis: "x", duration: 280, easing: cubicOut }}>{item === 3364 ? "Sweeper" : "Ward"} <b>ready</b></span>{/if}</p>

<style>
  p { display: flex; align-items: center; width: max-content; margin: 0; padding: 0.3em; border-radius: 0.6em; background: var(--scrim); font-weight: 600; line-height: 1.2; }
  img { width: 1.7em; height: 1.7em; border-radius: 0.35em; }
  span { padding: 0 0.5em 0 0.55em; color: var(--ink); font-size: 1em; white-space: nowrap; }
  b { color: var(--good); font-weight: 700; }
</style>
