<script lang="ts">
  import { onDestroy, onMount, untrack } from "svelte";
  import { fly } from "./motion";
  import { cubicOut } from "svelte/easing";
  import Preview, { type Kind } from "./Preview.svelte";
  import Switcher from "./Switcher.svelte";
  import { call, keyName, onWindows, peel, type Settings } from "./peel.svelte";
  let { close }: { close: () => void } = $props();
  type Switch = { [K in keyof Settings]: Settings[K] extends boolean ? K : never }[keyof Settings];
  type Row = [Switch, string, string];

  const tabs = [["overlay", "Overlay"], ["select", "Champion select"], ["app", "App"]] as const;
  const asked = import.meta.env.DEV ? new URLSearchParams(location.search).get("settings") : null;
  let tab = $state(tabs.find((t) => t[0] === asked)?.[0] ?? tabs[0][0]);

  const overlay: [Kind & Switch, string, string][] = [
    ["items", "Counter items", "Three items that help against the enemies in this game. Until you have boots, the best pair comes first."],
    ["details", "More details while you’re dead", "Shows why each item helps, everyone’s rank and win rate, and who’s ahead in item gold. Opens when you die and closes when you respawn."],
    ["skill", "Next ability", "Tells you which ability to level up as soon as you can."],
    ["bench", "Live benchmark", "Your item gold lead with a small chart, and your minions and kills next to your lane opponent’s. In ARAM it’s deaths instead of minions, next to their team’s average. Starts at minute three."],
    ["augments", "Augments", `Grades the Mayhem augments you’re offered from S to D for the champion you’re playing, and marks the best one. A question mark means that few people take it on your champion, so the letter is Peel’s guess. Needs League in English${onWindows ? ", and a Windows language that can read text on screen" : ""}.`],
    ["objectives", "Objective reminders", "Tells you a minute before a dragon, Void Grubs, Rift Herald or Baron spawns, and counts down the last 15 seconds. Not in Swiftplay, which has its own times."],
    ["relics", "ARAM health relics", "Counts down on the minimap, right where each relic lies, until it’s back. A < in front of the number means your team didn’t see it being taken, so it can be back sooner. Your minimap has to be on the right side."],
    ["inhibs", "Inhibitors", "Counts down on the minimap, right where a destroyed inhibitor stood, until it’s back. Works on Summoner’s Rift and in ARAM, but not in Swiftplay. Your minimap has to be on the right side."],
    ["trinket", "Trinket reminder", "Shows “Ward ready” above your items when your ward or sweeper is back. After ten seconds only its picture stays, until you use it."],
    ["players", "Loading screen", `Everyone’s win rate and how they usually play, in every mode. On Summoner’s Rift you also see their lane and rank. ${onWindows ? "Space hides it and brings it back. " : ""}In Rift games, other players’ names are sent to a stats site to look them up. Yours isn’t.`],
  ];
  const app: Row[] = onWindows ? [
    ["startWithWindows", "Start with Windows", "Peel starts in the tray when your PC does. No window pops up."],
    ["closeToTray", "Keep running when I close the window", "The X only hides Peel, and you’ll find it in the tray. Turn this off if you want the X to quit."],
    ["secondScreen", "Use my second screen", "Peel moves there for champion select, and when League is in Fullscreen."],
  ] : [
    ["startWithWindows", "Start with your Mac", "Peel starts when you sign in. No window pops up, so click its icon in the Dock when you want to see it."],
    ["closeToTray", "Keep running when I close the window", "The X only hides Peel. Click its icon in the Dock to bring it back. Turn this off if you want the X to quit."],
    ["secondScreen", "Use my second screen", "Peel moves there for champion select."],
  ];
  const flash: [Settings["flash"], string][] = [["left", "Left (D)"], ["right", "Right (F)"]];

  // One place at a time can have something to say, right where it happened.
  let problem = $state({ at: "", text: "" }), recording = $state(false);
  async function set(at: string, change: Partial<Settings>) { const text = await peel.set(change); if (text || problem.at === at) problem = { at, text }; }

  // This one is League's own setting, not ours. League has to be open for it, and a running game would undo the change.
  const shut = $derived(peel.state.phase === "offline" ? "Open League to change this." : ["loading", "game"].includes(peel.state.phase) ? "You’re in a game, so change it there under Interface." : peel.state.campTimers === null ? "League hasn’t said yet how this is set." : "");
  const timers = $derived(peel.state.campTimers);
  let changing = false, wanted = false;
  async function setTimers(box: HTMLInputElement) {
    wanted = box.checked;
    if (changing) return;
    changing = true;
    // A second click while League is still busy with the first one counts too.
    let text: string, sent: boolean;
    do { sent = wanted; text = await peel.setCampTimers(sent); } while (!text && sent !== wanted);
    changing = false;
    if (text || problem.at === "timers") problem = { at: "timers", text };
    box.checked = !!peel.state.campTimers;
  }
  // League can be slow and take it after all. Then what we said about it is no longer true.
  $effect(() => { void timers; untrack(() => { if (problem.at === "timers") problem = { at: "", text: "" }; }); });

  function record() { recording = true; problem = { at: "", text: "" }; call("pause_shortcut", { pause: true }); }
  function stop() { if (!recording) return; recording = false; problem = { at: "", text: "" }; listen(); }
  /** Another program can have the keys, and then nothing would happen in the game. */
  async function listen() { try { await call("pause_shortcut", { pause: false }); } catch (e) { problem = { at: "shortcut", text: String(e) }; } }
  // Windows itself can turn off starting with Windows while this page is open, and macOS can give its permission.
  onMount(() => { peel.refresh(); listen(); const again = () => { peel.refresh(); }; window.addEventListener("focus", again); return () => window.removeEventListener("focus", again); });
  onDestroy(stop);
  // Two held keys, or F6 to F11. Anything simpler is taken by League or by typing, and would stop working there.
  function key(e: KeyboardEvent) {
    if (!recording) { if (e.key === "Escape") close(); return; }
    e.preventDefault();
    if (e.key === "Escape") return stop();
    if (["Control", "Shift", "Alt", "AltGraph", "Meta"].includes(e.key)) return;
    const single = /^F([6-9]|1[01])$/.test(e.key);
    const main = single ? e.key : /^[a-z]$/i.test(e.key) ? e.key.toUpperCase() : /^(?:Key|Digit)(.)$/.exec(e.code)?.[1];
    const held = [e.ctrlKey && "Ctrl", e.altKey && "Alt", e.shiftKey && "Shift"].filter(Boolean);
    if (!main || (!single && held.length < 2)) { problem = { at: "shortcut", text: `That won’t work. Hold two of ${keyName("Ctrl")}, ${keyName("Alt")} and Shift and press a letter or number, or use F6 to F11.` }; return; }
    const shortcut = [...held, main].join("+");
    if (shortcut === peel.settings.shortcut) return stop();
    recording = false;
    // Saving listens for the new keys. If that fails, it goes back to the old ones.
    set("shortcut", { shortcut });
  }
</script>

<svelte:window onkeydown={key} />

{#snippet knob(k: Switch)}<input type="checkbox" role="switch" name={k} aria-describedby="{k}-help" checked={peel.settings[k]} onchange={(e) => { const box = e.currentTarget; set(k, { [k]: box.checked }).then(() => (box.checked = peel.settings[k])); }} />{/snippet}
{#snippet words(k: Switch, name: string, help: string)}<span class="name"><strong>{name}</strong>{@render knob(k)}</span><span class="soft" id="{k}-help">{help}</span>{/snippet}
{#snippet trouble(at: string)}{#if problem.at === at && problem.text}<p class="trouble" role="alert">{problem.text}</p>{/if}{/snippet}
{#snippet row([k, name, help]: Row)}<li><label class="row">{@render words(k, name, help)}</label>{@render trouble(k)}</li>{/snippet}
{#snippet card(kind: Kind, k: Switch, name: string, help: string)}<label class:off={!peel.settings[k]}><Preview {kind} /><span class="text">{@render words(k, name, help)}</span></label>{@render trouble(k)}{/snippet}

<section class="page" aria-label="Settings" in:fly={{ y: 16, duration: 260, easing: cubicOut }}>
  <header>
    <h2>Settings</h2>
    <nav aria-label="Settings sections">
      {#each tabs as [k, name] (k)}<button type="button" aria-current={tab === k ? "page" : undefined} onclick={() => { stop(); tab = k; }}>{name}</button>{/each}
    </nav>
    <button type="button" class="plain" onclick={close}>Done</button>
  </header>

  <div class="body">
    {#if tab === "overlay"}
      <ul class="rows">
        {#if peel.sight}
          <li>
            <div class="row keys">
              <strong>Peel can’t see your game yet</strong>
              <span class="soft" id="sight-help">{peel.asked ? "Is Peel turned on in macOS’ list for screen recording? Then restart it, because macOS won’t let it look before that." : "It reads augments, your minimap and your trinket from the screen, and macOS wants your OK for that. Click Allow, turn on Peel in the list for screen recording, and let macOS reopen it. The pictures never leave your Mac."}</span>
              <span class="two"><button type="button" class="plain" aria-describedby="sight-help" onclick={() => peel.look(true)}>{peel.asked ? "Open the list" : "Allow"}</button>{#if peel.asked}<button type="button" class="plain" onclick={() => call("reopen")}>Restart Peel</button>{/if}</span>
            </div>
          </li>
        {/if}
        {@render row(["overlay", "Show advice over the game", `${!onWindows ? "Set League to Borderless if you can. In Fullscreen, some of this may not show up." : peel.state.fullscreen ? "League is in Fullscreen, so nothing can show up there yet. Set Window Mode to Borderless in the game’s Video options." : peel.state.fullscreen === false ? "League isn’t in Fullscreen, so this works." : "League has to be in Borderless or Windowed."} If you turn this off, you still get the advice in this window.`])}
        <li>
          <div class="row keys">
            <strong class:recording aria-live="polite">{#if recording}Press your new keys, or Esc to keep the old ones{:else}Press {#each peel.settings.shortcut.split("+") as k (k)}<kbd>{keyName(k)}</kbd>{/each} to hide or show the whole overlay{/if}</strong>
            <span class="soft">Works in a game, on the loading screen and in ARAM champion select. Your next game always starts with the overlay showing.</span>
            <button type="button" class="plain" aria-label={recording ? "Cancel" : "Change the keys"} onclick={() => (recording ? stop() : record())} onblur={stop}>{recording ? "Cancel" : "Change"}</button>
          </div>
          {@render trouble("shortcut")}
        </li>
      </ul>
      <ul class="cards">
        {#each overlay as [k, name, help] (k)}<li class="card">{@render card(k, k, name, help)}</li>{/each}
        <li class="card">
          <label class:off={!timers}>
            <Preview kind="timers" />
            <span class="text">
              <span class="name"><strong>Jungle timers</strong><input type="checkbox" role="switch" name="timers" aria-describedby={shut ? "timers-shut timers-help" : "timers-help"} checked={!!timers} aria-disabled={!!shut} onclick={(e) => { if (shut) e.preventDefault(); }} onchange={(e) => setTimers(e.currentTarget)} /></span>
              <span class="soft" id="timers-help">Turns on “Enable All Minimap Timers” in League, so you can see when each jungle camp is back. A camp gets a timer when your team sees it being cleared.</span>
            </span>
          </label>
          {#if shut}<p class="extra" id="timers-shut">{shut}</p>{/if}
          {@render trouble("timers")}
        </li>
      </ul>
    {:else if tab === "select"}
      <ul class="cards">
        <li class="card">{@render card("bestPick", "bestPick", "Best champion in ARAM", "Shows you which champion to take, on your cards and on the bench in League’s own window. You also see how often the others win, and their tier in Mayhem.")}</li>
        <li class="card">{@render card("runes", "autoRunes", "Set my runes", "Adds up to three rune pages, all with names that start with Peel, and picks the best one. You can switch between them in the app or in League. Your own pages aren’t touched.")}</li>
        <li class="card">{@render card("itemSets", "itemSets", "Builds in League’s shop", "Adds up to four builds, with the best one first. Pick another one after you lock in and it goes first instead. Your own item sets aren’t touched.")}</li>
        <li class="card">
          {@render card("spells", "spells", "Set my summoner spells", "Picks the ones most players take on your champion, in your lane if you have one, and tells you when it switches them. If you’ve picked your own, Peel leaves them alone.")}
          <div class="extra">
            <span aria-hidden="true">Put Flash on</span>
            <Switcher label="Put Flash on" options={flash} bind:value={() => (peel.settings.flash === "left" ? "left" : "right"), (v) => set("flash", { flash: v as Settings["flash"] })} --track="var(--bg)" />
            {@render trouble("flash")}
          </div>
        </li>
      </ul>
      <ul class="rows">{@render row(["popUp", "Open when champion select starts", "Peel pops up in front of your other windows."])}</ul>
    {:else}
      <ul class="rows">
        {#each app as r (r[0])}{@render row(r)}{/each}
        {#if peel.update}{@render row(["updates", "Update by itself", peel.update.trouble || `${peel.update.ready ? `Peel ${peel.update.ready} is ready. It opens the next time you start Peel.` : "Peel gets new versions from GitHub while you’re not in a game."} You have version ${peel.update.version}.`])}{/if}
      </ul>
    {/if}
  </div>
</section>

<style>
  .page { position: absolute; z-index: 20; inset: 40px 0 0; display: grid; grid-template-rows: auto minmax(0, 1fr); background: var(--bg); }
  header { display: grid; grid-template-columns: 1fr auto 1fr; align-items: center; gap: var(--s4); padding: var(--s2) max(var(--s5), calc((100% - 1240px) / 2)) var(--s4); }
  header .plain { justify-self: end; font-size: var(--body); }
  nav { display: flex; padding: 2px; border-radius: 10px; background: var(--panel); }
  nav button { height: 36px; padding: 0 var(--s4); border-radius: 8px; color: var(--soft); font-weight: 600; transition: background-color var(--fast), color var(--fast); }
  nav button:hover, nav [aria-current] { color: var(--ink); }
  nav [aria-current] { background: var(--raised); }
  .body { overflow-y: auto; padding: 0 var(--s5) var(--s5); display: grid; align-content: start; gap: var(--s4); }
  .body > * { width: 100%; max-width: 1240px; margin-inline: auto; }
  ul { margin: 0; padding: 0; list-style: none; display: grid; }
  .rows { border-radius: 12px; background: var(--panel); }
  .rows li + li { border-top: 1px solid var(--line); }
  label { cursor: pointer; }
  .row { display: grid; padding: var(--s3) var(--s4); }
  .name { display: flex; align-items: center; justify-content: space-between; gap: var(--s3); }
  strong { font-weight: 650; }
  .keys { grid-template-columns: minmax(0, 1fr) auto; gap: 2px var(--s4); }
  .keys > button, .two { grid-area: 1 / 2 / 3; align-self: center; }
  .two { display: flex; gap: var(--s3); }
  .recording { color: var(--us); }
  .cards { grid-template-columns: repeat(3, minmax(0, 1fr)); gap: var(--s4); }
  .card { display: flex; flex-direction: column; border-radius: 12px; overflow: clip; background: var(--panel); }
  .card > label { display: block; transition: background-color var(--fast); }
  .card > label:hover, label.row:hover { background: var(--raised); }
  .text { display: grid; gap: 2px; padding: var(--s3) var(--s4) var(--s4); }
  .card :global(.pic) { transition: opacity var(--fast); }
  .off :global(.pic) { opacity: 0.35; filter: grayscale(1); }
  .extra { display: grid; justify-items: start; gap: var(--s2); padding: 0 var(--s4) var(--s4); font-size: var(--small); color: var(--soft); }
  input[role="switch"] { appearance: none; flex: none; position: relative; width: 40px; height: 24px; margin: 0; border-radius: 12px; background: var(--line); cursor: pointer; transition: background-color var(--fast); }
  input[role="switch"][aria-disabled="true"] { opacity: 0.5; cursor: default; }
  input[role="switch"]::before { content: ""; position: absolute; inset: 3px auto auto 3px; width: 18px; height: 18px; border-radius: 50%; background: var(--soft); transition: transform var(--fast) var(--ease), background-color var(--fast); }
  input[role="switch"]:checked { background: var(--us); }
  input[role="switch"]:checked::before { transform: translateX(16px); background: var(--bg); }
  .plain { height: 40px; }
  .plain:active { transform: scale(0.98); }
  kbd { margin-right: var(--s1); padding: var(--s1) var(--s2); border-radius: 6px; background: var(--line); font: inherit; font-weight: 650; }
  kbd:last-of-type { margin-right: 0; }
  .trouble { color: var(--them); font-size: var(--small); }
  li > .trouble { padding: 0 var(--s4) var(--s3); }
</style>
