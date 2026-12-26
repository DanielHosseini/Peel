<script lang="ts">
  import { untrack } from "svelte";
  import { fly } from "$lib/motion";
  import { cubicOut } from "svelte/easing";
  import { prefersReducedMotion } from "svelte/motion";
  import { peel, call, type PatchCard, type PatchNotes } from "$lib/peel.svelte";
  let { at = $bindable("") }: { at: string } = $props();
  let list = $state.raw<PatchCard[]>([]), notes = $state.raw<PatchNotes | null>(null), trouble = $state("");
  let page = $state<HTMLElement>();
  const date = (d: string, year = true) => new Date(d).toLocaleDateString("en-GB", { day: "numeric", month: "long", year: year ? "numeric" : undefined, timeZone: "UTC" });
  const years = $derived([...new Set(list.map((c) => c.date.slice(0, 4)))].map((y) => ({ y, cards: list.filter((c) => c.date.startsWith(y)) })));
  async function show(id: string) {
    at = shown = id; notes = null; trouble = "";
    try { const n = await call<PatchNotes>("get_patch", { id }); if (at === id && n) { notes = n; page?.scrollTo(0, 0); } } catch (e) { if (at === id) trouble = String(e); }
  }
  async function start() {
    trouble = "";
    try { list = (await call<PatchCard[]>("get_patches")) ?? []; const id = list.some((c) => c.id === at) ? at : list[0]?.id; if (id) await show(id); } catch (e) { trouble = String(e); }
  }
  start();
  // The back button of your mouse can choose another patch too.
  let shown = "";
  $effect(() => { const id = at; if (list.length && id && id !== shown) untrack(() => show(id)); });
  const go = (i: number) => page?.querySelector(`#part-${i}`)?.scrollIntoView({ behavior: prefersReducedMotion.current ? "auto" : "smooth" });
  // Champions you really play stand out in a long list.
  const mine = $derived(new Set([...new Set(peel.mine?.games.map((g) => g.champ))].filter((c) => peel.mine!.games.filter((g) => g.champ === c).length >= 3).map((c) => peel.name(c))));
  // Riot sends these at full size, which is far more than fits here.
  const small = (u: string, w = 96) => (u.includes("cmsassets") ? `${u}?w=${w}` : u);
  const hide = (e: Event) => ((e.currentTarget as HTMLElement).style.display = "none");
</script>

<div class="page">
  <nav class="rail" aria-label="Patches">
    {#each years as y (y.y)}
      <p class="soft">{y.y}</p>
      {#each y.cards as c (c.id)}<button aria-current={at === c.id ? "page" : undefined} onclick={() => show(c.id)}><strong class="num">{c.name}</strong><span class="soft">{date(c.date, false)}</span></button>{/each}
    {:else}{#if !trouble}{#each [0, 1, 2, 3, 4, 5] as i (i)}<span class="ghost" style:height="40px"></span>{/each}{/if}{/each}
  </nav>

  <div class="read" bind:this={page}>
    {#if trouble}
      <div class="none"><p>{trouble}</p><div class="row"><button class="plain" onclick={() => (list.length ? show(at) : start())}>Try again</button>{#if at}<button class="plain" onclick={() => call("read_online", { id: at })}>Open on Riot’s site</button>{/if}</div></div>
    {:else if !notes}
      <div class="body">{#each [120, 220, 180] as h (h)}<span class="ghost" style:height="{h}px"></span>{/each}</div>
    {:else}
      {#key notes.id}
        <article class="body" in:fly={{ y: 16, duration: 320, easing: cubicOut }}>
          <header><h2 class="big">Patch {notes.name}</h2><p class="soft">{date(notes.date)}, from Riot’s patch notes</p><button class="plain" onclick={() => call("read_online", { id: at })}>Open on Riot’s site</button></header>
          <p class="intro">{notes.intro}</p>
          {#each notes.sections as s, i (i)}
            <section id="part-{i}">
              <h3>{s.name}</h3>
              {#each s.parts as p, n (n)}
                <div class="part">
                  {#if p.name}<h4 class="who">{#if p.icon}<img src={small(p.icon)} alt="" width="48" height="48" loading="lazy" onerror={hide} />{/if}{p.name}{#if mine.has(p.name)}<span class="yours">You play this</span>{/if}</h4>{/if}
                  {#each p.blocks as b, k (k)}
                    {#if b.kind === "why"}<p class="why">{b.text}</p>
                    {:else if b.kind === "group"}<h4 class="group">{b.text}</h4>
                    {:else if b.kind === "head"}<h5>{#if b.icon}<img src={small(b.icon)} alt="" width="28" height="28" loading="lazy" onerror={hide} />{/if}{b.text}</h5>
                    {:else if b.kind === "change" && b.before}<p class="change"><span class="what">{#if b.tag}<em>{b.tag}</em>{/if}{b.what}</span><span><span class="was">{b.before}</span> <svg width="14" height="10" viewBox="0 0 14 10" role="img" aria-label="is now"><path d="M1 5h11M8.5 1.5 12 5 8.5 8.5" fill="none" stroke="currentColor" stroke-width="1.5" /></svg> <strong>{b.after}</strong></span></p>
                    {:else if b.kind === "change" && b.what}<p class="change"><span class="what">{#if b.tag}<em>{b.tag}</em>{/if}{b.what}</span><span>{b.after}</span></p>
                    {:else if b.kind === "change"}<p class="point">{#if b.tag}<em>{b.tag}</em>{/if}{b.after}</p>
                    {:else if b.kind === "picture"}<figure><img src={small(b.url, p.blocks.filter((x) => x.kind === "picture").length > 1 ? 720 : 1520)} alt="" loading="lazy" onerror={hide} />{#if b.text}<figcaption class="soft">{b.text}</figcaption>{/if}</figure>
                    {:else}<p>{b.text}</p>{/if}
                  {/each}
                </div>
              {/each}
            </section>
          {/each}
        </article>
      {/key}
    {/if}
  </div>

  <nav class="parts" aria-label="In this patch">{#if notes}<p class="soft">In this patch</p>{#each notes.sections as s, i (i)}<button onclick={() => go(i)}>{s.name}</button>{/each}{/if}</nav>
</div>

<style>
  .page { grid-row: 2 / 4; min-height: 0; display: grid; grid-template-columns: 176px minmax(0, 1fr) 176px; gap: var(--s5); padding-inline: max(var(--s4), calc((100% - 1240px) / 2)); }
  nav { min-height: 0; overflow-y: auto; padding: var(--s4) 0 var(--s5); display: grid; align-content: start; gap: 2px; }
  nav p { padding: var(--s2) var(--s3); }
  nav button { min-height: 36px; padding: var(--s1) var(--s3); border-radius: 8px; color: var(--soft); font-size: var(--small); font-weight: 600; transition: background-color var(--fast), color var(--fast); }
  nav button:hover { background: var(--panel); color: var(--ink); }
  .rail button { display: flex; justify-content: space-between; align-items: center; }
  .rail strong { color: var(--ink); font-size: var(--body); }
  .rail [aria-current] { background: var(--raised); }
  .read { min-height: 0; overflow-y: auto; padding: var(--s4) var(--s2) var(--s6) 0; }
  .body { display: grid; gap: var(--s4); max-width: 800px; margin-inline: auto; user-select: text; }
  header { display: grid; grid-template-columns: minmax(0, 1fr) auto; align-items: center; gap: 2px var(--s4); }
  header .soft { grid-row: 2; }
  header .plain { grid-row: 1 / 3; grid-column: 2; }
  .intro, .why { color: var(--soft); white-space: pre-line; }
  .body p { max-width: 78ch; overflow-wrap: break-word; }
  section { display: grid; gap: var(--s2); padding-top: var(--s3); scroll-margin-top: 0; }
  h3, h4, h5 { margin: 0; font-weight: 650; }
  h3 { margin-bottom: var(--s1); font-size: 1.5rem; font-stretch: 112%; letter-spacing: -0.015em; line-height: 1.1; }
  .part { display: grid; gap: var(--s2); padding: var(--s4); border-radius: 12px; background: var(--panel); }
  .who { display: flex; align-items: center; gap: var(--s3); font-size: var(--title); }
  .who img { border-radius: 8px; }
  .yours { margin-left: auto; color: var(--us); font-size: var(--small); font-weight: 600; }
  .group { margin-top: var(--s3); font-size: var(--title); }
  h5 { display: flex; align-items: center; gap: var(--s2); margin-top: var(--s3); font-size: var(--body); }
  h5 img { border-radius: 6px; }
  .change { display: grid; grid-template-columns: minmax(0, 11rem) minmax(0, 1fr); gap: var(--s4); font-size: var(--small); }
  .body .change { max-width: none; }
  .what { color: var(--soft); }
  .was { color: var(--soft); }
  .change svg { margin: 0 var(--s1); color: var(--soft); }
  .change strong { font-weight: 650; }
  em { margin-right: var(--s2); color: var(--good); font-style: normal; font-weight: 650; }
  .point { padding-left: var(--s4); text-indent: calc(-1 * var(--s4)); font-size: var(--small); }
  .point::before { content: "–"; display: inline-block; width: var(--s4); color: var(--soft); text-indent: 0; }
  .part:has(figure + figure) { grid-template-columns: repeat(2, minmax(0, 1fr)); }
  .part:has(figure + figure) > :not(figure) { grid-column: 1 / -1; }
  figure { margin: 0; display: grid; gap: var(--s1); align-content: start; }
  figure img { width: 100%; border-radius: 8px; background: var(--line); }
  .none { display: grid; gap: var(--s3); justify-items: start; padding: var(--s5); border-radius: 12px; background: var(--panel); }
  .row { display: flex; gap: var(--s2); }
</style>
