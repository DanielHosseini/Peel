<script lang="ts">
  // What most players take and buy, in the order they do it.
  import { fly, scale } from "$lib/motion";
  import { cubicOut } from "svelte/easing";
  import { peel, pct, spellNames, type Sheet } from "$lib/peel.svelte";
  import Tiers from "$lib/Tiers.svelte";
  let { sheet: s }: { sheet: Sheet } = $props();
  const p = $derived(s.plan), mayhem = $derived(s.spot === "mayhem"), perks = $derived(p?.runes?.page.perks ?? []);
  /** Two potions are one picture with a 2. */
  const start = $derived([...new Set(p?.start)].map((i) => ({ i, n: p!.start.filter((x) => x === i).length })));
  const levels = $derived([...(p?.skills ?? "")]), order = $derived(p?.order?.max ?? []);
</script>

{#snippet rune(r: number, i: number, first = false)}
  <li class:first in:fly={{ x: -10, delay: 60 * i, duration: 360, easing: cubicOut }}><img src={peel.runeIcon(r)} alt="" width={first ? 64 : 40} height={first ? 64 : 40} /><span>{peel.rune(r)}</span></li>
{/snippet}

{#if p}
  <div class="all" class:mayhem>
    {#if !mayhem}
      <section>
        <h3>Runes</h3>
        {#if p.runes}
          <p class="soft num">This page won {pct(p.runes.wins / p.runes.games)} of {p.runes.games.toLocaleString("en")} games.</p>
          <div class="trees">
            <ol>{@render rune(perks[0], 0, true)}{#each perks.slice(1, 4) as r, i (r)}{@render rune(r, i + 1)}{/each}</ol>
            <ol class="second">{#each perks.slice(4, 6) as r, i (r)}{@render rune(r, i + 3)}{/each}
              <li class="small">{#each perks.slice(6) as r, i (i)}<img src={peel.runeIcon(r)} alt={peel.rune(r)} title={peel.rune(r)} width="24" height="24" />{/each}</li></ol>
          </div>
        {:else}<p class="soft">There aren’t enough games here to pick one rune page.</p>{/if}
      </section>
    {/if}
    <div class="main">
      <section>
        <h3>Items, in the order you buy them</h3>
        {#if mayhem}<p class="soft">This is what people buy in normal ARAM, because Peel has no item stats for Mayhem.</p>
        {:else if p.styles.length === 2}<p class="soft num">It wins {pct(p.styles[0][1])} as {p.styles[0][0]} and {pct(p.styles[1][1])} as {p.styles[1][0]}.</p>{/if}
        <ol class="path">
          {#each p.items as b, i (b)}<li in:scale={{ start: 0.7, delay: 90 * i, duration: 360, easing: cubicOut }}><img src={peel.itemIcon(b)} alt="" width="56" height="56" /><span>{peel.item(b)}</span></li>{/each}
        </ol>
      </section>
      <div class="row">
        {#if start.length}<section><h3>Start with</h3><ul>{#each start as x (x.i)}<li class="pic"><img src={peel.itemIcon(x.i)} alt={peel.item(x.i)} title={peel.item(x.i)} width="40" height="40" />{#if x.n > 1}<small class="num">{x.n}</small>{/if}</li>{/each}</ul></section>{/if}
        {#if p.spells.every((x) => spellNames[x]) && p.spells.length}<section><h3>Spells</h3><ul>{#each p.spells as x (x)}<li class="pic"><img src={peel.spellIcon(x)} alt={spellNames[x][0]} title={spellNames[x][0]} width="40" height="40" /></li>{/each}</ul></section>{/if}
        {#if p.more.length}<section><h3>Also bought</h3><ul>{#each p.more as i (i)}<li class="pic"><img src={peel.itemIcon(i)} alt={peel.item(i)} title={peel.item(i)} width="40" height="40" /></li>{/each}</ul></section>{/if}
      </div>
      {#if levels.length >= 9 && order.length}
        <section>
          <h3>Max {order[0]} first, then {order.slice(1).join(", then ")}</h3>
          <div class="skills" style:--n={levels.length} role="img" aria-label="What to level from 1 to {levels.length}: {levels.join(", ")}">
            {#each "QWER" as k (k)}
              <img src={peel.spell(s.champ, k).icon} alt="" title={peel.spell(s.champ, k).name} width="28" height="28" />
              {#each levels as l, i (i)}<span class:top={k === order[0]}>{#if l === k}<i class="num" style:--i={i}>{i + 1}</i>{/if}</span>{/each}
            {/each}
          </div>
        </section>
      {/if}
    </div>
  </div>
{:else if s.waiting}
  <div class="all"><span class="ghost" style:height="320px"></span><span class="ghost" style:height="320px"></span></div>
{:else}<p class="soft">Can’t load the build right now. Peel keeps trying.</p>{/if}
{#if s.augments.length}<div class="cards"><Tiers list={s.augments} champ={s.champ} /></div>{/if}

<style>
  .all { display: grid; grid-template-columns: minmax(300px, 380px) minmax(0, 1fr); gap: var(--s6); }
  .mayhem { grid-template-columns: minmax(0, 1fr); }
  .main { display: grid; gap: var(--s5); align-content: start; min-width: 0; }
  .cards { display: grid; gap: var(--s3); margin-top: var(--s6); }
  section { min-width: 0; }
  h3 { margin-bottom: var(--s1); }
  ol, ul { margin: 0; padding: 0; list-style: none; }
  .trees { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: var(--s4); margin-top: var(--s4); }
  .trees ol { position: relative; display: grid; gap: var(--s3); align-content: start; }
  .trees .second { padding-top: 76px; }
  .trees li { position: relative; display: grid; grid-template-columns: 64px minmax(0, 1fr); gap: var(--s2); align-items: center; font-size: var(--small); font-weight: 600; line-height: 1.25; }
  .trees .second li { grid-template-columns: 40px minmax(0, 1fr); }
  .trees li img { justify-self: center; border-radius: 50%; background: var(--panel); }
  .trees .first { font-size: 1.0625rem; font-weight: 650; }
  /* One thread runs through each tree. */
  .trees ol::before { content: ""; position: absolute; left: 31px; top: 32px; bottom: 20px; width: 2px; background: var(--line); transform-origin: top; animation: grow 700ms var(--ease) backwards; }
  .trees .second::before { left: 19px; top: 96px; }
  @keyframes grow { from { transform: scaleY(0); } }
  .trees .second .small { display: flex; gap: var(--s1); padding-left: var(--s2); }
  .path { position: relative; display: grid; grid-template-columns: repeat(6, minmax(0, 1fr)); gap: var(--s2); margin-top: var(--s3); }
  .path::before { content: ""; position: absolute; top: 27px; left: 8.33%; right: 8.33%; height: 2px; background: var(--line); transform-origin: left; animation: run 800ms var(--ease) backwards; }
  @keyframes run { from { transform: scaleX(0); } }
  .path li { position: relative; display: grid; justify-items: center; align-content: start; gap: var(--s2); font-size: var(--small); line-height: 1.25; text-align: center; }
  .path img { border-radius: 8px; box-shadow: 0 0 0 4px var(--bg); }
  .row { display: flex; flex-wrap: wrap; gap: var(--s4) var(--s6); }
  .row ul { display: flex; gap: var(--s2); margin-top: var(--s2); }
  .pic { position: relative; }
  .pic small { position: absolute; right: 0; bottom: 0; padding: 0 var(--s1); border-radius: 6px 0 8px; background: var(--solid); font-weight: 700; }
  .row img { border-radius: 8px; }
  .skills { display: grid; grid-template-columns: 28px repeat(var(--n), minmax(0, 1fr)); gap: var(--s1); margin-top: var(--s3); }
  .skills img { margin-right: var(--s1); border-radius: 6px; }
  .skills span { height: 28px; border-radius: 5px; background: var(--panel); }
  .skills i { display: grid; place-content: center; height: 100%; border-radius: 5px; background: var(--line); font-size: var(--small); font-style: normal; font-weight: 650; animation: pop 320ms var(--ease) calc(var(--i) * 28ms) backwards; }
  .skills .top i { background: var(--us); color: var(--bg); }
  @keyframes pop { from { transform: scale(0.4); opacity: 0; } }
  @media (max-width: 1080px) { .all { gap: var(--s5); grid-template-columns: 300px minmax(0, 1fr); } .mayhem { grid-template-columns: minmax(0, 1fr); } }
</style>
