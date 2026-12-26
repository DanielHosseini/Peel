// Turns copied champion tier lists into src-tauri/data/champions.json.
// OP.GG gives the order and the tiers of both modes. Mobalytics (ARAM) and arammayhem.com (Mayhem) give the win rates.
// The tiers are pictures on OP.GG, so the place of the last champion in tiers 1 to 4 is given by hand.
import { readFileSync, writeFileSync } from "node:fs";
const stop = (why) => { console.error(why + " Nothing was changed."); process.exit(1); };
const [file, ...ends] = process.argv.slice(2);
if (!file) stop("Give the text file with the copied page.");
const text = readFileSync(file, "utf8"), lines = text.split(/\r?\n/).map((l) => l.trim()).filter(Boolean);
const has = (t) => text.includes(t), share = (t) => +(parseFloat(t) / 100).toFixed(4);
const [mode, order, patched] = has("ARAM: Mayhem champion tier list for patch") ? ["mayhem", true, /for patch (\d+\.\d+)/] : has("ARAM champion tier list for patch") ? ["aram", true, /for patch (\d+\.\d+)/]
  : has("GOD TIER") ? ["mayhem", false, /Updated for Patch (\d+\.\d+)/] : has("LoL ARAM Tier List") ? ["aram", false, /^\s*(1\d\.\d+)\s*$/m] : stop("This is none of the four known pages.");
// Riot's 26.24 is called 16.24 on OP.GG and Mobalytics.
const patch = text.match(patched)?.[1].replace(/^1\d/, (y) => +y + 10) ?? stop("No patch number found.");
const rows = [];
if (order) {
  // Number, name and, for ARAM only, a win rate.
  let i = lines.findIndex((l) => /^#\s+Champion$/.test(l)) + 1;
  while (i && lines[i] === String(rows.length + 1)) { rows.push({ name: lines[i + 1] }); i += /%$/.test(lines[i + 2]) ? 3 : 2; }
  const at = ends.map(Number);
  if (at.length !== 4 || at.some((n, i) => !(n > (at[i - 1] ?? 0) && n < rows.length))) stop("Give the place of the last champion in tiers 1, 2, 3 and 4 after the file.");
  rows.forEach((c, n) => { c.grade = "SABCD"[at.filter((e) => n >= e).length]; });
} else if (mode === "aram") {
  // Number, name twice, letter, the word for it, win rate, pick rate, games.
  lines.forEach((l, i) => { if (l !== String(rows.length + 1) || !lines[i + 1] || lines[i + 1] !== lines[i + 2]) return;
    const [won, picked, games] = lines.slice(i + 5, i + 8);
    if (![won, picked].every((t) => /^[\d.]+%$/.test(t)) || !/^[\d\s]+$/.test(games)) stop(`Could not read ${lines[i + 1]}.`);
    rows.push({ name: lines[i + 1], rate: share(won), picked: share(picked), games: +games.replace(/\s/g, "") }); });
} else {
  // Name twice, letter, sometimes a move up or down, win rate. The augments further down are left alone.
  const end = lines.indexOf("Augment Tier List");
  lines.slice(0, end < 0 ? undefined : end).forEach((l, i) => { if (l !== lines[i + 1] || !/^(S\+|[SABCD])$/.test(lines[i + 2])) return;
    const won = lines.slice(i + 3, i + 5).find((t) => /^[\d.]+%$/.test(t)) ?? stop(`Could not read ${l}.`);
    rows.push({ name: l, rate: share(won) }); });
}
// The game's own list says whether anyone is missing.
const get = async (path) => { const r = await fetch("https://ddragon.leagueoflegends.com/" + path); if (!r.ok) stop("Could not get the champion list."); return r.json(); };
const real = Object.values((await get(`cdn/${(await get("api/versions.json"))[0]}/data/en_US/champion.json`)).data).map((c) => c.name), names = rows.map((c) => c.name);
const missing = real.filter((n) => !names.includes(n)), unknown = names.filter((n, i) => !real.includes(n) || names.indexOf(n) !== i);
if (missing.length || unknown.length) stop(`Missing: ${missing.join(", ") || "nobody"}. Unknown or twice: ${unknown.join(", ") || "nobody"}.`);

const out = new URL("../src-tauri/data/champions.json", import.meta.url), all = JSON.parse(readFileSync(out, "utf8")), old = all[mode], by = (l) => new Map(l.map((c) => [c.name, c]));
if (order) {
  // Win rates of an older patch go, so they can't be mistaken for new ones.
  const had = old.patch === patch ? by(old.champs) : new Map();
  all[mode] = { patch, champs: rows.map((c) => { const { rate, picked, games } = had.get(c.name) ?? {}; return { ...c, rate, picked, games }; }) };
} else {
  if (old.patch !== patch) stop(`These win rates are for patch ${patch}, the list is for ${old.patch}. Add OP.GG's page for ${patch} first.`);
  const now = by(rows);
  old.champs = old.champs.map((c) => ({ name: c.name, grade: c.grade, ...now.get(c.name) }));
}
writeFileSync(out, "{" + Object.entries(all).map(([m, l]) => `\n "${m}": { "patch": "${l.patch}", "champs": [\n${l.champs.map((c) => "  " + JSON.stringify(c)).join(",\n")}\n ] }`).join(",") + "\n}\n");
const now = all[mode].champs;
console.log(`${mode}, patch ${patch}: ${now.length} champions (${[..."SABCD"].map((g) => `${g} ${now.filter((c) => c.grade === g).length}`).join(", ")}), ${now.filter((c) => c.rate).length} with a win rate.`);
