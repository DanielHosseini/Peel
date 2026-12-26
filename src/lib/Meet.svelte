<script lang="ts">
  // The loading screen over the game: a card for everyone, your team facing theirs. It covers League's own cards, so it shows what those show too.
  // Each mode shows what counts there: lanes on the Rift, and elsewhere how well someone knows their champion below their rank. Arena has no two sides, so it has its own look.
  import { fly, scale } from "$lib/motion";
  import { backOut, cubicOut } from "svelte/easing";
  import Count from "$lib/Count.svelte";
  import Field from "$lib/Field.svelte";
  import Side from "$lib/Side.svelte";
  import { peel, keyName, onWindows, standing, form, tone, crest, party, lanes, mastery, spellNames, type Lobby } from "$lib/peel.svelte";
  let { lobby, away = false }: { lobby: Lobby; away?: boolean } = $props();
  const looking = $derived(lobby.people.some((p) => p.waiting > 0));
  const sides = $derived([true, false].map((ours) => lobby.people.filter((p) => p.ours === ours)));
  /** How many cards stand on each side, as the panel is only as wide as they need. Arena's grid takes the room of a full game. */
  const count = $derived(peel.state.mode === "arena" ? [5, 5] : sides.map((s) => s.length));
</script>

<section class="meet" class:away style:--ours={count[0]} style:--theirs={count[1]} in:fly={{ y: 24, duration: 420, easing: cubicOut }}>
  {#if peel.state.mode === "arena"}<div class="field"><Field people={lobby.people} /></div>
  {:else}{#each sides as side, s (s)}
    {#if s && side.length && sides[0].length}<b class="vs" in:scale={{ start: 1.8, duration: 520, delay: 380, easing: cubicOut }}>VS</b>{/if}
    <ul>
      {#each side as p, i (i)}
        {@const f = form(p)}
        {@const before = i > 0 && !!p.group && side[i - 1].group === p.group}
        {@const wait = 90 * (s ? i : side.length - 1 - i)}
        <li class:me={p.me} in:fly={{ x: s ? 90 : -90, duration: 620, delay: wait, easing: cubicOut }}>
          <img class="art" src={peel.tall(p.champ)} alt={peel.name(p.champ)} />
          {#if p.group}<span class="party" class:before>{before ? "" : party(p, lobby.people)}</span>{/if}
          <div class="told">
            <strong class="who">{#if lanes[p.role]}<i role="img" aria-label={lanes[p.role]} style:--lane="url(/lanes/{p.role.toLowerCase()}.svg)"></i>{/if}<span>{p.name || peel.name(p.champ)}</span></strong>
            <div class="rank">{#if crest(p)}<span class="crest" style:--crest="url({crest(p)})" style:--wait="{wait}ms" in:scale={{ start: 0.2, duration: 620, delay: wait + 200, easing: backOut }}><img src={crest(p)} alt="" /></span>{/if}<span>{standing(p)}{#if !peel.rift && p.points !== null}<small>{mastery(p.points)} mastery</small>{/if}</span></div>
            <div class="rate">{#if f}<b class={tone(f)}><Count to={f.rate * 100} delay={wait} />%</b><small>{f.few}</small>{:else if p.waiting}<small>Looking up</small>{/if}</div>
            <div class="kit">
              {#each p.spells.filter((x) => spellNames[x]) as x (x)}<img src={peel.spellIcon(x)} alt={spellNames[x][0]} />{/each}
              {#each p.runes.filter((x) => peel.rune(x)) as x (x)}<img class="rune" src={peel.runeIcon(x)} alt={peel.rune(x)} in:scale={{ start: 0.6, duration: 320 }} />{/each}
            </div>
            <div class="chips">{#each p.chips as c, n (c.text)}<b class:good={c.good === true} class:them={c.good === false} in:scale={{ start: 0.8, duration: 280, delay: 90 * n }}>{c.text}</b>{/each}</div>
          </div>
        </li>
      {/each}
    </ul>
  {/each}
    {#each lobby.teams as t (t.ours)}<div class="sum" class:right={!t.ours}><Side side={t} /></div>{/each}
  {/if}
  <div class="lines">
    {#each lobby.lines as l (l.head)}<p in:fly={{ y: 12, duration: 320, easing: cubicOut }}><img src={peel.face(l.champ)} alt="" /><strong>{l.head}</strong><span>{l.why}</span></p>{:else}<p class="none"><span>{looking ? "Looking everyone up" : "Nothing stands out, so it looks like an even game."}</span></p>{/each}
    <p class="key"><!-- On a Mac nobody has seen yet that Space works, but the shortcut does not depend on that. --><span>{#each onWindows ? ["Space"] : peel.settings.shortcut.split("+") as k (k)}<kbd>{keyName(k)}</kbd>{" "}{/each}hides this</span></p>
  </div>
</section>

<style>
  /* A card is never wider than its picture, or one against one would show two foreheads: at 13.75rem the picture is as wide as the card and shows its upper 60%. */
  .meet { --room: min(94vw, 160vh); --vs: 5rem; --card: min(13.75rem, (var(--room) - var(--vs)) / (var(--ours) + var(--theirs))); position: fixed; left: 50vw; top: 50vh; translate: -50% -50%; width: max-content; display: grid; grid-template-columns: calc(var(--ours) * var(--card)) var(--vs) calc(var(--theirs) * var(--card)); border-radius: 0.8rem; background: var(--bg); overflow: clip; box-shadow: 0 0 0 100vmax var(--scrim); transition: opacity var(--fast), visibility var(--fast); }
  .away { opacity: 0; visibility: hidden; }
  ul { list-style: none; margin: 0; padding: 0; display: grid; grid-auto-flow: column; grid-auto-columns: minmax(0, 1fr); gap: 0.15rem; }
  li { position: relative; height: 25rem; overflow: clip; }
  .art { width: 100%; height: 60%; object-fit: cover; object-position: 50% 0; }
  .told { position: absolute; inset: 0; padding: 0 0.6rem 0.7rem; display: flex; flex-direction: column; justify-content: flex-end; background: linear-gradient(to top, var(--bg) 46%, var(--clear) 72%); }
  .told > * { flex: none; }
  .who { display: flex; align-items: center; gap: 0.35rem; font-size: 1rem; font-weight: 700; }
  .who span { min-width: 0; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  /* League's own lane icon, in our colour. */
  .who i { flex: none; width: 1.2rem; height: 1.2rem; background: var(--ink); -webkit-mask: var(--lane) center / contain no-repeat; mask: var(--lane) center / contain no-repeat; }
  .field { grid-column: 1 / -1; }
  .rank { display: flex; align-items: center; gap: 0.35rem; height: 2.6rem; font-size: 0.9rem; font-weight: 600; line-height: 1.2; white-space: nowrap; }
  .rank small { display: block; color: var(--soft); font-size: 0.78rem; font-weight: 450; }
  .sum { min-width: 0; padding: 0.8rem 1rem 0.3rem; } .sum.right { grid-column: 3; }
  .crest { flex: none; position: relative; width: 2.6rem; height: 2.6rem; margin-left: -0.15rem; -webkit-mask: var(--crest) center / 100% 100% no-repeat; mask: var(--crest) center / 100% 100% no-repeat; }
  .crest img { width: 100%; height: 100%; }
  /* Light passes over the emblem now and then, cut to its shape. */
  .crest::after { content: ""; position: absolute; inset: 0; background: linear-gradient(105deg, var(--clear) 40%, var(--ink) 50%, var(--clear) 60%) 100% 0 / 100% 100% no-repeat; opacity: 0.55; transform: translateX(-100%); }
  @media (prefers-reduced-motion: no-preference) { .crest::after { animation: sheen 4.5s calc(900ms + var(--wait)) var(--ease) infinite; } }
  @keyframes sheen { 0% { transform: translateX(-100%); } 32%, 100% { transform: translateX(100%); } }
  .rate { display: flex; align-items: baseline; gap: 0.4rem; height: 2rem; white-space: nowrap; }
  .rate b { font-size: 1.6rem; font-weight: 750; font-stretch: 112%; letter-spacing: -0.03em; line-height: 1.25; font-variant-numeric: tabular-nums; }
  .rate small { color: var(--soft); font-size: 0.8rem; }
  .good { color: var(--good); } .them { color: var(--them); }
  .kit { display: flex; gap: 0.25rem; height: 1.5rem; margin: 0.25rem 0 0.5rem; }
  .kit img { width: 1.5rem; height: 1.5rem; border-radius: 0.3rem; }
  .kit .rune { border-radius: 50%; background: var(--raised); }
  .chips { display: flex; flex-wrap: wrap; align-content: start; gap: 0.25rem; height: 4.5rem; }
  .chips b { padding: 0 0.4rem; border-radius: 0.3rem; background: var(--raised); font-size: 0.78rem; line-height: 1.33rem; font-weight: 600; white-space: nowrap; }
  .party { position: absolute; z-index: 1; inset: 0 -0.15rem auto 0; height: 1.6rem; padding: 0 0.6rem; background: var(--solid); font-size: 0.8rem; font-weight: 650; line-height: 1.6rem; }
  /* Only your own card is marked. */
  li.me::after { content: ""; position: absolute; z-index: 2; inset: 0; border: 0.14rem solid var(--us); border-radius: 0.4rem; }
  .vs { place-self: center; font-size: 1.9rem; font-weight: 800; font-stretch: 125%; letter-spacing: -0.04em; }
  .lines { grid-column: 1 / -1; display: flex; flex-wrap: wrap; align-items: center; gap: 0.6rem 1.2rem; padding: 0.7rem 1rem; min-height: 3.8rem; }
  p { flex: 1 1 14rem; min-width: 0; display: grid; grid-template-columns: 2.4rem minmax(0, 1fr); gap: 0 0.6rem; align-content: center; line-height: 1.3; }
  p img { width: 2.4rem; height: 2.4rem; border-radius: 0.4rem; grid-row: 1 / 3; }
  p strong { font-size: 0.95rem; align-self: end; } p span { color: var(--soft); font-size: 0.85rem; }
  .none { grid-template-columns: auto; }
  .key { flex: none; margin-left: auto; grid-template-columns: auto; }
  kbd { padding: 0.15rem 0.5rem; border-radius: 0.3rem; background: var(--raised); color: var(--ink); font: 600 0.8rem var(--face); }
  /* On squarish screens, such as a MacBook with a camera notch, the cards are narrow, and on small ones the text can't shrink along. */
  @media (max-aspect-ratio: 14/9), (max-height: 878px) { .meet { --room: 98vw; --vs: 3rem; } .told { padding-inline: 0.4rem; } .who { font-size: 0.9rem; } .rank { gap: 0.2rem; font-size: 0.78rem; } .crest { width: 2.1rem; height: 2.1rem; } .rate { gap: 0.25rem; } .rate b { font-size: 1.35rem; } .rate small { font-size: 0.72rem; } .kit { gap: 0.15rem; } .chips b { font-size: 0.72rem; padding-inline: 0.3rem; } .vs { font-size: 1.4rem; } }
  /* On 4:3 and 5:4 a card is under 8rem wide, but there is height to spare. So the one chip with a champion's name may take a second line. */
  @media (max-aspect-ratio: 4/3) { li { height: 26.35rem; } .told { padding-inline: 0.3rem; } .chips { height: 5.85rem; } .chips b { padding-inline: 0.2rem; font-size: 0.68rem; white-space: normal; } .rank { gap: 0.15rem; font-size: 0.72rem; } .rank small { font-size: 0.68rem; } .crest { width: 1.6rem; height: 1.6rem; } .rate b { font-size: 1.2rem; } .rate small { font-size: 0.68rem; } }
</style>
