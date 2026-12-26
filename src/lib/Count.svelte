<script lang="ts">
  // A number that counts up to its value, and on to the next one when it changes.
  import { Tween, prefersReducedMotion } from "svelte/motion";
  import { cubicOut } from "svelte/easing";
  let { to, delay = 0, say = (x) => `${Math.round(x)}` }: { to: number; delay?: number; say?: (x: number) => string } = $props();
  const now = new Tween(0, { duration: 900, easing: cubicOut });
  $effect(() => { now.set(to, prefersReducedMotion.current ? { duration: 0 } : { delay }); });
</script>
{say(now.current)}
