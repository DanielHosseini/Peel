<script lang="ts">
  import { onMount, untrack } from "svelte";
  import { fade, fly, morph, scale } from "$lib/motion";
  import { cubicOut } from "svelte/easing";
  import { Tween } from "svelte/motion";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { isTauri } from "@tauri-apps/api/core";
  import { peel, call, onWindows, nameOf, type Report, pct, gold, tiers, guess, spellNames, spawnIcon } from "$lib/peel.svelte";
  import Team from "$lib/Team.svelte";
  import Field from "$lib/Field.svelte";
  import Side from "$lib/Side.svelte";
  import Choices from "$lib/Choices.svelte";
  import Bans from "$lib/Bans.svelte";
  import Settings from "$lib/Settings.svelte";
  import About from "$lib/About.svelte";
  import Accounts from "$lib/Accounts.svelte";
  import SpellNote from "$lib/SpellNote.svelte";
  import Combos from "$lib/Combos.svelte";
  import Benchmark from "$lib/Benchmark.svelte";
  import After from "$lib/After.svelte";
  import Tiers from "$lib/Tiers.svelte";
  import Home from "$lib/pages/Home.svelte";
  import Champion from "$lib/pages/Champion.svelte";
  import Champions from "$lib/pages/Champions.svelte";
  import TierList from "$lib/pages/TierList.svelte";
  import Patches from "$lib/pages/Patches.svelte";
  import WindowMode from "$lib/pages/WindowMode.svelte";

  const pages = [["home", "Home"], ["champions", "My champions"], ["tiers", "Tier list"], ["patches", "Patch notes"]] as const;
  // In a browser, ?page=tiers (or champions, patches) opens that page.
  let page = $state<string>((import.meta.env.DEV && new URLSearchParams(location.search).get("page")) || "home");
  /** One of your older games, opened from a list, and the champion whose page is open, with where it is played and which part is shown. */
  let past = $state.raw<Report | null>(null), champion = $state(0), spot = $state(""), tab = $state("build"), patch = $state("");
  function visit(k: string) { asked++; page = k; past = null; champion = 0; spot = ""; settings = false; guide = ""; }
  let asked = 0;
  /** Opens a champion's page. What is known about it comes first, so the page is never empty while it slides in. `part` is one of its tabs. */
  async function show(c: number, as = "", part = "") {
    const n = ++asked;
    if (!peel.name(c) || (c === champion && !past && (!as || as === spot))) return;
    await peel.sheet(c, as);
    if (n === asked && !live) morph(() => { past = null; champion = c; spot = as; tab = part || (tab === "you" ? "build" : tab); });
  }
  // In a browser, ?settings=overlay (or select, app) opens the settings for a look.
  /** How to leave Fullscreen. Opens by itself until you have seen it, and only on the quiet start page. */
  let guide = $state<"" | "how" | "busy" | "done">("");
  const hidden = $derived(!!peel.state.fullscreen && peel.settings.overlay);
  /** A Mac without the permission for the screen, while something is turned on that needs it. */
  const blind = $derived(!!peel.sight && (peel.settings.augments || (peel.settings.overlay && (peel.settings.relics || peel.settings.inhibs || peel.settings.trinket))));
  $effect(() => { if (!hidden) { if (guide === "how") guide = peel.settings.overlay && peel.state.fullscreen === false ? "done" : ""; } else if (!guide && peel.statics && peel.settings.windowTip && st.phase === "idle" && page === "home" && !past && !champion && !settings) guide = "how"; });
  function seen() { if (guide && peel.settings.windowTip) peel.set({ windowTip: false }); guide = ""; }
  let settings = $state(import.meta.env.DEV && new URLSearchParams(location.search).has("settings")), now = $state(Date.now());
  // In a browser, ?champion=103&spot=MIDDLE&tab=skills opens a champion.
  onMount(async () => { await peel.start(); const q = new URLSearchParams(location.search); if (import.meta.env.DEV && q.has("champion")) show(+q.get("champion")!, q.get("spot") ?? "", q.get("tab") ?? ""); });
  // The clock only runs while there is a countdown to show.
  $effect(() => { if (!peel.state.select || peel.state.game || peel.state.lobby) return; now = Date.now(); const t = setInterval(() => (now = Date.now()), 250); return () => clearInterval(t); });

  const st = $derived(peel.state), sel = $derived(st.select), game = $derived(st.game);
  const lobby = $derived(st.game ? null : st.lobby), /** What to keep in mind, from your last games of this kind. */ mind = $derived([peel.mine?.looks?.[st.mode]].find((l) => l?.mind));
  const looking = $derived(!!lobby && lobby.people.some((p) => p.waiting > 0));
  // A new champion select matters more than the settings page.
  let was = "";
  $effect(() => { if (st.phase === "select" && was && was !== "select") visit("home"); was = st.phase; });
  // Neither is an open champion or game there when a match is over: then it is time for the result.
  $effect(() => { if (live) untrack(() => { asked++; page = "home"; past = null; champion = 0; spot = ""; }); });
  // Where you have been on the start pages, for the back and forward buttons of a mouse.
  type Place = { page: string; past: Report | null; champion: number; spot: string; tab: string; patch: string };
  const same = (a: Place | undefined, b: Place) => !!a && a.page === b.page && a.past === b.past && a.champion === b.champion && a.spot === b.spot && a.tab === b.tab && a.patch === b.patch;
  let trail: Place[] = [], here = -1;
  /** The one before this, for what the back button on a champion's page says. */
  let behind = $state.raw<Place | undefined>();
  $effect(() => {
    const p: Place = { page, past, champion, spot, tab: champion ? tab : "", patch: page === "patches" ? patch : "" }, now = trail[here];
    if (live) return;
    // Patch notes open the newest patch by themselves. That is no step, and neither is another lane or part of the same champion.
    if (now && !now.patch && same({ ...now, patch: p.patch }, p) || now?.champion && same({ ...now, spot: p.spot, tab: p.tab }, p)) trail[here] = p;
    else if (!same(now, p)) { trail = [...trail.slice(0, here + 1), p].slice(-50); here = trail.length - 1; }
    behind = trail[here - 1];
  });
  function go(by: number) {
    if (settings) { if (by < 0) settings = false; return; }
    if (live) return;
    if (guide) { if (by < 0) seen(); return; }
    if (by < 0 && page === "home" && !past && !champion && st.after?.report && !peel.other) { call("close_report"); return; }
    const to = trail[here + by];
    if (!to) return;
    asked++; here += by;
    // With two quick presses both land on the last one.
    const move = () => { const to = trail[here]; ({ page, past, champion, spot } = to); if (to.patch) patch = to.patch; if (to.tab) tab = to.tab; };
    if (to.champion !== champion) morph(move); else move();
  }
  /** A back button on the page: a step back when you came from there, so that forward still works. */
  function up() { if (!past && behind?.past) return go(-1); const to = { page, past: null, champion: past ? champion : 0, spot: past ? spot : "", tab: past && champion ? tab : "", patch: "" }; if (same(trail[here - 1], to)) go(-1); else { asked++; morph(() => ({ past, champion, spot } = to)); } }
  /** Another of your accounts. A game that is open belongs to the old one, and only Home and My champions are about your games. */
  function switchTo(id: string) {
    asked++; seen(); settings = false; past = null;
    trail = trail.slice(0, here + 1).filter((p) => !p.past); here = trail.length - 1; behind = trail[here - 1];
    if (!champion && page !== "champions") page = "home";
    peel.view(id);
  }
  const side = (e: MouseEvent) => (e.button === 3 ? -1 : e.button === 4 ? 1 : 0);
  const buys = $derived(game && peel.settings.items ? game.buys : []);
  const live = $derived(!!game || !!sel || !!lobby);
  const secs = $derived(sel && !lobby ? Math.max(0, Math.ceil((sel.endsAt - now) / 1000)) : 0);
  const sum = (r: { gold: number }[]) => r.reduce((a, x) => a + x.gold, 0);
  const lead = new Tween(0, { duration: 700, easing: cubicOut });
  $effect(() => { if (game) lead.set(sum(game.allies) - sum(game.enemies)); });
  const step = $derived(game ? "game" : lobby ? "meet" : !sel ? "" : sel.offered ? "done" : sel.step === "done" ? "done" : sel.step === "ban" ? "ban" : sel.step === "pick" ? "pick" : sel.enemies.length || sel.allies.some((a) => a.locked) ? "wait" : "ban");
  const calm = $derived(({ offline: ["Start League", "Peel connects by itself when the client opens."], idle: ["Ready when you are", "Queue up and accept. Peel takes it from there."],
    queue: ["Finding a match", "Peel opens champion select when you accept."], found: ["Match found", "Accept it in League."], loading: ["Loading in", peel.settings.overlay ? "Advice moves to the overlay once the game starts." : "Your advice shows up here once the game starts."],
    after: after(), select: ["Champion select", ""], game: ["Joining your game", ""] } as Record<string, string[]>)[st.phase]);
  /** While you look at an account that isn't signed in, Home says whose it is. A match that is being found matters more. */
  const says = $derived.by(() => {
    if (!peel.other || !["offline", "idle", "after"].includes(st.phase)) return calm;
    const [now, last] = [peel.mine!.id, peel.mine!.last].map((id) => nameOf(peel.mine!.accounts.find((a) => a.id === id))[0]);
    return [now, `${st.phase === "offline" ? "" : `You’re signed in as ${last}. `}Newer games on this account show up once you sign in to it.`];
  });
  function after() {
    const a = st.after;
    if (!a) return ["Good game", "Queue again whenever you like."];
    const lane = !a.foe ? "" : Math.abs(a.lead) < 100 ? `, even on gold with ${peel.name(a.foe)}` : `, ${gold(Math.abs(a.lead))} gold ${a.lead > 0 ? "ahead of" : "behind"} ${peel.name(a.foe)}`;
    return [a.won === null ? "Good game" : a.won ? "Victory" : "Defeat", `${a.kda.join(" / ")} on ${peel.name(a.champ)}${lane}.`];
  }
  const runeNote = $derived(!sel ? "" : ({ saved: "Set in League", saving: "Setting in League", off: peel.settings.autoRunes ? "Click a page to use it in League" : "“Set my runes” is off in Settings. Click a page to use it.", yours: "Your own page is active, so it stays", nothing: "" } as Record<string, string>)[sel.runeState] ?? sel.runeState);
  /** League has Peel's two spells, or shows them in a moment. */
  const spellsOn = $derived(!!sel?.bestSpells && (sel.bestSpells.every((s, i) => s === sel.spells[i]) || sel.spellState === "set"));
  /** What you have instead of them, or what went wrong. */
  const spellsNote = $derived.by(() => {
    if (!sel) return "";
    const { spells: now, bestSpells: best, spellState: how } = sel;
    if (!["", "set", "yours", "joined"].includes(how)) return how;
    if (spellsOn) return "";
    if (best && best[0] === now[1] && best[1] === now[0]) return "You have Flash on the other key";
    const have = `You have ${now.map((s) => spellNames[s]?.[0]).join(" and ")}`;
    return best && how === "joined" && peel.settings.spells ? `Peel was opened too late to set these. ${have}.` : have;
  });
  /** Why this build is on top in League's shop, or what went wrong there. */
  const wayNote = $derived(!sel ? "" : sel.shop !== "saved" ? sel.shop || sel.wayWhy : !sel.ways.length ? "" : !sel.wayWhy ? "You picked this one, so it’s first in your shop"
    : sel.ways.length > 1 ? `${sel.wayWhy}, so it’s first in your shop` : `${sel.wayWhy} is in your shop`);
  const me = $derived(game?.allies.find((a) => a.me)?.champ ?? 0);
  /** Why there is nothing to suggest in this mode at all. */
  const without = $derived(st.mode === "arena" ? "Peel has no suggestions for Arena yet." : st.mode === "classic" ? "There are no stats for League Classic, so Peel can’t suggest anything." : "");
  // On Summoner's Rift nothing can be recommended before the lane is known.
  const noLane = $derived(!!sel && !sel.role && !sel.hasBench && !["aram", "mayhem"].includes(st.mode));
  const ability = $derived(!game || !peel.settings.skill ? "" : game.skill ? `Level ${game.skill} now` : game.next ? `Next: ${game.next}` : "");
  /** The champion you point at while picking, and what the suggestions are called. */
  const hover = $derived(sel?.allies.find((a) => a.me)?.champ ?? 0);
  const laners: Record<string, string> = { TOP: "top laners", JUNGLE: "junglers", MIDDLE: "mid laners", BOTTOM: "bot laners", UTILITY: "supports" };
  const pickLine = $derived(!sel ? "" : sel.foe ? `Best ${laners[sel.role]} against ${peel.name(sel.foe)}` : hover && !sel.picks.some((p) => p.champ === hover) ? `Other strong ${laners[sel.role]}` : `Strong ${laners[sel.role]} right now`);
  // The lower part gets its height from what is in it, so that it slides to a new height instead of jumping there.
  let lower = $state<HTMLElement>(), tall = $state(0), high = $state(0), full = $state(false);
  $effect(() => { void high; void game; void lobby; full = !!lower && tall + 48 > parseFloat(getComputedStyle(lower).maxHeight) + 1; });
  const win = (f: "minimize" | "close") => isTauri() && getCurrentWindow()[f]();
</script>

<!-- A mouse with its own back and forward buttons. Some send the keys of a browser instead. -->
<svelte:window bind:innerHeight={high} onmousedown={(e) => { if (side(e)) e.preventDefault(); }} onmouseup={(e) => { const by = side(e); if (by) { e.preventDefault(); go(by); } }}
  onkeydowncapture={(e) => { const by = e.key === "BrowserBack" || (e.altKey && e.key === "ArrowLeft") ? -1 : e.key === "BrowserForward" || (e.altKey && e.key === "ArrowRight") ? 1 : 0; if (by) { e.preventDefault(); e.stopPropagation(); go(by); } }} />

<main>
  <header data-tauri-drag-region>
    <h1 data-tauri-drag-region>Peel</h1>
    {#if !live}<nav aria-label="Pages">{#each pages as [k, name] (k)}<button aria-current={page === k && !settings && !guide ? "page" : undefined} onclick={() => { seen(); visit(k); }}>{name}</button>{/each}</nav>{/if}
    <p class="soft" role="status" data-tauri-drag-region>{!live && (page !== "home" || past || champion || guide) && ["queue", "found"].includes(st.phase) ? `${calm[0]}. ${st.phase === "found" ? calm[1] : ""}` : live && st.noStats && !without ? "Can’t load new stats right now, so you’re seeing the saved ones." : game && st.fullscreen ? "League is in Fullscreen, so your advice is here. Set Window Mode to Borderless to see it in the game." : live && hidden && !game ? "League is in Fullscreen, so your advice can’t show up in the game." : ""}</p>
    {#if hidden && !live}<button class="mode" aria-expanded={!!guide} onclick={() => { if (guide) seen(); else { settings = false; guide = "how"; } }}>League is in Fullscreen</button>{/if}
    {#if blind && !live && !settings}<button class="mode" onclick={() => { guide = ""; settings = true; }}>Peel can’t see your game</button>{/if}
    {#if peel.update?.ready && !live}<button class="mode new" title="Peel {peel.update.ready} is ready" onclick={() => call("reopen")}>Restart to update</button>{/if}
    {#if !live}<Accounts pick={switchTo} />{/if}
    <button aria-expanded={settings} onclick={() => { guide = ""; settings = !settings; }}>Settings</button>
    <button aria-label="Minimise" onclick={() => win("minimize")}><svg width="12" height="12" viewBox="0 0 12 12" aria-hidden="true"><path d="M1 6h10" stroke="currentColor" stroke-width="1.5" /></svg></button>
    <button aria-label={!peel.settings.closeToTray ? "Quit" : onWindows ? "Close to tray" : "Hide"} onclick={() => win("close")}><svg width="12" height="12" viewBox="0 0 12 12" aria-hidden="true"><path d="m1.5 1.5 9 9m0-9-9 9" stroke="currentColor" stroke-width="1.5" /></svg></button>
  </header>

  {#if settings}<Settings close={() => (settings = false)} />{/if}

  <!-- Settings lies over this, so the keyboard must not reach it then. -->
  <div class="under" inert={settings}>
    {#if live}
      <div class="note" role="status">{#if st.phase === "select" && !lobby && sel?.spellNote}<SpellNote note={sel.spellNote} />{/if}</div>
      {#if st.lobby && st.mode === "arena"}<section class="field" in:fade={{ duration: 300 }}><Field people={st.lobby.people} named live={game && [...game.allies, ...game.enemies]} /></section>
      {:else}<section class="arena" in:fade={{ duration: 300 }}>
        <div in:fly={{ x: -120, duration: 700, easing: cubicOut }}><Team side="us" known={st.lobby?.people.filter((p) => p.ours)} seats={game?.allies ?? lobby?.people.filter((p) => p.ours) ?? sel?.allies ?? []} /></div>
        <div class="versus" in:scale={{ start: 1.6, duration: 520, delay: 260, easing: cubicOut }}>
          <span class="vs">VS</span>
          {#if game}
            <span class="lead num" class:down={lead.current < 0}>{gold(Math.abs(Math.round(lead.current / 100) * 100))}</span>
            <span class="soft">{Math.abs(lead.current) < 100 ? "Even" : lead.current > 0 ? "You lead" : "They lead"}</span>
          {:else if secs > 0}<span class="lead num" class:hurry={secs <= 8}>{secs}</span><span class="soft">seconds</span>{/if}
        </div>
        <div in:fly={{ x: 120, duration: 700, easing: cubicOut }}><Team side="them" known={st.lobby?.people.filter((p) => !p.ours)} foe={game ? (st.after?.foe ?? 0) : (sel?.foe ?? 0)} seats={game?.enemies ?? lobby?.people.filter((p) => !p.ours) ?? sel?.enemies ?? []} hidden={sel?.hasBench && !game && !lobby ? "You’ll see them when the game loads" : ""} /></div>
      </section>{/if}

      <section class="now" class:full bind:this={lower} style:height={tall ? `${tall + 48}px` : undefined}><div bind:clientHeight={tall}>
        {#key step}
          <div class="step" in:fly={{ y: 24, duration: 460, easing: cubicOut }}>
            {#if game}
              {#if game.offers.length}
                {@const best = game.offers.filter((o) => o.best)}
                <h2>{best.length ? `Take ${best.map((o) => o.tip.name).join(" or ")}` : "Your augments"}{#if ability}<span class="level">{ability}</span>{/if}</h2>
                <ul class="buys">
                  {#each game.offers as o (o.tip.id)}
                    <li class:pick={o.best} in:fly={{ y: 14, duration: 320, easing: cubicOut }}><b class="tier t{"SABCD".indexOf(o.tip.grade)}">{o.tip.grade}</b><div><strong>{o.tip.name}</strong><span class="soft">{tiers[o.tip.grade]}. {guess(o.tip)}</span></div></li>
                  {/each}
                </ul>
                {#if buys.length}<h2>Buy next</h2><ul class="build">{#each buys as b (b.item)}<li><img src={peel.itemIcon(b.item)} alt={peel.item(b.item)} title={peel.item(b.item)} width="48" height="48" /></li>{/each}</ul>{/if}
              {:else if game.threat}
                <h2>{peel.name(game.threat.champ)} {game.threat.ahead ? "is ahead" : game.enemies.length > 1 ? "is their biggest threat" : "is your opponent"}{#if ability}<span class="level">{ability}</span>{/if}</h2>
                <p class="soft">{game.threat.line}. {!peel.settings.items ? "" : !buys.length ? "No item tips right now." : buys[1]?.boots ? "Any of these will help, but you only need one pair of boots." : "Any of these will help."}</p>
                <ul class="buys">
                  {#each buys as b (b.item)}
                    <li in:fly={{ y: 14, duration: 380, easing: cubicOut }}><img src={peel.itemIcon(b.item)} alt="" width="48" height="48" /><div><strong>{peel.item(b.item)}</strong><span class="soft">{b.why}</span></div><span class="num">{b.gold}</span></li>
                  {/each}
                </ul>
              {:else}<h2>Game on{#if ability}<span class="level">{ability}</span>{/if}</h2><p class="soft">{without || "You’ll get item advice once both teams are in."}</p>{/if}
              {#if sel?.skills && peel.settings.skill}<p class="soft">Max {sel.skills.max[0]} first, then {sel.skills.max.slice(1).join(", then ")}.</p>{/if}
              {#if game.spawns.length}<ul class="spawns">{#each game.spawns as s (s.name)}<li><img src={spawnIcon(s.name)} alt="" width="40" height="40" /><span><strong>{s.name}</strong> in <b class="num">{s.left}s</b></span></li>{/each}</ul>{/if}
              {#if game.bench.length || game.benchIn || game.combos.length}<div class="pair">{#if game.bench.length || game.benchIn}<Benchmark rows={game.bench} rival={game.rival} trend={game.trend} wait={game.benchIn} />{/if}{#if game.combos.length && me}<Combos list={game.combos} champ={me} />{/if}</div>{/if}
            {:else if lobby}
              {#if lobby.teams.length}<div class="sums">{#each lobby.teams as t (t.ours)}<Side side={t} />{/each}</div>{/if}
              <h2>{lobby.lines.length ? "Before you start" : looking ? "Looking everyone up" : "Nothing stands out, so it looks like an even game."}</h2>
              <ul class="buys">
                {#each lobby.lines as l (l.head)}
                  <li in:fly={{ y: 14, duration: 380, easing: cubicOut }}><img src={peel.face(l.champ)} alt="" width="48" height="48" /><div><strong>{l.head}</strong><span class="soft">{l.why}</span></div></li>
                {:else}{#if looking}{#each [0, 1, 2] as i (i)}<li class="ghost" style:height="72px"></li>{/each}{/if}{/each}
              </ul>
            {:else if sel && without}
              <h2>{step === "ban" ? "Ban a champion" : step === "pick" ? "Pick a champion" : step === "wait" ? "Waiting for the others" : sel.champ ? `You’re playing ${peel.name(sel.champ)}` : "Choose a champion"}</h2><p class="soft">{without}</p>
            {:else if sel && step === "done"}
              {#if sel.offered ? sel.bench.length : sel.hasBench && sel.bench.length > 1}
                <Choices {sel} title={sel.best?.text ?? (sel.offered ? "Comparing your champions" : "Comparing the bench")} />
              {/if}
              {#if !sel.champ && !sel.offered}<h2>Choose a champion</h2><p class="soft">You’ll see your build and combos here.</p>{/if}
              {#if sel.about}<About about={sel.about} />{/if}
              {#if sel.combos.length && sel.about}<Combos list={sel.combos} champ={sel.about.champ} />{/if}
              {#if sel.tip}<p class="tip" in:fly={{ y: 10, duration: 320, easing: cubicOut }}><img src={peel.face(sel.foe)} alt="" width="40" height="40" /><span><strong>Against {peel.name(sel.foe)}</strong> {sel.tip}</span></p>
              {:else if sel.champ && sel.foe && sel.waiting}<p class="tip"><img src={peel.face(sel.foe)} alt="" width="40" height="40" /><span class="wait" role="status">Loading the tip against {peel.name(sel.foe)}…</span></p>
              {:else if sel.champ && mind}<p class="tip" in:fly={{ y: 10, duration: 320, easing: cubicOut }}><span><strong>From your last {mind.games} games</strong> {mind.mind}</span></p>{/if}
              {#if sel.champ}<div class="split">
                {#if st.mode === "mayhem"}
                <div>
                  <Tiers list={sel.augments} champ={sel.champ} />
                </div>
                {:else}
                <div>
                  <h2>Runes <span class="soft" role="status">{runeNote}</span></h2>
                  <div class="runes" role="group" aria-label="Rune pages">
                    {#each sel.runes as r, i (r.page.perks[0])}
                      {@const on = sel.runeOn && i === sel.rune}
                      <button aria-pressed={on} class:on onclick={() => call("choose_rune", { index: i })}>
                        <img src={peel.runeIcon(r.page.perks[0])} alt="" width="40" height="40" />
                        <span><strong>{peel.rune(r.page.perks[0])}</strong><span class="soft num">{r.source === "riot" ? "Riot’s suggestion" : r.source === "lane" ? `${pct(r.rate)} into ${peel.name(sel.foe)}` : `${pct(r.rate)}, most played`}</span></span>
                      </button>
                    {:else}{#if sel.waiting}{#each [0, 1, 2] as i (i)}<span class="ghost" style:height="64px"></span>{/each}{:else}<p class="soft">No rune pages for this mode.</p>{/if}{/each}
                  </div>
                </div>
                {/if}
                {#if sel.spells.every((s) => spellNames[s])}<div>
                  <h2>Spells</h2>
                  {#if sel.bestSpells}
                  <button class="two" class:on={spellsOn} onclick={() => call("choose_spells", { champ: sel.champ })}>
                    {#each sel.bestSpells as s (s)}<img src={peel.spellIcon(s)} alt={spellNames[s][0]} title={spellNames[s][0]} width="40" height="40" />{/each}
                    <strong>{spellsOn ? "In use" : "Use these"}</strong>
                  </button>
                  {:else}<ul class="build">{#each sel.spells as s (s)}<li><img src={peel.spellIcon(s)} alt={spellNames[s][0]} title={spellNames[s][0]} width="48" height="48" /></li>{/each}</ul>{/if}
                  <p class="soft have" role="status">{spellsNote}</p>
                </div>{/if}
                <div>
                  <h2>Build <span class="soft" role="status">{wayNote}</span></h2>
                  <div class="made">
                  {#if sel.ways.length > 1}<div class="ways" role="group" aria-label="Your build">
                    {#each sel.ways as w, i (w.name)}<button aria-pressed={i === sel.way} class:on={i === sel.way} onclick={() => call("choose_way", { champ: sel.champ, name: w.name })}>{w.name}</button>{/each}
                  </div>{/if}
                  {#if sel.ways[sel.way]}<ul class="build">{#each sel.ways[sel.way].items as b, i (b)}<li in:scale={{ start: 0.8, delay: 60 * i, duration: 320 }}><img src={peel.itemIcon(b)} alt={peel.item(b)} title={peel.item(b)} width="48" height="48" /></li>{/each}</ul>
                  {:else if sel.waiting}<div class="build">{#each [0, 1, 2, 3, 4, 5] as i (i)}<span class="ghost" style:width="48px" style:height="48px"></span>{/each}</div>
                  {:else}<p class="soft">No build for this mode.</p>{/if}
                  </div>
                </div>
              </div>{/if}
            {:else if sel}
              {@const ban = step === "ban"}
              {#if ban && (sel.bans.length || sel.teamBans.length)}<Bans lane={sel.bans} team={sel.teamBans} />
              {:else if !ban && !noLane && sel.picks.length}<Choices {sel} title={pickLine} />
              {:else}
              <h2>{ban ? "Best bans" : noLane ? "Which lane are you playing?" : pickLine}</h2>
              {#if noLane && !ban}<p class="soft">Hover a champion in League and you’ll see the best picks for its lane.</p>
              {:else if sel.waiting}<div class="ghosts">{#each [0, 1, 2] as i (i)}<span class="ghost" style:height={ban ? "148px" : "84px"}></span>{/each}</div>
              {:else}<p class="soft">Can’t load suggestions right now. They’ll show up as soon as the stats load.</p>{/if}
              {/if}
              {#if !ban && !noLane}
                <!-- Always as tall, so nothing moves while you go through champions. The old one fades out under the new one. -->
                <div class="mind">
                  {#key sel.about?.champ ?? -hover}
                    <div in:fade={{ duration: 260, delay: sel.about ? 60 : 180 }} out:fade={{ duration: 160 }}>
                      {#if sel.about}<About about={sel.about} />{#if sel.combos.length}<Combos list={sel.combos} champ={sel.about.champ} />{/if}
                      {:else if hover}<div class="load"><span class="ghost" style:height="44px" style:width="420px"></span><span class="ghost" style:height="76px" style:width="560px"></span></div>
                      {:else}<p class="soft">Hover a champion in League and you’ll see your record and combos here.</p>{/if}
                    </div>
                  {/key}
                </div>
              {/if}
            {/if}
          </div>
        {/key}
      </div></section>
    {:else if guide}<WindowMode bind:step={guide} close={seen} />
    {:else if past && peel.statics}
      <After report={past} note="" back={up} {show} />
    {:else if champion && peel.statics}{#key champion}<Champion champ={champion} bind:spot bind:tab from={behind?.past ? "Your game" : (pages.find((p) => p[0] === page)?.[1] ?? "Back")} back={up} {show} open={(r) => (past = r)} />{/key}
    {:else if page === "champions"}<Champions {show} />
    {:else if page === "tiers"}<TierList {show} />
    {:else if page === "patches"}<Patches bind:at={patch} />
    {:else if st.after?.report && peel.statics && !peel.other}
      <After report={st.after.report} note={st.phase === "queue" ? "Finding your next match." : ""} {show} />
    {:else}
      <Home title={says[0]} line={says[1]} open={(r) => (past = r)} {show} />
    {/if}
  </div>
</main>

<style>
  main { position: relative; display: grid; grid-template: 40px minmax(0, 1fr) auto / minmax(0, 1fr); height: 100vh; background: var(--bg); overflow: clip; }
  .under { display: contents; }
  header { display: flex; align-items: center; gap: var(--s2); padding-left: var(--s4); z-index: 30; background: var(--bg); view-transition-name: top; }
  h1 { font-size: var(--body); }
  header p { flex: 1; min-width: 0; padding-left: var(--s3); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  nav { display: flex; padding-left: var(--s3); }
  nav button { position: relative; height: 40px; padding: 0 var(--s3); font-size: var(--small); font-weight: 600; color: var(--soft); white-space: nowrap; transition: color var(--fast); }
  nav button:hover, nav [aria-current] { color: var(--ink); }
  nav [aria-current]::after { content: ""; position: absolute; inset: auto var(--s3) 0; height: 2px; border-radius: 1px; background: var(--ink); }
  header > button { height: 40px; min-width: 44px; padding: 0 var(--s3); display: grid; place-content: center; font-size: var(--small); color: var(--soft); transition: background-color var(--fast), color var(--fast); }
  header > button:hover { background: var(--raised); color: var(--ink); }
  header > .mode { color: var(--tier-c); white-space: nowrap; } header > .new { color: var(--us); }
  @media (max-width: 1100px) { header { gap: var(--s1); } nav { padding-left: var(--s2); } nav button, header > button { padding-inline: var(--s2); } header > button { min-width: 40px; } nav [aria-current]::after { inset-inline: var(--s2); } header p { padding-left: var(--s2); } }
  .arena { display: grid; grid-template-columns: minmax(0, 1fr) 104px minmax(0, 1fr); min-height: 0; }
  .field { min-height: 0; overflow-y: auto; }
  .note { position: absolute; z-index: 10; top: calc(40px + var(--s1)); left: 50%; translate: -50% 0; width: max-content; font-size: var(--small); }
  .versus { display: grid; align-content: center; justify-items: center; gap: 2px; }
  .vs { font-size: 2.5rem; font-weight: 800; font-stretch: 125%; letter-spacing: -0.04em; line-height: 1; margin-bottom: var(--s3); }
  .lead { font-size: var(--title); font-weight: 700; color: var(--us); }
  .lead.down, .lead.hurry { color: var(--them); }
  .now { padding: var(--s5); min-height: 184px; max-height: calc(100vh - 170px); overflow: hidden; transition: height var(--slow) var(--ease); }
  .now.full { overflow-y: auto; }
  /* In a small window the advice scrolls, so that everyone's name stays in view. */
  main:has(:global(.known)) .now { max-height: calc(100vh - 280px); }
  main:has(:global(.met)) .now, main:has(.field) .now { min-height: 0; max-height: max(72px, calc(100vh - 350px)); }
  .step { display: grid; gap: var(--s3); max-width: 1240px; margin-inline: auto; }
  .mind { display: grid; min-height: 152px; }
  .mind > div { grid-area: 1 / 1; display: grid; gap: var(--s3); align-content: start; min-width: 0; }
  /* Without an answer it doesn't go on for ever. */
  .load { display: grid; gap: var(--s3); animation: enough 300ms 8s forwards; }
  .load .ghost { max-width: 100%; }
  @keyframes enough { to { opacity: 0; } }
  .spawns { display: flex; flex-wrap: wrap; gap: var(--s4); margin: 0; padding: 0; list-style: none; }
  .spawns li { display: flex; align-items: center; gap: var(--s2); }
  .sums { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: var(--s6); margin-bottom: var(--s2); }
  .pair { display: flex; flex-wrap: wrap; gap: var(--s4) var(--s6); align-items: start; }
  /* The runes keep room for their names, also when a whole sentence stands beside the build. */
  .split { margin-top: var(--s2); display: grid; grid-template-columns: minmax(430px, 1fr); grid-auto-flow: column; grid-auto-columns: auto; gap: var(--s5); }
  .split > div { display: grid; gap: var(--s3); align-content: start; }
  /* A long reason goes on in a second line and doesn't take the room from the runes. */
  .split > div:last-child { max-width: 480px; }
  .tip { display: flex; gap: var(--s3); align-items: center; max-width: 110ch; color: var(--soft); }
  .tip img { border-radius: 8px; flex: none; }
  .tip strong { color: var(--ink); }
  .ghosts { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: var(--s3); }
  .runes { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: var(--s2); }
  .runes button, .two { display: flex; gap: var(--s2); align-items: center; padding: var(--s3); border-radius: 12px; background: var(--panel); box-shadow: inset 0 0 0 1px var(--clear); transition: background-color var(--fast), box-shadow var(--fast), transform var(--fast); }
  .runes button:hover, .two:hover { background: var(--raised); }
  .runes button:active, .two:active { transform: scale(0.98); }
  .runes .on, .two.on { background: var(--raised); box-shadow: inset 0 0 0 2px var(--us); }
  .runes button > span, .buys div { display: grid; min-width: 0; }
  .ways { display: flex; flex-wrap: wrap; gap: var(--s2); }
  .ways button { padding: 6px var(--s3); border-radius: 10px; background: var(--panel); font-weight: 650; box-shadow: inset 0 0 0 1px var(--clear); transition: background-color var(--fast), box-shadow var(--fast), transform var(--fast); }
  .ways button:hover { background: var(--raised); }
  .ways button:active { transform: scale(0.98); }
  .ways .on { background: var(--raised); box-shadow: inset 0 0 0 2px var(--us); }
  strong { font-weight: 650; }
  .build, .buys { display: flex; gap: var(--s2); list-style: none; margin: 0; padding: 0; }
  .made { display: grid; gap: var(--s3); }
  /* The builds get a row of their own, which leaves room for the names of the runes. */
  @media (max-width: 1240px) { .split { grid-template-columns: minmax(0, 1fr) auto; grid-auto-flow: row; } .split > div:last-child { grid-column: 1 / -1; max-width: none; } .made { display: flex; flex-wrap: wrap; align-items: center; gap: var(--s3) var(--s5); } }
  .two { justify-self: start; }
  .two strong { min-width: 4.6em; }
  /* Goes on in a new line under the button and takes no room from the runes. */
  .have { width: 0; min-width: 100%; }
  /* Without a gap, but still there: a screen reader only tells what changes in something it already knows. */
  .have:empty { margin-top: calc(-1 * var(--s3)); }
  .build img, .buys img, .two img { border-radius: 8px; }
  .buys { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: var(--s3); }
  .buys li { display: grid; grid-template-columns: 48px minmax(0, 1fr) auto; gap: var(--s3); align-items: center; padding: var(--s3); border-radius: 12px; background: var(--panel); }
  .buys .pick { background: var(--raised); box-shadow: inset 0 0 0 2px var(--us); }
  .tier { width: 48px; height: 48px; display: grid; place-content: center; border-radius: 8px; color: var(--bg); font-size: 1.75rem; font-weight: 800; }
  /* A card that can't be judged. The colours of the letters are in app.css. */
  .tier:global(.t-1) { background: var(--line); color: var(--soft); }
  .level { margin-left: var(--s4); color: var(--us); }
</style>
