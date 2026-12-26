// Writes a version into the only two places that have it, Cargo.toml and Cargo.lock, and prints it: node scripts/version.mjs 0.2.0
// Without one it prints the version the project is at.
import { readFileSync, writeFileSync } from "node:fs";
const wanted = process.argv[2]?.trim(), stop = (why) => { console.error(why); process.exit(1); };
const places = [["src-tauri/Cargo.toml", /^version = "(.*)"/m], ["src-tauri/Cargo.lock", /name = "peel"\nversion = "(.*)"/]];
const read = (file) => readFileSync(file, "utf8").replaceAll("\r\n", "\n"), now = places[0][1].exec(read(places[0][0]))[1];
if (wanted) {
  if (!/^\d+\.\d+\.\d+$/.test(wanted)) stop(`“${wanted}” isn’t a version. It has to be three numbers, such as 0.2.0.`);
  const [a, b] = [wanted, now].map((v) => v.split(".").map(Number)), i = a.findIndex((n, k) => n !== b[k]);
  if (i >= 0 && a[i] < b[i]) stop(`This project is at ${now} already, so ${wanted} would be a step back.`);
  for (const [file, at] of places) { const text = read(file); if (!at.test(text)) stop(`There is no version in ${file}.`); writeFileSync(file, text.replace(at, (all, old) => all.replace(`"${old}"`, `"${wanted}"`))); }
}
console.log(wanted || now);
