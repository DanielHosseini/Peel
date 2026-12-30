// Sample states for looking at the screens in a browser: /?demo=ban, pick, waiting, locked, aram, cards, game, after. ?champion=103&spot=MIDDLE&tab=skills opens a champion. &free=none for a bench that is still closed, and &taken for one that someone else takes. Add &mode=classic (or arena) for the modes without suggestions, &boots=1 (or 2) for someone who still needs boots, &size=1 (or 1,3) for a loading screen or game with fewer players, &fullscreen for League in Fullscreen (=stuck when it stays that way), &fresh for someone without games. Never part of the built app.
import type { Person, Side, State } from "./peel.svelte";
const V = "16.24.1";
export async function statics() {
  const g = (f: string) => fetch(`https://ddragon.leagueoflegends.com/cdn/${V}/data/en_US/${f}.json`).then((r) => r.json());
  const [c, i, r] = await Promise.all([g("championFull"), g("item"), g("runesReforged")]);
  const runes: Record<string, [string, string]> = {};
  for (const t of r) { runes[t.id] = [t.name, t.icon]; for (const s of t.slots) for (const x of s.runes) runes[x.id] = [x.name, x.icon]; }
  return { version: V, champs: Object.fromEntries(Object.values<any>(c.data).map((x) => [x.key, [x.name, x.id, x.spells.map((s: any) => [s.name, s.image.full])]])), items: Object.fromEntries(Object.entries<any>(i.data).map(([k, x]) => [k, x.name])), runes, augments: {} } as any;
}
const seat = (champ: number, role = "", me = false, locked = champ > 0) => ({ champ, role, me, locked });
const roles = ["TOP", "JUNGLE", "MIDDLE", "BOTTOM", "UTILITY"];
const base: State = { phase: "idle", mode: "rift", select: null, game: null, after: null, lobby: null, noStats: false, fullscreen: new URLSearchParams(location.search).has("fullscreen"), campTimers: new URLSearchParams(location.search).get("timers") === "on", hidden: false, away: false };
const p = (champ: number, rate: number, games: number, why: string, grade = " ") => ({ champ, rate, games, why, grade });
const m = (champ: number, rate: number, grade: string, place: number, own: string) => ({ ...p(champ, rate, 0, `Number ${place}${own || " of 173"}`), grade, place });
const ban = (champ: number, grade: string, rate: number, games: number, why: string, role = "UTILITY") => ({ ...p(champ, rate, games, why), grade, role });
const buy = (item: number, gold: number, why: string, boots = false) => ({ item, gold, why, boots });
const rune = (perks: number[], primary: number, sub: number, games: number, rate: number) => ({ page: { primary, sub, perks }, games, rate, source: (games > 9999 ? "usual" : games ? "lane" : "riot") as "usual" | "lane" | "riot" });
const combos = [
  { kind: "With your ultimate", keys: ["Q", "E", "A", "R"], name: "Q + E + AA + R", video: "4e1RayunSYs" }, { kind: "Basic", keys: ["Q", "W", "E"], name: "Q + W + E", video: "IBu3ErcdugI" },
  { kind: "With Flash", keys: ["Flash", "Q", "W", "E", "R"], name: "Flash + Q + W + E + R", video: "vUCGzQRwDl0" }];
const person = (champ: number, ours: boolean, rank: string, on: number[] | null, ranked: boolean, points: number | null) => ({ champ, ours, me: champ === 53, role: "", rank, on, ranked, recent: [9, 20], alike: true, streak: 0, points, group: 0, note: "", bot: false, private: champ === 99, waiting: 0, name: "", spells: [] as number[], runes: [] as number[], chips: [] as Person["chips"] });
const people = [person(86, true, "Gold II", [34, 61], true, 231000), person(254, true, "", [1, 4], false, 18200), person(103, true, "Platinum IV", [70, 118], true, 412000), person(16, true, "Silver I", null, false, 900), person(53, true, "Gold IV", [2, 4], false, 52000),
  person(122, false, "Emerald II", [22, 51], true, 96000), person(64, false, "Grandmaster", [81, 140], true, 1240000), person(99, false, "", [3, 7], false, 34000), person(222, false, "Diamond I", [44, 56], true, 640000), person(89, false, "Silver III", null, false, null)];
/** The same ten on the loading screen, with everything there is to know. Their names are made up. */
const chip = (text: string, good: boolean | null = null) => ({ text, good });
const loading: Person[] = people.map((p, i) => ({ ...p, role: roles[i % 5], group: [0, 0, 1, 1, 0, 0, 0, 0, 1, 1][i], name: ["Ironwall", "Loud Jungler", "ninth tail", "banana farmer", "You", "Axe Enjoyer", "one more ward", "", "Rocket Science", "sunrise"][i],
  spells: [[4, 12], [11, 4], [4, 14], [4, 7], [14, 4], [4, 12], [4, 11], [4, 14], [4, 7], [4, 14]][i], runes: [[8010, 8400], [9923, 8200], [8112, 8200], [8214, 8400], [8439, 8300], [8010, 8400], [8010, 8300], [8229, 8300], [9923, 8200], [8439, 8300]][i],
  chips: [[chip("Rarely dies", true), chip("Top main")], [chip("Usually top", false)], [chip("Ahri main", true), chip("High damage", true)], [chip("New to Soraka", false), chip("Usually support", false), chip("Dies a lot", false)], [chip("Great vision", true), chip("Support main")],
    [chip("Dies a lot", false), chip("Top main")], [chip("Lee Sin main", true), chip("Great vision", true)], [], [chip("Jinx main", true), chip("Won the last 5", true), chip("High damage", true)], [chip("Usually jungle", false)]][i] }));
/** One card for each letter and rarity, one of them judged by Peel. They have no pictures here. */
const cards = ["silver", "gold", "prismatic"].flatMap((rarity, r) => [["S", "Celestial Body"], ["S", "Goliath"], ["A", "Firebrand"], ["B", "Typhoon"], ["C", "Ultra Hydra"], ["D", "Escape Plan"]].map(([grade, name], i) => ({ id: r * 10 + i, name, grade, rarity, icon: `none-${r}-${i}`, guess: false, why: "" })));
/** The same ten outside the Rift, where lanes and ranks don't count. Someone plays this too little, someone else hardly plays at all. */
const teams: Side[] = [{ ours: true, kinds: [0.31, 0.63, 0.06], damage: 4, tip: "Expect them to buy magic resist.", rank: "Gold II", ranked: 4, of: 5 }, { ours: false, kinds: [0.67, 0.24, 0.09], damage: 8, tip: "Armor goes a long way against them.", rank: "Emerald II", ranked: 4, of: 5 }];
const casual = (runes: boolean): Person[] => loading.map((p, i) => ({ ...p, role: "", ranked: false, on: i === 8 ? [7, 9] : [1, 2], recent: [[13, 20], [9, 20], [11, 19], [2, 20], [10, 20], [8, 17], [15, 20], null, [12, 20], [2, 4]][i], alike: i !== 3, runes: runes ? p.runes : [],
  spells: i % 3 ? [4, 32] : [6, 4], chips: [[chip("Soaks up damage")], [], [chip("Ahri main", true), chip("High damage", true)], [chip("New to Soraka", false), chip("Rarely plays ARAM", false)], [chip("Rarely dies", true)], [chip("Dies a lot", false)], [chip("Lee Sin main", true), chip("Won the last 5", true)], [], [chip("Jinx main", true), chip("High damage", true), chip("Dies a lot", false)], []][i] }));
/** Eighteen in teams of three, some of whom queued together. */
const crowd: Person[] = [53, 222, 103, 86, 254, 122, 64, 99, 89, 16, 51, 25, 201, 412, 1, 2, 3, 51].map((champ, i) => ({ ...loading[i % 10], champ, ours: i < 2, me: i === 0, private: champ === 99, name: champ === 99 ? "" : ["You", "Rocket Science", "ninth tail", "Ironwall", "Loud Jungler", "Axe Enjoyer"][i] ?? `Player ${i + 1}`,
  role: "", ranked: false, on: [1, 2], recent: champ === 99 ? null : [[9, 14], [11, 20], [15, 20], [5, 16], [6, 12], [3, 17]][i % 6], alike: i !== 11, group: [1, 1, 1, 1, 1, 2, 2, 3, 3][i] ?? 0, spells: [], runes: [],
  chips: champ === 99 ? [] : [[], [chip("High damage", true)], [chip("First in 6 of 20", true), chip("High damage", true)], [chip("Dies a lot", false)], [], i === 11 ? [chip("Rarely plays Arena", false)] : [chip("Soaks up damage")]][i % 6] }));
/** What is left of a sample in another mode: `&mode=aram`, `mayhem`, `other`, `arena` or `classic`. */
export function demo(k: string): State {
  const s = every(k), size = new URLSearchParams(location.search).get("size");
  if (!size || !s.lobby || s.mode === "arena") return s;
  // `&size=1` is one against one, `&size=1,3` one against three.
  const [us, them = us] = size.split(",").map(Number), side = (ours: boolean) => s.lobby!.people.filter((p) => p.ours === ours);
  const people = [...side(true).slice(5 - us), ...side(false).slice(0, them)].map((p) => ({ ...p, group: 0 }));
  return { ...s, game: s.game && { ...s.game, allies: s.game.allies.slice(5 - us), enemies: s.game.enemies.slice(0, them) }, lobby: { ...s.lobby, people, teams: s.lobby.teams.map((t) => { const of = people.filter((p) => p.ours === t.ours).length; return { ...t, of, ranked: Math.min(of, t.ranked) }; }), lines: s.lobby.lines.filter((l) => people.some((p) => p.champ === l.champ)) } };
}
function every(k: string): State {
  const s = sample(k), mode = new URLSearchParams(location.search).get("mode") as State["mode"] | null;
  if (!mode) return s;
  if (s.lobby && k === "loading" && mode === "classic") {
    // The ranked records are about today's League, so only the last games are left.
    return { ...s, mode, lobby: { ...s.lobby, people: s.lobby.people.map((p) => ({ ...p, ranked: false, on: p.on && p.ranked ? [Math.round((14 * p.on[0]) / p.on[1]), 14] : p.on })),
      lines: [{ champ: 222, ours: false, head: "Respect their Jinx", why: "Wins 79% on it in 14 recent games" }, { champ: 122, ours: false, head: "Pressure their Darius", why: "Wins 43% on it in 14 recent games" }, { champ: 103, ours: true, head: "Play around your Ahri", why: "Wins 57% on it in 14 recent games" }] } };
  }
  if (s.lobby && k === "loading") {
    const arena = mode === "arena", lines = arena ? [{ champ: 103, ours: false, head: "Watch out for Ahri", why: "Top half in 15 of the last 20 Arenas" }, { champ: 122, ours: false, head: "Go for Darius", why: "Top half in 3 of the last 17 Arenas" }]
      : [{ champ: 64, ours: false, head: "Respect their Lee Sin", why: "Won 15 of the last 20 ARAMs" }, { champ: 89, ours: false, head: "Pressure their Leona", why: "New to this champion" }, { champ: 86, ours: true, head: "Play around your Garen", why: "Won 13 of the last 20 ARAMs" }];
    // A mode that comes and goes: nobody can be new to it, and it has no name of its own there.
    if (mode === "other") return { ...s, mode, lobby: { ...s.lobby, people: casual(true).map((p) => ({ ...p, chips: p.chips.filter((c) => !c.text.startsWith("Rarely plays")) })), lines: lines.map((l) => ({ ...l, why: l.why.replace("ARAMs", "in this mode") })) } };
    return { ...s, mode, lobby: { ...s.lobby, people: arena ? crowd : casual(mode !== "mayhem"), lines, teams: arena ? [] : [teams[0], { ...teams[1], kinds: [0.41, 0.54, 0.05], damage: 6, tip: "Armor or magic resist alone won’t be enough." }] } };
  }
  const rows = crowd.map((p, i) => ({ champ: p.champ, gold: 5000 + 170 * i, level: 11, kda: [i % 7, 3, 4 + (i % 5)], me: p.me, dead: false }));
  return { ...s, mode, lobby: mode === "arena" && s.game ? { people: crowd, lines: [], teams: [], over: true } : s.lobby, select: s.select && { ...s.select, picks: [], bans: [], teamBans: [], runes: [], ...(mode === "arena" || mode === "classic" ? { ways: [], bestSpells: null } : {}), combos: [], about: null, tip: "", foe: 0, shop: "", runeState: "" },
    game: s.game && { ...s.game, ...(mode === "arena" ? { allies: rows.slice(0, 9), enemies: rows.slice(9) } : {}), threat: null, buys: [], skill: null, next: null, bench: [], trend: [], benchIn: 0, combos: [], spawns: [], relics: [], inhibs: [], offers: [] } };
}
function sample(k: string): State {
  // &note shows the note about your spells, and &note=moved the one for Flash alone. Also on /overlay. &spells=joined is a Peel opened in the middle of champion select.
  const q = new URLSearchParams(location.search), noted = q.has("note") && (q.get("note") || "set");
  const free = (all: number[]) => (q.get("free") === "none" ? [] : all);
  const sel = {
    allies: [86, 254, 103, 222, 0].map((c, i) => seat(c, roles[i], i === 4)), enemies: [[122, "TOP"], [64, "JUNGLE"], [0, ""], [51, "BOTTOM"], [89, "UTILITY"]].map(([c, r]) => seat(c as number, r as string)), banned: [25, 412], bench: [], hasBench: false, offered: false, shown: [], best: { champ: 16, text: "", why: "" }, free: free([16, 25, 53]),
    step: "pick" as const, endsAt: Date.now() + 24000, role: "UTILITY", champ: 0, foe: 89, tip: "", waiting: false, combos: [], skills: null, about: null, augments: [], shop: "saved", spells: q.has("spells") ? [6, 7] : [14, 4], bestSpells: [14, 4], spellState: q.get("spells") || "set", spellNote: noted ? { spells: [14, 4], moved: noted === "moved" } : null, ways: [], way: 0, wayWhy: "", runeState: "off", runeOn: false, rune: 0, runes: [],
    picks: [p(16, 0.531, 90412, "Beats Leona, and your team needs magic damage", "S"), p(25, 0.524, 80655, "Beats Leona", "S"), p(53, 0.503, 70508, "Even into Leona", "A")],
    bans: [ban(25, "S", 0.531, 7204, "Beats Blitzcrank"), ban(412, "S", 0.511, 282400, "Picked in 14% of games"), ban(201, "S", 0.517, 104900, "Picked in 5% of games")],
    teamBans: [ban(14, "S", 0.544, 121300, "Picked in 6% of games", "JUNGLE"), ban(245, "S", 0.516, 110400, "Picked in 6% of games", "MIDDLE"), ban(4, "A", 0.509, 121000, "Picked in 6% of games", "MIDDLE")],
  };
  if (k === "ban") return { ...base, phase: "select", select: { ...sel, step: "ban", enemies: [0, 0, 0, 0, 0].map((c) => seat(c)), banned: [] } };
  if (k === "pick") return { ...base, phase: "select", select: sel };
  if (k === "nolane") return { ...base, phase: "select", select: { ...sel, step: "pick", role: "", foe: 0, picks: [], allies: [86, 0, 103, 0, 0].map((c, i) => seat(c, "", i === 4)), enemies: [0, 0, 0, 0, 0].map((c) => seat(c)) } };
  if (k === "waiting") return { ...base, phase: "select", select: { ...sel, picks: [], best: null, waiting: true } };
  if (k === "after") return { ...base, phase: "after", after: { won: true, champ: 53, kda: [2, 6, 19], gold: 8200, foe: 89, lead: 1300, report: null } };
  const done = { ...sel, step: "done" as const, champ: 53, combos, about: { champ: 53, rate: 0.51, games: 172400, rank: 8, of: 44, styles: [], mine: [2, 4], points: 52000, fit: ["You lock enemies down and Jinx finishes them"] }, // &runes=off is without "Set my runes", and swift is Swiftplay. Also yours, or what League said when it refused a page.
    runeState: (q.get("runes") ?? "saved").replace("swift", "off"), runeOn: !q.has("runes"), tip: "Keep minions between you and Leona so her Zenith Blade can’t reach you, and hook her carry once she has gone in.", 
    // &way=1 is a build you picked yourself, and &ways=1 a champion with only one.
    ways: [{ name: "Tank", items: [3190, 3047, 3050, 3110, 3109, 3075] }, { name: "AP", items: [3118, 3020, 3087, 4646, 3089, 4645] }, { name: "Bruiser / Tank", items: [3078, 3047, 3053, 6333, 3110, 3075] }, { name: "Winter’s Approach Tank", items: [3119, 3111, 3084, 3075, 3083, 3110] }].slice(0, +(q.get("ways") ?? 4)), way: +(q.get("way") ?? 0), wayWhy: q.has("way") ? "" : q.get("why") ?? "The usual build against Leona",
    allies: sel.allies.map((s, i) => (i === 4 ? seat(53, "UTILITY", true) : s)),
    runes: [rune([8439, 8463, 8473, 8242, 8306, 8347, 5007, 5001, 5011], 8400, 8300, 42642, 0.512), rune([8465, 8463, 8473, 8242, 8306, 8347, 5007, 5001, 5011], 8400, 8300, 1867, 0.508), rune([8351, 8306, 8345, 8347, 8463, 8242, 5007, 5001, 5011], 8300, 8400, 0, 0)] };
  if (k === "locked") return { ...base, phase: "select", select: done };
  // ?demo=cards&cards=2 for two of them, or 4. Both also work on /overlay, as they are drawn over League's window. &mode=aram has no letters.
  if (k === "cards") { const n = +(new URLSearchParams(location.search).get("cards") ?? 3), plain = new URLSearchParams(location.search).get("mode") === "aram";
    const all = [m(99, 0.49, "B", 162, ""), m(17, 0.538, "S", 3, ", and you won 5 of 8"), m(53, 0.467, "C", 171, ""), m(22, 0.482, "B", 120, "")].slice(0, n).sort((a, b) => b.rate - a.rate);
    return { ...base, phase: "select", mode: "mayhem", select: { ...sel, hasBench: true, offered: true, shown: [99, 17, 53, 22].slice(0, n), free: free([99, 17, 53, 22]), best: { champ: 17, text: "Pick Teemo", why: "" }, step: "done", allies: sel.allies.map((_, i) => seat([86, 0, 103, 0, 0][i], "", i === 4)), enemies: [], foe: 0, picks: [], bans: [], teamBans: [], bench: plain ? all.map((x) => ({ ...x, grade: " ", place: 0, why: "Wins 54% as mage" })) : all } }; }
  if (k === "aram") return { ...base, phase: "select", mode: "mayhem", select: { ...done, spells: [32, 4], bestSpells: [32, 4], spellNote: noted ? { spells: [32, 4], moved: noted === "moved" } : null, hasBench: true, shown: [81, 99, 17, 22, 222], free: free([81, 99, 17, 22, 222]), best: { champ: 17, text: "Teemo is worth the swap", why: "It’s number 3 in the tier list, and yours is number 171." }, allies: sel.allies.map((s, i) => seat([86, 254, 103, 222, 53][i], "", i === 4)), enemies: [], foe: 0, tip: "", banned: [], about: { ...done.about, champ: 53, grade: "C", rate: 0.467, games: 0, rank: 171, of: 173 }, bench: [m(17, 0.538, "S", 3, ", and you won 5 of 8"), m(99, 0.49, "B", 162, ""), m(22, 0.482, "B", 120, ""), m(222, 0.505, "B", 131, ", and you won 9 of 14"), m(81, 0.469, "C", 170, ""), m(53, 0.467, "C", 171, "")].sort((a, b) => a.place - b.place), augments: cards } };
  const row = (champ: number, g: number, kda: number[], me = false, dead = false) => ({ champ, gold: g, level: 11, kda, me, dead });
  if (k === "game" || k === "overlay" || k === "dead") return { ...base, phase: "game", mode: "mayhem", lobby: { people: casual(false), lines: [], teams, over: true }, game: { combos,
    allies: [row(86, 7200, [4, 5, 9]), row(254, 6100, [3, 6, 8]), row(103, 8350, [8, 4, 10]), row(16, 4900, [1, 5, 17]), row(53, 5200, [2, 6, 19], true, k !== "game")],
    enemies: [row(122, 6900, [5, 5, 7]), row(64, 5700, [4, 6, 6]), row(99, 6300, [4, 3, 12]), row(222, 11900, [14, 2, 6]), row(89, 4300, [0, 4, 21])],
    threat: { champ: 222, ahead: true, line: "They’re building crit" }, skill: "E", next: "E", bench: [{ name: "Deaths", mine: 6, theirs: 4, good: false }, { name: "Kills and assists", mine: 21, theirs: 14, good: true }, { name: "Item gold", mine: 5200, theirs: 7020, good: false }], rival: 0, trend: [0, 0, 60, 180, 250, 210, 400, 520, 480, 300, 340, 90, -120, -80, -350, -700, -640, -900, -1300, -1250, -1500], benchIn: 0, spawns: k === "dead" ? [{ name: "Baron", left: 12 }] : [], relics: k === "game" ? [] : [{ x: 0.9109, y: 0.9156, size: 0.2357, left: 64, most: false }, { x: 0.9227, y: 0.8926, size: 0.2357, left: 105, most: false }, { x: 0.9532, y: 0.8432, size: 0.2357, left: 38, most: true }],
    // One of ARAM, or with &inhibs all six of the Rift.
    inhibs: k === "game" ? [] : (new URLSearchParams(location.search).has("inhibs") ? [[0.8933, 0.9668, 300], [0.8911, 0.936, 251], [0.8731, 0.9304, 188], [0.9831, 0.8098, 97], [0.9654, 0.8044, 64], [0.9624, 0.7731, 9]] : [[0.9617, 0.8135, 187]]).map(([x, y, left]) => ({ x, y, size: 0.2357, left })), trinket: k === "game" ? null : [0.616, 0.931, 0.0222], ward: 3340, dead: k !== "game",
    buys: [...[buy(3047, 1200, "3 of them deal physical damage", true), buy(3111, 1250, "Magic resist and shorter crowd control against Lux", true)].slice(0, Number(new URLSearchParams(location.search).get("boots") ?? 0)), buy(3143, 2700, "Jinx’s crits hit you softer"), buy(3110, 2500, "Slows Jinx’s attacks"), buy(3075, 2450, "Cuts Lux’s healing")].slice(0, 3),
    offers: k === "overlay" ? [{ x: 0.308, y: 0.1975, best: true, sure: true, tip: { rarity: "gold", icon: "", id: 1, name: "Celestial Body", grade: "S", why: "", guess: false } }, { x: 0.5, y: 0.1975, best: false, sure: true, tip: { rarity: "gold", icon: "", id: 2, name: "Firebrand", grade: "A", why: "", guess: false } }, { x: 0.692, y: 0.1975, best: false, sure: true, tip: { rarity: "gold", icon: "", id: 3, name: "Upgrade Ravenous Hydra", grade: "D", why: "Champions like yours hardly ever take it", guess: true } }] : [],
  } };
  if (k === "loading") return { ...base, phase: "loading", lobby: { people: loading, teams, over: false, lines: [
    { champ: 222, ours: false, head: "Respect their Jinx", why: "Wins 79% on it in 56 ranked games" }, { champ: 122, ours: false, head: "Pressure their Darius", why: "Wins 43% on it in 51 ranked games" }, { champ: 103, ours: true, head: "Play around your Ahri", why: "Wins 59% on it in 118 ranked games" }] } };
  return { ...base, phase: k as State["phase"] };
}

const note = (head: string, why: string) => ({ head, why });
const first = "You die first in 31% of your team’s fights, and 20% would be an even share. Let someone tougher go in before you.";
const look = (games: number) => ({ games, kill_share: 0.71, parts: [1.12, 0.77, 0.83, 0.6, 1.02, 0.93, 0], good: games < 5 ? [] : [note("You deal more than your share", "You deal 12% more than an even share of your team’s damage."), note("You stay alive", "Your deaths are 7% below an even share of your team’s.")],
  work: games < 5 ? [] : [note("You’re often the first to fall", first), note("You miss some of the fights", "You’re part of 58% of your team’s kills, and about 67% is usual. Stay closer to your team.")], mind: games < 5 ? "" : first });
/** What the backend would answer. A test can put real answers in `window.peel` first. */
export function answer(cmd: string, args: any = {}): unknown {
  const real = (window as any).peel?.[cmd];
  if (real !== undefined) return typeof real === "function" ? real(args) : real;
  const pool = [53, 222, 103, 86, 16, 99, 254, 64], kinds = ["mayhem", "mayhem", "aram", "mayhem", "solo", "mayhem", "normal", "classic"], some = (i: number, n: number) => ((i * 7919 + 31) % 97) % n;
  if (cmd === "take_champion") return new Promise((ok, no) => setTimeout(() => (new URLSearchParams(location.search).has("taken") ? no("Someone on your team was faster.") : ok(null)), 500));
  if (cmd === "get_update") { const u = new URLSearchParams(location.search).get("update"); return { version: "0.1.0", ready: u === "ready" ? "0.2.0" : "", trouble: u === "stuck" ? "Peel 0.2.0 is out, but it can’t replace itself in this folder. Move Peel.exe to another one, such as Documents, and open it there." : "" }; }
  if (cmd === "sight") return new URLSearchParams(location.search).get("sight") ?? "";
  if (cmd === "go_borderless") return new Promise((ok, no) => setTimeout(() => (new URLSearchParams(location.search).get("fullscreen") === "stuck" ? no("League kept Fullscreen. Change it in a game instead.") : ok(null)), 700));
  if (cmd === "set_camp_timers") return new Promise((ok, no) => setTimeout(() => (new URLSearchParams(location.search).get("timers") === "stuck" ? no("League kept it as it was. Change it in a game instead, under Interface.") : ok(null)), 400));
  if (cmd === "get_mine" && new URLSearchParams(location.search).has("fresh")) return new URLSearchParams(location.search).get("fresh") === "none" ? { whole: true, rank: "", points: {}, games: [], id: "one", last: "one", accounts: [] } : null;
  // &accounts for a second account, or =4 for more, with the longest name there is, one without a name and one without games. The third has a picture that Riot's site doesn't know yet.
  const q = new URLSearchParams(location.search), accounts = [["one", "Sample player#EUW", "Gold IV", 74, 53, 588], ["two", "Second one#0001", "", 26, 222, 29], ["three", "WWWWWWWWWWWWWWWW#WWWWW", "Grandmaster", 1204, 86, 999999], ["four", "", "Silver IV flex", 1, 0, null]].slice(0, q.has("accounts") ? +(q.get("accounts") || 2) : 1).map(([id, name, rank, games, champ, icon]) => ({ id, name, rank, games, champ, icon }));
  if (cmd === "get_mine" && args.account && args.account !== "one") { const me = accounts.find((a) => a.id === args.account)!, all = answer("get_mine") as any; return { ...all, id: me.id, rank: me.rank, whole: me.id !== "four", games: me.id === "four" ? [] : all.games.filter((g: any) => g.id % 3 === 0).map((g: any) => ({ ...g, at: g.at - 6e8 })) }; }
  if (cmd === "get_mine") return { whole: true, id: "one", last: "one", accounts, rank: "Gold IV", looks: { all: look(20), mayhem: look(20), aram: look(9), solo: look(3), rift: look(12) }, points: { 53: 52000, 222: 231000, 103: 18200, 86: 9100, 16: 1240000 },
    games: Array.from({ length: 74 }, (_, i) => ({ id: i + 1, at: Date.now() - i * 19e6 - 36e5, mode: kinds[some(i, 8)], champ: pool[Math.min(some(i, 8), some(i + 3, 8))], won: some(i, 9) > 3, remake: i === 6, kda: [some(i, 14), some(i + 1, 11), some(i + 2, 26)], secs: 900 + some(i, 90) * 14, damage: 9000 + some(i, 80) * 420, cs: 30 + some(i, 90), items: [3190, 3047, 3050, 3110, 3109, 3075].slice(0, 3 + some(i, 4)) })) };
  if (cmd === "get_game") return { won: true, remake: false, minutes: 21, damage_share: 0.18, kill_share: 0.62, form: 0.12, good: [note("Most crowd control in the game", "54 seconds. The next best had 45 seconds."), note("You won your lane", "1.1k gold ahead after 15 minutes, against {89}."), note("You came back from 4.2k gold behind", "That was at minute 14. After that, you were part of 11 of your team’s 18 kills.")], work: [note("8 of your 10 deaths got nothing back", "Nobody on their team died within 10 seconds of those. Go in when your team can follow you."), note("3 of your deaths cost an objective", "They took a turret and a dragon within 30 seconds of you dying. Play it safe when one of those is up next."), note("You died with 2.1k gold to spend", "That’s most of an item. Go back and buy it before the next fight.")], augments: [],
    seen: { parts: [0.9, 1.4, 1.8, 0.4, 0.95, 1.2, 0], kill_share: 0.62 }, story: { map: "bloom", foe: 0, tale: "Your team took the lead for good at minute 14. They were 2.4k ahead before that.",
      gold: Array.from({ length: 22 }, (_, i) => [i * 60, i < 2 ? 0 : Math.round(Math.sin(i / 3.3) * -2400 + (i > 13 ? (i - 13) * 700 : 0)), i < 2 ? 0 : Math.round(Math.cos(i / 4) * 900)]),
      kills: Array.from({ length: 60 }, (_, i) => ({ at: 80 + i * 19, x: 0.25 + some(i, 50) / 100, y: 0.75 - some(i, 50) / 100 + some(i + 5, 9) / 100, ours: i % 2 === 0, part: i % 6 === 1 ? "death" : i % 4 === 0 ? "assist" : i % 10 === 2 ? "kill" : "", killer: pool[i % 5], victim: pool[(i + 3) % 8] })),
      marks: [{ at: 500, ours: false, what: "Turret" }, { at: 760, ours: true, what: "Turret" }, { at: 1190, ours: true, what: "Inhibitor" }] },
    players: loading.map((p, i) => ({ champ: p.champ, name: p.name, ours: p.ours, me: p.me, kda: [some(i, 14), some(i + 1, 11), some(i + 2, 26)], damage: 30000 - i * 1900, taken: 21000 + i * 700, gold: 11000 - i * 200, heal: 900, cc: 20, cs: 40, vision: 0 })) };
  if (cmd === "get_tiers") { const own = args.mode !== "solo", some8 = own ? pool : [...pool, 122, 89, 51, 25, 201, 412, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12];
    return { patch: own ? "26.24" : "", champs: some8.map((champ, i) => ({ champ, role: own ? "" : roles[i % 5], main: true, grade: "SABCD"[Math.floor((i * 5) / some8.length)], rate: 0.532 - i * 0.002, ...(own ? { games: 0, picked: 0 } : { games: 148000 - i * 3100, picked: 0.07 }), banned: own ? 0 : 0.18 })) }; }
  if (cmd === "get_sheet") {
    const lane = roles.includes(args.spot), spot = args.spot || "MIDDLE", rift = lane || !args.spot, other = (champ: number, i: number, role = "") => ({ champ, role, rate: 0.475 + i * 0.009, games: 5200 - i * 240, feel: Math.min(2, Math.floor(i / 2) - 2) });
    const at = (id: string, grade: string, rate: number, place: number, of: number) => ({ id, grade, rate, games: roles.includes(id) ? 214000 : 0, picked: roles.includes(id) ? 0.107 : 0, banned: rift ? 0.044 : 0, place, of });
    return { champ: args.champ, title: "the sample champion", line: "A ranged mage and assassin. Deals mostly magic damage.", waiting: false, spot, spots: [at("MIDDLE", "S", 0.514, 1, 13), at("aram", "A", 0.51, 23, 173), at("mayhem", "S", 0.517, 20, 173)], combos: combos,
      kit: ["Passive", "First", "Second", "Third", "Ultimate"].map((n, i) => ({ name: `${n} ability`, icon: ["Ahri_SoulEater2.png", "AhriQ.png", "AhriW.png", "AhriE.png", "AhriR.png"][i], text: "A sample of what this ability does, in one or two sentences.", cooldown: i ? ["", "7", "9/8/7/6/5", "14", "130/105/80"][i] : "", cost: i === 1 ? "55/65/75/85/95 mana" : "" })),
      plan: { runes: { page: { primary: 8100, sub: 8200, perks: [8112, 8139, 8140, 8106, 8210, 8226, 5005, 5008, 5001] }, games: 64371, wins: 32652 }, start: [1056, 2003, 2003], items: [3118, 3020, 4645, 3157, 3089, 3135], more: [3100, 4629, 4646], spells: [4, 14], skills: "WQEQQRQWQWRWWEE", order: { champ: args.champ, start: ["W", "Q", "E"], max: ["Q", "W", "E"] }, styles: [] },
      against: rift ? [122, 89, 51, 25, 201, 1, 4, 7, 8, 99, 64].map((c, i) => other(c, i)) : [], with: rift ? [[64, "JUNGLE"], [254, "JUNGLE"], [222, "BOTTOM"], [51, "BOTTOM"], [89, "UTILITY"], [16, "UTILITY"]].map(([c, r], i) => ({ ...other(c as number, 6 - i, r as string), games: 500 - i * 60 })) : [],
      foe: rift ? 99 : 0, matchup: { tip: rift ? "A sample tip about this lane." : "", runes: null, waiting: false }, trend: rift ? [51.4, 51.2, 50.9, 51.1, 50.8, 51.2, 51.4, 51.3, 51.3, 51.3].map((r, i) => ({ name: `26.${15 + i}`, rate: r / 100, picked: 0.09 + i * 0.002, banned: 0.04 })) : [],
      lengths: rift ? [[0, 25, 0.503], [25, 30, 0.52], [30, 35, 0.517], [35, 40, 0.509], [40, 0, 0.496]] : [], failed: false, augments: spot === "mayhem" ? cards : [] };
  }
  if (cmd === "get_matchup") return { tip: `A sample tip about ${args.foe}.`, runes: null, waiting: false };
  if (cmd === "get_pros") return { won: 13, items: [[3118, 21], [4645, 17], [3089, 15], [3100, 15], [3157, 9], [3020, 12]], keystones: [[8112, 24]], games: Array.from({ length: 24 }, (_, i) => ({ day: `2026-11-${String(28 - i).padStart(2, "0")}`, player: `Player ${i + 1}`, team: "Sample team", foe: "Other team", event: "Sample league", won: some(i, 9) > 3, kda: [some(i, 9), some(i + 1, 6), some(i + 2, 12)], keystone: 8112, items: [3118, 4645, 3089, 3020].slice(some(i, 2)) })) };
  if (cmd === "get_patches") return [["26.24", "2026-12-08"], ["26.23", "2026-11-17"], ["26.22", "2026-11-03"]].map(([name, date]) => ({ id: `patch-${name.replace(".", "-")}`, name, date }));
  if (cmd === "get_patch") return { id: args.id, name: "26.24", date: "2026-12-08", intro: "Sample notes for looking at this page.", sections: [
    { name: "Champions", parts: [{ name: "Blitzcrank", icon: `https://ddragon.leagueoflegends.com/cdn/${V}/img/champion/Blitzcrank.png`, blocks: [{ kind: "why", text: "A sample reason." }, { kind: "head", text: "Q - Rocket Grab", icon: "" },
      { kind: "change", tag: "", what: "Damage", before: "105 / 155 / 205", after: "110 / 160 / 210" }, { kind: "change", tag: "New", what: "Range", before: "", after: "Goes a little further" }] }] },
    { name: "Bugfixes", parts: [{ name: "", icon: "", blocks: [{ kind: "group", text: "Augments" }, { kind: "change", tag: "", what: "", before: "", after: "Fixed a sample bug." }] }] }] };
  return undefined;
}
