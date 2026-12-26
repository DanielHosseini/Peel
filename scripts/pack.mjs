// Puts what a Mac needs to build Peel into one file: Peel-Mac.tar.gz. The notes beside it stay here, as nothing is built from them.
import { spawnSync } from "node:child_process";
import { join } from "node:path";
// Windows' own tar. Other ones write your Windows user name next to every file.
const tar = process.platform === "win32" ? join(process.env.SystemRoot ?? "C:\\Windows", "System32", "tar.exe") : "tar";
const { status, error } = spawnSync(tar, ["-czf", "Peel-Mac.tar.gz", "--exclude=src-tauri/target", "build", "scripts", "src", "src-tauri", "static", "package.json", "pnpm-lock.yaml", "svelte.config.js", "tsconfig.json", "vite.config.js", "README.md"], { stdio: "inherit" });
if (error) throw error;
process.exit(status ?? 1);
