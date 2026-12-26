<script lang="ts">
  import { peel, call, type Combo } from "./peel.svelte";
  /** `point` hears which combo you point at, and `on` is the one that is playing. */
  let { list, champ, small = false, on, point }: { list: Combo[]; champ: number; small?: boolean; on?: Combo | null; point?: (c: Combo) => void } = $props();
  const shown = $derived(small ? list.filter((c) => c.keys.length).slice(0, 1) : list);
  const ability = (k: string) => "QWER".includes(k);
  const icon = (k: string) => (k === "Flash" ? peel.spellIcon(4) : k === "Ignite" ? peel.spellIcon(14) : k === "Tiamat" ? peel.itemIcon(3077) : k === "Ward" ? peel.itemIcon(3340) : ability(k) ? peel.spell(champ, k).icon : "");
  const word = (k: string) => (k === "A" ? "Attack" : ability(k) ? peel.spell(champ, k).name : k);
  const spoken = (c: Combo) => `${c.kind || c.name}${c.keys.length ? `: ${c.keys.map((k) => (k === "A" ? "Attack" : k)).join(", ")}` : ""}. Watch it on YouTube`;
</script>

{#snippet body(c: Combo)}
  <span class="soft">{c.kind || "Video"}</span>
  {#if c.keys.length}
    <span class="keys">{#each c.keys as k, i (i)}<span class="key" title={word(k)}>{#if icon(k)}<img src={icon(k)} alt={k.length > 1 ? k : ""} />{/if}{#if k.length === 1}<b class:bare={!icon(k)}>{k}</b>{/if}</span>{/each}</span>
  {:else}<strong>{c.name}</strong>{/if}
{/snippet}

<ul class:small aria-label="Combos">
  {#each shown as c, i (i)}
    <li onpointerenter={() => point?.(c)}>
      {#if c.video && !small}<button type="button" class:on={on?.video === c.video} onfocus={() => point?.(c)} onclick={() => call("watch", { id: c.video })} title="Watch it on YouTube" aria-label={spoken(c)}>{@render body(c)}</button>
      {:else}<div>{@render body(c)}</div>{/if}
    </li>
  {/each}
</ul>

<style>
  ul { display: flex; flex-wrap: wrap; gap: var(--s2); list-style: none; margin: 0; padding: 0; }
  button, div { display: grid; gap: 0.35em; align-content: start; height: 100%; padding: var(--s2) var(--s3) var(--s3); border-radius: 12px; background: var(--panel); transition: background-color var(--fast), transform var(--fast); }
  button:hover, .on { background: var(--raised); }
  button:active { transform: scale(0.98); }
  strong { font-weight: 650; line-height: 2.2em; }
  .keys { display: flex; flex-wrap: wrap; gap: 0.3em; }
  .key { position: relative; width: 2.2em; height: 2.2em; border-radius: 0.4em; overflow: hidden; background: var(--line); }
  img { width: 100%; height: 100%; }
  b { position: absolute; right: 0; bottom: 0; padding: 0 0.25em; border-radius: 0.3em 0 0; background: var(--solid); font-size: 0.8em; font-weight: 750; line-height: 1.3; }
  .bare { inset: 0; display: grid; place-content: center; background: none; font-size: 1.05em; }
  .small div { padding: 0; background: none; }
</style>
