<script lang="ts">
  // How you play, from your last games of the mode you picked.
  import { peel, modes, sum, type Past } from "$lib/peel.svelte";
  import Form from "$lib/Form.svelte";
  import Notes from "$lib/Notes.svelte";
  import Parts from "$lib/Parts.svelte";
  let { games, mode, visit }: { games: Past[]; mode: string; visit: (champ: number) => void } = $props();
  const look = $derived(peel.mine?.looks?.[mode]), /** Games you were really there for. */ last = $derived(games.filter((g) => !g.remake && g.damage > 0).slice(0, 20));
  const most = $derived([...new Set(last.map((g) => g.champ))].filter((c) => peel.name(c)).map((champ) => ({ champ, ...sum(last.filter((g) => g.champ === champ)) })).sort((a, b) => b.games - a.games || b.wins - a.wins).slice(0, 3));
</script>

<aside aria-label="How you play">
  {#if look && look.games >= 5}
    {#if look.good.length}<section><h3>What you’re good at</h3><Notes list={look.good} good /></section>{/if}
    {#if look.work.length}<section><h3>What to work on</h3><Notes list={look.work} /></section>{/if}
  {:else if look && !["arena", "other"].includes(mode)}
    <section><h3>How you play</h3><p class="soft">After 5 {mode === "all" ? "" : `${modes[mode]} `}games you’ll see here what you’re good at and what to work on. {look.games ? `Peel has read ${look.games} so far.` : ""}</p></section>
  {/if}
  {#if last.length >= 3}<section><h3>Your last {last.length} games</h3><Form games={last} /></section>{/if}
  {#if look && look.games >= 5}<section><h3>You next to your team</h3><Parts parts={look.parts} /></section>{/if}
  {#if most.length}
    <section class="most">
      <h3>Most played lately</h3>
      <ul>{#each most as m (m.champ)}<li><button onclick={() => visit(m.champ)}><img src={peel.face(m.champ)} alt="" width="72" height="72" loading="lazy" /><strong>{peel.name(m.champ)}</strong><span class="soft num">Won {m.wins} of {m.games}</span></button></li>{/each}</ul>
    </section>
  {/if}
</aside>

<style>
  aside { display: grid; gap: var(--s5); align-content: start; }
  h3 { margin: 0 0 var(--s3); }
  ul { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: var(--s3); margin: 0; padding: 0; list-style: none; }
  button { display: grid; width: 100%; border-radius: 8px; }
  img { width: 100%; height: auto; aspect-ratio: 1; margin-bottom: var(--s1); border-radius: 8px; transition: transform var(--fast) var(--ease); }
  button:hover img { transform: translateY(-2px); }
  strong { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-weight: 650; }
  @media (max-width: 1080px) { aside { grid-template-columns: repeat(2, minmax(0, 1fr)); } .most { display: none; } }
</style>
