<script lang="ts" module>
  let mode = $state("solo"), lane = $state("all"), find = $state("");
  // The list as you left it, for when you come back to it.
  let board = $state.raw<Board | null>(null), left = { champ: 0, scroll: 0 };
</script>
<script lang="ts">
  import { onMount } from "svelte";
  import { fade, fly } from "$lib/motion";
  import { cubicOut } from "svelte/easing";
  import { peel, call, pct, share, fits, lanes, type Board, type Placed } from "$lib/peel.svelte";
  import Search from "./Search.svelte";
  import Switcher from "$lib/Switcher.svelte";
  let { show }: { show: (champ: number, spot?: string) => void } = $props();
  let at = $state.raw<Placed | null>(null), art = $state(0), group = $state<HTMLElement>(), page = $state<HTMLElement>();
  const solo = $derived(mode === "solo"), list = $derived(board?.champs);
  async function load(m: string) { const b = (await call<Board>("get_tiers", { mode: m })) ?? { patch: "", champs: [] }; if (m === mode) board = b; }
  $effect(() => { peel.placed; load(mode); });
  // Nothing yet can mean the stats could not be reached, so keep asking while this page is open.
  $effect(() => { if (list?.length) return; const t = setInterval(() => load(mode), 5000); return () => clearInterval(t); });
  const here = $derived((list ?? []).filter((p) => (!solo || (lane === "all" ? p.main : p.role === lane)) && fits(peel.name(p.champ), find)));
  const rows = $derived(["S", "A", "B", "C", "D", " "].map((g) => ({ g, champs: here.filter((p) => p.grade === g) })).filter((r) => r.champs.length));
  /** Place in the whole list, so searching does not change it. */
  const nth = $derived(new Map(list?.map((p, i) => [p, i + 1])));
  /** The champion at the top of the page: the one you point at, or else the best one. */
  const top = $derived(here.find((p) => p.champ === at?.champ && p.role === at.role) ?? here[0]);
  function open(p: Placed) { at = p; art = p.champ; left.champ = p.champ; show(p.champ, solo ? p.role : mode); }
  onMount(() => { const p = here.find((p) => p.champ === left.champ); if (p) { at = p; art = p.champ; } if (page) page.scrollTop = left.scroll; });
  // Its picture waits until you stay on a champion, or crossing the page would load dozens of them.
  $effect(() => { const c = top?.champ ?? 0; if (!art) { art = c; return; } const t = setTimeout(() => (art = c), 120); return () => clearTimeout(t); });
  function key(e: KeyboardEvent) {
    if (e.key === "Enter" && top) { e.preventDefault(); open(top); return; }
    const step = { ArrowRight: 1, ArrowLeft: -1 }[e.key];
    if (!step || !top) return;
    e.preventDefault();
    // The page shows them row by row, which is not always the order of the list.
    const all = rows.flatMap((r) => r.champs), i = Math.min(all.length - 1, Math.max(0, all.indexOf(top) + (at ? step : 0)));
    at = all[i];
    group?.querySelectorAll("li")[i]?.scrollIntoView({ block: "nearest" });
  }
</script>

<section class="page" bind:this={page} onscroll={() => (left.scroll = page?.scrollTop ?? 0)}>
  <div class="in" in:fly={{ y: 16, duration: 320, easing: cubicOut }}>
    <div class="bar">
      <h2>Tier list{#if board?.patch}<span class="soft">Patch {board.patch}</span>{/if}</h2>
      <!-- Only ranked has lanes. The filter keeps its place, so nothing beside it moves. -->
      <div class:away={!solo}><Switcher label="Lane" options={[["all", "All"], ...Object.entries(lanes)]} bind:value={lane} /></div>
      <Switcher label="Mode" options={[["solo", "Ranked Solo/Duo"], ["aram", "ARAM"], ["mayhem", "ARAM Mayhem"]]} bind:value={() => mode, (v) => { mode = v; board = null; at = null; }} />
      <Search bind:value={find} go={() => { if (find && top) open(top); }} />
    </div>
    {#if !list?.length || !peel.statics}
      <span class="ghost" style:height="96px"></span>
      <div class="ghosts">{#each { length: 54 } as _, i (i)}<span class="ghost"></span>{/each}</div>
      {#if list && peel.state.noStats}<p class="soft">Can’t load the tier list right now. Peel keeps trying.</p>{/if}
    {:else if !top}<p class="soft none">{find ? `No champion called “${find}” ${lane === "all" || !solo ? "in this list" : "in this lane"}.` : "Nothing in this lane."}</p>
    {:else}
      <div class="top">
        <div class="card">
          {#key art}{#if art}<img class="art" src={peel.splash(art)} alt="" in:fade={{ duration: 260 }} />{/if}{/key}
          <div class="who"><strong>{peel.name(top.champ)}</strong><span class="soft">{solo ? lanes[top.role] : `Number ${nth.get(top)} of ${list.length}`}</span></div>
          {#if top.rate}
            <dl class="facts num">
              <div><dd>{pct(top.rate)}</dd><dt>Won</dt></div>
              {#if top.games}<div><dd>{top.games.toLocaleString("en")}</dd><dt>Games</dt></div>{/if}
              {#if top.picked}<div><dd>{solo ? share(top.picked) : pct(top.picked)}</dd><dt>Picked</dt></div>{/if}
              {#if solo}<div><dd>{share(top.banned)}</dd><dt>Banned</dt></div>{/if}
            </dl>
          {/if}
        </div>
      </div>
      <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions (the arrow keys and Enter do what pointing and clicking do) -->
      <div bind:this={group} class="rows" role="group" tabindex="0" aria-label="Champions by tier. Use the arrow keys to go through them, and Enter to open one." onkeydown={key} onpointerleave={() => (at = null)}>
        {#each rows as r (r.g)}
          <div class="row" class:flat={r.g === " "}>
            {#if r.g !== " "}<b class="t{"SABCD".indexOf(r.g)}">{r.g}</b>{/if}
            <ul>
              {#each r.champs as p (p.champ + p.role)}
                <li class:lit={!!at && top === p} onpointerenter={() => (at = p)}><button type="button" tabindex="-1" onclick={() => open(p)}><img src={peel.face(p.champ)} alt={peel.name(p.champ)} width="48" height="48" loading="lazy" /><span class="soft num">{p.rate ? pct(p.rate) : nth.get(p)}</span></button></li>
              {/each}
            </ul>
          </div>
        {/each}
      </div>
    {/if}
  </div>
</section>

<style>
  .page { grid-row: 2 / 4; min-height: 0; overflow-y: auto; scrollbar-gutter: stable; }
  .in { padding: 0 var(--gutter) var(--s5); }
  .bar { display: flex; flex-wrap: wrap; align-items: center; gap: var(--s2) var(--s3); padding: var(--s4) 0 var(--s2); }
  .bar h2 { margin-right: auto; }
  .away { visibility: hidden; }
  /* Stays in view, or pointing at a champion further down would seem to do nothing. */
  .top { position: sticky; top: 0; z-index: 1; padding: var(--s2) 0; background: var(--bg); }
  .card { position: relative; display: flex; align-items: center; gap: var(--s6); height: 96px; padding: 0 var(--s5); border-radius: 12px; background: var(--panel); overflow: clip; }
  .art { position: absolute; inset: 0 0 0 auto; width: 46%; height: 100%; object-fit: cover; object-position: 50% 18%; mask-image: linear-gradient(90deg, transparent, black 55%); view-transition-name: champ-art; }
  .who { position: relative; display: grid; width: 220px; }
  strong { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 1.75rem; font-weight: 700; font-stretch: 112%; letter-spacing: -0.02em; line-height: 1.2; view-transition-name: champ-name; }
  .facts { position: relative; flex-wrap: nowrap; gap: var(--s5); }
  .facts dd { font-size: var(--title); }
  .rows { border-radius: 12px; }
  .row { display: grid; grid-template-columns: 36px minmax(0, 1fr); gap: var(--s4); padding: var(--s3) 0; }
  .row + .row { border-top: 1px solid var(--line); }
  /* The letter stays beside its champions while a long tier goes by. */
  b { position: sticky; top: 124px; display: grid; place-content: center; align-self: start; width: 36px; height: 48px; border-radius: 8px; color: var(--bg); font-size: 1.375rem; font-weight: 800; }
  ul, .ghosts { display: grid; grid-template-columns: repeat(auto-fill, minmax(52px, 1fr)); gap: var(--s2) var(--s1); margin: 0; padding: 0; list-style: none; }
  li button { display: grid; justify-items: center; gap: 2px; width: 100%; }
  li button:active img { transform: scale(1.02); }
  li img { border-radius: 8px; background: var(--line); transition: transform var(--fast) var(--ease); }
  .lit img { transform: scale(1.1); box-shadow: 0 0 0 2px var(--ink); }
  .lit .soft { color: var(--ink); }
  .flat { grid-template-columns: minmax(0, 1fr); }
  .ghosts { margin-top: var(--s4); }
  .ghosts .ghost { height: 48px; border-radius: 8px; }
  .none { padding: var(--s3) 0; }
</style>
