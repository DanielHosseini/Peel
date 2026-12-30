<script lang="ts">
  // Whose games the start pages show. Only there when more than one account has signed in on this computer.
  import { tick } from "svelte";
  import { cubicOut } from "svelte/easing";
  import { fly } from "./motion";
  import { crest, nameOf, peel } from "./peel.svelte";
  let { pick }: { pick: (id: string) => void } = $props();
  const all = $derived(peel.mine?.accounts ?? []), now = $derived(all.find((a) => a.id === peel.mine?.id));
  /** Pictures that didn't come: Riot's site can get a new one later than League. Then it is the champion you play most. */
  let missing = $state<(number | null)[]>([]);
  let open = $state(false), box = $state<HTMLElement>(), button = $state<HTMLElement>();
  const lines = () => [...(box?.querySelectorAll<HTMLElement>("[role=menuitemradio]") ?? [])];
  async function turn(to: boolean) {
    // The keyboard goes where the eyes are, and back to the button only when it was in the list.
    if (!to && box?.querySelector("[role=menu]")?.contains(document.activeElement)) button?.focus();
    open = to;
    if (to) { missing = []; await tick(); (lines().find((l) => l.ariaChecked === "true") ?? lines()[0])?.focus(); }
  }
  function key(e: KeyboardEvent) {
    if (!open || e.altKey) return;
    const l = lines(), at = l.indexOf(document.activeElement as HTMLElement);
    const to = ({ ArrowDown: at + 1, ArrowUp: at < 0 ? l.length - 1 : at - 1, Home: 0, End: l.length - 1 } as Record<string, number>)[e.key];
    if (to !== undefined) l[(to + l.length) % l.length]?.focus();
    else if (e.key === "Escape") turn(false);
    else return;
    e.preventDefault(); e.stopPropagation();
  }
</script>

<svelte:window onpointerdown={(e) => { if (open && !box?.contains(e.target as Node)) open = false; }} />

{#if all.length > 1 && now}
  <div class="who" role="presentation" bind:this={box} onkeydown={key} onfocusout={(e) => { if (e.relatedTarget && !box?.contains(e.relatedTarget as Node)) open = false; }}>
    <button class="now" bind:this={button} aria-haspopup="menu" aria-expanded={open} aria-label="Account: {nameOf(now)[0]}" title={open ? undefined : "Switch account"} onclick={() => turn(!open)}>
      <span>{nameOf(now)[0]}</span><svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true"><path d="m1.5 3.25 3.5 3.5 3.5-3.5" fill="none" stroke="currentColor" stroke-width="1.5" /></svg>
    </button>
    {#if open}
      <div class="list" role="menu" aria-label="Your accounts" in:fly={{ y: -6, duration: 180, easing: cubicOut }}>
        {#each all as a (a.id)}
          {@const [name, tag] = nameOf(a)}
          <button role="menuitemradio" aria-checked={a.id === now.id} tabindex="-1" onclick={() => { turn(false); if (a.id !== now.id) pick(a.id); }}>
            {#if peel.statics && a.icon !== null && !missing.includes(a.icon)}<img src={peel.avatar(a.icon)} alt="" width="40" height="40" onerror={() => missing.push(a.icon)} />{:else if peel.name(a.champ)}<img src={peel.face(a.champ)} alt="" width="40" height="40" />{:else}<i></i>{/if}
            <span><strong>{name}{#if tag}<em>#{tag}</em>{/if}</strong><span class="soft num">{a.rank || "Unranked"}, {a.games} {a.games === 1 ? "game" : "games"}</span></span>
            {#if a.id === peel.mine?.last && peel.state.phase !== "offline"}<small>Signed in</small>{/if}
            {#if crest(a)}<img class="crest" src={crest(a)} alt="" width="32" height="32" />{/if}
          </button>
        {/each}
      </div>
    {/if}
  </div>
{/if}

<style>
  .who { position: relative; flex: none; }
  .now { display: flex; align-items: center; gap: 6px; height: 40px; max-width: 190px; padding: 0 var(--s3); color: var(--soft); font-size: var(--small); transition: background-color var(--fast), color var(--fast); }
  .now:hover, .now[aria-expanded="true"] { background: var(--raised); color: var(--ink); }
  .now:focus-visible { outline-offset: -2px; }
  .now span { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .now svg { flex: none; }
  .list { position: absolute; top: calc(100% + var(--s1)); right: 0; display: grid; gap: 2px; width: max-content; min-width: 260px; max-width: 380px; max-height: calc(100vh - 56px); padding: var(--s1); overflow-y: auto; border-radius: 12px; background: var(--panel); box-shadow: 0 0 0 1px var(--line), 0 12px 32px var(--bg); }
  .list button { display: grid; grid-template-columns: 40px minmax(0, 1fr) auto 32px; gap: var(--s3); align-items: center; padding: var(--s2); border-radius: 8px; transition: background-color var(--fast); }
  .list button:hover, .list [aria-checked="true"] { background: var(--raised); }
  .list button:focus-visible { outline-offset: -2px; }
  img, i { width: 40px; height: 40px; border-radius: 50%; }
  /* Always at the end, so the emblems stand below each other. */
  .crest { grid-column: 4; width: 32px; height: 32px; border-radius: 0; object-fit: contain; }
  i { background: var(--line); }
  .list button > span { display: grid; min-width: 0; }
  strong { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-weight: 650; }
  em { color: var(--soft); font-style: normal; font-weight: 450; }
  small { color: var(--good); font-size: var(--small); }
  @media (max-width: 1100px) { .now { max-width: 130px; padding-inline: var(--s2); } }
</style>
