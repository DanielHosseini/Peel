// The text of a release: what CHANGELOG.md says about that version, and how to get it. node scripts/notes.mjs 0.2.0
import { readFileSync } from "node:fs";
const version = process.argv[2], repo = /const REPO: &str = "(.*?)"/.exec(readFileSync("src-tauri/src/update.rs", "utf8"))[1];
const part = readFileSync("CHANGELOG.md", "utf8").replaceAll("\r\n", "\n").split(/^## /m).find((p) => p.split("\n")[0].trim() === version);
console.log(`${part ? part.slice(part.indexOf("\n")).trim() : "Small fixes."}

## Get it

Already have Peel? Then you don’t have to do anything, because it updates itself.

**Windows 10 or 11:** Download \`Peel.exe\` below, put it in a folder of your own, such as Documents, and open it. The first time, Windows may say that it doesn’t know the program. Click **More info**, then **Run anyway**.

**macOS 13 or newer:** Open Terminal and paste this line. A download from the browser won’t open, because Peel isn’t registered with Apple.

\`\`\`
curl -fsSL https://github.com/${repo}/releases/latest/download/install-mac.sh | bash
\`\`\``);
