<script lang="ts">
  // Everyone in Arena, while loading and in the app also during the game: more than two teams, so no sides. You come first, and whoever queued together stands together.
  // The client doesn't say who is in which team, so nothing here claims to know.
  import { scale } from "$lib/motion";
  import Count from "$lib/Count.svelte";
  import { peel, standing, form, tone, crest, party, only, gold, type Person, type Row } from "$lib/peel.svelte";
  let { people, named = false, live = null }: { people: Person[]; /** with the names of the champions */ named?: boolean; /** how the game goes for everyone, once it runs */ live?: Row[] | null } = $props();
</script>

<ul style:--wide={people.length > 12 ? 6 : 4} aria-label="Everyone in this game">
  {#each people as p, i (p.champ + ":" + i)}
    {@const f = form(p)}
    {@const r = live && only(live.filter((r) => r.champ === p.champ && r.me === p.me))}
    <li class:me={p.me}>
      <img class="art" src={peel.tall(p.champ)} alt={peel.name(p.champ)} />
      <div class="told">
        <strong>{#if crest(p)}<img src={crest(p)} alt={p.rank} title={p.rank} />{/if}<span>{p.name || peel.name(p.champ)}</span></strong>
        <p class="soft">{named && p.name ? `${peel.name(p.champ)}${standing(p) ? `, ${standing(p)}` : ""}` : standing(p)}</p>
        <p class="rate">{#if f}<b class={tone(f)}><Count to={f.rate * 100} delay={24 * i} />%</b><small>{f.few}</small>{:else if p.waiting}<small>Looking up</small>{/if}</p>
        <div class="chips">{#if p.group && !p.me}<b class="party" class:us={p.ours}>{p.ours ? "With you" : party(p, people)}</b>{/if}{#if r}<b>{gold(r.gold)}</b><b class="party">{r.kda.join(" / ")}</b>{:else if !live}{#each p.chips.slice(0, 2) as c (c.text)}<b class:good={c.good === true} class:them={c.good === false} in:scale={{ start: 0.8, duration: 280 }}>{c.text}</b>{/each}{/if}</div>
      </div>
    </li>
  {/each}
</ul>

<style>
  ul { list-style: none; margin: 0; padding: 0; min-height: 100%; display: grid; grid-template-columns: repeat(var(--wide), minmax(0, 1fr)); grid-auto-rows: minmax(9rem, 1fr); gap: 0.15rem; }
  li { position: relative; overflow: clip; background: var(--panel); }
  .art { position: absolute; inset: 0 0 0 auto; width: 46%; height: 100%; object-fit: cover; object-position: 50% 16%; }
  .told { position: absolute; inset: 0; padding: 0.6rem 0.7rem; display: grid; grid-template-columns: minmax(0, 1fr); align-content: center; gap: 0.1rem; background: linear-gradient(to right, var(--panel) 54%, var(--clear) 96%); }
  strong { display: flex; align-items: center; gap: 0.3rem; font-size: 0.95rem; font-weight: 700; }
  strong img { flex: none; width: 1.5rem; height: 1.5rem; margin: -0.2rem 0 -0.2rem -0.15rem; }
  span, .soft { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  p { margin: 0; line-height: 1.25; font-size: 0.8rem; }
  .soft { min-height: 1rem; }
  .rate { display: flex; align-items: baseline; gap: 0.4rem; height: 1.9rem; white-space: nowrap; }
  .rate b { font-size: 1.45rem; font-weight: 750; font-stretch: 112%; letter-spacing: -0.03em; font-variant-numeric: tabular-nums; }
  .rate small { color: var(--soft); font-size: 0.8rem; }
  .good { color: var(--good); } .them { color: var(--them); }
  /* Always two rows high, so that all names stand in line. A third would leave the card. */
  .chips { display: flex; flex-wrap: wrap; align-content: start; gap: 0.2rem; height: 2.8rem; overflow: clip; }
  .chips b { padding: 0 0.4rem; border-radius: 0.3rem; background: var(--raised); font-size: 0.75rem; line-height: 1.3rem; font-weight: 600; white-space: nowrap; }
  .party { color: var(--soft); } .party.us { color: var(--us); }
  @media (max-width: 1100px) { .told { padding-inline: 0.45rem; } .rate { gap: 0.25rem; } .rate b { font-size: 1.3rem; } .rate small { font-size: 0.72rem; } }
  li.me::after { content: ""; position: absolute; inset: 0; border: 0.14rem solid var(--us); border-radius: 0.4rem; }
</style>
