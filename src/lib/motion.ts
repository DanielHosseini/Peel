// Svelte's own movements, skipped when Windows is set to show no animations.
import * as t from "svelte/transition";
import * as a from "svelte/animate";
import { tick } from "svelte";
import { prefersReducedMotion } from "svelte/motion";
const calm = <P extends object>(move: (n: Element, p?: P) => t.TransitionConfig) => (n: Element, p?: P) => (prefersReducedMotion.current ? { duration: 0 } : move(n, p));
export const fly = calm(t.fly), fade = calm(t.fade), scale = calm(t.scale), slide = calm(t.slide);
/** Changes the page while pictures with the same `view-transition-name` slide from their old place to the new one. */
export function morph(change: () => void) {
  if (prefersReducedMotion.current || !document.startViewTransition || document.hidden) return change();
  // Another change right after this one skips the rest of it, and that is fine.
  document.startViewTransition(async () => { change(); await tick(); }).ready.catch(() => {});
}
/** Slides to its new place when a list changes. */
export const flip: typeof a.flip = (n, r, p) => (prefersReducedMotion.current ? { duration: 0 } : a.flip(n, r, p));
