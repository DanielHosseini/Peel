// Signs and publishes the draft that GitHub built (.github/workflows/release.yml), so that every Peel out there finds it within a few hours.
//   pnpm release                          the draft that is waiting
//   pnpm release 0.2.0                    starts the build for Windows and Mac first, and waits for it. Add --windows or --mac for only one of them
//   pnpm release 0.2.0 --dry <folder>     a test: puts a release there from the Peel.exe that is here, without GitHub
// The key stays on this computer. So nobody who gets into the GitHub account can give people another program.
import { spawnSync } from "node:child_process";
import { createHash, createPublicKey, verify } from "node:crypto";
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { homedir, tmpdir } from "node:os";
import { join, resolve } from "node:path";

const args = process.argv.slice(2), has = (flag) => args.includes(flag), wanted = args.find((a) => /^\d/.test(a));
const dry = has("--dry") && resolve(args[args.indexOf("--dry") + 1]);
const stop = (why) => { console.error(why); process.exit(1); };
const nap = (seconds) => new Promise((r) => setTimeout(r, seconds * 1000));
/** Runs a program and gives what it printed, or null when it failed and that is allowed. */
const run = (what, args, { show, may } = {}) => {
  const r = spawnSync(what, args, { stdio: show ? "inherit" : ["ignore", "pipe", may ? "ignore" : "inherit"], encoding: "utf8" });
  if (!r.error && r.status === 0) return (r.stdout ?? "").trim();
  return may ? null : stop(`This didn’t work: ${what} ${args.join(" ")}`);
};
const rust = readFileSync("src-tauri/src/update.rs", "utf8"), said = (name) => new RegExp(`const ${name}: &str = "(.*?)"`).exec(rust)[1], repo = said("REPO");
const key = process.env.PEEL_KEY ?? join(homedir(), ".peel", "update.key"), WINDOWS = "Peel.exe", MAC = "Peel.app.tar.gz";
if (!existsSync(key)) stop(`The key that signs updates isn’t at ${key}. Put your copy of it back there. Without it, nobody’s Peel takes an update.`);
if (wanted && !/^\d+\.\d+\.\d+$/.test(wanted)) stop("A version is three numbers. For example: pnpm release 0.2.0");

/** Signs a file, and makes sure that the Peel people have will accept it: a wrong key would leave them all behind. */
function sign(at) {
  run(process.execPath, ["node_modules/@tauri-apps/cli/tauri.js", "signer", "sign", "-f", key, "-p", "", at]);
  const text = Buffer.from(readFileSync(`${at}.sig`, "utf8"), "base64").toString(), lines = text.split("\n").map((l) => l.trim()); rmSync(`${at}.sig`);
  const sig = Buffer.from(lines[1], "base64"), all = Buffer.from(lines[3], "base64"), pub = Buffer.from(said("KEY"), "base64");
  const known = createPublicKey({ key: Buffer.concat([Buffer.from("302a300506032b6570032100", "hex"), pub.subarray(10)]), format: "der", type: "spki" });
  const good = sig.subarray(0, 2).toString() === "ED" && sig.subarray(2, 10).equals(pub.subarray(2, 10)) && verify(null, createHash("blake2b512").update(readFileSync(at)).digest(), known, sig.subarray(10))
    && verify(null, Buffer.concat([sig.subarray(10), Buffer.from(lines[2].replace("trusted comment: ", ""))]), known, all);
  if (!good) stop(`The signature of ${at} doesn’t fit the key in update.rs, so nothing was published.`);
  return text;
}
/** What every Peel reads to find out about a new version: the version and the signature of each file, signed as well. */
function latest(version, files, work) {
  const release = JSON.stringify({ version, files: Object.fromEntries(files.map((f) => [f, sign(join(work, f))])) }), at = join(work, "release");
  writeFileSync(at, release); const signature = sign(at); rmSync(at);
  writeFileSync(join(work, "latest.json"), JSON.stringify({ release, signature }));
}

if (dry) {
  if (!wanted) stop("Which version? For example: pnpm release 0.2.0 --dry some-folder");
  const [newest, own] = [join(dry, "latest", "download"), join(dry, "download", `v${wanted}`)], files = [WINDOWS, MAC].filter((f) => existsSync(f));
  mkdirSync(newest, { recursive: true }); mkdirSync(own, { recursive: true });
  for (const f of files) copyFileSync(f, join(own, f));
  latest(wanted, files, own); copyFileSync(join(own, "latest.json"), join(newest, "latest.json")); rmSync(join(own, "latest.json"));
  console.log(`Peel ${wanted} is in ${dry}. Serve that folder and start Peel with PEEL_UPDATES set to its address.`);
  process.exit(0);
}

const gh = (...a) => run("gh", a), ask = (what) => JSON.parse(gh("api", what)), git = (...a) => run("git", a);
git("fetch", "--quiet", "origin", "main");
if (wanted) {
  if (git("status", "--porcelain")) stop("Some changes here aren’t committed yet, so they wouldn’t be in the release. Commit and push them first.");
  if (git("rev-parse", "HEAD") !== git("rev-parse", "origin/main")) stop("This folder and GitHub aren’t at the same commit. Push or pull first.");
  const platform = has("--windows") ? "Windows" : has("--mac") ? "Mac" : "Windows and Mac", known = () => JSON.parse(gh("run", "list", "--repo", repo, "--workflow", "release.yml", "--limit", "10", "--json", "databaseId")).map((r) => r.databaseId), before = new Set(known());
  gh("workflow", "run", "release.yml", "--repo", repo, "--ref", "main", "-f", `platform=${platform}`, "-f", `version=${wanted}`);
  let id; for (let i = 0; i < 20 && !id; i++) { await nap(3); id = known().find((x) => !before.has(x)); }
  if (!id) stop("GitHub didn’t start the build.");
  console.log(`GitHub is building Peel ${wanted} for ${platform}: https://github.com/${repo}/actions/runs/${id}`);
  run("gh", ["run", "watch", `${id}`, "--repo", repo, "--exit-status", "--interval", "20"], { show: true });
  git("fetch", "--quiet", "origin", "main");
}

const all = ask(`repos/${repo}/releases?per_page=30`), draft = all.find((r) => r.draft && (!wanted || r.tag_name === `v${wanted}`)), out = all.find((r) => !r.draft && !r.prerelease);
if (!draft) stop(`No draft is waiting. Start “Release files” at https://github.com/${repo}/actions, or type for example: pnpm release 0.2.0`);
const version = draft.tag_name.slice(1), commit = draft.target_commitish, built = [WINDOWS, MAC].filter((f) => draft.assets.some((a) => a.name === f));
if (!/^\d+\.\d+\.\d+$/.test(version) || !/^[0-9a-f]{40}$/.test(commit)) stop(`The draft ${draft.tag_name} wasn’t made by “Release files”, so it isn’t published.`);
if (!built.length) stop("There is no program in the draft yet.");
// What gets the signature has to come from the code on this computer. The only thing that may be new is the version, which GitHub writes.
const strange = (run("git", ["diff", "--name-only", "HEAD", commit], { may: true }) ?? stop("The draft was built from code that isn’t on GitHub’s main branch, so it isn’t published.")).split("\n").filter((f) => f && !/^src-tauri\/Cargo\.(toml|lock)$/.test(f));
if (strange.length) stop(`The draft was built from other code than what is here, so it isn’t published. These files differ:\n  ${strange.join("\n  ")}`);

const work = mkdtempSync(join(tmpdir(), "peel-release-"));
for (const f of built) {
  gh("release", "download", draft.tag_name, "--repo", repo, "--pattern", f, "--dir", work);
  gh("attestation", "verify", join(work, f), "--repo", repo, "--signer-workflow", `${repo}/.github/workflows/release.yml`, "--source-ref", "refs/heads/main", "--deny-self-hosted-runners");
  console.log(`${f} was built by GitHub from this code.`);
}
latest(version, built, work);
// Built for one system only: the other one keeps its last file, so that the download links go on working. It isn't in latest.json, so nobody updates to it.
const kept = [WINDOWS, MAC].filter((f) => !built.includes(f) && out?.assets.some((a) => a.name === f));
for (const f of kept) gh("release", "download", out.tag_name, "--repo", repo, "--pattern", f, "--dir", work);
if (kept.length) {
  const notes = join(work, "notes.md"), line = `Nothing is new on ${kept[0] === MAC ? "Mac" : "Windows"} in this version. The file for it is the same as before.`;
  if (!draft.body.includes(line)) { writeFileSync(notes, `${line}\n\n${draft.body}`); gh("release", "edit", draft.tag_name, "--repo", repo, "--notes-file", notes); }
}
gh("release", "upload", draft.tag_name, "--repo", repo, "--clobber", join(work, "latest.json"), ...kept.map((f) => join(work, f)));
gh("release", "edit", draft.tag_name, "--repo", repo, "--draft=false", "--latest");
// Reads it back the way Peel does.
const signed = readFileSync(join(work, "latest.json"), "utf8"), address = `https://github.com/${repo}/releases/latest/download/latest.json`;
let there = false; for (let i = 0; i < 10 && !there; i++) { there = (await fetch(address, { cache: "no-store" }).then((r) => r.text(), () => "")) === signed; if (!there) await nap(3); }
rmSync(work, { recursive: true, force: true });
if (!there) stop(`Peel ${version} is published, but ${address} doesn’t show it yet. Look there again in a few minutes.`);
if (run("git", ["merge", "--ff-only", "--quiet", commit], { may: true }) === null) console.warn("The new version number isn’t in this folder yet. Run git pull when your changes are committed.");
console.log(`Peel ${version} is out: https://github.com/${repo}/releases/tag/${draft.tag_name}\nEvery Peel updates itself within a few hours.`);
