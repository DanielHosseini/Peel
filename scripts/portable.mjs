// Builds the program and puts it at the top of the project as one file: Peel.exe. With --copy it only copies what was built last.
import { spawnSync } from "node:child_process";
import { copyFileSync, existsSync, readFileSync, renameSync, rmSync, statSync } from "node:fs";
import { homedir } from "node:os";
const [built, app, old] = ["src-tauri/target/release/peel.exe", "Peel.exe", "Peel.old.exe"], home = homedir();
if (!process.argv.includes("--copy")) {
  // Rust writes the path of every library into the program, and with it your Windows user name. This turns C:\Users\you into ~.
  const { CARGO_ENCODED_RUSTFLAGS: coded, RUSTFLAGS: plain } = process.env, hide = `--remap-path-prefix=${home}=~`;
  // Cargo takes flags from one place only. Join the ones in the environment, or else add to the ones in its config file.
  const given = coded !== undefined ? coded.split("\x1f") : plain?.split(" "), env = { ...process.env }, more = [];
  if (given) env.CARGO_ENCODED_RUSTFLAGS = [...given.filter(Boolean), hide].join("\x1f"); else more.push("--", "--config", `build.rustflags=[${JSON.stringify(hide)}]`);
  const { status } = spawnSync(process.execPath, ["node_modules/@tauri-apps/cli/tauri.js", "build", "--no-bundle", ...more], { stdio: "inherit", env });
  if (status !== 0) process.exit(status ?? 1);
}
const low = (b) => b.toString("latin1").toLowerCase();
if (low(readFileSync(built)).includes(low(Buffer.from(home)))) console.warn("Careful: this Peel.exe holds your Windows user name, so don't share it. Build it with pnpm portable, and without rustflags for one target in a cargo config.");
try { rmSync(old, { force: true }); } catch { /* the old version is still running */ }
let running = false;
try { copyFileSync(built, app); } catch (e) {
  if (e.code !== "EBUSY" && e.code !== "EPERM") throw e;
  // Windows won't overwrite a running program, but it can be renamed. It keeps running, and the next start is the new version.
  if (existsSync(old)) throw new Error("Two older versions are still running. Quit Peel from the tray icon and try again.");
  renameSync(app, old); copyFileSync(built, app); running = true;
}
console.log(`Peel.exe is ready, ${(statSync(app).size / 1e6).toFixed(1)} MB${running ? ". Open Peel again to switch to it." : ""}`);
