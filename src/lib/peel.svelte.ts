import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export type Seat = { champ: number; locked: boolean; role: string; me: boolean };
/** `grade` and `place` are from the Mayhem list, a space and 0 elsewhere. */
export type Pick = { champ: number; rate: number; games: number; why: string; grade?: string; place?: number };
/** `role` is the lane it is strong in. `grade` is its letter there, or a space without one. */
export type Ban = Pick & { role: string; grade: string };
export type Rune = { page: { primary: number; sub: number; perks: number[] }; games: number; rate: number; source: "usual" | "lane" | "riot" };
export type Select = {
  allies: Seat[]; enemies: Seat[]; banned: number[]; bench: Pick[]; hasBench: boolean; offered: boolean; /** ARAM: the cards or the bench from left to right, as League has them */ shown: number[]; /** the one to mark in `bench` or `picks`, in ARAM with a sentence. Null while its numbers are still coming in */ best: { champ: number; text: string; why: string } | null; /** those in `bench` or `picks` that a click gets you now */ free: number[]; step: "ban" | "pick" | "wait" | "done"; endsAt: number;
  role: string; champ: number; picks: Pick[]; bans: Ban[]; teamBans: Ban[]; runes: Rune[]; rune: number; runeState: string; /** League uses the page at `rune`. Without it that one is only the best one */ runeOn: boolean; /** the ways to build your champion, which one is on top of League's shop, and why. No reason means that you picked it */ ways: Way[]; way: number; wayWhy: string; shop: string; spells: number[]; /** the two Peel would take, on your keys */ bestSpells: number[] | null; spellState: string; /** for ten seconds after Peel switched them */ spellNote: SpellNote | null; foe: number; tip: string; waiting: boolean;
  combos: Combo[]; skills: SkillPlan | null; about: About | null; augments: AugmentTip[];
};
export type Way = { name: string; items: number[] };
/** The spells you have now. `moved` means that only Flash went to the other key. */
export type SpellNote = { spells: number[]; moved: boolean };
export type About = { champ: number; grade?: string; /** 0 when it's too rare in your lane for any numbers */ rate: number; games: number; rank: number; of: number; styles: { name: string; games: number; wins: number }[]; mine: number[] | null; points: number; fit: string[] };
export type Report = {
  won: boolean; remake: boolean; minutes: number; damage_share: number; kill_share: number; form: number | null; good: Note[]; work: Note[]; augments: number[]; seen: Seen; /** missing when League has no timeline of the game */ story: Story | null;
  players: { champ: number; ours: boolean; me: boolean; kda: number[]; damage: number; taken: number; gold: number; heal: number; cc: number; cs: number; vision: number; /** damage to turrets, missing in games read before 27 December 2026 */ turrets?: number; /** empty for a bot, and missing in games that League forgot before Peel saved names */ name?: string }[];
};
/** Something you did well or can work on. A champion is in there as {id}: show it with `say`. */
export type Note = { head: string; why: string };
/** Each of `parts` against an even share of your team's, which is 1. See `partNames`. */
export type Seen = { parts: number[]; kill_share: number };
export type Story = {
  map: "rift" | "abyss" | "bloom" | "bilgewater" | "crepe"; /** your lane opponent, or 0 for the average enemy */ foe: number; /** seconds, your team's lead, your own lead */ gold: [number, number, number][];
  /** `ours` means someone on their team died. `x` and `y` are parts of the map. */ kills: { at: number; x: number; y: number; ours: boolean; part: "kill" | "assist" | "death" | ""; killer: number; victim: number }[];
  marks: { at: number; ours: boolean; what: string }[]; tale: string;
};
/** Your last games of one mode together. Without notes until there are five. */
export type Look = Seen & { games: number; good: Note[]; work: Note[]; /** your weakest spot, for champion select */ mind: string };
/** `keys` is empty when only the video explains it. */
export type Combo = { kind: string; keys: string[]; name: string; video: string };
export type SkillPlan = { champ: number; start: string[]; max: string[] };
export type Bench = { name: string; mine: number; theirs: number; good: boolean };
export type AugmentTip = { id: number; name: string; grade: string; why: string; guess: boolean; rarity: string; icon: string };
/** Records are [wins, games]. */
export type Person = {
  champ: number; ours: boolean; me: boolean; role: string; rank: string; on: number[] | null; ranked: boolean; /** their last games of this mode, or of any mode when `alike` is false */ recent: number[] | null; alike: boolean;
  streak: number; points: number | null; group: number; note: string; bot: boolean; private: boolean; waiting: number;
  name: string; spells: number[]; /** the keystone and the second tree, once the game shares them */ runes: number[]; /** `good` speaks for them, or against */ chips: { text: string; good: boolean | null }[];
};
/** One team on the loading screen. `kinds` are physical, magic and true damage as parts of 1, and `damage` goes from 1 to 10. `rank` is the average of the `ranked` ones out of `of` players, empty until it is known. */
export type Side = { ours: boolean; kinds: number[]; damage: number; tip: string; rank: string; ranked: number; of: number };
export type Lobby = { people: Person[]; lines: { champ: number; ours: boolean; head: string; why: string }[]; /** yours and theirs, none in Arena */ teams: Side[]; over: boolean };
export type Row = { champ: number; gold: number; level: number; kda: number[]; me: boolean; dead: boolean };
export type Game = {
  allies: Row[]; enemies: Row[]; threat: { champ: number; ahead: boolean; line: string } | null; /** until you have boots, one or two pairs come first */ buys: { item: number; gold: number; why: string; boots: boolean }[];
  skill: string | null; next: string | null; bench: Bench[]; rival: number; /** your lead in item gold so far */ trend: number[]; /** seconds until the benchmark starts */ benchIn: number; spawns: { name: string; left: number }[]; /** `size` is the minimap's side, and with `most` it can be back sooner */ relics: { x: number; y: number; size: number; left: number; most: boolean }[]; /** inhibitors that are down */ inhibs: { x: number; y: number; size: number; left: number }[]; /** middle and size, as parts of the screen */ trinket: [number, number, number] | null; /** which trinket you have, or 0 */ ward: number; combos: Combo[]; dead: boolean;
  offers: { x: number; y: number; best: boolean; sure: boolean; tip: AugmentTip }[];
};
export type After = { won: boolean | null; champ: number; kda: number[]; gold: number; foe: number; lead: number; report: Report | null };
export type State = {
  phase: "offline" | "idle" | "queue" | "found" | "select" | "loading" | "game" | "after"; mode: "rift" | "aram" | "mayhem" | "arena" | "classic" | "other";
  select: Select | null; game: Game | null; after: After | null; lobby: Lobby | null; noStats: boolean; /** null until something has told us */ fullscreen: boolean | null; /** League’s own timers for every jungle camp. null while League hasn’t said */ campTimers: boolean | null; /** the whole overlay, with the shortcut */ hidden: boolean; /** only the loading screen cards, with Space */ away: boolean;
};
export type Settings = { autoRunes: boolean; popUp: boolean; augments: boolean; players: boolean; secondScreen: boolean; itemSets: boolean; bench: boolean; spells: boolean; /** the best champion, in League's own window */ bestPick: boolean;
  /** "auto" until Peel has seen in your games which key you use */ flash: "auto" | "left" | "right"; overlay: boolean; objectives: boolean; relics: boolean; inhibs: boolean; trinket: boolean; items: boolean; skill: boolean; details: boolean; shortcut: string; closeToTray: boolean; startWithWindows: boolean; /** still has to explain Borderless */ windowTip: boolean; /** gets newer versions by itself */ updates: boolean };
/** One of your own games. `at` is when it started. */
export type Past = { id: number; at: number; mode: string; champ: number; won: boolean; remake: boolean; kda: number[]; secs: number; damage: number; cs: number; items: number[] };
export type Mine = { games: Past[]; whole: boolean; points: Record<string, number>; rank: string; /** by mode, "rift" for all with lanes, and "all" */ looks: Record<string, Look>; /** whose games these are, and who is signed in, or was last */ id: string; last: string; /** `last` first */ accounts: Account[] };
/** `name` is "Name#TAG", without the tag when only an older game told it, or empty. `champ` is the one played most. */
export type Account = { id: string; name: string; /** the picture you chose in League, once Peel has heard which */ icon: number | null; rank: string; games: number; champ: number };
export type Placed = { champ: number; role: string; main: boolean; grade: string; rate: number; games: number; picked: number; banned: number };
/** A letter of " " means that the list has only an order. */
export type Board = { patch: string; champs: Placed[] };
export type PatchCard = { id: string; name: string; date: string };
export type PatchBlock = { kind: "why" | "group" | "text"; text: string } | { kind: "head"; text: string; icon: string } | { kind: "change"; tag: string; what: string; before: string; after: string } | { kind: "picture"; url: string; text: string };
export type PatchNotes = PatchCard & { intro: string; sections: { name: string; parts: { name: string; icon: string; blocks: PatchBlock[] }[] }[] };
/** One way to play a champion: a lane, "aram" or "mayhem". It is number `place` of `of`. */
export type Spot = { id: string; grade: string; rate: number; games: number; picked: number; banned: number; place: number; of: number };
/** An opponent or a teammate, with the win rate of the champion the page is about. */
export type Other = { champ: number; role: string; rate: number; games: number; /** from -2, hard, to 2, easy */ feel: number };
type RuneStat = { page: { primary: number; sub: number; perks: number[] }; games: number; wins: number };
export type Matchup = { tip: string; runes: RuneStat | null; waiting: boolean };
export type Skill = { name: string; icon: string; text: string; cooldown: string; cost: string };
/** Everything on a champion's page. See `sheet.rs`. */
export type Sheet = {
  champ: number; title: string; line: string; /** the passive, then Q, W, E and R */ kit: Skill[]; combos: Combo[]; spots: Spot[]; spot: string; waiting: boolean;
  plan: { runes: RuneStat | null; start: number[]; items: number[]; /** what else is bought */ more: number[]; spells: number[]; skills: string; order: SkillPlan | null; /** two that really differ, the better one first, or nothing */ styles: [string, number][] } | null;
  /** hardest first */ against: Other[]; /** best first */ with: Other[]; foe: number; matchup: Matchup;
  /** the last patches, oldest first */ trend: { name: string; rate: number; picked: number; banned: number }[]; /** from and until which minute (0 is no end), and the win rate */ lengths: [number, number, number][]; augments: AugmentTip[]; /** the stats about the lane could not be loaded */ failed: boolean;
};
export type ProGame = { day: string; player: string; team: string; foe: string; event: string; won: boolean; kda: number[]; keystone: number; items: number[] };
/** `items` and `keystones` come with their number of games. */
export type Pros = { games: ProGame[]; won: number; items: [number, number][]; keystones: [number, number][] };
type Statics = { version: string; champs: Record<string, [string, string, [string, string][]]>; items: Record<string, string>; runes: Record<string, [string, string]>; augments: Record<string, [string, string]> };

/** Otherwise it is a Mac, which has other keys, other window modes and a permission for looking at the game. */
export const onWindows = navigator.userAgent.includes("Windows");
/** What a key of the shortcut is called on this keyboard. */
export const keyName = (k: string) => (onWindows ? k : ({ Ctrl: "Control", Alt: "Option" }[k] ?? k));
const CDN = "https://ddragon.leagueoflegends.com/cdn";
/** The three small ones at the end of a rune page. Riot's list of runes leaves them out. */
const shards: Record<number, [string, string]> = { 5001: ["Health for each level", "HealthScaling"], 5005: ["Attack speed", "AttackSpeed"], 5007: ["Ability haste", "CDRScaling"], 5008: ["Adaptive force", "AdaptiveForce"], 5010: ["Move speed", "MovementSpeed"], 5011: ["Health", "HealthPlus"], 5013: ["Tenacity", "Tenacity"] };
/** Riot's own clip of an ability, as on their website. A few champions have none. */
export const clip = (champ: number, key: string, kind: "webm" | "mp4" | "jpg") => { const n = `${champ}`.padStart(4, "0"); return `https://d28xe8vt774jo5.cloudfront.net/champion-abilities/${n}/ability_${n}_${key}1.${kind}`; };
class Peel {
  state = $state<State>({ phase: "offline", mode: "other", select: null, game: null, after: null, lobby: null, noStats: false, fullscreen: null, campTimers: null, hidden: false, away: false });
  statics = $state.raw<Statics | null>(null);
  settings = $state<Settings>({ autoRunes: true, popUp: true, augments: true, players: true, secondScreen: true, itemSets: true, bench: true, spells: true, bestPick: true,
    flash: "auto", overlay: true, objectives: true, relics: true, inhibs: true, trinket: true, items: true, skill: true, details: true, shortcut: "Ctrl+Shift+X", closeToTray: true, startWithWindows: false, windowTip: true, updates: true });

  /** What keeps Peel from seeing the game on a Mac: your permission ("ask"). */
  sight = $state<"" | "ask">("");
  /** The version that runs, a newer one that waits for a restart, and why that didn't work. Null when there is no place for updates. */
  update = $state.raw<{ version: string; ready: string; trouble: string } | null>(null);
  /** You were sent to macOS' settings for that. It only counts once Peel has restarted. */
  asked = $state(false);
  /** Only Summoner's Rift has lanes. */
  rift = $derived(this.state.mode === "rift" || this.state.mode === "classic");
  /** Your games, also from before League was opened. */
  mine = $state.raw<Mine | null>(null);
  /** The account you picked to look at, or "" for the one that is signed in, or was last. */
  private who = "";
  /** You are looking at an account that isn't the one signed in. */
  other = $derived(!!this.mine && this.mine.id !== this.mine.last);
  /** Goes up when new statistics for the tier list are in. */
  placed = $state(0);
  /** Goes up when there is more for the champion page that is open. */
  sheets = $state(0);
  /** Champion pages from before, so that going back to one shows it at once. */
  known = new Map<string, Sheet>();

  /** The overlay leaves out your games and the tier list, as it never shows them. */
  async start(pages = true) {
    if (!isTauri()) {
      if (import.meta.env.DEV) { const d = await import("./demo"); this.statics = await d.statics(); this.state = d.demo(new URLSearchParams(location.search).get("demo") ?? "idle"); this.settings.autoRunes = new URLSearchParams(location.search).get("runes") !== "off"; await this.read(); await this.look(); this.update = await call("get_update"); }
      return;
    }
    await listen<State>("state", (e) => { this.state = e.payload; if (this.who && ["select", "loading", "game"].includes(e.payload.phase)) this.view(""); });
    await listen<Settings>("settings", (e) => (this.settings = e.payload));
    await listen("ready", () => this.load(pages));
    if (pages) { await listen("update", async () => (this.update = await invoke("get_update"))); await listen("mine", () => this.read()); await listen("tiers", () => { this.placed++; this.sheets++; }); await listen("sheet", () => this.sheets++); }
    await this.load(pages);
  }
  private async load(pages: boolean) {
    this.settings = await invoke<Settings>("get_settings");
    this.statics = await invoke<Statics | null>("get_statics");
    if (pages) { await this.look(); this.update = await invoke("get_update"); }
    if (pages) { await this.read(); this.known.clear(); this.placed++; this.sheets++; }
    const s = await invoke<State | null>("get_state");
    if (s) this.state = s;
  }
  private async read() {
    const { who, mine: old } = this, m = await call<Mine | null>("get_mine", { account: who });
    // You picked another one meanwhile.
    if (who !== this.who) return;
    // Someone else has signed in, so now it is about them.
    if (who && m && old && m.last !== old.last) return this.view("");
    this.mine = m ?? null;
  }
  /** Shows the games of one of your accounts. What Peel does in League always goes by the one signed in, so a champion select brings that one back. */
  async view(id: string) { this.who = id === this.mine?.last ? "" : id; await this.read(); }
  /** Whether you still want to see this account. Right after you pick another one, `mine` is the old one for a moment. */
  shows(id: string) { return id === (this.who || this.mine?.last); }
  /** Task Manager can turn "Start with Windows" off, so ask again before showing the switches. */
  async refresh() { const now = await call<Settings>("get_settings"); if (now) this.settings = now; await this.look(); }
  /** Whether Peel can see the game. With `ask` macOS asks you for that. */
  async look(ask = false) { this.asked ||= ask; this.sight = (await call<Peel["sight"]>("sight", { ask })) ?? ""; }
  /** Saves at once, and sends only what changed. Gives back a sentence when something could not be done, and then the old setting stands. */
  async set(change: Partial<Settings>): Promise<string> {
    const old = this.settings;
    this.settings = { ...old, ...change };
    try { await call("save_settings", { change }); return ""; } catch (e) { this.settings = old; await this.refresh(); return String(e); }
  }
  /** Changes a setting in League itself. Gives back a sentence when that didn't work. */
  async setCampTimers(on: boolean): Promise<string> { try { await call("set_camp_timers", { on }); this.state.campTimers = on; return ""; } catch (e) { return String(e); } }
  /** What is known about a champion now. Peel asks for the rest, and `sheets` goes up when it is there. */
  async sheet(champ: number, spot: string) {
    const s = await call<Sheet | null>("get_sheet", { champ, spot });
    if (s) this.known.set(`${champ}${spot}`, s);
    return s;
  }
  name = (c: number) => this.statics?.champs[c]?.[0] ?? "";
  item = (i: number) => this.statics?.items[i] ?? "";
  rune = (r: number) => this.statics?.runes[r]?.[0] ?? shards[r]?.[0] ?? "";
  face = (c: number) => `${CDN}/${this.statics?.version}/img/champion/${this.statics?.champs[c]?.[1]}.png`;
  avatar = (i: number) => `${CDN}/${this.statics?.version}/img/profileicon/${i}.png`;
  tall = (c: number) => `${CDN}/img/champion/loading/${this.statics?.champs[c]?.[1]}_0.jpg`;
  splash = (c: number) => `${CDN}/img/champion/splash/${this.statics?.champs[c]?.[1]}_0.jpg`;
  spellIcon = (i: number) => `${CDN}/${this.statics?.version}/img/spell/Summoner${spellNames[i]?.[1]}.png`;
  itemIcon = (i: number) => `${CDN}/${this.statics?.version}/img/item/${i}.png`;
  spell = (c: number, key: string) => { const s = this.statics?.champs[c]?.[2]?.["QWER".indexOf(key)]; return { name: s?.[0] ?? key, icon: s ? `${CDN}/${this.statics?.version}/img/spell/${s[1]}` : "" }; };
  /** The passive and the abilities of a champion page, by their place in `kit`. */
  skillIcon = (s: Skill, i: number) => `${CDN}/${this.statics?.version}/img/${i ? "spell" : "passive"}/${s.icon}`;
  augment = (id: number) => this.statics?.augments?.[id];
  augmentIcon = (path: string) => `https://raw.communitydragon.org/latest/game/${path}`;
  /** The game's own picture of the map. Howling Abyss has several looks. */
  mapPicture = (map: Story["map"]) => (map === "rift" ? `${CDN}/${this.statics?.version}/img/map/map11.png` : `https://raw.communitydragon.org/latest/game/assets/maps/info/map12/2dlevelminimap${{ abyss: "", bloom: "_bloom", bilgewater: "_bilgewater2", crepe: "_crepe" }[map]}.png`);
  /** Puts the names in a note. */
  say = (text: string) => text.replace(/\{(\d+)\}/g, (_, c) => this.name(+c) || "your opponent");
  runeIcon = (r: number) => `${CDN}/img/${shards[r] ? `perk-images/StatMods/StatMods${shards[r][1]}Icon.png` : this.statics?.runes[r]?.[1]}`;
}
export const peel = new Peel();
export const call = async <T,>(cmd: string, args?: Record<string, unknown>): Promise<T> => {
  if (isTauri()) return invoke<T>(cmd, args);
  if (import.meta.env.DEV) return (await import("./demo")).answer(cmd, args) as T;
  return undefined as T;
};
/** What an account is called, and the part after the #. */
export const nameOf = (a: Account | undefined) => { const [name, tag = ""] = (a?.name ?? "").split("#"); return [name || "Unnamed account", tag]; };
/** What to show as someone's rank, or in Arena how well they know their champion. Empty while it is still being looked up. */
export const standing = (p: Person) => (p.bot ? "Bot" : p.private ? "Private profile" : peel.state.mode !== "arena" ? p.rank || (p.waiting === 2 ? "" : "Unranked") : p.points === null ? "" : p.points ? `${mastery(p.points)} mastery` : "No mastery");
/** The game's own picture of what is about to appear. */
export const spawnIcon = (name: string) => `/objectives/${({ Dragon: "dragon", "Elder Dragon": "elder", "Void Grubs": "grubs", "Rift Herald": "herald", Baron: "baron" } as Record<string, string>)[name] ?? "relic"}.webp`;
export const pct = (x: number) => `${(x * 100).toFixed(1)}%`;
export const share = (x: number) => `${Math.round(x * 100)}%`;
/** Where the arrow keys, Home and End lead in a row that ends at `last`. Other keys lead nowhere. */
export function arrows(e: KeyboardEvent, at: number, last: number) {
  const to = ({ ArrowLeft: at - 1, ArrowRight: at + 1, Home: 0, End: last } as Record<string, number>)[e.key];
  if (to === undefined || e.altKey) return;
  e.preventDefault();
  return Math.min(last, Math.max(0, to));
}
/** What players call each mode, in the order the filters show them. */
export const modes: Record<string, string> = { mayhem: "ARAM Mayhem", aram: "ARAM", solo: "Ranked Solo/Duo", flex: "Ranked Flex", normal: "Normal", classic: "League Classic", arena: "Arena", other: "Other" };
export const lanes: Record<string, string> = { TOP: "Top", JUNGLE: "Jungle", MIDDLE: "Mid", BOTTOM: "Bot", UTILITY: "Support" };
/** Filters for the modes you have really played. */
export const inModes = (all: Past[]): [string, string][] => [["all", "All"], ...Object.entries(modes).filter(([k]) => all.some((g) => g.mode === k))];
/** Your numbers over some games. Leave remakes out before. */
export function sum(all: Past[]) {
  const n = Math.max(1, all.length), add = (f: (g: Past) => number) => all.reduce((a, g) => a + f(g), 0), minutes = Math.max(1, add((g) => g.secs) / 60), wins = add((g) => +g.won);
  const kda = [0, 1, 2].map((i) => add((g) => g.kda[i]));
  return { games: all.length, wins, rate: wins / n, score: kda.map((x) => x / n), kda: (kda[0] + kda[2]) / Math.max(1, kda[1]), damage: add((g) => g.damage) / minutes, cs: add((g) => g.cs) / minutes };
}
/** "kaisa" finds Kai'Sa and "mundo" finds Dr. Mundo, but "kai" does not find Mordekaiser: only starts of words count. */
export const fits = (name: string, find: string) => { const bare = (t: string) => t.toLowerCase().replace(/[^a-z0-9]/g, ""); return [...name.matchAll(/[A-Za-z0-9]+/g)].some((w) => bare(name.slice(w.index)).startsWith(bare(find))); };
/** Summoner spells: name, and Riot's name for the picture. */
export const spellNames: Record<number, [string, string]> = { 1: ["Cleanse", "Boost"], 3: ["Exhaust", "Exhaust"], 4: ["Flash", "Flash"], 6: ["Ghost", "Haste"], 7: ["Heal", "Heal"], 11: ["Smite", "Smite"], 12: ["Teleport", "Teleport"], 13: ["Clarity", "Mana"], 14: ["Ignite", "Dot"], 21: ["Barrier", "Barrier"], 32: ["Mark", "Snowball"] };
/** What each augment tier means. */
export const tiers: Record<string, string> = { S: "Excellent", A: "Great", B: "Good", C: "Situational", D: "Not good", "?": "Not rated" };
/** Only for cards without a badge on your champion: that the letter is ours, and why. */
export const guess = (t: AugmentTip) => (!t.guess ? "" : t.grade === "?" ? t.why : `Peel’s guess. ${t.why}`);
/** The most telling win rate we have for someone, and what it covers. */
export function form(p: Person): { rate: number; games: number; few: string } | null {
  // In ARAM you get your champion by chance, so a handful of games on it says less than all of them together. In Arena everyone has the same measure.
  if (p.on && peel.state.mode !== "arena" && p.on[1] >= (peel.rift ? 3 : 8)) return { rate: p.on[0] / p.on[1], games: p.on[1], few: peel.rift ? `${p.on[1]} ${p.ranked ? "ranked" : "recent"}` : `${p.on[1]} on it` };
  if (p.recent && p.recent[1] >= 5) return { rate: p.recent[0] / p.recent[1], games: p.recent[1], few: !p.alike ? "any mode" : peel.state.mode === "arena" ? `top half in ${p.recent[1]}` : ["aram", "mayhem"].includes(peel.state.mode) ? `${p.recent[1]} ARAMs` : `last ${p.recent[1]}` };
  return null;
}
/** Few games say little, so their win rate stays white. */
export const tone = (f: { rate: number; games: number }) => (f.games < 10 ? "" : f.rate >= 0.55 ? "good" : f.rate <= 0.45 ? "them" : "");
/** "Platinum IV" has a picture named after its first word. */
export const crest = (p: { rank: string; private?: boolean }) => (p.rank && !p.private ? `/ranks/${p.rank.split(" ")[0].toLowerCase()}.webp` : "");
/** How often someone plays their champion, and how it goes. */
export function played(p: Person): { rate: number | null; games: string; tone: string } | null {
  if (!peel.rift) { const f = form(p); return f && { rate: f.rate, games: f.few, tone: tone(f) }; }
  if (p.on && p.on[1] > 0) return { rate: p.on[0] / p.on[1], tone: tone({ rate: p.on[0] / p.on[1], games: p.on[1] }), games: p.ranked ? `${p.on[1]} ranked` : `${p.on[1]} of last ${p.recent?.[1] ?? 20}` };
  return p.recent ? { rate: null, tone: "", games: `0 of last ${p.recent[1]}` } : null;
}
/** Some modes have a champion more than once. Then nobody can tell whose record it is, so there is none. */
export const only = <T>(list: T[]) => (list.length === 1 ? list[0] : undefined);
/** Where a champion is played. */
export const spotName = (id: string) => lanes[id] ?? modes[id] ?? "";
export const mastery = (n: number) => (n >= 1e6 ? `${(n / 1e6).toFixed(1)}M` : n >= 1000 ? `${Math.round(n / 1000)}k` : `${n}`);
export function party(p: Person, all: Person[]) {
  if (!p.group) return "";
  const n = all.filter((x) => x.ours === p.ours && x.group === p.group).length, more = all.some((x) => x.ours === p.ours && x.group > 1);
  return `${{ 2: "Duo", 3: "Trio" }[n] ?? `Group of ${n}`}${more ? ` ${p.group}` : ""}`;
}
/** The order of `parts`. */
export const partNames = ["Damage", "Damage taken", "Crowd control", "Healing", "Gold", "Deaths", "Vision"];
/** Seconds as on the game clock. */
export const clock = (s: number) => `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, "0")}`;
export const gold = (x: number) => (x >= 1000 ? `${(x / 1000).toFixed(1)}k` : `${x}`);
