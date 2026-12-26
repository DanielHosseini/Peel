<script lang="ts">
  import { fade, fly, scale } from "./motion";
  import { cubicOut } from "svelte/easing";
  import { peel, lanes as roles, standing, gold, form, tone, crest, party, played, only, mastery, spellNames, type Seat, type Row, type Person } from "./peel.svelte";
  let { side, seats, foe = 0, hidden = "", known = [] }: { /** during the game: who plays what */ known?: Person[]; side: "us" | "them"; seats: (Seat | Row | Person)[]; foe?: number; hidden?: string } = $props();
  const isRow = (s: Seat | Row | Person): s is Row => "gold" in s;
  const isPerson = (s: Seat | Row | Person): s is Person => "points" in s;
  const people = $derived(seats.filter(isPerson));
  // Once everyone is known, a smaller game has no empty places.
  const few = $derived(seats.length > 0 && seats.length < 5 && seats.every((s) => isRow(s) || isPerson(s)));
  // Enemies stand in their likely lane, opposite the teammate they meet there.
  const five = $derived.by(() => {
    const lanes = seats.filter((s): s is Seat => !isRow(s) && !isPerson(s) && s.champ > 0 && s.role in roles);
    if (side === "them" && lanes.length && lanes.length === seats.filter((s) => s.champ > 0).length) return Object.keys(roles).map((r) => lanes.find((s) => s.role === r) ?? null);
    if (few) return seats;
    return [...seats, ...Array(Math.max(0, 5 - seats.length)).fill(null)] as (Seat | Row | Person | null)[];
  });
</script>

<ul class="team {side}" class:few aria-label={side === "us" ? "Your team" : "Enemy team"}>
  {#each five as s, i (i)}
    <li class:me={s?.me} class:wide={!people.length && !few} class:foe={!!s && foe > 0 && s.champ === foe} class:dead={s && isRow(s) && s.dead} class:hover={s && !isRow(s) && !isPerson(s) && s.champ > 0 && !s.locked}>
      {#if s && s.champ > 0}
        {#key s.champ}
          <!-- The last champion stays under it for a moment, and a picture shows only once it is there. -->
          <span class="art" in:fly={{ y: side === "us" ? 60 : -60, duration: 620, easing: cubicOut }} out:fade={{ duration: 420 }}><img src={peel.tall(s.champ)} alt="" onload={(e) => e.currentTarget.classList.add("here")} /></span>
        {/key}
        {#if isPerson(s) && s.group}<span class="party">{party(s, people)}</span>{/if}
        <div class="tag" class:known={isRow(s) && known.length > 0} class:met={isPerson(s)}>
          <strong>{peel.name(s.champ)}</strong>
          {#if isPerson(s)}
            {@const f = form(s)}
            <!-- The same as on the cards over the game, in `Meet`. Every row keeps its place, so nothing moves as the answers come in. -->
            <span class="who soft">{#if roles[s.role]}<i role="img" aria-label={roles[s.role]} style:--lane="url(/lanes/{s.role.toLowerCase()}.svg)"></i>{/if}<span>{s.name || (roles[s.role] ?? "")}</span></span>
            <span class="rank">{#if crest(s)}<img class="here" src={crest(s)} alt="" />{/if}{standing(s)}</span>
            <span class="rate">{#if f}<b class="num {tone(f)}">{Math.round(f.rate * 100)}%</b><span class="soft">{f.few}</span>{:else if s.waiting}<i class="load"></i>{/if}</span>
            <span class="soft num points">{s.points !== null ? `${mastery(s.points)} mastery` : ""}</span>
            <span class="kit">
              {#each s.spells.filter((x) => spellNames[x]) as x (x)}<img class="here" src={peel.spellIcon(x)} alt={spellNames[x][0]} title={spellNames[x][0]} />{/each}
              {#each s.runes.filter((x) => peel.rune(x)) as x (x)}<img class="here rune" src={peel.runeIcon(x)} alt={peel.rune(x)} title={peel.rune(x)} />{/each}
            </span>
            <span class="chips">{#each s.chips as c, n (c.text)}<b class:good={c.good === true} class:them={c.good === false} in:scale={{ start: 0.8, duration: 280, delay: 90 * n }}>{c.text}</b>{/each}</span>
          {:else if isRow(s)}
            {@const p = only(known.filter((p) => p.champ === s.champ && p.me === s.me && !p.bot))}
            {#if p}
              {@const on = played(p)}
              <span>{standing(p)}</span>
              {#if on}{#if on.rate !== null}<span class="num" class:good={on.tone === "good"} class:bad={on.tone === "them"}>{Math.round(on.rate * 100)}% won</span>{/if}<span class="soft num">{on.games}</span>{:else if p.waiting}<i class="load"></i>{/if}
              {#if p.points !== null}<span class="soft num mastery">{mastery(p.points)} mastery</span>{/if}
            {/if}
            <span class="num" class:gap={!!p}>{gold(s.gold)}</span><span class="soft num">{s.kda.join(" / ")}</span>
          {:else}<span class="soft">{s.locked ? (roles[s.role] ?? "") : "Thinking"}</span>{/if}
        </div>
      {:else}
        <div class="tag"><span class="soft">{s && !isRow(s) && !isPerson(s) ? (s.me ? "You" : (roles[s.role] ?? "")) : ""}</span></div>
      {/if}
    </li>
  {/each}
  {#if hidden}<p class="hidden soft">{hidden}</p>{/if}
</ul>

<style>
  .team { position: relative; display: flex; gap: 3px; list-style: none; margin: 0; padding: 0; min-width: 0; height: 100%; }
  li { position: relative; flex: 1 1 0; min-width: 0; overflow: hidden; background: var(--panel); transition: opacity var(--slow) var(--ease); }
  li.wide.me, li.wide.foe { flex-grow: 1.55; }
  /* Then a card is as wide as its whole picture, or narrower, and stands next to the "VS". */
  .few.us { justify-content: flex-end; }
  .few li { flex: 0 1 auto; aspect-ratio: 308 / 560; }
  .art { position: absolute; inset: 0; }
  img { width: 100%; height: 100%; object-fit: cover; object-position: 50% 18%; opacity: 0; transition: opacity var(--slow) var(--ease); }
  img:global(.here) { opacity: 1; }
  .hover img:global(.here) { opacity: 0.45; }
  .dead img:global(.here) { opacity: 0.3; }
  li::after { content: ""; position: absolute; inset: auto 0 0; height: 3px; background: var(--us); opacity: 0.7; }
  .them li::after { background: var(--them); }
  li.me::after, li.foe::after { opacity: 1; }
  .tag { position: absolute; z-index: 1; inset: auto 0 0; display: grid; grid-template-columns: minmax(0, 1fr); padding: 56px 6px var(--s3); background: linear-gradient(var(--clear), var(--scrim) 62%); font-size: var(--small); line-height: 1.35; }
  .tag strong { font-weight: 650; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  /* Nothing stands in line with these, so a long name takes two lines. */
  .tag:not(.known, .met) strong { white-space: normal; }
  .tag b { margin-top: var(--s2); font-size: 1.5rem; font-weight: 700; line-height: 1.1; }
  /* Everyone's name at the same height, whatever is known about them. */
  .known { min-height: 224px; align-content: start; background: linear-gradient(var(--clear), var(--scrim) 34%); }
  @media (max-width: 1100px) { .mastery { display: none; } .tag { font-size: 0.72rem; } .tag:is(.known, .met) strong { font-size: 0.68rem; } li.wide.me, li.wide.foe { flex-grow: 1.1; } }
  .gap { margin-top: var(--s2); }
  .good { color: var(--good); } .bad { color: var(--them); }
  /* The loading screen. */
  .met { min-height: 304px; align-content: start; background: linear-gradient(var(--clear), var(--scrim) 26%); }
  .met .good { color: var(--good); } .met .them { color: var(--them); }
  .who, .rank { display: flex; align-items: center; gap: var(--s1); white-space: nowrap; }
  .who { height: 20px; }
  .who span { min-width: 0; overflow: hidden; text-overflow: ellipsis; }
  .who img { flex: none; width: 20px; height: 20px; object-fit: contain; }
  .who i { flex: none; width: 15px; height: 15px; background: var(--ink); -webkit-mask: var(--lane) center / contain no-repeat; mask: var(--lane) center / contain no-repeat; }
  .rank { height: 26px; font-size: 0.75rem; font-weight: 600; }
  .rank img { flex: none; width: 22px; height: 22px; object-fit: contain; }
  .rate { display: grid; align-content: start; height: 46px; white-space: nowrap; }
  .rate b { margin: 0; }
  .points { height: 18px; }
  .kit { display: flex; gap: 3px; height: 20px; margin: var(--s1) 0 var(--s2); }
  .kit img { width: 20px; height: 20px; border-radius: 4px; }
  .kit .rune { border-radius: 50%; background: var(--raised); }
  .chips { display: flex; flex-wrap: wrap; align-content: start; gap: 3px; }
  .chips b { margin: 0; padding: 0 5px; border-radius: 4px; background: var(--raised); font-size: 0.72rem; font-weight: 600; line-height: 20px; }
  /* In a small window a card is about 80 pixels wide. */
  @media (max-width: 1100px) { .points, .rank img { display: none; } .rank { font-size: 0.68rem; } .kit { gap: 2px; } .kit img { width: 16px; height: 16px; } .chips b { padding: 1px var(--s1); font-size: 0.68rem; line-height: 1.25; } }
  .party { position: absolute; z-index: 1; inset: 0 0 auto; height: 24px; padding: 0 6px; background: var(--solid); font-size: 0.75rem; font-weight: 650; line-height: 24px; }
  .load { width: 48px; height: 24px; margin-top: var(--s2); border-radius: 6px; background: var(--line); animation: load 1s ease-in-out infinite alternate; }
  @keyframes load { to { opacity: 0.4; } }
  .hidden { position: absolute; inset: 0; display: grid; place-content: center; text-align: center; padding: var(--s5); }
</style>
