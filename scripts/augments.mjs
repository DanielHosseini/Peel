// Turns what scripts/augments.page.js read into src-tauri/data/augments.json.
import { readFileSync, writeFileSync } from "node:fs";
const key = (name) => name.replace(/^Quest:\s*/i, "").toLowerCase().replace(/[^\p{L}\p{N}?]/gu, "");
const stop = (why) => { console.error(why + " Nothing was changed."); process.exit(1); };

if (!process.argv[2]) stop("Give the text file with what the page script read.");
const lines = readFileSync(process.argv[2], "utf8").split(/\r?\n/).filter(Boolean), take = (word) => lines.shift()?.match(`^${word} (.+)$`)?.[1] ?? stop(`"${word}" is missing.`);
// Riot's 26.24 is called 16.24 on OP.GG.
const patch = take("patch").match(/^(\d+)\.(\d+)$/) ?? stop("The pages are not all of one patch. Read them again.");
const cards = lines.splice(0, +take("cards")), rows = lines.splice(0, +take("champions")).map((l) => l.split(" "));
if (lines.join() !== "end") stop("The end is missing, so the text was cut off.");

const get = async (url) => { const r = await fetch(url); if (!r.ok) stop(`Could not get ${url}.`); return r.json(); };
const riot = "https://ddragon.leagueoflegends.com/", game = "https://raw.communitydragon.org/latest/plugins/rcp-be-lol-game-data/global/default/v1/";
const [all, lists, champs] = await Promise.all([get(game + "cherry-augments.json"), get(game + "augment-lists.json"), get(riot + "api/versions.json").then((v) => get(`${riot}cdn/${v[0]}/data/en_US/champion.json`))]);
const ids = new Map(Object.values(champs.data).map((c) => [c.id.toLowerCase(), +c.key])), out = {};
for (const [slug, counts, order] of rows) {
  const id = ids.get(slug) ?? stop(`Nobody is called ${slug}.`), list = order.match(/../g).map((s) => (s.charCodeAt(0) - 97) * 26 + s.charCodeAt(1) - 97), n = counts.split(",").map(Number);
  if (n[6]) stop(`${slug} has ${n[6]} cards with a badge that augments.page.js doesn't know.`);
  if (n.reduce((a, b) => a + b) !== list.length || new Set(list).size !== list.length || list.some((i) => !cards[i])) stop(`The cards of ${slug} don't add up.`);
  if (list.length < 100 || !n[0]) stop(`${slug} has only ${list.length} cards, ${n[0]} of them with the best badge.`);
  out[id] = n.slice(0, 6).map((k) => list.splice(0, k));
}
const nobody = [...ids].filter(([, id]) => !out[id]).map(([slug]) => slug);
if (nobody.length) stop(`Missing: ${nobody.join(", ")}.`);

// The cards the game can offer in Mayhem, to see whether both lists mean the same ones.
const names = new Map(all.map((a) => [a.augmentNameId.toLowerCase(), a.nameTRA.trim()]));
const pool = [...new Set((lists.find((l) => l.modeName === "KIWI")?.augmentList ?? stop("The game's Mayhem list is gone.")).map((p) => names.get(p.split("/").pop().toLowerCase())).filter(Boolean))].sort();
const known = new Set(cards.map(key)), real = new Set(all.map((a) => key(a.nameTRA)));
const odd = cards.filter((c) => !real.has(key(c)));
if (odd.length > 5) stop(`The game doesn't know these: ${odd.join(", ")}.`);

// The 15 champions whose badges are most like yours. A card that is not on your own page is judged by theirs: tried on cards that
// are on the page, that tells the better of two cards right 92 times in 100 (Mobalytics' list for everyone: 53, on patch 26.24).
const badge = Object.fromEntries(Object.entries(out).map(([id, t]) => [id, new Map(t.flatMap((l, n) => l.map((c) => [c, n])))]));
const like = (a, b) => {
  const both = [...a].filter(([c]) => b.has(c)).map(([c, n]) => [n, b.get(c)]), mean = (i) => both.reduce((s, p) => s + p[i], 0) / both.length, [x, y] = [mean(0), mean(1)];
  const sum = (f) => both.reduce((s, p) => s + f(p[0] - x, p[1] - y), 0);
  return sum((p, q) => p * q) / Math.sqrt(sum((p) => p * p) * sum((_, q) => q * q));
};
const alike = Object.fromEntries(Object.keys(out).map((id) => [id, Object.keys(out).filter((o) => o !== id).map((o) => [like(badge[id], badge[o]), +o]).sort((p, q) => q[0] - p[0]).slice(0, 15).map((p) => p[1])]));

const list = (o) => Object.entries(o).map(([id, t]) => `  "${id}": ${JSON.stringify(t)}`).join(",\n");
writeFileSync(new URL("../src-tauri/data/augments.json", import.meta.url), `{\n "patch": "${+patch[1] + 10}.${patch[2]}",\n "cards": ${JSON.stringify(cards)},\n "champs": {\n${list(out)}\n },\n "alike": {\n${list(alike)}\n }\n}\n`);
const per = Object.values(out).map((t) => t.flat().length).sort((a, b) => a - b);
console.log(`Patch ${+patch[1] + 10}.${patch[2]}: ${rows.length} champions, ${cards.length} cards, ${per[0]} to ${per.at(-1)} per champion.`);
if (odd.length) console.log(`Not in the game's own list: ${odd.join(", ")}`);
console.log(`Offered in Mayhem but on nobody's page (${pool.filter((n) => !known.has(key(n))).length}): ${pool.filter((n) => !known.has(key(n))).join(", ")}`);
